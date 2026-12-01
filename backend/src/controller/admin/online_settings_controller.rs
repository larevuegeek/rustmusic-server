//! Fonctions en ligne du serveur (podcasts, radios) : activables par
//! l'administrateur, coupées par défaut comme en 0.5, et les réglages des
//! épisodes (lecture, vitesse, rafraîchissement, ménage).

use axum::Json;
use axum::extract::State;
use karbon::error::{AppError, AppResult};
use karbon::http::AppState;
use karbon::security::AuthGuard;
use serde_json::{Value, json};

use crate::repository::settings::settings_repository::SettingsRepository;
use crate::request::online::online::OnlineSettingsRequest;
use crate::service::podcast::podcast_service;
use crate::service::radio::radio_service;
use crate::utils::http::http_response::{FieldErrors, HttpResponse};

/// Valeurs admises des réglages des épisodes (les mêmes que la 0.4).
const PLAY_MODES: [&str; 2] = ["stream", "download"];
const REFRESHES: [&str; 4] = ["never", "1h", "6h", "24h"];
const CLEANUPS: [&str; 5] = ["never", "now", "24h", "7d", "30d"];

pub(crate) async fn enabled(state: &AppState, key: &str) -> AppResult<bool> {
    Ok(SettingsRepository::get(state.db.pool(), key).await?.as_deref() == Some("true"))
}

/// Un réglage global, ou sa valeur par défaut.
async fn value(state: &AppState, key: &str, default: &str) -> AppResult<String> {
    Ok(SettingsRepository::get(state.db.pool(), key).await?.unwrap_or_else(|| default.to_string()))
}

async fn settings(state: &AppState) -> AppResult<Value> {
    Ok(json!({
        "podcasts": enabled(state, podcast_service::ENABLED_KEY).await?,
        "radios": enabled(state, radio_service::ENABLED_KEY).await?,
        "podcast_play_mode": value(state, podcast_service::PLAY_MODE_KEY, "stream").await?,
        "podcast_speed": value(state, podcast_service::SPEED_KEY, "1").await?,
        "podcast_refresh": value(state, podcast_service::REFRESH_KEY, "6h").await?,
        "podcast_cleanup": value(state, podcast_service::CLEANUP_KEY, "24h").await?,
    }))
}

/// Vitesse lisible et dans les bornes du lecteur.
fn valid_speed(value: &str) -> bool {
    value.parse::<f32>().is_ok_and(|v| (0.75..=2.0).contains(&v))
}

pub struct OnlineSettingsController;

#[karbon::controller(prefix = "/admin/settings/online", role = "ROLE_ADMIN")]
impl OnlineSettingsController {

    #[karbon::get("/")]
    async fn show(State(state): State<AppState>, _auth: AuthGuard) -> AppResult<Json<HttpResponse<Value>>> {
        Ok(Json(HttpResponse::ok(settings(&state).await?)))
    }

    #[karbon::put("/")]
    async fn update(State(state): State<AppState>, _auth: AuthGuard, Json(payload): Json<OnlineSettingsRequest>) -> AppResult<Json<HttpResponse<Value>>> {

        let mut errors = FieldErrors::new();

        if payload.podcast_play_mode.as_deref().is_some_and(|v| !PLAY_MODES.contains(&v)) {
            errors.add("podcast_play_mode", "podcast_play_mode_unknown", "Mode de lecture inconnu.");
        }
        if payload.podcast_speed.as_deref().is_some_and(|v| !valid_speed(v)) {
            errors.add("podcast_speed", "podcast_speed_range", "La vitesse va de 0,75 à 2.");
        }
        if payload.podcast_refresh.as_deref().is_some_and(|v| !REFRESHES.contains(&v)) {
            errors.add("podcast_refresh", "podcast_refresh_unknown", "Fréquence inconnue.");
        }
        if payload.podcast_cleanup.as_deref().is_some_and(|v| !CLEANUPS.contains(&v)) {
            errors.add("podcast_cleanup", "podcast_cleanup_unknown", "Délai de ménage inconnu.");
        }

        if !errors.is_empty() {
            return Ok(Json(HttpResponse::invalid(errors)));
        }

        let pool = state.db.pool();
        let save = |e| AppError::internal(e, "Enregistrement impossible");

        for (key, on) in [(podcast_service::ENABLED_KEY, payload.podcasts), (radio_service::ENABLED_KEY, payload.radios)] {
            SettingsRepository::set(pool, key, if on { "true" } else { "false" }).await.map_err(save)?;
        }
        for (key, value) in [
            (podcast_service::PLAY_MODE_KEY, &payload.podcast_play_mode),
            (podcast_service::SPEED_KEY, &payload.podcast_speed),
            (podcast_service::REFRESH_KEY, &payload.podcast_refresh),
            (podcast_service::CLEANUP_KEY, &payload.podcast_cleanup),
        ] {
            if let Some(value) = value {
                SettingsRepository::set(pool, key, value).await.map_err(save)?;
            }
        }

        podcast_service::set_enabled(payload.podcasts);
        radio_service::set_enabled(payload.radios);

        Ok(Json(HttpResponse::ok(settings(&state).await?)))
    }
}
