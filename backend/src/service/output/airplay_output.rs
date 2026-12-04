//! AirPlay par karbon-audio : sa sortie AirPlay tient la session (ALAC 16 bits 44,1 kHz,
//! chiffrement, horloge, maintien de connexion) et son lecteur joue la file du serveur
//! sur l'appareil, comme sur la carte son : enchaînement sans blanc, pause et
//! déplacement immédiats, DSD et multicanal convertis. Les radios passent par le
//! serveur (`local_radio`), qui lit le flux et l'envoie à l'appareil.
//!
//! L'appareil est trouvé par la recherche du serveur (`core::network_player::airplay`).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use karbon_audio::output::airplay::{AirplayDevice as Device, AirplayDisplay, AirplayEncryption, AirplayTarget, NowPlaying};
use karbon_audio::player::{AudioPlayer, PlayerOptions};

use crate::core::network_player::airplay::device::{AirplayDevice, Encryption};

/// L'appareil choisi, et sa session ouverte au premier morceau.
struct Session {
    device: AirplayDevice,
    open: Option<(AirplayTarget, AudioPlayer)>,
    /// Morceau dont les infos sont affichées sur l'appareil.
    shown: Option<PathBuf>,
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

/// Choisit l'appareil (`None` : aucun) ; la session en cours est fermée.
pub fn select(device: Option<AirplayDevice>) {
    let old = std::mem::replace(&mut *session(), device.map(|device| Session { device, open: None, shown: None }));
    if let Some((target, player)) = old.and_then(|s| s.open) {
        let _ = player.stop();
        target.close();
    }
}

pub fn selected() -> Option<AirplayDevice> {
    session().as_ref().map(|s| s.device.clone())
}

/// Le lecteur de l'appareil choisi, s'il a déjà joué.
pub fn current() -> Option<AudioPlayer> {
    session().as_ref().and_then(|s| s.open.as_ref().map(|(_, player)| player.clone()))
}

/// Le lecteur de l'appareil choisi, créé au besoin (la connexion s'ouvre au premier son).
pub async fn player() -> Result<AudioPlayer, String> {
    let target = {
        let guard = session();
        let s = guard.as_ref().ok_or("Aucun appareil AirPlay choisi.")?;
        if let Some((_, player)) = s.open.as_ref() {
            return Ok(player.clone());
        }
        AirplayTarget::new(to_karbon(&s.device))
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

/// Position entendue, après un déplacement ou une reprise (barre de progression de l'appareil).
pub fn sync_position(seconds: f64) {
    if let Some((target, _)) = session().as_ref().and_then(|s| s.open.as_ref()) {
        target.set_position(seconds);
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
