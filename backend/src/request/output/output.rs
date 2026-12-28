use serde::Deserialize;
use crate::core::amp_remote::model::Amp;

/// Une radio à faire jouer par le lecteur réseau (il lit lui-même le flux).
#[derive(Debug, Deserialize)]
pub struct NetworkRadioRequest {
    pub stream_url: String,
    pub name: String,
    pub codec: Option<String>,
    /// Logo affiché par le lecteur (adresse publique de l'annuaire).
    pub favicon: Option<String>,
}

/// Morceaux à jouer sur le serveur, à partir de `start`.
#[derive(Debug, Deserialize)]
pub struct LocalPlayRequest {
    pub track_ids: Vec<String>,
    #[serde(default)]
    pub start: usize,
}

/// Morceaux à ajouter à la file du serveur (`next` : juste après celui en cours).
#[derive(Debug, Deserialize)]
pub struct LocalEnqueueRequest {
    pub track_ids: Vec<String>,
    #[serde(default)]
    pub next: bool,
}

#[derive(Debug, Deserialize)]
pub struct SeekRequest {
    pub seconds: f64,
}

#[derive(Debug, Deserialize)]
pub struct VolumeRequest {
    pub volume: f32,
}

/// Un préréglage Equalizer APO / AutoEQ collé (ParametricEQ.txt).
#[derive(Debug, Deserialize)]
pub struct ApoImportRequest {
    pub text: String,
}

#[derive(Debug, Deserialize)]
pub struct NetworkSettingsRequest {
    pub upnp: bool,
    pub airplay: bool,
    pub amp: bool,
    /// AirPlay 2, à l'essai ; absent (anciens clients), le réglage ne change pas.
    #[serde(default)]
    pub airplay2: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct DeviceRequest {
    pub id: Option<String>,
    /// En AirPlay 1, même si l'appareil accepte AirPlay 2.
    #[serde(default)]
    pub airplay1: bool,
}

/// Appareil AirPlay 2 à associer.
#[derive(Debug, Deserialize)]
pub struct PairingRequest {
    pub id: String,
}

/// Code affiché par l'appareil. Sans `Debug` : il ne s'écrit nulle part.
#[derive(Deserialize)]
pub struct PairingCodeRequest {
    pub attempt: u64,
    pub code: String,
}

#[derive(Debug, Deserialize)]
pub struct AmpRequest {
    pub amp: Option<Amp>,
}

#[derive(Debug, Deserialize)]
pub struct NetworkVolumeRequest {
    pub volume: u8,
}

/// Sortie dont on veut les capacités (`None` : celle par défaut du système).
#[derive(Debug, Deserialize)]
pub struct CapabilitiesQuery {
    pub device: Option<String>,
}
