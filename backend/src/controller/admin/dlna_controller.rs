//! Serveur DLNA/UPnP intégré (administrateurs) : les téléviseurs, amplis et
//! lecteurs réseau du réseau local parcourent les bibliothèques partagées et
//! reçoivent les fichiers intacts. Le DLNA n'a pas d'authentification : seules
//! les bibliothèques cochées sont visibles, aucune par défaut.

use axum::Json;
use axum::extract::State;
use karbon::error::AppError;
use karbon::http::AppState;
use karbon::security::AuthGuard;
use serde_json::{Value, json};

use crate::service::dlna::dlna_service;
use crate::core::dlna_server::library::sqlite_provider::SHARED_KEY;
use crate::repository::library::library_repository::LibraryRepository;
use crate::repository::settings::settings_repository::SettingsRepository;
use crate::utils::http::http_response::{FieldErrors, HttpResponse};
use crate::validator::string;
use crate::utils::http::command_reply::Reply;
use crate::request::admin::dlna::DlnaSettingsRequest;

async fn state_of(app: &AppState) -> Reply {
    let pool = app.db.pool();
    let status = dlna_service::dlna_status(pool).await.map_err(|e| AppError::internal(e, "DLNA indisponible"))?;
    let shared: Vec<i64> = SettingsRepository::get(pool, SHARED_KEY)
        .await?
        .map(|ids| ids.split(',').filter_map(|id| id.trim().parse().ok()).collect())
        .unwrap_or_default();
    let libraries: Vec<Value> = LibraryRepository::find_all(pool).await?.iter().map(|l| json!({ "id": l.id, "name": l.name, "tracks": l.total_tracks })).collect();
    Ok(Json(HttpResponse::ok(json!({ "status": status, "shared": shared, "libraries": libraries }))))
}

pub struct DlnaController;

#[karbon::controller(prefix = "/admin/dlna", role = "ROLE_ADMIN")]
impl DlnaController {

    #[karbon::get("/")]
    async fn show(State(state): State<AppState>, _auth: AuthGuard) -> Reply {
        state_of(&state).await
    }

    #[karbon::put("/")]
    async fn update(State(state): State<AppState>, _auth: AuthGuard, Json(payload): Json<DlnaSettingsRequest>) -> Reply {
        let name = payload.friendly_name.trim();
        let mut errors = FieldErrors::new();
        if !string::validate_length(name, 2, 64) || !string::validate_no_control_chars(name) {
            errors.add("friendly_name", "name_length_2_64", "Le nom doit faire entre 2 et 64 caractères.");
        }
        if payload.port < 1024 {
            errors.add("port", "port_range", "Choisissez un port entre 1024 et 65535.");
        }
        if !errors.is_empty() {
            return Ok(Json(HttpResponse::invalid(errors)));
        }

        let ids: Vec<String> = payload.library_ids.iter().map(i64::to_string).collect();
        SettingsRepository::set(state.db.pool(), SHARED_KEY, &ids.join(",")).await?;
        dlna_service::dlna_update_settings(state.db.pool(), Some(name.to_string()), Some(payload.port))
            .await
            .map_err(|e| AppError::internal(e, "Réglages DLNA impossibles"))?;
        state_of(&state).await
    }

    #[karbon::post("/start")]
    async fn start(State(state): State<AppState>, _auth: AuthGuard) -> Reply {
        if let Err(message) = dlna_service::dlna_start(state.db.pool()).await {
            return Ok(Json(HttpResponse::invalid(FieldErrors::uncoded("port", message))));
        }
        state_of(&state).await
    }

    #[karbon::post("/stop")]
    async fn stop(State(state): State<AppState>, _auth: AuthGuard) -> Reply {
        dlna_service::dlna_stop(state.db.pool()).await.map_err(|e| AppError::internal(e, "Arrêt impossible"))?;
        state_of(&state).await
    }
}
