//! Lecteur audio : une poignée légère côté appelant, un thread dédié côté son.
//! Les ordres partent par canal ; l'état courant se lit dans un instantané partagé ;
//! les changements (début/fin de piste, erreur) arrivent par un second canal.

use super::player_thread::PlayerThread;
use crate::audio::decoder::AudioSpec;
use crate::audio::output::{HardwareFormat, OutputOptions};
use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq)]
pub(super) enum PlayerCommand {
    /// Remplace la lecture en cours (et vide la file).
    Play(PathBuf),
    /// Ajoute en fin de file ; enchaîné sans blanc si le format est identique.
    Enqueue(PathBuf),
    Pause,
    Resume,
    Seek(f64),
    Stop,
    Shutdown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlaybackState {
    #[default]
    Idle,
    Playing,
    Paused,
}

/// Instantané de l'état du lecteur.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlayerStatus {
    pub state: PlaybackState,
    /// Piste entendue (pas forcément celle en cours de décodage pendant un enchaînement).
    pub path: Option<PathBuf>,
    pub source: Option<AudioSpec>,
    pub hardware: Option<HardwareFormat>,
    /// Position entendue dans la piste, d'après l'horloge du périphérique.
    pub position_seconds: f64,
    pub duration_seconds: Option<f64>,
    /// Trames matérielles jouées depuis le dernier déplacement (compteur brut de l'horloge).
    pub played_hardware_frames: u64,
    /// Instant de lecture de ce compteur (pour mesurer le rythme de l'horloge).
    pub clock_sampled_at: Option<Instant>,
    /// Trames écrites pas encore entendues.
    pub latency_frames: u64,
    /// Fichiers en attente dans la file.
    pub queued: usize,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PlayerEvent {
    /// Une piste devient audible ; `gapless` : enchaînée sans réouvrir le périphérique.
    TrackStarted { path: PathBuf, hardware: HardwareFormat, gapless: bool },
    /// Une piste a été entièrement jouée.
    TrackEnded { path: PathBuf },
    /// Plus rien à jouer.
    QueueFinished,
    Error { path: Option<PathBuf>, message: String },
}

pub struct AudioPlayer {
    commands: Sender<PlayerCommand>,
    events: Receiver<PlayerEvent>,
    status: Arc<Mutex<PlayerStatus>>,
    thread: Option<JoinHandle<()>>,
}

impl AudioPlayer {
    /// Démarre le thread de lecture ; le périphérique n'est ouvert qu'au premier `play`.
    pub fn new(options: OutputOptions) -> io::Result<Self> {
        let (command_sender, command_receiver) = mpsc::channel();
        let (event_sender, event_receiver) = mpsc::channel();
        let status = Arc::new(Mutex::new(PlayerStatus::default()));
        let worker = PlayerThread::new(options, command_receiver, event_sender, Arc::clone(&status));
        let thread = std::thread::Builder::new().name("rustmusic-audio".into()).spawn(move || worker.run())?;
        Ok(Self { commands: command_sender, events: event_receiver, status, thread: Some(thread) })
    }

    pub fn play(&self, path: impl Into<PathBuf>) -> io::Result<()> {
        self.send(PlayerCommand::Play(path.into()))
    }

    pub fn enqueue(&self, path: impl Into<PathBuf>) -> io::Result<()> {
        self.send(PlayerCommand::Enqueue(path.into()))
    }

    pub fn pause(&self) -> io::Result<()> {
        self.send(PlayerCommand::Pause)
    }

    pub fn resume(&self) -> io::Result<()> {
        self.send(PlayerCommand::Resume)
    }

    pub fn seek(&self, seconds: f64) -> io::Result<()> {
        self.send(PlayerCommand::Seek(seconds.max(0.0)))
    }

    pub fn stop(&self) -> io::Result<()> {
        self.send(PlayerCommand::Stop)
    }

    pub fn status(&self) -> PlayerStatus {
        self.status.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn try_event(&self) -> Option<PlayerEvent> {
        self.events.try_recv().ok()
    }

    /// Attend le prochain événement au plus `timeout`.
    pub fn next_event(&self, timeout: Duration) -> Option<PlayerEvent> {
        match self.events.recv_timeout(timeout) {
            Ok(event) => Some(event),
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => None,
        }
    }

    fn send(&self, command: PlayerCommand) -> io::Result<()> {
        self.commands
            .send(command)
            .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "Le thread de lecture est arrêté"))
    }
}

impl Drop for AudioPlayer {
    fn drop(&mut self) {
        let _ = self.commands.send(PlayerCommand::Shutdown);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
