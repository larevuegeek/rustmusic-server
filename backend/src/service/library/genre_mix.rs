//! Genres d'une bibliothèque et mixes de l'accueil (oubliés, hi-res, hasard, par genre, par période).

use sqlx::SqlitePool;

use crate::entity::library::genre_view::GenreView;
use crate::query::track::track_list_row::TrackListRow;
use crate::repository::library::library_genre_repository::LibraryGenreRepository;
use crate::repository::library::library_track_repository::LibraryTrackRepository;

// ============================================================================
// GENRES
// ============================================================================

/// Les mixes de l'accueil, tirés au hasard : `oublies`, `hires`, `hasard`, ou
/// `genre` avec le genre voulu.
pub async fn get_mix_tracks(
    pool: &SqlitePool,
    library_id: i64,
    kind: String,
    genre: Option<String>,
    decade: Option<i64>,
    year: Option<i64>,
    limit: i64,
) -> Result<Vec<TrackListRow>, String> {
    LibraryTrackRepository::find_mix_tracks(pool, library_id, &kind, genre.as_deref(), decade, year, limit.clamp(1, 200))
        .await
        .map_err(|e| format!("get_mix_tracks: {}", e))
}

/// Un mix pris dans des albums donnés (onglet Qualité). Les identifiants étrangers à
/// la bibliothèque ne tirent rien : le tirage reste borné à `library_id`.
pub async fn get_album_mix_tracks(
    pool: &SqlitePool,
    library_id: i64,
    albums: Vec<String>,
    limit: i64,
) -> Result<Vec<TrackListRow>, String> {
    if albums.is_empty() {
        return Ok(Vec::new());
    }
    let albums_json = serde_json::to_string(&albums).map_err(|e| format!("get_album_mix_tracks: {e}"))?;
    LibraryTrackRepository::find_album_mix_tracks(pool, library_id, &albums_json, limit.clamp(1, 200))
        .await
        .map_err(|e| format!("get_album_mix_tracks: {}", e))
}

/// Tous les titres d'une liste d'albums (fiche d'un niveau de qualité).
pub async fn get_album_tracks(pool: &SqlitePool, library_id: i64, albums: Vec<String>) -> Result<Vec<TrackListRow>, String> {
    if albums.is_empty() {
        return Ok(Vec::new());
    }
    let albums_json = serde_json::to_string(&albums).map_err(|e| format!("get_album_tracks: {e}"))?;
    LibraryTrackRepository::find_tracks_by_albums(pool, library_id, &albums_json)
        .await
        .map_err(|e| format!("get_album_tracks: {}", e))
}

pub async fn get_tracks_by_genre(
    pool: &SqlitePool,
    library_id: i64,
    genre: String,
) -> Result<Vec<TrackListRow>, String> {
    LibraryTrackRepository::find_tracks_by_genre(pool, library_id, &genre)
        .await
        .map_err(|e| format!("get_tracks_by_genre: {}", e))
}

/// Les titres d'une période (une décennie, ou une année quand `start == end`).
pub async fn get_tracks_by_years(
    pool: &SqlitePool,
    library_id: i64,
    start: i64,
    end: i64,
) -> Result<Vec<TrackListRow>, String> {
    LibraryTrackRepository::find_tracks_by_years(pool, library_id, start, end)
        .await
        .map_err(|e| format!("get_tracks_by_years: {}", e))
}

/// Un genre de la bibliothèque assez varié pour faire un mix.
#[derive(serde::Serialize)]
pub struct GenreMix {
    #[serde(rename = "nom")]
    pub name: String,
    #[serde(rename = "titres")]
    pub tracks_count: i64,
    #[serde(rename = "artistes")]
    pub artists: i64,
}

/// Les genres qui font un vrai mix (assez d'artistes et de titres), les plus fournis d'abord.
pub async fn get_mix_genres(pool: &SqlitePool, library_id: i64) -> Result<Vec<GenreMix>, String> {
    use crate::core::smart_playlist::mix_variety::{MIN_ARTISTS, MIN_TRACKS};
    let lines = LibraryGenreRepository::find_mix_genres(pool, library_id, MIN_TRACKS, MIN_ARTISTS)
        .await
        .map_err(|e| format!("get_mix_genres: {e}"))?;
    Ok(lines.into_iter().map(|(name, tracks_count, artists)| GenreMix { name, tracks_count, artists }).collect())
}

pub async fn get_genres(
    pool: &SqlitePool,
    library_id: i64,
) -> Result<Vec<GenreView>, String> {
    let rows = LibraryGenreRepository::find_all_genres(pool, library_id)
        .await
        .map_err(|e| format!("Lecture des genres impossible : {}", e))?;

    // Pochettes et artistes phares en deux requêtes pour tous les genres, plutôt qu'une par genre.
    let mut covers: std::collections::HashMap<String, Vec<String>> = std::collections::HashMap::new();
    for (genre, cover) in LibraryGenreRepository::find_all_covers(pool, library_id).await {
        covers.entry(genre).or_default().push(cover);
    }
    let mut artists: std::collections::HashMap<String, Vec<String>> = std::collections::HashMap::new();
    for (genre, name) in LibraryGenreRepository::find_top_artists(pool, library_id).await {
        artists.entry(genre).or_default().push(name);
    }

    let mut genres = Vec::with_capacity(rows.len());
    for (name, total_albums, total_tracks, last_played_at) in rows {
        // Clé en minuscules ASCII, comme le `LOWER` de SQLite.
        let k = name.to_ascii_lowercase();
        let covers = covers.remove(&k).unwrap_or_default();
        let top_artists = artists.remove(&k).unwrap_or_default();
        genres.push(GenreView { name, total_albums, total_tracks, covers, top_artists, last_played_at });
    }

    Ok(genres)
}
