//! Lecture sur un appareil du réseau (Réglages › Lecteurs réseau) : une file
//! côté serveur, jouée sur le lecteur UPnP/DLNA (il lit nos fichiers, publiés
//! sur le réseau local) ou l'appareil AirPlay (le lecteur de karbon-audio lui
//! envoie le son et enchaîne lui-même la file).
//!
//! Un fil surveille l'appareil deux fois par seconde : morceau enchaîné par le
//! lecteur UPnP ou AirPlay, fin d'un morceau — et passe au suivant.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};

use karbon_audio::player::{AudioPlayer, PlaybackState};

use crate::core::network_player::session;
use crate::service::output::airplay_output;
use crate::service::output::local_radio::{self, LocalRadio};
use crate::service::output::network_player::{self, Device};
use crate::service::output::player_tracks::player_tracks;

#[derive(Default)]
struct Queue {
    tracks: Vec<PathBuf>,
    index: usize,
    playing: bool,
    /// Fin déjà traitée pour ce morceau (le lecteur la signale plusieurs fois).
    ended: Option<PathBuf>,
}

/// Le lecteur AirPlay, s'il joue (l'appareil choisi est AirPlay et a déjà joué).
fn airplay_player() -> Option<AudioPlayer> {
    matches!(network_player::current_device(), Some(Device::Airplay(_))).then(airplay_output::current).flatten()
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
            q.tracks.extend(tracks.iter().cloned());
            !q.playing && !q.tracks.is_empty()
        };
        if !start && let Some(player) = airplay_player() {
            // La file du lecteur suit celle du serveur, dans le même ordre.
            if let Err(e) = player.enqueue_all(player_tracks(&tracks).await) {
                tracing::warn!("📡 File AirPlay non complétée : {e}");
            }
            return;
        }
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
            Some(Device::Airplay(_)) => {
                // Toute la file part au lecteur : il enchaîne sans blanc, la surveillance suit.
                let (tracks, index) = {
                    let q = queue();
                    (q.tracks.clone(), q.index)
                };
                let player = airplay_output::player().await?;
                player.play_all(player_tracks(&tracks).await, index).map_err(|e| e.to_string())?;
                airplay_output::show(&path, 0.0);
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
                if let Some(player) = airplay_player() {
                    player.toggle_pause().map_err(|e| e.to_string())?;
                    airplay_output::sync_position(player.status().position_seconds);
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
                if let Some(player) = airplay_player() {
                    player.seek(seconds.max(0.0)).map_err(|e| e.to_string())?;
                    airplay_output::sync_position(seconds.max(0.0));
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
                if let Some(player) = airplay_player() {
                    player.set_volume(f32::from(volume) / 100.0).map_err(|e| e.to_string())?;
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
            Some(Device::Airplay(_)) => airplay_player().map(|p| (p.status().volume * 100.0).round() as u8),
            None => None,
        };
        remember_volume(Some(key), volume);
        volume
    }

    /// Arrête la lecture réseau (changement d'appareil, nouvelle file).
    pub async fn stop() {
        airplay_output::stop();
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

    /// Une radio sur l'appareil, la file vidée. Le lecteur UPnP (Sonos compris) lit lui-même
    /// le flux ; pour AirPlay, le serveur le lit et envoie le son (titres notés pour `profile_id`).
    pub async fn play_radio(url: &str, station: &str, codec: Option<&str>, logo: Option<&str>, profile_id: i64) -> Result<(), String> {
        let device = network_player::current_device().ok_or("Aucun lecteur réseau choisi.")?;
        Self::stop().await;
        Self::clear();
        match device {
            Device::Upnp(_) => session::play_stream(url, station, codec, logo).await?,
            Device::Airplay(_) => {
                local_radio::set_station(Some(LocalRadio {
                    station: station.to_string(),
                    stream_url: url.to_string(),
                    logo: logo.map(str::to_string),
                    title: None,
                    profile_id,
                }));
                let player = airplay_output::player().await?;
                player.play(local_radio::radio_path(url)).map_err(|e| e.to_string())?;
                airplay_output::show_radio(station, None);
                watch();
            }
        }
        set_radio(Some(station.to_string()));
        Ok(())
    }

    /// Morceau annoncé par la radio jouée en AirPlay.
    fn airplay_radio_title() -> Option<String> {
        local_radio::station_heard(&airplay_player()?.status())?.title
    }

    /// L'appareil, la file et la position, pour l'interface.
    pub async fn status() -> Value {
        let device = network_player::network_player_selected();
        let (position, duration, paused) = match network_player::current_device() {
            Some(Device::Upnp(_)) => {
                let (position, duration) = session::progress();
                (position, duration, session::snapshot().2)
            }
            // Position entendue (latence de l'appareil comprise), d'après le lecteur.
            Some(Device::Airplay(_)) => match airplay_player() {
                Some(player) => {
                    let status = player.status();
                    (status.position_seconds, status.duration_seconds.unwrap_or(0.0), status.state == PlaybackState::Paused)
                }
                None => (0.0, 0.0, false),
            },
            None => (0.0, 0.0, false),
        };
        let volume = Self::volume().await;
        let radio_title = Self::airplay_radio_title();
        let q = queue();
        json!({
            "device": device,
            "volume": volume,
            "radio": radio(),
            "radio_title": radio_title,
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
            // Radio en AirPlay : l'appareil affiche la station et le morceau annoncé.
            if radio().is_some() {
                if let Some(player) = airplay_player()
                    && let Some(heard) = local_radio::station_heard(&player.status())
                {
                    airplay_output::show_radio(&heard.station, heard.title.as_deref());
                }
                continue;
            }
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
                // Le lecteur enchaîne seul : la file suit le morceau entendu, l'appareil
                // affiche ses infos ; plus rien à jouer, la file s'arrête.
                Some(Device::Airplay(_)) => {
                    let Some(player) = airplay_player() else { continue };
                    let status = player.status();
                    let snapshot = player.queue();
                    let heard = status.item.and_then(|item| snapshot.items.iter().position(|i| i.id == item));
                    if let Some(index) = heard {
                        // Le chemin de la file : celui du lecteur est le fichier de tout l'album
                        // pour une piste CUE ou SACD.
                        let path = {
                            let mut q = queue();
                            q.index = index;
                            q.tracks.get(index).cloned()
                        };
                        if let Some(path) = path {
                            airplay_output::show(&path, status.position_seconds);
                        }
                    }
                    if status.state == PlaybackState::Idle && heard.is_none() {
                        queue().playing = false;
                        if let Some(error) = status.last_error {
                            tracing::warn!("📡 AirPlay : {error}");
                        }
                    }
                }
                None => queue().playing = false,
            }
        }
    });
}

#[cfg(test)]
#[path = "network_output_live_tests.rs"]
mod live_tests;
