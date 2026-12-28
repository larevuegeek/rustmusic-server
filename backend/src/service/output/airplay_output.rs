//! AirPlay par karbon-audio : sa sortie AirPlay tient la session (ALAC 16 bits 44,1 kHz,
//! chiffrement, horloge, maintien de connexion) et son lecteur joue la file du serveur
//! sur l'appareil, comme sur la carte son : enchaînement sans blanc, pause et
//! déplacement immédiats, DSD et multicanal convertis. Les radios passent par le
//! serveur (`local_radio`), qui lit le flux et l'envoie à l'appareil.
//!
//! L'appareil est trouvé par la recherche du serveur (`core::network_player::airplay`), ou par
//! celle de karbon-audio quand AirPlay 2, à l'essai, est allumé.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use karbon_audio::output::airplay::{AirplayDevice as Device, AirplayDisplay, AirplayEncryption, AirplayFailure, AirplayOptions, AirplayTarget, NowPlaying};
use karbon_audio::player::{AudioPlayer, PlayerOptions};

use super::airplay_keys::{self, KeptKeys};
use crate::core::network_player::airplay::choice::AirplayChoice;
use crate::core::network_player::airplay::device::{AirplayDevice, Encryption};

/// Nom donné aux appareils AirPlay 2.
pub(super) const SENDER_NAME: &str = "RustMusic Server";

/// L'appareil choisi, et sa session ouverte au premier morceau.
struct Session {
    /// Distingue cette session d'une autre ouverte depuis.
    number: u64,
    device: AirplayChoice,
    /// Clés d'association AirPlay 2, si l'appareil a demandé un code.
    keys: Option<KeptKeys>,
    open: Option<(AirplayTarget, AudioPlayer)>,
    /// Morceau dont les infos sont affichées sur l'appareil.
    shown: Option<PathBuf>,
    seen: Seen,
}

/// Dernier état lu par [`check`] : la cible fait attendre pendant toute une ouverture.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Seen {
    airplay2: bool,
    failure: Option<AirplayFailure>,
    /// Échec d'AirPlay 2, même rattrapé par AirPlay 1 : pour le journal.
    airplay2_error: Option<String>,
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);

fn session() -> std::sync::MutexGuard<'static, Option<Session>> {
    SESSION.lock().unwrap_or_else(PoisonError::into_inner)
}

fn to_karbon(device: &AirplayDevice) -> Device {
    Device {
        id: device.id.clone(),
        name: device.name.clone(),
        model: device.model.clone(),
        ip: device.ip,
        port: device.port,
        encryption: match device.encryption {
            Encryption::None => AirplayEncryption::None,
            Encryption::Rsa => AirplayEncryption::Rsa,
        },
        display: AirplayDisplay { text: device.shows.text, artwork: device.shows.artwork, progress: device.shows.progress },
    }
}

fn next_number() -> u64 {
    static NUMBER: AtomicU64 = AtomicU64::new(1);
    NUMBER.fetch_add(1, Ordering::Relaxed)
}

/// La cible de l'appareil : AirPlay 2 n'est essayé que pour un appareil de sa recherche.
fn target(device: &AirplayChoice, keys: Option<&KeptKeys>) -> AirplayTarget {
    match device {
        AirplayChoice::Classic(device) => AirplayTarget::new(to_karbon(device)),
        AirplayChoice::Endpoint(endpoint) => {
            let options = AirplayOptions { airplay2: true, credentials: keys.map(|kept| kept.credentials.clone()), sender_name: SENDER_NAME.into() };
            AirplayTarget::with_options(endpoint, &options)
        }
    }
}

/// Choisit l'appareil (`None` : aucun) ; la session en cours est fermée.
pub fn select(device: Option<AirplayChoice>, keys: Option<KeptKeys>) {
    let number = next_number();
    let old = std::mem::replace(&mut *session(), device.map(|device| Session { number, device, keys, open: None, shown: None, seen: Seen::default() }));
    if let Some((target, player)) = old.and_then(|s| s.open) {
        let _ = player.stop();
        target.close();
    }
}

pub fn selected() -> Option<AirplayChoice> {
    session().as_ref().map(|s| s.device.clone())
}

fn opened() -> Option<(AirplayTarget, AudioPlayer)> {
    session().as_ref()?.open.clone()
}

/// Le lecteur de l'appareil choisi, s'il a déjà joué.
pub fn current() -> Option<AudioPlayer> {
    opened().map(|(_, player)| player)
}

/// Le lecteur de l'appareil choisi, créé au besoin (la connexion s'ouvre au premier son).
pub async fn player() -> Result<AudioPlayer, String> {
    let target = {
        let mut guard = session();
        let s = guard.as_mut().ok_or("Aucun appareil AirPlay choisi.")?;
        // Après un échec, une cible neuve : sans l'ancien message, avec les clés du moment.
        if s.seen.failure.is_some() {
            s.seen = Seen::default();
            s.number = next_number();
            if let Some((target, player)) = s.open.take() {
                std::thread::spawn(move || {
                    let _ = player.stop();
                    target.close();
                });
            }
        }
        if let Some((_, player)) = s.open.as_ref() {
            return Ok(player.clone());
        }
        target(&s.device, s.keys.as_ref())
    };
    let opener = target.opener();
    let sources = super::local_radio::sources();
    let player = tokio::task::spawn_blocking(move || AudioPlayer::with_output(PlayerOptions::default(), opener, sources))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("AirPlay indisponible : {e}"))?;
    let mut guard = session();
    let s = guard.as_mut().ok_or("Aucun appareil AirPlay choisi.")?;
    Ok(s.open.get_or_insert((target, player)).1.clone())
}

/// Arrête la lecture ; la session se ferme seule après 30 s de silence.
pub fn stop() {
    if let Some(player) = current() {
        let _ = player.stop();
    }
    if let Some(s) = session().as_mut() {
        s.shown = None;
    }
}

/// Volume (0 à 1) : celui de l'appareil, ou le volume logiciel du lecteur si l'appareil ne donne
/// pas le sien. `None` tant qu'il n'a rien joué.
pub fn volume() -> Option<f32> {
    let (target, player) = opened()?;
    Some(target.volume().unwrap_or_else(|| player.status().volume))
}

pub fn set_volume(volume: f32) -> Result<(), String> {
    let Some((target, player)) = opened() else { return Ok(()) };
    if target.set_volume(volume) { Ok(()) } else { player.set_volume(volume).map_err(|e| e.to_string()) }
}

/// Position entendue, après un déplacement ou une reprise (barre de progression de l'appareil).
pub fn sync_position(seconds: f64) {
    let trial = matches!(selected(), Some(AirplayChoice::Endpoint(_)));
    if trial && let Some((target, _)) = opened() {
        // La cible fait attendre pendant toute une ouverture : à part.
        std::thread::spawn(move || target.set_position(seconds));
        return;
    }
    if let Some((target, _)) = session().as_ref().and_then(|s| s.open.as_ref()) {
        target.set_position(seconds);
    }
}

/// La session ouverte est-elle en AirPlay 2 ?
pub fn is_airplay2() -> bool {
    session().as_ref().is_some_and(|s| s.seen.airplay2)
}

pub fn has_keys() -> bool {
    session().as_ref().is_some_and(|s| s.keys.is_some())
}

/// Pourquoi l'appareil ne joue pas (AirPlay 2 allumé seulement).
pub fn failure() -> Option<AirplayFailure> {
    session().as_ref()?.seen.failure
}

/// AirPlay 2 allumé : relit l'état de la session, note un échec dans le journal, et oublie les
/// clés que l'appareil ne reconnaît plus.
pub async fn check() {
    let Some((number, target)) = session().as_ref().filter(|s| matches!(s.device, AirplayChoice::Endpoint(_))).and_then(|s| Some((s.number, s.open.as_ref()?.0.clone()))) else { return };
    let read = tokio::task::spawn_blocking(move || {
        let (airplay2, failure, report) = (target.is_airplay2(), target.failure(), target.airplay2_report());
        (Seen { airplay2, failure, airplay2_error: report.as_ref().and_then(|r| r.error.clone()) }, report)
    });
    let Ok((seen, report)) = read.await else { return };
    let forgotten = {
        let mut guard = session();
        let Some(s) = guard.as_mut().filter(|s| s.number == number && s.open.is_some()) else { return };
        if s.seen == seen {
            return;
        }
        let failed = (seen.failure.is_some() || seen.airplay2_error.is_some()) && (seen.failure, &seen.airplay2_error) != (s.seen.failure, &s.seen.airplay2_error);
        if let Some(report) = report.filter(|_| failed) {
            // Ni clé ni code dans ce déroulé.
            tracing::warn!("📡 AirPlay 2, étape {:?} : {:?}\n{}", report.step, seen.failure, report.log.join("\n"));
        }
        let code_asked = seen.failure == Some(AirplayFailure::PairingRequired) && s.seen.failure != seen.failure;
        s.seen = seen;
        if !code_asked {
            return;
        }
        if let Some(device) = s.device.airplay2() {
            airplay_keys::note_code_asked(device);
        }
        s.keys.take()
    };
    if let Some(kept) = forgotten
        && let Err(e) = kept.forget().await
    {
        tracing::warn!("📡 Association AirPlay 2 non effacée : {e}");
    }
}

/// La session, si `shown` n'est pas déjà affiché sur l'appareil (il le devient).
fn claim(shown: &Path) -> Option<AirplayTarget> {
    let mut guard = session();
    let s = guard.as_mut()?;
    if s.shown.as_deref() == Some(shown) {
        return None;
    }
    s.shown = Some(shown.to_path_buf());
    s.open.as_ref().map(|(target, _)| target.clone())
}

/// Le morceau entendu change : ses infos (titre, artiste, album, pochette réduite) sont
/// lues à part puis envoyées à l'appareil.
pub fn show(path: &Path, position_seconds: f64) {
    let Some(target) = claim(path) else { return };
    let path = path.to_path_buf();
    std::thread::spawn(move || {
        let (meta, cover) = crate::core::network_player::session::read_meta(&path);
        let artwork_jpeg = cover.and_then(|(bytes, _)| crate::core::audio_metadata::injector::image_prep::thumbnail(&bytes, 600).ok());
        let info = NowPlaying { title: meta.title, artist: meta.artist, album: meta.album, artwork_jpeg, duration_seconds: meta.duration };
        target.set_now_playing(info, position_seconds);
    });
}

/// Une radio : la station, et le morceau qu'elle annonce (« Artiste - Titre »).
pub fn show_radio(station: &str, announced: Option<&str>) {
    let key = PathBuf::from(format!("radio\n{station}\n{}", announced.unwrap_or_default()));
    let Some(target) = claim(&key) else { return };
    let (artist, title) = match announced.and_then(|t| t.split_once(" - ")) {
        Some((artist, title)) => (Some(artist.trim().to_string()), title.trim().to_string()),
        None => (None, announced.unwrap_or(station).to_string()),
    };
    let info = NowPlaying { title, artist, album: Some(station.to_string()), ..NowPlaying::default() };
    std::thread::spawn(move || target.set_now_playing(info, 0.0));
}
