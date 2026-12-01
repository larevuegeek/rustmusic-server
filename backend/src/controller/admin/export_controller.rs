//! Export et import des réglages, profils, playlists et titres aimés
//! (administrateurs : l'export couvre tous les profils du serveur).
//!
//! Le fichier passe par le navigateur : téléchargé à l'export, envoyé à
//! l'import (aperçu d'abord, sans rien écrire). Il est posé le temps de la
//! lecture dans `uploads/`, puis supprimé.


use axum::extract::{Multipart, State};
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::response::{IntoResponse, Response};
use karbon::error::{AppError, AppResult};
use karbon::http::AppState;
use karbon::security::AuthGuard;

use crate::service::export::settings_transfer;
use crate::service::export::import_service::ImportOptions;
use crate::utils::storage::data_path;
use crate::utils::http::command_reply::{Reply, invalid, ok, refused};

/// Le fichier envoyé, posé dans `uploads/`, et les options d'import.
async fn received(multipart: Multipart) -> AppResult<Option<(std::path::PathBuf, ImportOptions)>> {
    let mut multipart = multipart;
    let mut file = None;
    let mut options = ImportOptions::default();

    while let Some(field) = multipart.next_field().await.map_err(|e| AppError::BadRequest(e.to_string()))? {
        if field.name() == Some("options") {
            let text = field.text().await.map_err(|e| AppError::BadRequest(e.to_string()))?;
            options = serde_json::from_str(&text).map_err(|e| AppError::BadRequest(e.to_string()))?;
        } else if field.file_name().is_some() {
            let bytes = field.bytes().await.map_err(|e| AppError::BadRequest(e.to_string()))?;
            let path = data_path("uploads").join(format!("{}.json", uuid::Uuid::new_v4()));
            tokio::fs::write(&path, bytes).await.map_err(|e| AppError::internal(e, "Envoi impossible"))?;
            file = Some(path);
        }
    }

    Ok(file.map(|path| (path, options)))
}

pub struct ExportController;

#[karbon::controller(prefix = "/admin/export", role = "ROLE_ADMIN")]
impl ExportController {

    /// Le fichier d'export, à télécharger.
    #[karbon::get("/")]
    async fn export(State(state): State<AppState>, _auth: AuthGuard) -> AppResult<Response> {
        let path = data_path("uploads").join(format!("{}.json", uuid::Uuid::new_v4()));
        settings_transfer::export_settings_and_playlists(state.db.pool(), path.display().to_string())
            .await
            .map_err(|e| AppError::internal(e, "Export impossible"))?;
        let json = tokio::fs::read(&path).await.map_err(|e| AppError::internal(e, "Export impossible"))?;
        let _ = tokio::fs::remove_file(&path).await;

        let name = format!("rustmusic-export-{}.json", chrono::Local::now().format("%Y%m%d"));
        Ok(([(CONTENT_TYPE, "application/json".to_string()), (CONTENT_DISPOSITION, format!("attachment; filename=\"{name}\""))], json).into_response())
    }

    /// Ce que ferait l'import (appariement des morceaux compris), sans rien écrire.
    #[karbon::post("/preview")]
    async fn preview(State(state): State<AppState>, _auth: AuthGuard, multipart: Multipart) -> Reply {
        let Some((path, options)) = received(multipart).await? else {
            return invalid("file", "file_missing", "Aucun fichier reçu.");
        };
        let result = settings_transfer::preview_import(state.db.pool(), path.display().to_string(), Some(options)).await;
        let _ = tokio::fs::remove_file(&path).await;
        match result {
            Ok(report) => ok(report),
            Err(message) => refused("file", &message),
        }
    }

    #[karbon::post("/import")]
    async fn import(State(state): State<AppState>, _auth: AuthGuard, multipart: Multipart) -> Reply {
        let Some((path, options)) = received(multipart).await? else {
            return invalid("file", "file_missing", "Aucun fichier reçu.");
        };
        let result = settings_transfer::import_settings_and_playlists(state.db.pool(), path.display().to_string(), Some(options)).await;
        let _ = tokio::fs::remove_file(&path).await;
        match result {
            Ok(report) => ok(report),
            Err(message) => refused("file", &message),
        }
    }
}
