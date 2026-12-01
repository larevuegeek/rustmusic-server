//! Sauvegardes de la base (administrateurs) : création à chaud, liste,
//! téléchargement, suppression, et restauration au prochain démarrage.


use axum::Json;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::response::Response;
use karbon::error::{AppError, AppResult};
use karbon::http::AppState;
use karbon::security::AuthGuard;
use serde_json::{Value, json};

use crate::service::backup::BackupService;
use crate::utils::http::http_response::HttpResponse;
use crate::validator::path;
use crate::utils::http::command_reply::{Reply, invalid, refused};

fn listing(state: &AppState) -> Value {
    json!({ "backups": BackupService::list(&state.config.db_name), "pending_restore": BackupService::has_pending(&state.config.db_name) })
}

pub struct BackupController;

#[karbon::controller(prefix = "/admin/backups", role = "ROLE_ADMIN")]
impl BackupController {

    #[karbon::get("/")]
    async fn list(State(state): State<AppState>, _auth: AuthGuard) -> Reply {
        Ok(Json(HttpResponse::ok(listing(&state))))
    }

    #[karbon::post("/")]
    async fn create(State(state): State<AppState>, _auth: AuthGuard) -> Reply {
        BackupService::create(state.db.pool(), &state.config.db_name)
            .await
            .map_err(|e| AppError::internal(e, "Sauvegarde impossible"))?;
        Ok(Json(HttpResponse::ok(listing(&state))))
    }

    #[karbon::get("/{name}")]
    async fn download(State(state): State<AppState>, _auth: AuthGuard, Path(name): Path<String>) -> AppResult<Response> {
        let file = path::validate_file_name(&name, "db")
            .then(|| BackupService::path(&state.config.db_name, &name))
            .flatten()
            .ok_or_else(|| AppError::NotFound("Sauvegarde introuvable.".into()))?;

        let stream = tokio_util::io::ReaderStream::new(tokio::fs::File::open(file).await.map_err(|e| AppError::internal(e, "Lecture impossible"))?);
        Response::builder()
            .header(CONTENT_TYPE, "application/vnd.sqlite3")
            .header(CONTENT_DISPOSITION, format!("attachment; filename=\"{name}\""))
            .body(Body::from_stream(stream))
            .map_err(|e| AppError::internal(e, "Réponse impossible"))
    }

    #[karbon::delete("/{name}")]
    async fn delete(State(state): State<AppState>, _auth: AuthGuard, Path(name): Path<String>) -> Reply {
        if let Some(file) = path::validate_file_name(&name, "db").then(|| BackupService::path(&state.config.db_name, &name)).flatten() {
            std::fs::remove_file(file).map_err(|e| AppError::internal(e, "Suppression impossible"))?;
        }
        Ok(Json(HttpResponse::ok(listing(&state))))
    }

    /// Dépose la sauvegarde : elle remplace la base au prochain démarrage.
    #[karbon::post("/{name}/restore")]
    async fn restore(State(state): State<AppState>, _auth: AuthGuard, Path(name): Path<String>) -> Reply {
        if !path::validate_file_name(&name, "db") {
            return invalid("name", "backup_name_invalid", "Nom de sauvegarde invalide.");
        }
        if let Err(message) = BackupService::stage_restore(&state.config.db_name, &name).await {
            return refused("name", &message);
        }
        Ok(Json(HttpResponse::ok(listing(&state))))
    }

    #[karbon::delete("/restore")]
    async fn cancel_restore(State(state): State<AppState>, _auth: AuthGuard) -> Reply {
        BackupService::cancel_restore(&state.config.db_name);
        Ok(Json(HttpResponse::ok(listing(&state))))
    }
}
