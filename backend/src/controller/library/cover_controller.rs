//! Pochettes, portraits d'artistes et images de compositeurs.
//!
//!   GET  /api/covers?path=…&size=thumb|blur   → une image du dossier des pochettes
//!
//! Les images des albums d'une bibliothèque se changent par son profil ; les
//! portraits d'artistes et images de compositeurs sont communs à tout le
//! serveur : réservés aux administrateurs.

use std::path::{Path as FsPath, PathBuf};

use axum::Json;
use axum::body::Body;
use axum::extract::{Multipart, Path, Query, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use axum::response::{IntoResponse, Response};
use karbon::error::{AppError, AppResult};
use karbon::http::AppState;
use karbon::security::AuthGuard;
use karbon::storage::{AllowedMimes, UploadConfig, handle_upload};
use serde_json::Value;

use crate::app::platform::paths::covers_dir;
use crate::service::library::{album_cover, artist_portrait, composer, image_cache};
use crate::request::library::cover::{ArtistFetchRequest, AlbumCoverFetchRequest, CoverQuery, ImageSearchQuery, ImageUrlRequest, NameRequest};
use crate::security::guard::{ActiveProfil, ensure_album, ensure_artist, ensure_library};
use crate::utils::http::http_response::HttpResponse;
use crate::utils::library::thumbnail_helper::{blurred_cover, resolve_thumbnail};
use crate::utils::storage::data_path;
use crate::validator::url;
use crate::utils::http::command_reply::{Reply, invalid, json};

/// Taille maximale d'une image envoyée.
const IMAGE_MAX_BYTES: u64 = 20 * 1024 * 1024;

pub struct CoverController;

#[karbon::controller(prefix = "/covers")]
impl CoverController {

    /// Une image du dossier des pochettes. Rien hors de ce dossier n'est servi.
    #[karbon::get("/")]
    async fn image(_auth: AuthGuard, Query(q): Query<CoverQuery>) -> AppResult<Response> {
        let missing = || AppError::NotFound("Image introuvable.".into());

        let root = std::fs::canonicalize(covers_dir()).map_err(|_| missing())?;
        let requested = std::fs::canonicalize(&q.path).map_err(|_| missing())?;

        if !requested.starts_with(&root) {
            return Err(missing());
        }

        let source = requested.to_string_lossy().into_owned();
        let size = q.size.unwrap_or_default();

        //Chaque réglage du flou est un fichier en cache : valeurs bornées et arrondies
        //au dixième, pour qu'un client ne puisse pas en fabriquer à l'infini
        let tenth = |v: f32| (v * 10.0).round() / 10.0;
        let saturation = tenth(q.saturation.unwrap_or(1.2).clamp(0.0, 3.0));
        let flou = tenth(q.flou.unwrap_or(40.0).clamp(0.0, 60.0));

        //Miniature ou fond flouté : générés (puis gardés) au besoin
        let served: PathBuf = tokio::task::spawn_blocking(move || match size.as_str() {
            "thumb" => resolve_thumbnail(&source).map(PathBuf::from),
            "blur" => blurred_cover(&source, saturation, flou).ok(),
            _ => Some(PathBuf::from(source)),
        })
        .await
        .map_err(|e| AppError::internal(e, "Image indisponible"))?
        .ok_or_else(missing)?;

        let bytes = tokio::fs::read(&served).await.map_err(|_| missing())?;

        Ok((
            [(CONTENT_TYPE, image_mime(&served)), (CACHE_CONTROL, "private, max-age=604800")],
            Body::from(bytes),
        )
            .into_response())
    }

    // ─── Albums (profil) ───

    /// Pochettes proposées par Deezer pour une recherche.
    #[karbon::get("/deezer")]
    async fn deezer(_profil: ActiveProfil, Query(q): Query<ImageSearchQuery>) -> Reply {
        json(album_cover::search_deezer_covers(q.q, q.limit).await)
    }

    #[karbon::post("/albums/{album_id}/url")]
    async fn album_from_url(State(state): State<AppState>, profil: ActiveProfil, Path(album_id): Path<String>, Json(payload): Json<ImageUrlRequest>) -> Reply {
        ensure_album(&state, &profil, &album_id).await?;

        if !url::validate_image_source_url(payload.url.trim()) {
            return invalid("url", "cover_source_refused", "L'image doit venir d'une source de pochettes (Deezer, Cover Art Archive).");
        }

        json(album_cover::apply_deezer_cover(state.db.pool(), album_id, payload.url.trim().to_string()).await)
    }

    /// Cherche automatiquement la pochette d'un album (Deezer).
    #[karbon::post("/albums/{album_id}/fetch")]
    async fn album_fetch(State(state): State<AppState>, profil: ActiveProfil, Path(album_id): Path<String>, Json(payload): Json<AlbumCoverFetchRequest>) -> Reply {
        ensure_album(&state, &profil, &album_id).await?;
        json(album_cover::fetch_album_cover(state.db.pool(), album_id, payload.album_title, payload.artist_name).await)
    }

    /// Envoie une image comme pochette d'un album.
    #[karbon::post("/albums/{album_id}/upload")]
    async fn album_upload(State(state): State<AppState>, profil: ActiveProfil, Path(album_id): Path<String>, multipart: Multipart) -> Reply {
        ensure_album(&state, &profil, &album_id).await?;
        let file = upload_image(multipart).await?;
        let result = album_cover::set_album_cover(state.db.pool(), album_id, file.clone()).await;
        let _ = std::fs::remove_file(&file);
        json(result)
    }

    /// Cherche les pochettes manquantes de toute une bibliothèque, en tâche de fond.
    #[karbon::post("/libraries/{id}/fetch-all")]
    async fn albums_fetch_all(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>) -> Reply {
        ensure_library(&state, &profil, id).await?;
        let pool = state.db.pool().clone();
        tokio::spawn(async move {
            if let Err(e) = album_cover::fetch_all_album_covers(&pool, id).await {
                tracing::warn!("Pochettes de la bibliothèque {id} : {e}");
            }
        });
        Ok(Json(HttpResponse::ok(Value::Bool(true))))
    }

    // ─── Artistes et compositeurs (serveur, admin) ───

    #[karbon::get("/artists/portraits")]
    async fn portraits(auth: AuthGuard, Query(q): Query<ImageSearchQuery>) -> Reply {
        auth.require_role("ROLE_ADMIN")?;
        json(artist_portrait::search_artist_portraits(q.q, q.lang).await)
    }

    #[karbon::post("/artists/{artist_id}/url")]
    async fn artist_from_url(State(state): State<AppState>, auth: AuthGuard, Path(artist_id): Path<String>, Json(payload): Json<ImageUrlRequest>) -> Reply {
        auth.require_role("ROLE_ADMIN")?;
        json(artist_portrait::apply_artist_image_url(state.db.pool(), artist_id, payload.url).await)
    }

    #[karbon::post("/artists/{artist_id}/upload")]
    async fn artist_upload(State(state): State<AppState>, auth: AuthGuard, Path(artist_id): Path<String>, multipart: Multipart) -> Reply {
        auth.require_role("ROLE_ADMIN")?;
        let file = upload_image(multipart).await?;
        let result = artist_portrait::set_artist_image(state.db.pool(), artist_id, file.clone()).await;
        let _ = std::fs::remove_file(&file);
        json(result)
    }

    #[karbon::delete("/artists/{artist_id}")]
    async fn artist_clear(State(state): State<AppState>, auth: AuthGuard, Path(artist_id): Path<String>) -> Reply {
        auth.require_role("ROLE_ADMIN")?;
        json(artist_portrait::clear_artist_image(state.db.pool(), artist_id).await)
    }

    /// Cherche automatiquement le portrait d'un artiste qui n'en a pas (à la visite
    /// de sa page, comme la 0.4). Un portrait déjà posé, ou déjà cherché sans
    /// succès, n'est jamais remplacé : la route s'ouvre donc à tout profil dont
    /// une bibliothèque contient l'artiste ; un administrateur n'a pas à la nommer.
    #[karbon::post("/artists/{artist_id}/fetch")]
    async fn artist_fetch(
        State(state): State<AppState>,
        auth: AuthGuard,
        profil: ActiveProfil,
        Path(artist_id): Path<String>,
        Json(payload): Json<ArtistFetchRequest>,
    ) -> Reply {
        if auth.require_role("ROLE_ADMIN").is_err() {
            let library_id = payload.library_id.ok_or_else(|| AppError::NotFound("Artiste introuvable.".into()))?;
            ensure_artist(&state, &profil, &artist_id, library_id).await?;
        }
        json(artist_portrait::fetch_artist_image(state.db.pool(), artist_id, payload.name).await)
    }

    /// Cherche les portraits manquants de tous les artistes, en tâche de fond.
    #[karbon::post("/artists/fetch-all")]
    async fn artists_fetch_all(State(state): State<AppState>, auth: AuthGuard) -> Reply {
        auth.require_role("ROLE_ADMIN")?;
        let pool = state.db.pool().clone();
        tokio::spawn(async move {
            if let Err(e) = artist_portrait::fetch_all_artist_images(&pool, None).await {
                tracing::warn!("Portraits des artistes : {e}");
            }
        });
        Ok(Json(HttpResponse::ok(Value::Bool(true))))
    }

    #[karbon::post("/composers/fetch")]
    async fn composer_fetch(State(state): State<AppState>, auth: AuthGuard, Json(payload): Json<NameRequest>) -> Reply {
        auth.require_role("ROLE_ADMIN")?;
        json(composer::fetch_composer_image(state.db.pool(), payload.name).await)
    }

    /// Supprime du cache les images que plus rien n'utilise.
    #[karbon::post("/clean")]
    async fn clean(State(state): State<AppState>, auth: AuthGuard) -> Reply {
        auth.require_role("ROLE_ADMIN")?;
        json(image_cache::clean_image_cache(state.db.pool()).await)
    }
}

/// Enregistre l'image envoyée (type vérifié sur le contenu, Karbon) dans un
/// dossier temporaire et rend son chemin.
async fn upload_image(multipart: Multipart) -> AppResult<String> {
    let dir = data_path("uploads");
    let config = UploadConfig::new(dir.clone())
        .max_file_size(IMAGE_MAX_BYTES)
        .max_files(1)
        .allowed_mimes(AllowedMimes::images());

    let file = handle_upload(multipart, &config)
        .await?
        .into_iter()
        .next()
        .ok_or_else(|| AppError::BadRequest("Aucune image reçue.".into()))?;

    // `filepath` de Karbon (0.5.3) donne le dossier d'envoi, pas le fichier : le chemin
    // se reconstruit avec le nom attribué.
    Ok(dir.join(&file.filename).to_string_lossy().into_owned())
}

/// Type MIME d'après l'extension (les pochettes sont en JPEG, PNG ou WebP).
fn image_mime(path: &FsPath) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        _ => "image/jpeg",
    }
}
