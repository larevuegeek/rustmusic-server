use serde::Serialize;

/// Un fichier du cache des conversions, tel que le liste l'administration : la ligne
/// d'index et, quand le morceau est connu, son titre, son artiste et son album.
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct TranscodeCacheEntry {
    pub key: String,
    pub track_id: Option<String>,
    /// Chemin en bibliothèque de la source (`…/album.iso#sacd:stereo/3` pour une piste SACD).
    pub source_path: String,
    /// `flac`, `wav` ou `aac`.
    pub format: String,
    /// Débit AAC en bits par seconde ; `None` sans perte (ou débit par défaut).
    pub bitrate: Option<i64>,
    pub size: i64,
    pub created_at: String,
    pub last_used_at: String,
    pub hits: i64,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
}

/// Ce que l'index sait d'un fichier : de quoi le retrouver sur le disque et le compter.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct TranscodeCacheFile {
    pub key: String,
    pub format: String,
    pub size: i64,
}
