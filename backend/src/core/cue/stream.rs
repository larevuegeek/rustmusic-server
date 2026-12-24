//! Flux d'une piste CUE pour une réponse HTTP : le passage est toujours converti, en FLAC ou en
//! WAVE (sans nouvelle perte), en AAC seulement si on le demande. Mêmes règles que le moteur.

use std::io::{self, Read};
use std::path::Path;

use karbon_audio::decoder::{AudioDecoder, AudioSpec, SampleFormat};
use karbon_audio::dsp::{DownmixedDecoder, EqualizedDecoder};
use karbon_audio::encoder::aac::supported_sample_rate;
use karbon_audio::streaming::{ClientFormats, StreamFormat, StreamOptions};
use karbon_audio::transcoder::{DsdPcmDecoder, TranscodeContainer, TranscodeOptions, Transcoder};

use super::bounds::CueBounds;
use super::decoder::CueDecoder;

/// Fréquence la plus haute d'un flux AAC servi en streaming.
const AAC_MAX_SAMPLE_RATE: u32 = 48_000;

pub struct CueStream {
    transcoder: Transcoder,
    container: TranscodeContainer,
}

impl CueStream {
    pub fn open(file: &Path, bounds: CueBounds, options: &StreamOptions, client: &ClientFormats) -> io::Result<Self> {
        let mut decoder: Box<dyn AudioDecoder> = Box::new(CueDecoder::open(file, bounds)?);
        let spec = decoder.spec();
        let target = match options.format {
            StreamFormat::Auto | StreamFormat::Original => client
                .transcode_target()
                .ok_or_else(|| io::Error::new(io::ErrorKind::Unsupported, "Aucun format que le client sache lire"))?,
            other => other,
        };
        if options.start_seconds > 0.0 {
            let start = decoder.seek_near((options.start_seconds * f64::from(spec.sample_rate)) as u64)?;
            decoder = Box::new(StartedAt { inner: decoder, start });
        }
        let mut rate = if target == StreamFormat::Aac { aac_rate(spec, options.max_sample_rate) } else { target_rate(spec, options.max_sample_rate) };
        let equalizer = options.equalizer.as_ref().filter(|settings| !settings.is_neutral());
        let fold_to = client.max_channels().filter(|&max| spec.channels > max).map(|max| max.min(2));
        if (equalizer.is_some() || fold_to.is_some()) && spec.format == SampleFormat::Dsd {
            decoder = Box::new(DsdPcmDecoder::new(decoder, rate.unwrap_or(dsd_pcm_rate(spec)))?);
            rate = None;
        }
        if let Some(channels) = fold_to {
            decoder = Box::new(DownmixedDecoder::new(decoder, channels)?);
        }
        if let Some(settings) = equalizer {
            settings.validate()?;
            decoder = Box::new(EqualizedDecoder::new(decoder, settings)?);
        }
        let container = match target {
            StreamFormat::Wav => TranscodeContainer::Wav,
            StreamFormat::Aac => TranscodeContainer::Aac,
            _ => TranscodeContainer::Flac,
        };
        let mut transcode = TranscodeOptions::new(container);
        transcode.sample_rate = rate;
        transcode.bitrate = options.bitrate;
        let source_bits = match spec.format {
            SampleFormat::Int { bits } => bits,
            _ => 24,
        };
        transcode.bits = Some(source_bits.min(24).min(options.max_bits.unwrap_or(24)).max(8));
        Ok(Self { transcoder: Transcoder::new(decoder, transcode)?, container })
    }

    pub fn mime_type(&self) -> &'static str {
        self.container.mime_type()
    }

    /// Forme du signal envoyé.
    pub fn spec(&self) -> AudioSpec {
        let format = if self.container.is_lossy() { SampleFormat::Float } else { SampleFormat::Int { bits: self.transcoder.bits() } };
        AudioSpec { sample_rate: self.transcoder.sample_rate(), channels: self.transcoder.output_channels(), format }
    }
}

impl Read for CueStream {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.transcoder.read(buffer)
    }
}

/// PCM d'un DSD converti : 88,2 kHz pour le DSD64, 176,4 kHz au-delà.
fn dsd_pcm_rate(spec: AudioSpec) -> u32 {
    if spec.sample_rate > 3_072_000 { 176_400 } else { 88_200 }
}

/// `None` : la fréquence du fichier ; sinon la plus haute de sa famille sous la limite.
fn target_rate(spec: AudioSpec, max: Option<u32>) -> Option<u32> {
    let dsd = spec.format == SampleFormat::Dsd;
    let source = if dsd { dsd_pcm_rate(spec) } else { spec.sample_rate };
    let Some(max) = max.filter(|&max| max < source) else { return dsd.then_some(source) };
    let mut rate = if source % 44_100 == 0 { 44_100 } else { 48_000 };
    while rate * 2 <= max {
        rate *= 2;
    }
    Some(rate.min(max))
}

fn aac_rate(spec: AudioSpec, max: Option<u32>) -> Option<u32> {
    let limit = max.map_or(AAC_MAX_SAMPLE_RATE, |max| max.min(AAC_MAX_SAMPLE_RATE));
    let dsd = spec.format == SampleFormat::Dsd;
    let source = if dsd { dsd_pcm_rate(spec) } else { spec.sample_rate };
    if !dsd && source <= limit && supported_sample_rate(source) {
        return None;
    }
    let family: u32 = if source % 11_025 == 0 { 44_100 } else { 48_000 };
    (8_000..=family.min(limit)).rev().find(|&rate| supported_sample_rate(rate))
}

/// Flux repris en cours de piste : durée et positions comptées depuis là.
struct StartedAt {
    inner: Box<dyn AudioDecoder>,
    start: u64,
}

impl AudioDecoder for StartedAt {
    fn spec(&self) -> AudioSpec {
        self.inner.spec()
    }

    fn total_frames(&self) -> Option<u64> {
        self.inner.total_frames().map(|total| total.saturating_sub(self.start))
    }

    fn estimated_total_frames(&self) -> Option<u64> {
        self.inner.estimated_total_frames().map(|total| total.saturating_sub(self.start))
    }

    fn next_block(&mut self) -> io::Result<Option<karbon_audio::decoder::AudioBlock<'_>>> {
        self.inner.next_block()
    }

    fn seek(&mut self, frame: u64) -> io::Result<u64> {
        Ok(self.inner.seek(frame + self.start)?.saturating_sub(self.start))
    }
}
