use serde::Deserialize;

/// Payload de PUT /api/admin/transcode-cache : les réglages du cache des conversions.
#[derive(Debug, Deserialize)]
pub struct TranscodeCacheSettingsRequest {
    /// Dossier absolu ; vide : le dossier par défaut (dans les données du serveur).
    #[serde(default)]
    pub dir: String,
    /// Taille maximale en octets ; 0 coupe le cache.
    pub max_bytes: u64,
    /// Conversions simultanées au plus (flux et cache).
    pub max_parallel: usize,
    /// Changement de dossier : effacer les fichiers convertis de l'ancien.
    #[serde(default)]
    pub delete_old: bool,
}

/// `?page=&per_page=` : la page de la liste des fichiers (1 et 50 par défaut).
#[derive(Debug, Default, Deserialize)]
pub struct TranscodeCacheListQuery {
    pub page: Option<u32>,
    pub per_page: Option<u32>,
}
