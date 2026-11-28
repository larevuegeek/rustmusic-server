use axum::{Json, extract::State, http::StatusCode};
use simplelog::error;

use crate::utils::http::http_response::HttpResponse;
use crate::repository::profil::ProfilRepository;
use crate::repository::user::UserRepository;
use crate::response::account::MeResponse;
use crate::security::guard::AuthUser;
use crate::state::AppState;

/// Le compte connecté et ses profils — la première chose que le frontend
/// demande en arrivant sur /account : 401 = direction le login.
///
/// `auth: AuthUser` dans la signature = endpoint protégé : l'extracteur
/// a déjà rejeté en 401 tout porteur sans session valide.
pub async fn get_me(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<HttpResponse<MeResponse>>, StatusCode> {

    let user = UserRepository::find_by_id(&state, &auth.user_id)
        .await
        .map_err(|e| {
            error!("Erreur SQLX lors de la lecture du compte : {}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        })?
        //Session valide mais compte disparu : la session est orpheline
        .ok_or(StatusCode::UNAUTHORIZED)?;

    let profils = ProfilRepository::find_by_user(&state, &auth.user_id)
        .await
        .map_err(|e| {
            error!("Erreur SQLX lors de la lecture des profils : {}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        })?;

    Ok(Json(HttpResponse::ok(MeResponse { user, profils })))
}
