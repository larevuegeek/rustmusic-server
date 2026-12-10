//! Les préférences du profil d'écoute actif (accueil, effets, apparence…).
//!
//!   GET /api/account/settings   → toutes les préférences posées
//!   PUT /api/account/settings   → pose, remplace ou retire des préférences

use std::collections::HashMap;

use axum::Json;
use axum::extract::State;
use karbon::error::AppResult;
use karbon::http::AppState;

use crate::repository::profil::ProfilSettingsRepository;
use crate::request::account::settings::ProfilSettingsRequest;
use crate::security::guard::ActiveProfil;
use crate::utils::http::http_response::{FieldErrors, HttpResponse};
use crate::validator::string;

/// Nombre maximal de préférences envoyées d'un coup.
const MAX_SETTINGS: usize = 100;

/// Longueur maximale d'une clé et d'une valeur.
const MAX_KEY: usize = 64;
// L'historique des recherches (20 éléments avec leurs liens) est la plus longue valeur.
const MAX_VALUE: usize = 8192;

pub struct ProfilSettingsController;

#[karbon::controller(prefix = "/account/settings")]
impl ProfilSettingsController {

    /// Les préférences posées du profil ; le client applique ses valeurs par défaut aux autres.
    #[karbon::get("/")]
    async fn index(
        State(state): State<AppState>,
        profil: ActiveProfil,
    ) -> AppResult<Json<HttpResponse<HashMap<String, String>>>> {
        Ok(Json(HttpResponse::ok(ProfilSettingsRepository::find_all(&state, profil.id).await?)))
    }

    /// Pose plusieurs préférences ; renvoie l'ensemble à jour.
    #[karbon::put("/")]
    async fn update(
        State(state): State<AppState>,
        profil: ActiveProfil,
        Json(payload): Json<ProfilSettingsRequest>,
    ) -> AppResult<Json<HttpResponse<HashMap<String, String>>>> {

        let mut errors = FieldErrors::new();

        if payload.settings.len() > MAX_SETTINGS {
            errors.add("settings", "settings_too_many", format!("{MAX_SETTINGS} préférences au plus par envoi."));
        }

        for (key, value) in &payload.settings {
            if !string::validate_key(key, MAX_KEY) {
                errors.add(key.clone(), "setting_name_invalid", "Nom de préférence invalide.");
            } else if value.as_deref().is_some_and(|v| !string::validate_max_length(v, MAX_VALUE)) {
                errors.add(key.clone(), "setting_value_too_long", format!("{MAX_VALUE} caractères au plus."));
            }
        }

        if !errors.is_empty() {
            return Ok(Json(HttpResponse::invalid(errors)));
        }

        ProfilSettingsRepository::save(&state, profil.id, &payload.settings).await?;

        Ok(Json(HttpResponse::ok(ProfilSettingsRepository::find_all(&state, profil.id).await?)))
    }
}
