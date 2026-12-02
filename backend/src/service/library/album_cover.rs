//! Pochettes d'albums : image choisie sur le disque, recherche et application d'une pochette Deezer,
//! récupération automatique (un album, ou en lot avec progression).

use sqlx::SqlitePool;
use std::path::PathBuf;
use serde::Serialize;

use crate::repository::artist::artist_repository::ArtistRepository;
use crate::repository::library::library_album_repository::LibraryAlbumRepository;
use crate::service::library::artist_portrait::{client_deezer, RecoverySummary};
use crate::utils::http::command_reply::CommandError;
use crate::utils::library::image_fetch::{download, search_first, COVER_FETCH};

// ============================================================================
// CUSTOM COVER
// ============================================================================

/// Set a custom cover for an album from a local image file
pub async fn set_album_cover(
    pool: &SqlitePool,
    album_id: String,
    image_path: String,
) -> Result<String, CommandError> {
    let src = std::path::PathBuf::from(&image_path);
    if !src.exists() {
        return Err(CommandError::not_found("image_not_found", "Image introuvable."));
    }

    let image_data = std::fs::read(&src)
        .map_err(|e| format!("Lecture de l'image impossible : {}", e))?;

    let mut covers_dir = crate::app::platform::paths::app_data_dir();
    covers_dir.push("covers");

    let saved_path = crate::utils::library::thumbnail_helper::thumbnail_saver(&covers_dir, &image_data, false)
        .map_err(|e| format!("Enregistrement de la pochette impossible : {}", e))?;

    LibraryAlbumRepository::update_cover_url_by_id(pool, &album_id, &saved_path)
        .await
        .map_err(|e| format!("Mise à jour de la base impossible : {}", e))?;

    Ok(saved_path)
}

// ============================================================================
// ALBUM COVERS (Deezer)
// ============================================================================

#[derive(Serialize)]
pub struct DeezerCoverResult {
    pub title: String,
    pub artist: String,
    pub cover_small: String,
    pub cover_xl: String,
}

/// Recherche de covers album sur Deezer (retourne plusieurs résultats)
pub async fn search_deezer_covers(
    query: String,
    limit: Option<i64>,
) -> Result<Vec<DeezerCoverResult>, String> {
    let limit = limit.unwrap_or(12);

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .map_err(|e| format!("HTTP error: {}", e))?;

    let encoded = urlencoding::encode(&query);
    let url = format!("https://api.deezer.com/search/album?q={}&limit={}", encoded, limit);

    let resp = client.get(&url).send().await
        .map_err(|e| format!("Deezer API error: {}", e))?;

    let json = resp.json::<serde_json::Value>().await
        .map_err(|e| format!("JSON parse error: {}", e))?;

    let results = json["data"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    let title = item["title"].as_str()?.to_string();
                    let artist = item["artist"]["name"].as_str().unwrap_or("").to_string();
                    let cover_small = item["cover_medium"].as_str()?.to_string();
                    let cover_xl = item["cover_xl"].as_str()
                        .or_else(|| item["cover_big"].as_str())?.to_string();
                    Some(DeezerCoverResult { title, artist, cover_small, cover_xl })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    Ok(results)
}

/// Télécharge une cover depuis une URL et l'applique à un album
pub async fn apply_deezer_cover(
    pool: &SqlitePool,
    album_id: String,
    cover_url: String,
) -> Result<String, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .map_err(|e| format!("HTTP error: {}", e))?;

    let bytes = client.get(&cover_url).send().await
        .map_err(|e| format!("Download error: {}", e))?
        .bytes().await
        .map_err(|e| format!("Read error: {}", e))?;

    let mut covers_dir = crate::app::platform::paths::app_data_dir();
    covers_dir.push("covers");

    let saved_path = crate::utils::library::thumbnail_helper::thumbnail_saver(&covers_dir, &bytes.to_vec(), false)
        .map_err(|e| format!("Save error: {}", e))?;

    LibraryAlbumRepository::update_cover_url_by_id(pool, &album_id, &saved_path)
        .await
        .map_err(|e| format!("DB error: {}", e))?;

    Ok(saved_path)
}

pub(crate) fn covers_root() -> PathBuf {
    let mut folder = crate::app::platform::paths::app_data_dir();
    folder.push("covers");
    folder
}

const COVER_FIELDS: &[&str] = &["cover_xl", "cover_big", "cover_medium"];

/// Pochette d'un album via Deezer.
pub async fn fetch_album_cover(
    pool: &SqlitePool,
    album_id: String,
    album_title: String,
    artist_name: Option<String>,
) -> Result<Option<String>, String> {
    let client = client_deezer(3)?;
    let query = match artist_name {
        Some(ref artist_name) => format!("{} {}", artist_name, album_title),
        None => album_title.clone(),
    };
    let url = format!("https://api.deezer.com/search/album?q={}&limit=1", urlencoding::encode(&query));
    let image = match search_first(&client, &url, COVER_FIELDS).await {
        Ok(Some(image)) => image,
        Ok(None) => return Ok(None),
        Err(e) => {
            tracing::warn!("[pochettes] '{}' : {}", album_title, e);
            return Ok(None);
        }
    };
    let Some(bytes) = download(&client, &image).await else { return Ok(None) };
    let path_part = crate::utils::library::thumbnail_helper::thumbnail_saver(&covers_root(), &bytes, false)?;
    LibraryAlbumRepository::update_cover_url_by_id(pool, &album_id, &path_part)
        .await
        .map_err(|e| format!("Mise à jour de la pochette de l'album impossible : {}", e))?;
    Ok(Some(path_part))
}

/// Pochettes manquantes d'une bibliothèque, en lot, avec progression ; annulable.
pub async fn fetch_all_album_covers(
    pool: &SqlitePool,
    library_id: i64,
) -> Result<RecoverySummary, CommandError> {
    let Some(token) = COVER_FETCH.start() else { return Err(CommandError::conflict("cover_fetch_running", "Une recherche de pochettes est déjà en cours.")) };

    let albums = LibraryAlbumRepository::find_albums_without_cover(pool, library_id)
        .await
        .map_err(|e| format!("DB error: {}", e))?;
    let total = albums.len();
    if total == 0 {
        return Ok(RecoverySummary { found: 0, errors: 0, cancelled: false });
    }

    let client = client_deezer(5)?;
    let folder = covers_root();
    let mut found: u32 = 0;
    let mut errors: u32 = 0;

    for (i, album) in albums.iter().enumerate() {
        if token.is_cancelled() {
            break;
        }
        crate::app::events::emit("album-cover-progress", serde_json::json!({ "current": i, "total": total, "name": album.title }));

        let artist_name: Option<String> = ArtistRepository::find_name_by_id(pool, &album.artist_id).await.ok().flatten();
        let query = match artist_name {
            Some(ref a) => format!("{} {}", a, album.title),
            None => album.title.clone(),
        };
        let url = format!("https://api.deezer.com/search/album?q={}&limit=1", urlencoding::encode(&query));
        match search_first(&client, &url, COVER_FIELDS).await {
            Ok(None) => {}
            Ok(Some(image)) => {
                let saved = match download(&client, &image).await {
                    Some(bytes) => crate::utils::library::thumbnail_helper::thumbnail_saver(&folder, &bytes, false).ok(),
                    None => None,
                };
                match saved {
                    Some(path_part) => {
                        found += 1;
                        if let Err(e) = LibraryAlbumRepository::update_cover_url_by_id(pool, &album.id, &path_part).await {
                            tracing::warn!("[pochettes] pochette de l'album {} non enregistrée : {e}", album.id);
                        }
                        crate::app::events::emit("album-cover-ready", serde_json::json!({ "album_id": album.id, "cover_url": path_part }));
                    }
                    None => errors += 1,
                }
            }
            Err(e) => {
                errors += 1;
                tracing::warn!("[pochettes] '{}' : {}", album.title, e);
                if e.contains("Quota") {
                    token.sleep(5000).await;
                }
            }
        }

        token.sleep(500).await;
    }

    // `current` compte les albums déjà traités ; la dernière progression retire la tâche.
    crate::app::events::emit("album-cover-progress", serde_json::json!({ "current": total, "total": total, "name": "" }));
    crate::app::events::emit("album-cover-complete", serde_json::json!({
        "found": found, "total": total, "errors": errors, "cancelled": token.is_cancelled(),
    }));
    Ok(RecoverySummary { found, errors, cancelled: token.is_cancelled() })
}
