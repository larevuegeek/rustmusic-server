//! Le profil d'écoute actif de la requête.
//!
//! Un compte a plusieurs profils (comme en 0.5), chacun ses bibliothèques,
//! playlists et favoris. Le client envoie le profil choisi dans l'en-tête
//! `X-Profil-Id` ; sans en-tête, c'est le premier profil du compte.
//! Déclarer `profil: ActiveProfil` dans un handler suffit : l'extracteur
//! authentifie (AuthGuard de Karbon) puis vérifie que le profil est au compte.

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use karbon::error::AppError;
use karbon::http::AppState;
use karbon::security::AuthGuard;

use crate::repository::profil::ProfilRepository;

pub struct ActiveProfil {
    pub id: i64,
    pub user_id: String,
}

impl FromRequestParts<AppState> for ActiveProfil {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let auth = AuthGuard::from_request_parts(parts, state).await?;
        let user_id = auth
            .user_uuid()
            .ok_or_else(|| AppError::Unauthorized("Session invalide.".into()))?
            .to_string();

        let requested = parts
            .headers
            .get("x-profil-id")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<i64>().ok())
            // Un élément <audio> n'envoie pas d'en-tête : `?profil=` dans l'adresse
            .or_else(|| {
                parts.uri.query()?.split('&').find_map(|pair| pair.strip_prefix("profil=")?.parse::<i64>().ok())
            });

        let profil = match requested {
            Some(id) => ProfilRepository::find_owned(state, id, &user_id).await?,
            None => ProfilRepository::find_by_user(state, &user_id).await?.into_iter().next(),
        };

        let profil = profil.ok_or_else(|| AppError::Forbidden("Ce profil n'est pas accessible.".into()))?;

        //Les profils créés avant la file d'attente n'ont pas encore la leur
        sqlx::query("INSERT OR IGNORE INTO queue_state (profil_id) VALUES (?)")
            .bind(profil.id)
            .execute(state.db.pool())
            .await?;

        Ok(Self { id: profil.id, user_id })
    }
}
