//! Lecture sur un appareil du réseau (Réglages › Lecteurs réseau) : une file
//! côté serveur, jouée sur le lecteur UPnP/DLNA (il lit nos fichiers, publiés
//! sur le réseau local) ou l'appareil AirPlay (le serveur lui envoie le son).
//!
//! Un fil surveille l'appareil deux fois par seconde : morceau enchaîné par le
//! lecteur UPnP, fin d'un morceau, fin d'un rendu AirPlay — et passe au suivant.

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};

use crate::service::output::network_player::{self, Device};
use crate::core::network_player::airplay::sender as airplay;
use crate::core::network_player::session;
use crate::service::output::airplay_render::{RenderedTrack, render};

#[derive(Default)]
struct Queue {
    tracks: Vec<PathBuf>,
    index: usize,
    playing: bool,
    /// Fin déjà traitée pour ce morceau (le lecteur la signale plusieurs fois).
    ended: Option<PathBuf>,
    /// Piste AirPlay branchée : son identifiant chez l'émetteur et ses commandes.
    airplay: Option<(u64, AirplayHandles)>,
}

/// Ce que la file garde d'une piste AirPlay : sa fin, ses commandes, son déplacement.
struct AirplayHandles {
    finished: std::sync::Arc<std::sync::atomic::AtomicBool>,
    atomics: crate::core::network_player::airplay::track_state::PlaybackAtomics,
    shared: crate::core::network_player::airplay::track_state::SymphoniaSharedState,
}

fn queue() -> std::sync::MutexGuard<'static, Queue> {
    static QUEUE: OnceLock<Mutex<Queue>> = OnceLock::new();
    QUEUE.get_or_init(Mutex::default).lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct NetworkOutputService;

impl NetworkOutputService {
    /// Joue `tracks` à partir de `start` sur l'appareil choisi.
    pub async fn play(tracks: Vec<PathBuf>, start: usize) -> Result<(), String> {
        if network_player::current_device().is_none() {
            return Err("Aucun lecteur réseau choisi.".into());
        }
        Self::stop().await;
        set_radio(None);
        {
            let mut q = queue();
            q.index = start.min(tracks.len().saturating_sub(1));
            q.tracks = tracks;
        }
        Self::start_current().await?;
        watch();
        Ok(())
    }

    pub async fn enqueue(tracks: Vec<PathBuf>) {
        let start = {
            let mut q = queue();
            q.tracks.extend(tracks);
            !q.playing && !q.tracks.is_empty()
        };
        if start {
            if let Err(e) = Self::start_current().await {
                tracing::warn!("📡 Lecture réseau non démarrée : {e}");
            }
            watch();
        } else {
            Self::announce_next().await;
        }
    }

    /// Charge le morceau en cours de la file sur l'appareil.
    async fn start_current() -> Result<(), String> {
        let (path, _) = {
            let q = queue();
            (q.tracks.get(q.index).cloned().ok_or("File vide.")?, q.index)
        };
        match network_player::current_device() {
            Some(Device::Upnp(_)) => {
                session::play(path.clone()).await?;
            }
            Some(Device::Airplay(device)) => {
                let file = path.clone();
                let rendered = tokio::task::spawn_blocking(move || render(&file)).await.map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
                let RenderedTrack { track, finished, atomics, shared } = rendered;
                let id = tokio::task::spawn_blocking(move || airplay::attach(&device, track)).await.map_err(|e| e.to_string())??;
                airplay::now_playing(path.clone());
                queue().airplay = Some((id, AirplayHandles { finished, atomics, shared }));
            }
            None => return Err("Aucun lecteur réseau choisi.".into()),
        }
        {
            let mut q = queue();
            q.playing = true;
            q.ended = None;
        }
        Self::announce_next().await;
        Ok(())
    }

    /// UPnP : le morceau suivant est annoncé au lecteur, qui enchaîne sans blanc.
    async fn announce_next() {
        if matches!(network_player::current_device(), Some(Device::Upnp(_))) {
            let next = {
                let q = queue();
                q.tracks.get(q.index + 1).cloned()
            };
            session::set_next(next).await;
        }
    }

    async fn advance(step: isize) -> Result<(), String> {
        {
            let mut q = queue();
            let target = q.index as isize + step;
            if target < 0 || target as usize >= q.tracks.len() {
                q.playing = false;
                return Ok(());
            }
            q.index = target as usize;
        }
        Self::detach_airplay();
        Self::start_current().await
    }

    pub async fn next() -> Result<(), String> {
        Self::advance(1).await
    }

    pub async fn previous() -> Result<(), String> {
        Self::advance(-1).await
    }

    pub async fn jump(index: usize) -> Result<(), String> {
        let step = index as isize - queue().index as isize;
        Self::advance(step).await
    }

    pub async fn toggle() -> Result<(), String> {
        match network_player::current_device() {
            Some(Device::Upnp(_)) => session::toggle_pause().await,
            Some(Device::Airplay(_)) => {
                if let Some((_, rendered)) = queue().airplay.as_ref() {
                    let paused = &rendered.atomics.is_paused;
                    paused.store(!paused.load(Ordering::Relaxed), Ordering::Relaxed);
                }
                Ok(())
            }
            None => Ok(()),
        }
    }

    pub async fn seek(seconds: f64) -> Result<(), String> {
        match network_player::current_device() {
            Some(Device::Upnp(_)) => session::seek(seconds).await,
            Some(Device::Airplay(_)) => {
                if let Some((_, rendered)) = queue().airplay.as_ref() {
                    rendered.shared.pending_seek_frames.store((seconds.max(0.0) * f64::from(airplay::SAMPLE_RATE)) as usize, Ordering::Release);
                    rendered.shared.seek_flush.store(true, Ordering::Release);
                }
                Ok(())
            }
            None => Ok(()),
        }
    }

    pub async fn set_volume(volume: u8) -> Result<(), String> {
        let volume = volume.min(100);
        match network_player::current_device() {
            Some(Device::Upnp(_)) => session::set_volume(volume).await?,
            Some(Device::Airplay(_)) => {
                if let Some((_, rendered)) = queue().airplay.as_ref() {
                    rendered.atomics.volume.store(volume, Ordering::Relaxed);
                }
            }
            None => return Ok(()),
        }
        remember_volume(device_key(), Some(volume));
        Ok(())
    }

    /// Volume de l'appareil choisi (0–100), `None` s'il ne se pilote pas. Lu sur l'appareil
    /// une seule fois après son choix (l'état est demandé chaque seconde), puis suivi à
    /// chaque réglage.
    async fn volume() -> Option<u8> {
        let key = device_key()?;
        if let Some((known, volume)) = VOLUME.lock().unwrap_or_else(PoisonError::into_inner).clone() {
            if known == key {
                return volume;
            }
        }
        let volume = match network_player::current_device() {
            Some(Device::Upnp(_)) => session::volume().await,
            Some(Device::Airplay(_)) => queue().airplay.as_ref().map(|(_, r)| r.atomics.volume.load(Ordering::Relaxed)),
            None => None,
        };
        remember_volume(Some(key), volume);
        volume
    }

    fn detach_airplay() {
        if let Some((id, rendered)) = queue().airplay.take() {
            rendered.atomics.is_stopped.store(true, Ordering::Relaxed);
            airplay::detach(id);
        }
    }

    /// Arrête la lecture réseau (changement d'appareil, nouvelle file).
    pub async fn stop() {
        Self::detach_airplay();
        if matches!(network_player::current_device(), Some(Device::Upnp(_))) {
            // Lecteur parti ou déjà arrêté : la file s'arrête de toute façon.
            let _ = session::stop().await;
        }
        let mut q = queue();
        q.playing = false;
        q.ended = None;
        drop(q);
        set_radio(None);
    }

    pub fn clear() {
        let mut q = queue();
        q.tracks.clear();
        q.index = 0;
    }

    /// Une radio sur le lecteur UPnP (Sonos compris) : il lit lui-même le flux. La file
    /// est vidée, son suivi s'arrête. AirPlay ne lit pas de flux de lui-même.
    pub async fn play_radio(url: &str, station: &str, codec: Option<&str>, logo: Option<&str>) -> Result<(), String> {
        match network_player::current_device() {
            Some(Device::Upnp(_)) => {}
            Some(Device::Airplay(_)) => return Err("Un appareil AirPlay ne lit pas les radios : choisissez un lecteur UPnP ou Sonos.".into()),
            None => return Err("Aucun lecteur réseau choisi.".into()),
        }
        Self::stop().await;
        Self::clear();
        session::play_stream(url, station, codec, logo).await?;
        set_radio(Some(station.to_string()));
        Ok(())
    }

    /// L'appareil, la file et la position, pour l'interface.
    pub async fn status() -> Value {
        let device = network_player::network_player_selected();
        let (position, duration, paused) = match network_player::current_device() {
            Some(Device::Upnp(_)) => {
                let (position, duration) = session::progress();
                (position, duration, session::snapshot().2)
            }
            Some(Device::Airplay(_)) => {
                let q = queue();
                let frames = q.airplay.as_ref().map_or(0, |(_, r)| r.atomics.current_position_frames.load(Ordering::Relaxed));
                let paused = q.airplay.as_ref().is_some_and(|(_, r)| r.atomics.is_paused.load(Ordering::Relaxed));
                ((frames as f64 / f64::from(airplay::SAMPLE_RATE) - airplay::lag_secs()).max(0.0), 0.0, paused)
            }
            None => (0.0, 0.0, false),
        };
        let volume = Self::volume().await;
        let q = queue();
        json!({
            "device": device,
            "volume": volume,
            "radio": radio(),
            "queue": q.tracks.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
            "index": q.index,
            "playing": q.playing,
            "paused": paused,
            "position": position,
            "duration": duration,
        })
    }
}

/// La radio que joue le lecteur, le cas échéant (son nom).
static RADIO: Mutex<Option<String>> = Mutex::new(None);

fn set_radio(station: Option<String>) {
    *RADIO.lock().unwrap_or_else(PoisonError::into_inner) = station;
}

fn radio() -> Option<String> {
    RADIO.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Dernier volume connu, et l'appareil auquel il se rapporte.
static VOLUME: Mutex<Option<(String, Option<u8>)>> = Mutex::new(None);

/// L'appareil choisi, sous une forme comparable (son nom et son type).
fn device_key() -> Option<String> {
    network_player::network_player_selected().map(|device| format!("{device:?}"))
}

fn remember_volume(key: Option<String>, volume: Option<u8>) {
    if let Some(key) = key {
        *VOLUME.lock().unwrap_or_else(PoisonError::into_inner) = Some((key, volume));
    }
}

/// Suivi de l'appareil (un seul fil pour tout le serveur).
fn watch() {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_err() {
        return;
    }
    tokio::spawn(async {
        let mut tick = tokio::time::interval(Duration::from_millis(500));
        loop {
            tick.tick().await;
            if !queue().playing {
                continue;
            }
            match network_player::current_device() {
                Some(Device::Upnp(_)) => {
                    let (current, ended, _) = session::snapshot();
                    let (expected, next, already) = {
                        let q = queue();
                        (q.tracks.get(q.index).cloned(), q.tracks.get(q.index + 1).cloned(), q.ended.clone())
                    };
                    // Le lecteur est passé seul au suivant annoncé
                    if current.is_some() && current == next && current != expected {
                        queue().index += 1;
                        NetworkOutputService::announce_next().await;
                    } else if ended && current.is_some() && already != current {
                        queue().ended = current;
                        if let Err(e) = NetworkOutputService::next().await {
                            tracing::warn!("📡 Passage au morceau suivant impossible : {e}");
                        }
                    }
                }
                Some(Device::Airplay(_)) => {
                    let finished = queue().airplay.as_ref().is_some_and(|(_, r)| r.finished.load(Ordering::Acquire));
                    if finished && let Err(e) = NetworkOutputService::next().await {
                        tracing::warn!("📡 Passage au morceau suivant impossible (AirPlay) : {e}");
                    }
                }
                None => queue().playing = false,
            }
        }
    });
}
