//! Rendu d'une piste pour AirPlay : l'appareil reçoit du 44,1 kHz stéréo.
//! Le fichier est décodé par karbon-audio (DSD converti en PCM, multicanal
//! réduit en stéréo BS.775), rééchantillonné au besoin, puis livré en
//! échantillons entrelacés à l'émetteur.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use karbon_audio::decoder::{AudioDecoder, AudioPlanes, DecoderOptions, SampleFormat, open_audio_track};
use karbon_audio::dsp::{downmix_stereo, stereo_coefficients};
use karbon_audio::resampler::{AudioResampler, ResamplerQuality};
use karbon_audio::transcoder::DsdPcmDecoder;

use crate::core::network_player::airplay::sender::{CHANNELS, SAMPLE_RATE, Track};
use crate::core::network_player::airplay::track_state::{PlaybackAtomics, SymphoniaSharedState};

/// Une piste prête pour l'émetteur, et le drapeau levé à sa fin.
pub struct RenderedTrack {
    pub track: Track,
    pub finished: Arc<AtomicBool>,
    pub atomics: PlaybackAtomics,
    pub shared: SymphoniaSharedState,
}

struct Renderer {
    decoder: Box<dyn AudioDecoder>,
    resampler: Option<AudioResampler>,
    downmix: Vec<(f32, f32)>,
    source_rate: u32,
    /// Échantillons stéréo prêts, entrelacés.
    ready: VecDeque<f32>,
    planes: Vec<Vec<f32>>,
    stereo: [Vec<f32>; 2],
    resampled: Vec<Vec<f32>>,
    ended: bool,
}

impl Renderer {
    /// Décode le bloc suivant dans `ready` ; faux à la fin du fichier.
    fn decode(&mut self) -> bool {
        let block = match self.decoder.next_block() {
            Ok(Some(block)) => block,
            _ => {
                if let Some(resampler) = &mut self.resampler {
                    self.resampled.iter_mut().for_each(Vec::clear);
                    resampler.flush(&mut self.resampled);
                    interleave(&self.resampled, &mut self.ready);
                }
                return false;
            }
        };
        let channels = usize::from(block.spec.channels);
        self.planes.resize_with(channels, Vec::new);
        for (channel, plane) in self.planes.iter_mut().enumerate() {
            plane.clear();
            match block.planes {
                AudioPlanes::Int(planes) => {
                    let bits = match block.spec.format {
                        SampleFormat::Int { bits } => bits,
                        _ => 32,
                    };
                    let scale = 1.0 / (1u64 << (bits - 1)) as f32;
                    plane.extend(planes[channel][..block.frames].iter().map(|&s| s as f32 * scale));
                }
                AudioPlanes::Float(planes) => plane.extend_from_slice(&planes[channel][..block.frames]),
                AudioPlanes::Dsd(_) => {}
            }
        }
        // Stéréo : mono dupliqué, multicanal réduit
        let stereo: &[Vec<f32>] = match channels {
            1 => {
                self.stereo = [self.planes[0].clone(), self.planes[0].clone()];
                &self.stereo
            }
            2 => &self.planes,
            _ => {
                downmix_stereo(&self.planes, block.frames, &self.downmix, &mut self.stereo);
                &self.stereo
            }
        };
        match &mut self.resampler {
            Some(resampler) => {
                self.resampled.iter_mut().for_each(Vec::clear);
                let input: Vec<&[f32]> = stereo.iter().map(Vec::as_slice).collect();
                resampler.process(&input, &mut self.resampled);
                interleave(&self.resampled, &mut self.ready);
            }
            None => interleave(stereo, &mut self.ready),
        }
        true
    }

    fn seek(&mut self, frame_at_44k: usize) {
        let source_frame = frame_at_44k as u64 * u64::from(self.source_rate) / u64::from(SAMPLE_RATE);
        if let Err(e) = self.decoder.seek(source_frame) {
            tracing::warn!("📡 AirPlay : déplacement à la trame {source_frame} refusé par le décodeur : {e}");
        }
        self.ready.clear();
        self.ended = false;
        if self.resampler.is_some() {
            self.resampler = Some(AudioResampler::with_quality(self.source_rate, SAMPLE_RATE, 2, ResamplerQuality::High));
        }
    }
}

fn interleave(planes: &[Vec<f32>], out: &mut VecDeque<f32>) {
    let frames = planes.first().map_or(0, Vec::len);
    for index in 0..frames {
        out.push_back(planes[0][index]);
        out.push_back(planes.get(1).map_or(planes[0][index], |p| p[index]));
    }
}

/// Prépare la piste `path` (chemin de bibliothèque : fichier ou piste d'image SACD)
/// pour l'émetteur AirPlay.
pub fn render(path: &Path) -> std::io::Result<RenderedTrack> {
    let track = crate::utils::files::track_path::track_ref(&path.to_string_lossy());
    let mut decoder = open_audio_track(&track.path, track.track, DecoderOptions::default())?;
    if decoder.spec().format == SampleFormat::Dsd {
        decoder = Box::new(DsdPcmDecoder::new(decoder, 176_400)?);
    }
    let spec = decoder.spec();
    let channels = usize::from(spec.channels);
    let resampler = (spec.sample_rate != SAMPLE_RATE).then(|| AudioResampler::with_quality(spec.sample_rate, SAMPLE_RATE, 2, ResamplerQuality::High));

    let atomics = PlaybackAtomics::default();
    atomics.volume.store(100, Ordering::Relaxed);
    let shared = SymphoniaSharedState::default();
    let finished = Arc::new(AtomicBool::new(false));

    let mut state = Renderer {
        decoder,
        resampler,
        downmix: if channels > 2 { stereo_coefficients(channels) } else { Vec::new() },
        source_rate: spec.sample_rate,
        ready: VecDeque::new(),
        planes: Vec::new(),
        stereo: [Vec::new(), Vec::new()],
        resampled: vec![Vec::new(), Vec::new()],
        ended: false,
    };

    let (position, seek_flush, pending) = (atomics.current_position_frames.clone(), shared.seek_flush.clone(), shared.pending_seek_frames.clone());
    let done = finished.clone();
    let render = Box::new(move |out: &mut [f32]| {
        // Déplacement demandé (seek ou reprise après pause) : appliqué avant de rendre
        if seek_flush.load(Ordering::Acquire) {
            let target = pending.swap(usize::MAX, Ordering::AcqRel);
            if target != usize::MAX {
                state.seek(target);
                position.store(target, Ordering::Release);
                done.store(false, Ordering::Release);
            }
            seek_flush.store(false, Ordering::Release);
        }
        while state.ready.len() < out.len() && !state.ended {
            if !state.decode() {
                state.ended = true;
            }
        }
        let available = state.ready.len().min(out.len());
        for (slot, sample) in out.iter_mut().zip(state.ready.drain(..available)) {
            *slot = sample;
        }
        out[available..].iter_mut().for_each(|s| *s = 0.0);
        position.fetch_add(available / usize::from(CHANNELS), Ordering::Relaxed);
        if state.ended && state.ready.is_empty() {
            done.store(true, Ordering::Release);
        }
    });

    Ok(RenderedTrack {
        track: Track { render, atomics: atomics.clone(), shared: shared.clone() },
        finished,
        atomics,
        shared,
    })
}
