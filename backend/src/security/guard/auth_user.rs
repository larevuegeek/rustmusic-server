//! L'extracteur d'authentification.
//!
//! Déclarer `auth: AuthUser` dans la signature d'un handler suffit à le
//! protéger : Axum exécute l'extracteur avant même de lire le body, et
//! un porteur sans session valide reçoit son 401 sans que le handler ne
//! démarre. La signature EST la protection — impossible d'oublier le
//! garde, c'est le compilateur qui l'impose.
//!
//! Un futur `AdminUser` se construira sur le même moule : mêmes étapes,
//! plus une vérification de rôle qui rejette en 403.

use axum::extract::FromRequestParts;
use axum::http::{StatusCode, request::Parts};

use crate::security::guard::ensure_authenticated;
use crate::state::AppState;

/// Le compte authentifié porteur de la requête.
pub struct AuthUser {
    pub user_id: String,
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = StatusCode;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {

        let user_id = ensure_authenticated(state, &parts.headers).await?;

        Ok(AuthUser { user_id })
    }
}
