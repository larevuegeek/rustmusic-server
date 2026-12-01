use serde::Deserialize;

use crate::core::radio::directory::{RadioResult, StreamVariant};

/// Recherche dans l'annuaire des podcasts (`?term=&country=`).
#[derive(Debug, Deserialize)]
pub struct PodcastSearchQuery {
    pub term: String,
    #[serde(default = "default_country")]
    pub country: String,
}

/// Classement d'un pays, éventuellement d'un genre.
#[derive(Debug, Deserialize)]
pub struct PodcastTopQuery {
    #[serde(default = "default_country")]
    pub country: String,
    pub genre: Option<u32>,
}

fn default_country() -> String {
    "fr".to_string()
}

/// `?limit=` d'une liste.
#[derive(Debug, Deserialize)]
pub struct LimitQuery {
    pub limit: Option<i64>,
}

/// Une adresse de flux (podcast, radio collée, logo).
#[derive(Debug, Deserialize)]
pub struct UrlRequest {
    pub url: String,
}

/// Un interrupteur.
#[derive(Debug, Deserialize)]
pub struct ToggleRequest {
    pub on: bool,
}

/// Position d'écoute d'un épisode, en secondes.
#[derive(Debug, Deserialize)]
pub struct PositionRequest {
    pub position: f64,
}

/// Vitesse de lecture d'un épisode.
#[derive(Debug, Deserialize)]
pub struct SpeedRequest {
    pub speed: f32,
}

/// Vider les téléchargements (d'un podcast, ou de tous ; écoutés seulement ?).
#[derive(Debug, Deserialize)]
pub struct DeleteDownloadsQuery {
    pub podcast_id: Option<i64>,
    #[serde(default)]
    pub played_only: bool,
}

/// Recherche de radios (`?term=&country=&tag=`).
#[derive(Debug, Deserialize)]
pub struct RadioSearchQuery {
    #[serde(default)]
    pub term: String,
    pub country: Option<String>,
    pub tag: Option<String>,
}

/// Une adresse de l'annuaire des radios : flux relayé, logo d'une station.
#[derive(Debug, Deserialize)]
pub struct RadioUrlQuery {
    pub url: String,
}

/// Les variantes de flux d'une station.
#[derive(Debug, Deserialize)]
pub struct RadioVariantsQuery {
    pub name: String,
    pub country: Option<String>,
}

/// Une station à ajouter aux favorites.
#[derive(Debug, Deserialize)]
pub struct RadioStationRequest {
    pub station: RadioResult,
}

/// Une station qui commence (favorite ou non).
#[derive(Debug, Deserialize)]
pub struct RadioPlayRequest {
    pub station: RadioResult,
    pub radio_id: Option<i64>,
}

/// Nouveau nom d'une favorite.
#[derive(Debug, Deserialize)]
pub struct RadioRenameRequest {
    pub name: String,
}

/// Ordre des favorites.
#[derive(Debug, Deserialize)]
pub struct RadioOrderRequest {
    pub ids: Vec<i64>,
}

/// Autre flux d'une favorite.
#[derive(Debug, Deserialize)]
pub struct RadioStreamRequest {
    pub variant: StreamVariant,
}

/// Jeton ListenBrainz.
#[derive(Debug, Deserialize)]
pub struct TokenRequest {
    pub token: String,
}

/// Clé Last.fm personnelle, facultative.
#[derive(Debug, Deserialize)]
pub struct LastfmBeginRequest {
    pub api_key: Option<String>,
    pub api_secret: Option<String>,
}

/// Une écoute comptée ; `listened_at` : son début, en secondes Unix.
#[derive(Debug, Deserialize)]
pub struct ListenRequest {
    pub path: String,
    pub listened_at: i64,
}

/// Fonctions en ligne activées (réglage de l'administrateur).
#[derive(Debug, Deserialize)]
pub struct OnlineSettingsRequest {
    pub podcasts: bool,
    pub radios: bool,
    /// Épisodes : `stream` ou `download` (absent = inchangé).
    pub podcast_play_mode: Option<String>,
    /// Vitesse par défaut, de `0.75` à `2`.
    pub podcast_speed: Option<String>,
    /// Recherche de nouveaux épisodes : `never`, `1h`, `6h`, `24h`.
    pub podcast_refresh: Option<String>,
    /// Ménage des épisodes écoutés : `never`, `now`, `24h`, `7d`, `30d`.
    pub podcast_cleanup: Option<String>,
}
