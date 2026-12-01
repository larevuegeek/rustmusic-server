//! Export automatique des playlists (administrateurs) : le dossier du serveur où
//! s'écrit un .m3u8 (ou .m3u) par playlist cochée, à copier avec la musique sur
//! une clé ou un téléphone.

use axum::Json;
use axum::extract::State;
use karbon::error::{AppError, AppResult};
use karbon::http::AppState;
use karbon::security::AuthGuard;
use serde_json::{Value, json};

use crate::repository::settings::settings_repository::SettingsRepository;
use crate::service::playlist::auto_export::{self, DIR_KEY, FORMAT_KEY, RELATIVE_KEY};
use crate::utils::http::http_response::{FieldErrors, HttpResponse};
use crate::validator::path;
use crate::utils::http::command_reply::Reply;
use crate::request::admin::playlist_export::PlaylistExportRequest;

async fn current(state: &AppState) -> AppResult<Value> {
    let pool = state.db.pool();
    let get = |key| async move { SettingsRepository::get(pool, key).await };
    Ok(json!({
        "dir": get(DIR_KEY).await?.unwrap_or_default(),
        "format": get(FORMAT_KEY).await?.unwrap_or_else(|| "m3u8".into()),
        "relative": get(RELATIVE_KEY).await?.as_deref() != Some("false"),
    }))
}

pub struct PlaylistExportController;

#[karbon::controller(prefix = "/admin/settings/playlist-export", role = "ROLE_ADMIN")]
impl PlaylistExportController {

    #[karbon::get("/")]
    async fn show(State(state): State<AppState>, _auth: AuthGuard) -> Reply {
        Ok(Json(HttpResponse::ok(current(&state).await?)))
    }

    #[karbon::put("/")]
    async fn update(State(state): State<AppState>, _auth: AuthGuard, Json(payload): Json<PlaylistExportRequest>) -> Reply {
        let dir = payload.dir.trim();
        let mut errors = FieldErrors::new();
        if !dir.is_empty() && !path::validate_is_dir(dir) {
            errors.add("dir", "folder_missing_on_server", "Ce dossier n'existe pas sur le serveur.");
        }
        if !matches!(payload.format.as_str(), "m3u8" | "m3u") {
            errors.add("format", "playlist_format_invalid", "Format : m3u8 ou m3u.");
        }
        if !errors.is_empty() {
            return Ok(Json(HttpResponse::invalid(errors)));
        }

        let pool = state.db.pool();
        SettingsRepository::set(pool, DIR_KEY, dir).await?;
        SettingsRepository::set(pool, FORMAT_KEY, &payload.format).await?;
        SettingsRepository::set(pool, RELATIVE_KEY, if payload.relative { "true" } else { "false" }).await?;
        Ok(Json(HttpResponse::ok(current(&state).await?)))
    }

    /// « Exporter maintenant » : réécrit les playlists cochées qui ont changé.
    #[karbon::post("/run")]
    async fn run(State(state): State<AppState>, _auth: AuthGuard) -> Reply {
        let report = auto_export::run(state.db.pool()).await;
        Ok(Json(HttpResponse::ok(serde_json::to_value(report).map_err(|e| AppError::internal(e, "Export impossible"))?)))
    }
}
