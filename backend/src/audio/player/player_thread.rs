//! Thread de lecture : décode, pousse vers la sortie au rythme du matériel, écoute les ordres
//! entre deux écritures (au plus une période d'attente). Aucune panique : toute erreur est
//! renvoyée en événement et le lecteur revient au repos.

use super::audio_player::{PlaybackState, PlayerCommand, PlayerEvent, PlayerStatus};
use crate::audio::decoder::{AudioDecoder, AudioSpec, DecoderOptions, open_audio_decoder};
use crate::audio::output::{AudioOutput, OutputOptions, OutputState, open_audio_output};
use std::collections::VecDeque;
use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

/// Piste en cours de décodage.
struct Track {
    path: PathBuf,
    decoder: Box<dyn AudioDecoder>,
}

/// Portion du flux écrit appartenant à une piste. Les positions sont en trames source
/// comptées depuis le dernier vidage de la sortie.
struct Segment {
    path: PathBuf,
    spec: AudioSpec,
    total_frames: Option<u64>,
    /// Trames source déjà écrites quand la piste a commencé.
    start_written: u64,
    /// Position dans la piste de sa première trame écrite (après un déplacement).
    base_frame: u64,
}

/// Correspondance entre l'horloge matérielle et la position dans les pistes.
#[derive(Default)]
struct Timeline {
    segments: VecDeque<Segment>,
    written: u64,
    /// Trames source par trame matérielle (16 en DoP).
    ratio: u64,
}

/// Liaison avec la poignée : ordres, événements, état publié, file d'attente.
struct Link {
    commands: Receiver<PlayerCommand>,
    events: Sender<PlayerEvent>,
    status: Arc<Mutex<PlayerStatus>>,
    queue: VecDeque<PathBuf>,
}

impl Link {
    fn emit(&self, event: PlayerEvent) {
        // Personne n'écoute : sans importance.
        let _ = self.events.send(event);
    }

    fn publish(&self, change: impl FnOnce(&mut PlayerStatus)) {
        let mut status = self.status.lock().unwrap_or_else(PoisonError::into_inner);
        change(&mut status);
        status.queued = self.queue.len();
    }
}

/// Issue de l'écriture d'un bloc.
enum BlockOutcome {
    Written,
    EndOfStream,
    /// Un ordre exige d'abandonner le bloc ; `paused` : la sortie est restée en pause.
    Interrupted { command: PlayerCommand, paused: bool },
}

pub(super) struct PlayerThread {
    options: OutputOptions,
    link: Link,
    timeline: Timeline,
    output: Option<Box<dyn AudioOutput>>,
    /// Format source pour lequel la sortie a été ouverte.
    output_spec: Option<AudioSpec>,
    track: Option<Track>,
    paused: bool,
}

impl PlayerThread {
    pub(super) fn new(
        options: OutputOptions,
        commands: Receiver<PlayerCommand>,
        events: Sender<PlayerEvent>,
        status: Arc<Mutex<PlayerStatus>>,
    ) -> Self {
        Self {
            options,
            link: Link { commands, events, status, queue: VecDeque::new() },
            timeline: Timeline::default(),
            output: None,
            output_spec: None,
            track: None,
            paused: false,
        }
    }

    pub(super) fn run(mut self) {
        loop {
            let active = self.track.is_some() && !self.paused;
            let command = if active {
                match self.link.commands.try_recv() {
                    Ok(command) => Some(command),
                    Err(TryRecvError::Empty) => None,
                    Err(TryRecvError::Disconnected) => Some(PlayerCommand::Shutdown),
                }
            } else {
                Some(self.link.commands.recv().unwrap_or(PlayerCommand::Shutdown))
            };
            let result = match command {
                Some(PlayerCommand::Shutdown) => break,
                Some(command) => self.handle(command),
                None => self.pump(),
            };
            if let Err(error) = result {
                self.fail(error);
            }
        }
        self.release_output();
    }

    fn handle(&mut self, command: PlayerCommand) -> io::Result<()> {
        match command {
            PlayerCommand::Play(path) => {
                self.link.queue.clear();
                self.start(path)
            }
            PlayerCommand::Enqueue(path) => {
                self.link.queue.push_back(path);
                self.link.publish(|_| {});
                if self.track.is_none() { self.start_next_in_queue() } else { Ok(()) }
            }
            PlayerCommand::Pause => {
                if let (Some(output), Some(_)) = (self.output.as_mut(), self.track.as_ref()) {
                    output.pause()?;
                    self.paused = true;
                    self.link.publish(|status| status.state = PlaybackState::Paused);
                }
                Ok(())
            }
            PlayerCommand::Resume => {
                if let (Some(output), true) = (self.output.as_mut(), self.paused) {
                    output.resume()?;
                    self.paused = false;
                    self.link.publish(|status| status.state = PlaybackState::Playing);
                }
                Ok(())
            }
            PlayerCommand::Seek(seconds) => self.seek(seconds),
            PlayerCommand::Stop => {
                self.link.queue.clear();
                self.stop_playback();
                Ok(())
            }
            PlayerCommand::Shutdown => Ok(()),
        }
    }

    /// Ouvre une piste et la joue immédiatement (la précédente est abandonnée).
    fn start(&mut self, path: PathBuf) -> io::Result<()> {
        let decoder = open_audio_decoder(&path, DecoderOptions::default())
            .map_err(|error| io::Error::new(error.kind(), format!("{} : {error}", path.display())))?;
        let mut decoder = decoder;
        let spec = decoder.spec();
        let reuse = self.output_spec == Some(spec) && self.output.is_some();
        if reuse {
            if let Some(output) = self.output.as_mut() {
                output.flush()?;
                output.resume()?;
            }
        } else {
            self.release_output();
            let (output, opened) = open_with_dsd_fallback(decoder, &self.options)?;
            decoder = opened;
            self.output_spec = Some(decoder.spec());
            self.output = Some(output);
        }
        self.paused = false;
        self.begin_track(path, decoder, false);
        Ok(())
    }

    /// Repart de zéro sur la sortie (qui vient d'être vidée ou ouverte).
    fn begin_track(&mut self, path: PathBuf, decoder: Box<dyn AudioDecoder>, gapless: bool) {
        let spec = decoder.spec();
        let total_frames = decoder.total_frames();
        let Some(hardware) = self.output.as_ref().map(|output| output.format().clone()) else {
            return;
        };
        if !gapless {
            self.timeline = Timeline {
                segments: VecDeque::new(),
                written: 0,
                ratio: hardware.source_frames_per_hardware_frame(),
            };
            self.link.emit(PlayerEvent::TrackStarted { path: path.clone(), hardware: hardware.clone(), gapless: false });
            let shown = path.clone();
            self.link.publish(|status| {
                *status = PlayerStatus {
                    state: PlaybackState::Playing,
                    path: Some(shown),
                    source: Some(spec),
                    hardware: Some(hardware),
                    duration_seconds: total_frames.map(|frames| frames as f64 / f64::from(spec.sample_rate)),
                    ..PlayerStatus::default()
                };
            });
        }
        self.timeline.segments.push_back(Segment {
            path: path.clone(),
            spec,
            total_frames,
            start_written: self.timeline.written,
            base_frame: 0,
        });
        self.track = Some(Track { path, decoder });
    }

    fn start_next_in_queue(&mut self) -> io::Result<()> {
        match self.link.queue.pop_front() {
            Some(path) => self.start(path),
            None => Ok(()),
        }
    }

    fn seek(&mut self, seconds: f64) -> io::Result<()> {
        let (Some(track), Some(output)) = (self.track.as_mut(), self.output.as_mut()) else {
            return Ok(());
        };
        let spec = track.decoder.spec();
        output.flush()?;
        let target = (seconds * f64::from(spec.sample_rate)) as u64;
        let reached = track.decoder.seek(target)?;
        let total_frames = track.decoder.total_frames();
        self.timeline.segments.clear();
        self.timeline.written = 0;
        self.timeline.segments.push_back(Segment {
            path: track.path.clone(),
            spec,
            total_frames,
            start_written: 0,
            base_frame: reached,
        });
        let position = reached as f64 / f64::from(spec.sample_rate);
        let path = track.path.clone();
        self.link.publish(|status| {
            status.path = Some(path);
            status.position_seconds = position;
            status.played_hardware_frames = 0;
        });
        Ok(())
    }

    /// Décode un bloc et l'écrit en entier, en restant à l'écoute des ordres.
    fn pump(&mut self) -> io::Result<()> {
        let (Some(track), Some(output)) = (self.track.as_mut(), self.output.as_mut()) else {
            return Ok(());
        };
        match write_block(track.decoder.as_mut(), output.as_mut(), &mut self.link, &mut self.timeline)? {
            BlockOutcome::Written => Ok(()),
            BlockOutcome::EndOfStream => self.end_of_track(),
            BlockOutcome::Interrupted { command, paused } => {
                self.paused = paused;
                self.handle(command)
            }
        }
    }

    /// Fin du décodage : enchaîne le suivant de même format sans blanc, sinon vide la sortie.
    fn end_of_track(&mut self) -> io::Result<()> {
        while let Some(path) = self.link.queue.pop_front() {
            let decoder = match open_audio_decoder(&path, DecoderOptions::default()) {
                Ok(decoder) => decoder,
                Err(error) => {
                    self.link.emit(PlayerEvent::Error { path: Some(path.clone()), message: error.to_string() });
                    continue;
                }
            };
            if Some(decoder.spec()) == self.output_spec {
                self.begin_track(path, decoder, true);
                return Ok(());
            }
            // Format différent : jouer la fin de la piste courante puis rouvrir.
            self.finish_audible_tracks()?;
            self.release_output();
            let (output, decoder) = open_with_dsd_fallback(decoder, &self.options)?;
            self.output_spec = Some(decoder.spec());
            self.output = Some(output);
            self.begin_track(path, decoder, false);
            return Ok(());
        }
        self.finish_audible_tracks()?;
        self.release_output();
        self.track = None;
        self.link.emit(PlayerEvent::QueueFinished);
        self.link.publish(|status| status.state = PlaybackState::Idle);
        Ok(())
    }

    /// Laisse la sortie jouer ce qui reste, puis signale la fin des pistes encore audibles.
    fn finish_audible_tracks(&mut self) -> io::Result<()> {
        if let Some(output) = self.output.as_mut() {
            output.drain()?;
            self.timeline.update(output.as_ref(), &self.link)?;
        }
        while let Some(segment) = self.timeline.segments.pop_front() {
            self.link.emit(PlayerEvent::TrackEnded { path: segment.path });
        }
        Ok(())
    }

    fn stop_playback(&mut self) {
        if let Some(output) = self.output.as_mut() {
            let _ = output.flush();
        }
        self.release_output();
        self.track = None;
        self.paused = false;
        self.timeline = Timeline::default();
        self.link.publish(|status| {
            *status = PlayerStatus { last_error: status.last_error.take(), ..PlayerStatus::default() };
        });
    }

    fn release_output(&mut self) {
        if let Some(mut output) = self.output.take() {
            let _ = output.close();
        }
        self.output_spec = None;
    }

    fn fail(&mut self, error: io::Error) {
        let path = self.track.as_ref().map(|track| track.path.clone());
        let message = error.to_string();
        self.link.emit(PlayerEvent::Error { path, message: message.clone() });
        self.stop_playback();
        self.link.queue.clear();
        self.link.publish(|status| status.last_error = Some(message));
    }
}

/// Écrit tout un bloc. Entre deux écritures (une période au plus), traite les ordres :
/// la pause se fait ici même, sans perdre le bloc en cours.
/// Ouvre la sortie pour ce décodeur. Si un flux DSD n'est accepté ni en natif ni en DoP,
/// il est converti en PCM 176,4 kHz (192 kHz pour la famille 48 kHz) et la sortie rouverte.
fn open_with_dsd_fallback(
    decoder: Box<dyn AudioDecoder>,
    options: &OutputOptions,
) -> io::Result<(Box<dyn AudioOutput>, Box<dyn AudioDecoder>)> {
    let spec = decoder.spec();
    match open_audio_output(spec, options) {
        Ok(output) => Ok((output, decoder)),
        Err(error) if spec.format == crate::audio::decoder::SampleFormat::Dsd => {
            let rate = if spec.sample_rate % 352_800 == 0 { 176_400 } else { 192_000 };
            let converted: Box<dyn AudioDecoder> =
                Box::new(crate::audio::transcoder::DsdPcmDecoder::new(decoder, rate).map_err(|_| error)?);
            let output = open_audio_output(converted.spec(), options)?;
            Ok((output, converted))
        }
        Err(error) => Err(error),
    }
}

fn write_block(
    decoder: &mut dyn AudioDecoder,
    output: &mut dyn AudioOutput,
    link: &mut Link,
    timeline: &mut Timeline,
) -> io::Result<BlockOutcome> {
    let Some(block) = decoder.next_block()? else {
        return Ok(BlockOutcome::EndOfStream);
    };
    let mut offset = 0;
    while offset < block.frames {
        loop {
            let command = match link.commands.try_recv() {
                Ok(command) => command,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => PlayerCommand::Shutdown,
            };
            match command {
                PlayerCommand::Pause => {
                    output.pause()?;
                    link.publish(|status| status.state = PlaybackState::Paused);
                    if let Some(command) = wait_while_paused(output, link)? {
                        return Ok(BlockOutcome::Interrupted { command, paused: true });
                    }
                }
                PlayerCommand::Resume => {}
                PlayerCommand::Enqueue(path) => {
                    link.queue.push_back(path);
                    link.publish(|_| {});
                }
                command => return Ok(BlockOutcome::Interrupted { command, paused: false }),
            }
        }
        let consumed = output.write(&block, offset)?;
        if consumed == 0 {
            return Err(io::Error::other("La sortie n'a consommé aucune trame"));
        }
        offset += consumed;
        timeline.written += consumed as u64;
        timeline.update(output, link)?;
    }
    Ok(BlockOutcome::Written)
}

/// Bloque jusqu'à la reprise (`None`) ou jusqu'à un ordre qui abandonne le bloc.
fn wait_while_paused(output: &mut dyn AudioOutput, link: &mut Link) -> io::Result<Option<PlayerCommand>> {
    loop {
        match link.commands.recv().unwrap_or(PlayerCommand::Shutdown) {
            PlayerCommand::Resume => {
                output.resume()?;
                link.publish(|status| status.state = PlaybackState::Playing);
                return Ok(None);
            }
            PlayerCommand::Pause => {}
            PlayerCommand::Enqueue(path) => {
                link.queue.push_back(path);
                link.publish(|_| {});
            }
            command => return Ok(Some(command)),
        }
    }
}

impl Timeline {
    /// Lit l'horloge, bascule sur la piste suivante quand elle devient audible, publie l'état.
    fn update(&mut self, output: &dyn AudioOutput, link: &Link) -> io::Result<()> {
        let played_hardware = output.played_frames()?;
        let sampled_at = Instant::now();
        let latency = output.latency_frames()?;
        let played = played_hardware * self.ratio.max(1);
        while self.segments.len() > 1 && self.segments.get(1).is_some_and(|next| played >= next.start_written) {
            if let Some(finished) = self.segments.pop_front() {
                link.emit(PlayerEvent::TrackEnded { path: finished.path });
            }
            if let Some(started) = self.segments.front() {
                link.emit(PlayerEvent::TrackStarted {
                    path: started.path.clone(),
                    hardware: output.format().clone(),
                    gapless: true,
                });
            }
        }
        let Some(segment) = self.segments.front() else {
            return Ok(());
        };
        let rate = f64::from(segment.spec.sample_rate.max(1));
        let frame = segment.base_frame + played.saturating_sub(segment.start_written);
        let position = frame as f64 / rate;
        let duration = segment.total_frames.map(|frames| frames as f64 / rate);
        let path = segment.path.clone();
        let spec = segment.spec;
        let state = match output.state() {
            OutputState::Paused => PlaybackState::Paused,
            _ => PlaybackState::Playing,
        };
        link.publish(|status| {
            if status.path.as_ref() != Some(&path) {
                status.path = Some(path);
                status.source = Some(spec);
                status.duration_seconds = duration;
            }
            status.state = state;
            status.position_seconds = position;
            status.played_hardware_frames = played_hardware;
            status.clock_sampled_at = Some(sampled_at);
            status.latency_frames = latency;
        });
        Ok(())
    }
}
