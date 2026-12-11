use sqlx::SqlitePool;
use crate::entity::search::search_result::SearchResult;
use crate::repository::artist::artist_repository::ArtistRepository;
use crate::repository::library::library_album_repository::LibraryAlbumRepository;
use crate::repository::library::library_track_repository::LibraryTrackRepository;
use crate::service::library::composer;

pub async fn search(
    pool: &SqlitePool,
    query: String,
    limit: Option<i64>,
    // Le profil : chacun ne voit que ses bibliothèques.
    profile_id: i64,
) -> Result<Vec<SearchResult>, String> {
    let limit = limit.unwrap_or(10);
    let search_term = crate::utils::string::string::search_like(&query);

    let track_limit = (limit + 1) / 2;
    let album_limit = (limit * 3 / 10).max(1);
    let artist_limit = (limit * 2 / 10).max(1);

    let tracks = LibraryTrackRepository::search(pool, &search_term, track_limit, profile_id)
        .await
        .map_err(|e| format!("Recherche des morceaux impossible : {}", e))?;

    let albums = LibraryAlbumRepository::search(pool, &search_term, album_limit, profile_id)
        .await
        .map_err(|e| format!("Recherche des albums impossible : {}", e))?;

    let artists = ArtistRepository::search(pool, &search_term, artist_limit, profile_id)
        .await
        .map_err(|e| format!("Recherche des artistes impossible : {}", e))?;

    let composers = composer::search(pool, &query, artist_limit as usize, profile_id)
        .await
        .map_err(|e| format!("Recherche des compositeurs impossible : {}", e))?;

    let mut results: Vec<SearchResult> = Vec::new();
    results.extend(tracks);
    results.extend(albums);
    results.extend(artists);
    results.extend(composers);

    Ok(results)
}
