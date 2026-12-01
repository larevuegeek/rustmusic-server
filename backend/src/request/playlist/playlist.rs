use serde::Deserialize;

use crate::core::smart_playlist::rules::SmartRules;

/// Payload de POST et PUT /api/playlists.
#[derive(Debug, Deserialize)]
pub struct PlaylistRequest {
    pub name: String,
    pub description: Option<String>,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default = "default_icon")]
    pub icon: String,
}

fn default_color() -> String {
    "#22c55e".to_string()
}

fn default_icon() -> String {
    "lucide:list-music".to_string()
}

/// Ajout d'un morceau : par sa fiche de bibliothèque, ou par son chemin.
#[derive(Debug, Deserialize)]
pub struct PlaylistTrackRequest {
    pub track_id: Option<String>,
    pub path: Option<String>,
}

/// Nouvel ordre des playlists (barre latérale).
#[derive(Debug, Deserialize)]
pub struct ReorderRequest {
    pub ids: Vec<i64>,
}

#[derive(Debug, Deserialize)]
pub struct PinnedRequest {
    pub pinned: bool,
}

#[derive(Debug, Deserialize)]
pub struct EnabledRequest {
    pub enabled: bool,
}

/// Un morceau désigné par son chemin (favoris, récents).
#[derive(Debug, Deserialize)]
pub struct PathRequest {
    pub path: String,
}

/// Playlist intelligente : nom, apparence et règles.
#[derive(Debug, Deserialize)]
pub struct SmartPlaylistRequest {
    pub name: String,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub rules: SmartRules,
    #[serde(default)]
    pub is_mix: bool,
}

/// Aperçu ou comptage pendant qu'on compose les règles.
#[derive(Debug, Deserialize)]
pub struct SmartRulesRequest {
    pub rules: SmartRules,
}
