use serde::Deserialize;

/// Lecture d'un morceau.
#[derive(Debug, Default, Deserialize)]
pub struct StreamQuery {
    /// Départ en secondes (flux transcodé).
    pub start: Option<f64>,
    /// Fréquence maximale (économie de débit, appareils limités).
    pub max_rate: Option<u32>,
    /// Profondeur maximale (16 pour économiser le débit).
    pub max_bits: Option<u8>,
    /// `auto` (défaut), `flac`, `wav`, `original`, `aac`.
    pub format: Option<String>,
    /// Débit du flux `aac`, en kbit/s.
    pub bitrate: Option<u32>,
    /// Formats que le client décode (`flac,alac,dsd…`), à défaut de l'en-tête
    /// `X-RustMusic-Codecs` ; un navigateur sinon.
    pub codecs: Option<String>,
}

/// Téléchargement hors ligne : `original` (défaut), `auto` (l'original si le client
/// le lit, sinon converti sans perte), `flac` ou `aac`.
#[derive(Debug, Default, Deserialize)]
pub struct DownloadQuery {
    pub format: Option<String>,
    /// Formats que le client décode, pour `auto` (comme pour la lecture).
    pub codecs: Option<String>,
    /// Débit de l'AAC, en kbit/s (160 par défaut, 32 à 320).
    pub bitrate: Option<u32>,
}
