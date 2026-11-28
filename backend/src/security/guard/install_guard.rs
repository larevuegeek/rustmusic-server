use axum::http::{HeaderMap, StatusCode};
use simplelog::error;

use crate::service::install::InstallService;
use crate::state::AppState;

/// Statut d'installation, version HTTP : l'erreur SQL devient un 500 loggé.
pub async fn check_installed(state: &AppState) -> Result<bool, StatusCode> {
    InstallService::is_installed(state).await.map_err(|e| {
        error!("Erreur SQLX lors du check d'installation : {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })
}


pub async fn ensure_not_installed(state: &AppState) -> Result<(), StatusCode> {
    if check_installed(state).await? {
        return Err(StatusCode::FORBIDDEN);
    }

    Ok(())
}

/// Vérifie le code d'installation (header `X-Install-Token`).
pub fn ensure_valid_token(state: &AppState, headers: &HeaderMap) -> Result<(), StatusCode> {
    //Pas de token en mémoire = serveur installé : le wizard est fermé
    let expected = state.install_token.as_deref().ok_or(StatusCode::FORBIDDEN)?;

    let provided = headers
        .get("x-install-token")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");

    if provided != expected {
        return Err(StatusCode::UNAUTHORIZED);
    }

    Ok(())
}

/// Le garde complet du wizard : serveur pas encore installé + code valide.
pub async fn ensure_install_access(state: &AppState, headers: &HeaderMap) -> Result<(), StatusCode> {
    ensure_not_installed(state).await?;
    ensure_valid_token(state, headers)?;

    Ok(())
}
