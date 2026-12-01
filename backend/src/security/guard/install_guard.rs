use std::sync::{Arc, OnceLock};

use axum::http::HeaderMap;
use karbon::error::{AppError, AppResult};
use karbon::http::AppState;
use karbon::security::Crypto;

use crate::service::install::InstallService;

/// Code d'installation (modèle Jenkins) : généré au démarrage tant que le
/// serveur n'est pas installé, affiché dans la console, exigé par le wizard.
///
/// Partagé par `App::extension` (Karbon) : le `ServerBundle` le pose au
/// démarrage, une fois la base consultée, et les handlers du wizard le lisent
/// avec l'extracteur `Extension<InstallToken>`. Vide = serveur déjà installé
/// au démarrage, le wizard est fermé.
#[derive(Clone, Default)]
pub struct InstallToken(Arc<OnceLock<String>>);

impl InstallToken {
    /// Pose le code (une seule fois : un second appel est ignoré).
    pub fn set(&self, token: String) {
        let _ = self.0.set(token);
    }

    fn get(&self) -> Option<&str> {
        self.0.get().map(String::as_str)
    }
}

/// Statut d'installation, version HTTP : l'erreur SQL devient un 500 loggé.
pub async fn check_installed(state: &AppState) -> AppResult<bool> {
    Ok(InstallService::is_installed(state).await?)
}


pub async fn ensure_not_installed(state: &AppState) -> AppResult<()> {
    if check_installed(state).await? {
        return Err(AppError::Forbidden("Le serveur est déjà installé.".into()));
    }

    Ok(())
}

/// Vérifie le code d'installation (header `X-Install-Token`).
pub fn ensure_valid_token(install_token: &InstallToken, headers: &HeaderMap) -> AppResult<()> {
    //Pas de code en mémoire = serveur installé au démarrage : le wizard est fermé
    let expected = install_token
        .get()
        .ok_or_else(|| AppError::Forbidden("Le serveur est déjà installé.".into()))?;

    let provided = headers
        .get("x-install-token")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");

    //Comparaison en temps constant : la durée ne doit rien dire du code
    if !Crypto::tokens_match(provided, expected) {
        return Err(AppError::Unauthorized("Code d'installation invalide.".into()));
    }

    Ok(())
}

/// Le garde complet du wizard : serveur pas encore installé + code valide.
pub async fn ensure_install_access(
    state: &AppState,
    install_token: &InstallToken,
    headers: &HeaderMap,
) -> AppResult<()> {
    ensure_not_installed(state).await?;
    ensure_valid_token(install_token, headers)?;

    Ok(())
}
