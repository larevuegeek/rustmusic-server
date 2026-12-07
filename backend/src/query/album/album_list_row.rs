use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize, sqlx::FromRow)]
pub struct AlbumListRow {
    // ===== Identité Album =====
    pub id: String,
    pub library_id: i64,
    pub title: String,
    pub title_normalized: String,
    pub album_type: String, // album, single, ep, compilation
    pub musicbrainz_id: Option<String>,
    pub artist_id: Option<String>,
    pub artist: String, // nom uniquement pour listing
    pub year: Option<i32>,
    pub genre: Option<String>,
    pub cover_url: Option<String>,  // fallback éventuel depuis cache
    pub total_tracks: i64,
    pub total_duration: f64,
    pub notes: Option<String>,
    /// L'artiste n'est qu'invité sur cet album (compilation, BO, featuring).
    #[sqlx(default)]
    pub participation: bool,
    /// Meilleure qualité de l'album (profondeur, fréquence) : badge et filtre Hi-Res.
    #[sqlx(default)]
    pub max_bits: Option<i64>,
    #[sqlx(default)]
    pub max_sample_rate: Option<i64>,

    // ===== Qualité (onglet Qualité, mêmes règles que le client) =====
    /// Rang du morceau le plus faible (6 DSD … 2 Standard) : le niveau de l'album.
    #[sqlx(default)]
    pub quality_min: Option<i64>,
    /// Rang du meilleur morceau : au-dessus de `quality_min`, l'album est mixte.
    #[sqlx(default)]
    pub quality_max: Option<i64>,
    /// Plus petite profondeur et plus petite fréquence, sans les zéros.
    #[sqlx(default)]
    pub min_bits: Option<i64>,
    #[sqlx(default)]
    pub min_sample_rate: Option<i64>,
    /// Débit moyen (kbit/s) des seuls morceaux avec perte (rangs 2 et 3).
    #[sqlx(default)]
    pub lossy_bitrate: Option<f64>,
    /// Formats distincts, en capitales, séparés par des virgules.
    #[sqlx(default)]
    pub formats: Option<String>,

    // ===== Timestamps =====
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
