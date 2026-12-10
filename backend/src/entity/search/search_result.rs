use serde::Serialize;
use sqlx::FromRow;

#[derive(Debug, Serialize, Clone, Default, FromRow)]
pub struct SearchResult {
    pub id: String,
    pub result_type: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub thumbnail_path: Option<String>,
    pub path: Option<String>,
    pub library_id: Option<i64>,
    // Liens d'un morceau ou d'un album (artiste, album, année), gardés aussi par
    // l'historique des recherches. Absents des autres résultats.
    /// Identifiant de l'artiste dans la bibliothèque (`library_artists.id`), celui de sa page.
    #[sqlx(default)]
    pub artist_id: Option<String>,
    #[sqlx(default)]
    pub artist: Option<String>,
    #[sqlx(default)]
    pub album_id: Option<String>,
    #[sqlx(default)]
    pub album: Option<String>,
    #[sqlx(default)]
    pub year: Option<i64>,
}
