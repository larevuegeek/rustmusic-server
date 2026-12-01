use serde::Deserialize;

/// Réglages du serveur DLNA.
#[derive(Debug, Deserialize)]
pub struct DlnaSettingsRequest {
    pub friendly_name: String,
    pub port: u16,
    pub library_ids: Vec<i64>,
}
