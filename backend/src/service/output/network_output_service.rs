//! Lecture sur un appareil du réseau (Réglages › Lecteurs réseau) : une file
//! côté serveur, jouée sur le lecteur UPnP/DLNA (il lit nos fichiers, publiés
//! sur le réseau local) ou l'appareil AirPlay (le lecteur de karbon-audio lui
//! envoie le son et enchaîne lui-même la file).
//!
//! Un fil surveille l'appareil deux fois par seconde : morceau enchaîné par le
//! lecteur UPnP ou AirPlay, fin d'un morceau — et passe au suivant.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use karbon_audio::player::{AudioPlayer, PlaybackState};

use crate::core::network_player::control::is_unreachable;
use crate::core::network_player::session;
use crate::service::output::airplay_failure;
use crate::service::output::airplay_output;
use crate::service::output::local_radio::{self, LocalRadio};
use crate::service::output::network_player::{self, Device};
use crate::service::output::network_queue::NetworkQueue;
use crate::service::output::player_tracks::player_tracks;

/// Le lecteur AirPlay, s'il joue (l'appareil choisi est AirPlay et a déjà joué).
fn airplay_player() -> Option<AudioPlayer> {
    matches!(network_player::current_device(), Some(Device::Airplay(_))).then(airplay_output::current).flatten()
}

fn queue() -> std::sync::MutexGuard<'static, NetworkQueue> {
    static QUEUE: OnceLock<Mutex<NetworkQueue>> = OnceLock::new();
    QUEUE.get_or_init(Mutex::default).lock().unwrap_or_else(PoisonError::into_inner)
}

/// Morceaux illisibles sautés d'affilée, au plus : au-delà, c'est le disque ou l'appareil qui manque.
const MAX_SKIPPED: usize = 10;

pub struct NetworkOutputService;

impl NetworkOutputService {
    /// Joue `tracks` à partir de `start` sur l'appareil choisi.
    pub async fn play(tracks: Vec<PathBuf>, start: usize) -> Result<(), String> {
        if network_player::current_device().is_none() {
            return Err("Aucun lecteur réseau choisi.".into());
        }
        Self::stop().await;
        queue().replace(tracks, start);
        Self::start_current().await?;
        watch();
        Ok(())
    }

    pub async fn enqueue(tracks: Vec<PathBuf>, next: bool) {
        let (start, loading) = {
            let mut q = queue();
            (q.add(&tracks, next), q.loading)
        };
        if start {
            if let Err(e) = Self::start_current().await {
                tracing::warn!("📡 Lecture réseau non démarrée : {e}");
            }
            watch();
        } else if let Some(player) = airplay_player() {
            // La file du lecteur suit celle du serveur, dans le même ordre ; en plein
            // chargement, `start_current` lui donne la file à jour.
            if loading {
                return;
            }
            let files = player_tracks(&tracks).await;
            let added = if next {
                files.into_iter().rev().try_for_each(|file| player.enqueue_next(file).map(|_| ()))
            } else {
                player.enqueue_all(files).map(|_| ())
            };
            if let Err(e) = added {
                tracing::warn!("📡 File AirPlay non complétée : {e}");
            }
        } else {
            Self::announce_next().await;
        }
    }

    /// Charge le morceau en cours de la file sur l'appareil. Un arrêt ou un autre morceau
    /// demandé entre-temps l'emporte : ce chargement-ci n'est alors plus suivi.
    async fn start_current() -> Result<(), String> {
        let (path, load) = {
            let mut q = queue();
            (q.current().ok_or("File vide.")?, q.begin_load())
        };
        set_radio(None);
        let started = match network_player::current_device() {
            Some(Device::Upnp(_)) => session::play(path).await.map(|()| {
                queue().loaded(load, session::advances());
            }),
            Some(Device::Airplay(_)) => Self::start_airplay(&path, load).await,
            None => Err("Aucun lecteur réseau choisi.".into()),
        };
        if let Err(e) = started {
            return if queue().failed(load) { Err(e) } else { Ok(()) };
        }
        Self::announce_next().await;
        Ok(())
    }

    /// Toute la file part au lecteur : il enchaîne sans blanc, la surveillance suit.
    async fn start_airplay(path: &Path, load: u64) -> Result<(), String> {
        let player = airplay_output::player().await?;
        loop {
            let tracks = queue().tracks.clone();
            let files = player_tracks(&tracks).await;
            let mut q = queue();
            if !q.is_current(load) {
                return Ok(());
            }
            // Morceaux ajoutés pendant la préparation : on la refait.
            if q.tracks.len() == tracks.len() {
                player.play_all(files, q.index).map_err(|e| e.to_string())?;
                q.loaded(load, 0);
                break;
            }
        }
        airplay_output::show(path, 0.0);
        Ok(())
    }

    /// UPnP : le morceau suivant est annoncé au lecteur, qui enchaîne sans blanc.
    async fn announce_next() {
        if matches!(network_player::current_device(), Some(Device::Upnp(_))) {
            let next = queue().following();
            session::set_next(next).await;
        }
    }

    /// Hors de la file (précédent sur le premier morceau, suivant sur le dernier), la lecture continue.
    async fn advance(step: isize) -> Result<(), String> {
        if queue().move_by(step) { Self::start_current().await } else { Ok(()) }
    }

    /// Le morceau s'est terminé (ou n'a pas démarré) : le suivant, en sautant ceux qui ne se
    /// chargent pas ; plus rien, la file est finie.
    async fn play_following() {
        for _ in 0..MAX_SKIPPED {
            if !queue().move_by(1) {
                break;
            }
            match Self::start_current().await {
                Ok(()) => return,
                Err(e) => {
                    tracing::warn!("📡 Passage au morceau suivant impossible : {e}");
                    if is_unreachable(&e) {
                        return;
                    }
                }
            }
        }
        queue().finish();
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
            Some(Device::Airplay(_)) => airplay_output::set_volume(f32::from(volume) / 100.0)?,
            None => return Ok(()),
        }
        remember_volume(device_key(), Some(volume));
        Ok(())
    }

    /// Volume de l'appareil choisi (0–100), `None` s'il ne se pilote pas. Lu une seule fois sur
    /// un lecteur UPnP (l'état est demandé chaque seconde), puis suivi à chaque réglage ; sans
    /// réponse, il est redemandé un peu plus tard.
    async fn volume() -> Option<u8> {
        match network_player::current_device()? {
            Device::Airplay(_) => return airplay_output::volume().map(|volume| (volume * 100.0).round() as u8),
            Device::Upnp(_) => {}
        }
        let key = device_key()?;
        if let Some(known) = VOLUME.lock().unwrap_or_else(PoisonError::into_inner).as_ref()
            && known.device == key
            && (known.volume.is_some() || known.read_at.elapsed() < VOLUME_RETRY)
        {
            return known.volume;
        }
        let volume = session::volume().await;
        remember_volume(Some(key), volume);
        volume
    }

    /// Arrête la lecture réseau (changement d'appareil, nouvelle file).
    pub async fn stop() {
        // D'abord la file : la surveillance ne relance rien, un chargement en cours est abandonné.
        queue().stop();
        airplay_output::stop();
        if matches!(network_player::current_device(), Some(Device::Upnp(_))) {
            // Lecteur parti ou déjà arrêté : la file s'arrête de toute façon.
            let _ = session::stop().await;
        }
        set_radio(None);
    }

    pub fn clear() {
        queue().clear();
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
        let (position, duration, paused, lost) = match network_player::current_device() {
            Some(Device::Upnp(_)) => {
                let (position, duration) = session::progress();
                let heard = session::snapshot();
                (position, duration, heard.paused, heard.lost)
            }
            // Position entendue (latence de l'appareil comprise), d'après le lecteur.
            Some(Device::Airplay(_)) => match airplay_player() {
                Some(player) => {
                    let status = player.status();
                    (status.position_seconds, status.duration_seconds.unwrap_or(0.0), status.state == PlaybackState::Paused, false)
                }
                None => (0.0, 0.0, false, false),
            },
            None => (0.0, 0.0, false, false),
        };
        let volume = Self::volume().await;
        let radio_title = Self::airplay_radio_title();
        let converted = matches!(network_player::current_device(), Some(Device::Upnp(_))).then(session::converted).flatten();
        // Pourquoi l'appareil ne joue pas : connu avec AirPlay 2 allumé.
        let error = airplay_output::failure().map(|failure| {
            let (code, message) = airplay_failure::message(failure);
            json!({ "code": code, "message": message })
        });
        let q = queue();
        json!({
            "device": device,
            "volume": volume,
            "radio": radio(),
            "radio_title": radio_title,
            "queue": q.tracks.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
            "index": q.index,
            "playing": q.playing && !lost,
            "paused": paused,
            "position": position,
            "duration": duration,
            "converted": converted,
            "error": error,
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

/// Volume lu ou réglé sur un lecteur UPnP.
struct KnownVolume {
    device: String,
    volume: Option<u8>,
    read_at: Instant,
}

/// Attente avant de redemander son volume à un lecteur qui ne l'a pas donné.
const VOLUME_RETRY: Duration = Duration::from_secs(30);

static VOLUME: Mutex<Option<KnownVolume>> = Mutex::new(None);

/// L'appareil choisi, sous une forme comparable (son nom et son type).
fn device_key() -> Option<String> {
    network_player::network_player_selected().map(|device| format!("{device:?}"))
}

fn remember_volume(key: Option<String>, volume: Option<u8>) {
    if let Some(device) = key {
        *VOLUME.lock().unwrap_or_else(PoisonError::into_inner) = Some(KnownVolume { device, volume, read_at: Instant::now() });
    }
}

/// État de la session AirPlay 2, relu à part : la réponse peut tarder pendant une ouverture.
fn check_airplay2() {
    static CHECKING: AtomicBool = AtomicBool::new(false);
    if CHECKING.swap(true, Ordering::AcqRel) {
        return;
    }
    tokio::spawn(async {
        airplay_output::check().await;
        CHECKING.store(false, Ordering::Release);
    });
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
            check_airplay2();
            // Radio en AirPlay : l'appareil affiche la station et le morceau annoncé.
            if radio().is_some() {
                if let Some(player) = airplay_player()
                    && let Some(heard) = local_radio::station_heard(&player.status())
                {
                    airplay_output::show_radio(&heard.station, heard.title.as_deref());
                }
                continue;
            }
            {
                let q = queue();
                if !q.playing || q.loading {
                    continue;
                }
            }
            match network_player::current_device() {
                Some(Device::Upnp(_)) => {
                    let heard = session::snapshot();
                    let advanced = queue().follow(heard.advances);
                    if advanced {
                        NetworkOutputService::announce_next().await;
                    } else if heard.ended {
                        NetworkOutputService::play_following().await;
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
                            q.current()
                        };
                        if let Some(path) = path {
                            airplay_output::show(&path, status.position_seconds);
                        }
                    }
                    // `status.item` garde la dernière piste entendue : c'est la file du lecteur
                    // qui dit qu'il n'y a plus rien.
                    if status.state == PlaybackState::Idle && snapshot.current.is_none() {
                        queue().finish();
                        if let Some(error) = status.last_error {
                            tracing::warn!("📡 AirPlay : {error}");
                        }
                    }
                }
                None => queue().stop(),
            }
        }
    });
}

#[cfg(test)]
#[path = "network_output_live_tests.rs"]
mod live_tests;
