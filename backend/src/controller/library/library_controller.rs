//! Les bibliothèques du profil actif : création, dossiers, scans.
//!
//! Lire une bibliothèque est permis à son profil ; y ajouter des dossiers du
//! serveur est réservé aux administrateurs (un dossier ouvre l'accès à des
//! fichiers de la machine). Les scans tournent en tâche de fond, un seul à la
//! fois : `GET /api/libraries/tasks` en donne la progression.

use std::collections::HashMap;

use axum::Json;
use axum::extract::{Path, State};
use karbon::error::AppError;
use karbon::http::AppState;
use karbon::security::AuthGuard;
use serde_json::Value;

use crate::service::library::{library_audit, library_management, library_scan, library_stats};
use crate::entity::library::library::{Library, LibraryCreate};
use crate::entity::library::library_dirs::LibraryDir;
use crate::entity::library::library_stats::LibraryStats;
use crate::request::library::library::{DirRequest, LibraryRequest, RelocateRequest};
use crate::security::guard::{ActiveProfil, ensure_dir, ensure_library};
use crate::service::library::library_service::IMPORT;
use crate::utils::http::api_error::ApiResult;
use crate::utils::http::command_reply::{CommandError, reply};
use crate::utils::http::http_response::{FieldErrors, HttpResponse};
use crate::validator::{path, string};

/// Événements de progression rendus par GET /api/libraries/tasks.
const TASK_EVENTS: [&str; 14] = [
    "import-start",
    "import-listing",
    "import-progress",
    "import-complete",
    "rescan-start",
    "rescan-progress",
    "rescan-complete",
    "library-dirs-unavailable",
    "album-cover-progress",
    "artist-image-progress",
    "batch-progress",
    "batch-done",
    "artist-check-progress",
    "artist-check-done",
];

pub struct LibraryController;

#[karbon::controller(prefix = "/libraries")]
impl LibraryController {

    #[karbon::get("/")]
    async fn list(
        State(state): State<AppState>,
        profil: ActiveProfil,
    ) -> ApiResult<Json<HttpResponse<Vec<Library>>>> {

        reply(library_management::get_libraries(state.db.pool(), profil.id).await)
    }

    /// Crée une bibliothèque et lance l'import de ses dossiers.
    #[karbon::post("/")]
    async fn create(
        State(state): State<AppState>,
        profil: ActiveProfil,
        auth: AuthGuard,
        Json(payload): Json<LibraryRequest>,
    ) -> ApiResult<Json<HttpResponse<Library>>> {

        auth.require_role("ROLE_ADMIN")?;

        let name = payload.name.trim();
        let paths: Vec<String> = payload.paths.iter().map(|p| p.trim().to_owned()).filter(|p| !p.is_empty()).collect();

        let mut errors = FieldErrors::new();

        if !string::validate_length(name, 2, 64) || !string::validate_no_control_chars(name) {
            errors.add("name", "library_name_length", "Le nom de la bibliothèque doit faire entre 2 et 64 caractères.");
        }

        if let Some(invalid) = paths.iter().find(|p| !path::validate_is_dir(p)) {
            errors.add("paths", "folder_missing_on_server", format!("Ce dossier n'existe pas sur le serveur : {invalid}"));
        }

        if !errors.is_empty() {
            return Ok(Json(HttpResponse::invalid(errors)));
        }

        let library = library_management::create_library(
            state.db.pool(),
            LibraryCreate { profile_id: profil.id, name: name.to_owned(), description: None },
        )
        .await
        .map_err(|e| AppError::internal(e, "Création impossible"))?;

        import_dirs(&state, library.id, paths);

        Ok(Json(HttpResponse::ok(library)))
    }

    #[karbon::get("/tasks")]
    async fn tasks(
        _profil: ActiveProfil,
    ) -> ApiResult<Json<HttpResponse<HashMap<String, Value>>>> {

        let mut events: HashMap<String, Value> = TASK_EVENTS
            .iter()
            .filter_map(|name| crate::app::events::latest(name).map(|event| (name.to_string(), event)))
            .collect();

        events.insert("running".to_string(), Value::Bool(IMPORT.is_running()));

        Ok(Json(HttpResponse::ok(events)))
    }

    /// Arrête l'import ou le scan en cours (ce qui est fait reste en base).
    #[karbon::post("/scan/cancel")]
    async fn cancel_scan(
        _profil: ActiveProfil,
    ) -> ApiResult<Json<HttpResponse<bool>>> {

        Ok(Json(HttpResponse::ok(IMPORT.cancel())))
    }

    /// Un disque monté ailleurs : les chemins sous `old_root` passent sous `new_root`.
    #[karbon::post("/relocate")]
    async fn relocate(
        State(state): State<AppState>,
        auth: AuthGuard,
        Json(payload): Json<RelocateRequest>,
    ) -> ApiResult<Json<HttpResponse<u64>>> {

        auth.require_role("ROLE_ADMIN")?;

        if !path::validate_is_dir(payload.new_root.trim()) {
            let mut errors = FieldErrors::new();
            errors.add("new_root", "folder_missing_on_server", "Ce dossier n'existe pas sur le serveur.");
            return Ok(Json(HttpResponse::invalid(errors)));
        }

        reply(library_scan::relocate_library_root(state.db.pool(), payload.old_root, payload.new_root).await)
    }

    #[karbon::get("/{id}")]
    async fn show(
        State(state): State<AppState>,
        profil: ActiveProfil,
        Path(id): Path<i64>,
    ) -> ApiResult<Json<HttpResponse<Library>>> {

        ensure_library(&state, &profil, id).await?;
        reply(library_management::get_library(state.db.pool(), id).await)
    }

    #[karbon::put("/{id}")]
    async fn rename(
        State(state): State<AppState>,
        profil: ActiveProfil,
        Path(id): Path<i64>,
        Json(payload): Json<LibraryRequest>,
    ) -> ApiResult<Json<HttpResponse<()>>> {

        ensure_library(&state, &profil, id).await?;
        let name = payload.name.trim();

        if !string::validate_length(name, 2, 64) || !string::validate_no_control_chars(name) {
            let mut errors = FieldErrors::new();
            errors.add("name", "library_name_length", "Le nom de la bibliothèque doit faire entre 2 et 64 caractères.");
            return Ok(Json(HttpResponse::invalid(errors)));
        }

        reply(library_management::rename_library(state.db.pool(), id, name.to_owned()).await)
    }

    /// Supprime la bibliothèque de RustMusic (les fichiers restent sur le disque).
    #[karbon::delete("/{id}")]
    async fn delete(
        State(state): State<AppState>,
        profil: ActiveProfil,
        Path(id): Path<i64>,
    ) -> ApiResult<Json<HttpResponse<()>>> {

        ensure_library(&state, &profil, id).await?;
        reply(library_management::remove_library(state.db.pool(), id).await)
    }

    #[karbon::put("/{id}/default")]
    async fn set_default(
        State(state): State<AppState>,
        profil: ActiveProfil,
        Path(id): Path<i64>,
    ) -> ApiResult<Json<HttpResponse<()>>> {

        ensure_library(&state, &profil, id).await?;
        reply(library_management::set_default_library(state.db.pool(), id).await)
    }

    #[karbon::get("/{id}/stats")]
    async fn stats(
        State(state): State<AppState>,
        profil: ActiveProfil,
        Path(id): Path<i64>,
    ) -> ApiResult<Json<HttpResponse<LibraryStats>>> {

        ensure_library(&state, &profil, id).await?;
        reply(library_stats::get_library_stats(state.db.pool(), id).await)
    }

    #[karbon::get("/{id}/last-scan")]
    async fn last_scan(
        State(state): State<AppState>,
        profil: ActiveProfil,
        Path(id): Path<i64>,
    ) -> ApiResult<Json<HttpResponse<Option<String>>>> {

        ensure_library(&state, &profil, id).await?;
        reply(library_management::get_library_last_scan(state.db.pool(), id).await)
    }

    #[karbon::get("/{id}/dirs")]
    async fn dirs(
        State(state): State<AppState>,
        profil: ActiveProfil,
        Path(id): Path<i64>,
    ) -> ApiResult<Json<HttpResponse<Vec<LibraryDir>>>> {

        ensure_library(&state, &profil, id).await?;
        reply(library_management::get_library_dirs(state.db.pool(), id).await)
    }

    /// Ajoute un dossier du serveur et l'importe.
    #[karbon::post("/{id}/dirs")]
    async fn add_dir(
        State(state): State<AppState>,
        profil: ActiveProfil,
        auth: AuthGuard,
        Path(id): Path<i64>,
        Json(payload): Json<DirRequest>,
    ) -> ApiResult<Json<HttpResponse<bool>>> {

        auth.require_role("ROLE_ADMIN")?;
        ensure_library(&state, &profil, id).await?;

        let dir = payload.path.trim();
        let mut errors = FieldErrors::new();

        if !path::validate_is_dir(dir) {
            errors.add("path", "folder_missing_on_server", format!("Ce dossier n'existe pas sur le serveur : {dir}"));
        } else if IMPORT.is_running() {
            errors.add("path", "import_running", "Un import est déjà en cours.");
        }

        if !errors.is_empty() {
            return Ok(Json(HttpResponse::invalid(errors)));
        }

        import_dirs(&state, id, vec![dir.to_owned()]);

        Ok(Json(HttpResponse::ok(true)))
    }

    /// Retire un dossier : ses morceaux quittent la bibliothèque.
    #[karbon::delete("/{id}/dirs/{dir_id}")]
    async fn remove_dir(
        State(state): State<AppState>,
        profil: ActiveProfil,
        auth: AuthGuard,
        Path((id, dir_id)): Path<(i64, String)>,
    ) -> ApiResult<Json<HttpResponse<()>>> {

        auth.require_role("ROLE_ADMIN")?;

        if ensure_dir(&state, &profil, &dir_id).await? != id {
            return Err(CommandError::not_found("folder_not_found", "Dossier introuvable.").into());
        }

        reply(library_management::remove_library_dir(state.db.pool(), dir_id).await)
    }

    /// Rescanne toute la bibliothèque (seuls les fichiers nouveaux ou modifiés sont relus).
    #[karbon::post("/{id}/scan")]
    async fn scan(
        State(state): State<AppState>,
        profil: ActiveProfil,
        Path(id): Path<i64>,
    ) -> ApiResult<Json<HttpResponse<bool>>> {

        ensure_library(&state, &profil, id).await?;

        if IMPORT.is_running() {
            return Ok(Json(busy()));
        }

        let pool = state.db.pool().clone();
        tokio::spawn(async move {
            if let Err(e) = library_scan::rescan_library(&pool, id).await {
                tracing::warn!("Scan de la bibliothèque {id} : {e}");
            }
        });

        Ok(Json(HttpResponse::ok(true)))
    }

    /// Rescanne un seul dossier.
    #[karbon::post("/{id}/dirs/{dir_id}/scan")]
    async fn scan_dir(
        State(state): State<AppState>,
        profil: ActiveProfil,
        Path((id, dir_id)): Path<(i64, String)>,
    ) -> ApiResult<Json<HttpResponse<bool>>> {

        if ensure_dir(&state, &profil, &dir_id).await? != id {
            return Err(CommandError::not_found("folder_not_found", "Dossier introuvable.").into());
        }

        if IMPORT.is_running() {
            return Ok(Json(busy()));
        }

        let pool = state.db.pool().clone();
        tokio::spawn(async move {
            if let Err(e) = library_scan::rescan_library_dir(&pool, id, dir_id).await {
                tracing::warn!("Scan d'un dossier de la bibliothèque {id} : {e}");
            }
        });

        Ok(Json(HttpResponse::ok(true)))
    }

    /// Fichiers illisibles, tags manquants, doublons.
    #[karbon::get("/{id}/audit")]
    async fn audit(
        State(state): State<AppState>,
        profil: ActiveProfil,
        Path(id): Path<i64>,
    ) -> ApiResult<Json<HttpResponse<Value>>> {

        ensure_library(&state, &profil, id).await?;
        let report = library_audit::audit_library(state.db.pool(), id).await;

        reply(report.and_then(|r| serde_json::to_value(r).map_err(|e| e.to_string())))
    }

    /// Rejoue les liens morceaux ↔ artistes (après un changement de règles).
    #[karbon::post("/{id}/repair-artists")]
    async fn repair_artists(
        State(state): State<AppState>,
        profil: ActiveProfil,
        Path(id): Path<i64>,
    ) -> ApiResult<Json<HttpResponse<Value>>> {

        ensure_library(&state, &profil, id).await?;
        let report = library_scan::repair_artist_links(state.db.pool(), Some(id)).await;

        reply(report.and_then(|r| serde_json::to_value(r).map_err(|e| e.to_string())))
    }

    /// Les noms de tags présents dans la bibliothèque (colonnes des tableaux).
    #[karbon::get("/{id}/tag-keys")]
    async fn tag_keys(
        State(state): State<AppState>,
        profil: ActiveProfil,
        Path(id): Path<i64>,
    ) -> ApiResult<Json<HttpResponse<Value>>> {

        ensure_library(&state, &profil, id).await?;
        let keys = library_stats::get_library_tag_keys(state.db.pool(), id).await;

        reply(keys.and_then(|k| serde_json::to_value(k).map_err(|e| e.to_string())))
    }
}

/// Réponse « un import tourne déjà ».
fn busy<T>() -> HttpResponse<T> {
    let mut errors = FieldErrors::new();
    errors.add("scan", "import_running", "Un import est déjà en cours.");
    HttpResponse::invalid(errors)
}

/// Importe des dossiers les uns après les autres, en tâche de fond.
fn import_dirs(state: &AppState, library_id: i64, paths: Vec<String>) {
    if paths.is_empty() {
        return;
    }

    let pool = state.db.pool().clone();

    tokio::spawn(async move {
        for dir in paths {
            //Un import à la fois : on attend que le précédent libère la place
            while IMPORT.is_running() {
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            }

            if let Err(e) = library_scan::add_directory(&pool, library_id, dir.clone()).await {
                tracing::warn!("Import de {dir} : {e}");
            }
        }
    });
}
