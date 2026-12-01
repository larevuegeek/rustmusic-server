//! Cache des conversions (administrateurs) : réglages (dossier, taille maximale,
//! conversions simultanées), place occupée, liste des fichiers convertis, suppression
//! d'un fichier ou de tout le cache.
//!
//!   GET    /api/admin/transcode-cache?page=&per_page=
//!   PUT    /api/admin/transcode-cache          { dir, max_bytes, max_parallel, delete_old }
//!   DELETE /api/admin/transcode-cache/{key}
//!   DELETE /api/admin/transcode-cache

use std::path::PathBuf;
use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, Query, State};
use karbon::error::AppError;
use karbon::http::AppState;
use karbon::security::AuthGuard;

use crate::request::admin::transcode_cache::{TranscodeCacheListQuery, TranscodeCacheSettingsRequest};
use crate::response::admin::{TranscodeCacheData, TranscodeCachePageData, TranscodeCacheSettingsData, TranscodeCacheUsageData};
use crate::service::transcode::cache_key::is_key;
use crate::service::transcode::conversion_limit::{default_limit, limiter};
use crate::service::transcode::disk_space::free_bytes;
use crate::service::transcode::transcode_cache::{self, CacheSettings, DEFAULT_MAX_BYTES, TranscodeCache, default_dir, load_settings, save_settings};
use crate::utils::http::api_error::ApiResult;
use crate::utils::http::command_reply::CommandError;
use crate::utils::http::http_response::HttpResponse;
use crate::validator::transcode;

/// Fichiers par page, par défaut et au plus.
const PER_PAGE: u32 = 50;
const MAX_PER_PAGE: u32 = 200;

type CacheReply = ApiResult<Json<HttpResponse<TranscodeCacheData>>>;

/// Le cache, une fois démarré (quelques instants après le serveur).
fn cache() -> Result<Arc<TranscodeCache>, CommandError> {
    transcode_cache::global().ok_or_else(|| CommandError::unavailable("transcode_cache_starting", "Le cache des conversions démarre, réessayez dans un instant."))
}

/// Réglages, place occupée et une page de la liste.
async fn overview(state: &AppState, cache: &TranscodeCache, page: u32, per_page: u32) -> ApiResult<TranscodeCacheData> {
    let settings = load_settings(state.db.pool()).await;
    let (bytes, files) = cache.usage().await?;
    let dir = cache.dir();
    let free = {
        let dir = dir.clone();
        tokio::task::spawn_blocking(move || free_bytes(&dir)).await.ok().flatten()
    };
    let page = page.max(1);
    let per_page = per_page.clamp(1, MAX_PER_PAGE);
    let items = cache.entries(per_page, (page - 1).saturating_mul(per_page)).await?;

    Ok(TranscodeCacheData {
        settings: TranscodeCacheSettingsData {
            dir: dir.display().to_string(),
            default_dir: settings.dir.is_none(),
            default_dir_path: default_dir().display().to_string(),
            max_bytes: cache.max_bytes(),
            default_max_bytes: DEFAULT_MAX_BYTES,
            max_parallel: limiter().limit(),
            default_max_parallel: default_limit(),
        },
        usage: TranscodeCacheUsageData { bytes, files, free_bytes: free, active_conversions: limiter().active() },
        entries: TranscodeCachePageData { items, total: files, page, per_page },
    })
}

pub struct TranscodeCacheController;

#[karbon::controller(prefix = "/admin/transcode-cache", role = "ROLE_ADMIN")]
impl TranscodeCacheController {

    #[karbon::get("/")]
    async fn show(State(state): State<AppState>, _auth: AuthGuard, Query(query): Query<TranscodeCacheListQuery>) -> CacheReply {
        let cache = cache()?;
        let data = overview(&state, &cache, query.page.unwrap_or(1), query.per_page.unwrap_or(PER_PAGE)).await?;
        Ok(Json(HttpResponse::ok(data)))
    }

    #[karbon::put("/")]
    async fn update(State(state): State<AppState>, _auth: AuthGuard, Json(payload): Json<TranscodeCacheSettingsRequest>) -> CacheReply {
        let cache = cache()?;
        let dir = payload.dir.trim();

        if !transcode::validate_cache_dir(dir) {
            return Err(CommandError::invalid("transcode_cache_dir_relative", "Le dossier du cache doit être un chemin absolu.").into());
        }
        if !dir.is_empty() && !transcode::validate_writable_dir(dir) {
            return Err(CommandError::invalid("transcode_cache_dir_unwritable", "Le serveur ne peut pas créer ce dossier ou y écrire.").into());
        }
        if !transcode::validate_cache_size(payload.max_bytes) {
            return Err(CommandError::invalid("transcode_cache_size_too_large", "Taille maximale trop grande.").into());
        }
        if !transcode::validate_max_parallel(payload.max_parallel) {
            return Err(CommandError::invalid("transcode_parallel_out_of_range", format!("Conversions simultanées : de 1 à {}.", transcode::MAX_PARALLEL)).into());
        }

        let settings = CacheSettings {
            dir: (!dir.is_empty()).then(|| PathBuf::from(dir)),
            max_bytes: payload.max_bytes,
            max_parallel: payload.max_parallel,
        };
        save_settings(state.db.pool(), &settings).await.map_err(|e| AppError::internal(e, "Enregistrement impossible"))?;
        cache.apply(&settings, payload.delete_old).await.map_err(|e| AppError::internal(e, "Réglages du cache non appliqués"))?;

        Ok(Json(HttpResponse::ok(overview(&state, &cache, 1, PER_PAGE).await?)))
    }

    /// Vide tout le cache.
    #[karbon::delete("/")]
    async fn clear(State(state): State<AppState>, _auth: AuthGuard) -> CacheReply {
        let cache = cache()?;
        cache.clear().await.map_err(|e| AppError::internal(e, "Vidage du cache impossible"))?;
        Ok(Json(HttpResponse::ok(overview(&state, &cache, 1, PER_PAGE).await?)))
    }

    /// Retire un fichier converti.
    #[karbon::delete("/{key}")]
    async fn delete(State(state): State<AppState>, _auth: AuthGuard, Path(key): Path<String>, Query(query): Query<TranscodeCacheListQuery>) -> CacheReply {
        let cache = cache()?;
        if !is_key(&key) || !cache.remove(&key).await? {
            return Err(CommandError::not_found("transcode_cache_entry_not_found", "Fichier converti introuvable.").into());
        }
        let data = overview(&state, &cache, query.page.unwrap_or(1), query.per_page.unwrap_or(PER_PAGE)).await?;
        Ok(Json(HttpResponse::ok(data)))
    }
}
