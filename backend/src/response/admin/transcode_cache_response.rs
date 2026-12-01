use serde::Serialize;

use crate::entity::transcode::transcode_cache_entry::TranscodeCacheEntry;

/// Le cache des conversions tel que l'administration le voit.
#[derive(Debug, Serialize)]
pub struct TranscodeCacheData {
    pub settings: TranscodeCacheSettingsData,
    pub usage: TranscodeCacheUsageData,
    pub entries: TranscodeCachePageData,
}

#[derive(Debug, Serialize)]
pub struct TranscodeCacheSettingsData {
    /// Dossier en service.
    pub dir: String,
    /// Le dossier par défaut est-il en service (aucun dossier choisi) ?
    pub default_dir: bool,
    /// Le dossier par défaut, pour l'aide du formulaire.
    pub default_dir_path: String,
    pub max_bytes: u64,
    pub default_max_bytes: u64,
    pub max_parallel: usize,
    pub default_max_parallel: usize,
}

#[derive(Debug, Serialize)]
pub struct TranscodeCacheUsageData {
    pub bytes: u64,
    pub files: u64,
    /// Place libre sur le disque du dossier, si elle se lit.
    pub free_bytes: Option<u64>,
    /// Conversions en cours (flux et cache).
    pub active_conversions: usize,
}

#[derive(Debug, Serialize)]
pub struct TranscodeCachePageData {
    pub items: Vec<TranscodeCacheEntry>,
    pub total: u64,
    pub page: u32,
    pub per_page: u32,
}
