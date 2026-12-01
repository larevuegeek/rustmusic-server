//! Les fonctions en ligne que l'administrateur a ouvertes : la barre latérale
//! et les réglages de chaque profil n'affichent que celles-là.
//!
//!   GET /api/online/features → { podcasts, radios }

use axum::Json;
use axum::extract::State;
use karbon::error::AppResult;
use karbon::http::AppState;
use karbon::security::AuthGuard;
use serde_json::{Value, json};

use crate::controller::admin::online_enabled;
use crate::service::podcast::podcast_service;
use crate::service::radio::radio_service;
use crate::utils::http::http_response::HttpResponse;

pub struct OnlineFeaturesController;

#[karbon::controller(prefix = "/online/features")]
impl OnlineFeaturesController {

    #[karbon::get("/")]
    async fn show(State(state): State<AppState>, _auth: AuthGuard) -> AppResult<Json<HttpResponse<Value>>> {
        Ok(Json(HttpResponse::ok(json!({
            "podcasts": online_enabled(&state, podcast_service::ENABLED_KEY).await?,
            "radios": online_enabled(&state, radio_service::ENABLED_KEY).await?,
        }))))
    }
}
