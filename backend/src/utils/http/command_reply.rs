use std::fmt;

use axum::Json;
use karbon::error::AppError;
use serde::Serialize;
use serde_json::Value;

use crate::utils::http::api_error::{ApiError, ApiResult};
use crate::utils::http::http_response::{FieldErrors, HttpResponse};

/// Réponse d'une route qui renvoie des données libres.
pub type Reply = ApiResult<Json<HttpResponse<Value>>>;

/// Échec d'une commande. La faute du client part avec son statut (400, 404, 409, 503),
/// un code stable que les interfaces traduisent et un message français de repli ; une
/// panne du serveur reste un 500 dont le détail technique ne va qu'aux logs.
///
/// Les commandes qui renvoient `Result<_, String>` restent compatibles : une chaîne
/// devient une panne interne, et `?` convertit dans les deux sens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandError {
    /// Demande refusée telle quelle (400).
    Invalid { code: &'static str, message: String },
    /// L'élément visé n'existe pas (404).
    NotFound { code: &'static str, message: String },
    /// L'état du serveur l'empêche pour l'instant (409) : une analyse en cours…
    Conflict { code: &'static str, message: String },
    /// Un service extérieur ne répond pas (503).
    Unavailable { code: &'static str, message: String },
    /// Panne du serveur (500), détail masqué.
    Internal(String),
}

impl CommandError {
    pub fn invalid(code: &'static str, message: impl Into<String>) -> Self {
        Self::Invalid { code, message: message.into() }
    }

    pub fn not_found(code: &'static str, message: impl Into<String>) -> Self {
        Self::NotFound { code, message: message.into() }
    }

    pub fn conflict(code: &'static str, message: impl Into<String>) -> Self {
        Self::Conflict { code, message: message.into() }
    }

    pub fn unavailable(code: &'static str, message: impl Into<String>) -> Self {
        Self::Unavailable { code, message: message.into() }
    }

    /// Le code d'une faute du client, aucun pour une panne.
    pub fn code(&self) -> Option<&'static str> {
        match self {
            Self::Invalid { code, .. } | Self::NotFound { code, .. } | Self::Conflict { code, .. } | Self::Unavailable { code, .. } => Some(code),
            Self::Internal(_) => None,
        }
    }
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid { message, .. }
            | Self::NotFound { message, .. }
            | Self::Conflict { message, .. }
            | Self::Unavailable { message, .. }
            | Self::Internal(message) => f.write_str(message),
        }
    }
}

impl From<String> for CommandError {
    fn from(error: String) -> Self {
        Self::Internal(error)
    }
}

impl From<&str> for CommandError {
    fn from(error: &str) -> Self {
        Self::Internal(error.to_string())
    }
}

impl From<CommandError> for String {
    fn from(error: CommandError) -> Self {
        error.to_string()
    }
}

/// Pour les appelants qui rendent une [`AppError`] : le code se perd, le statut reste.
impl From<CommandError> for AppError {
    fn from(error: CommandError) -> Self {
        match error {
            CommandError::Invalid { message, .. } => AppError::BadRequest(message),
            CommandError::NotFound { message, .. } => AppError::NotFound(message),
            CommandError::Conflict { message, .. } => AppError::Conflict(message),
            CommandError::Unavailable { message, .. } => AppError::ServiceUnavailable(message),
            CommandError::Internal(m) => AppError::internal(m, "Opération impossible"),
        }
    }
}

/// La réponse HTTP d'une commande.
pub fn reply<T: Serialize, E: Into<CommandError>>(result: Result<T, E>) -> ApiResult<Json<HttpResponse<T>>> {
    result.map(|data| Json(HttpResponse::ok(data))).map_err(|error| ApiError::from(error.into()))
}

/// Comme [`reply`], les données mises en JSON libre (routes qui renvoient [`Reply`]).
pub fn json<T: Serialize, E: Into<CommandError>>(result: Result<T, E>) -> Reply {
    reply(result.map_err(Into::into).and_then(|data| serde_json::to_value(data).map_err(|e| CommandError::Internal(e.to_string()))))
}

/// Données toujours disponibles, mises en JSON libre.
pub fn ok<T: Serialize>(data: T) -> Reply {
    json(Ok::<T, CommandError>(data))
}

/// Formulaire refusé : le message s'affiche sous le champ nommé, traduit d'après son code.
pub fn invalid(field: &str, code: &str, message: &str) -> Reply {
    Ok(Json(HttpResponse::invalid(FieldErrors::one(field, code, message))))
}

/// Formulaire refusé par un message composé ailleurs (détail d'un service), montré tel quel.
pub fn refused(field: &str, message: &str) -> Reply {
    Ok(Json(HttpResponse::invalid(FieldErrors::uncoded(field, message))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_faults_keep_their_status_and_message() {
        let error: AppError = CommandError::conflict("library_scan_running", "Analyse déjà en cours").into();
        assert!(matches!(error, AppError::Conflict(ref m) if m == "Analyse déjà en cours"));
        let error: AppError = CommandError::invalid("image_url_refused", "Adresse refusée").into();
        assert!(matches!(error, AppError::BadRequest(_)));
    }

    #[test]
    fn plain_strings_stay_internal_and_masked() {
        let error: AppError = CommandError::from("SQL: no such table".to_string()).into();
        assert!(matches!(error, AppError::Failure(ref m) if m == "Opération impossible"));
        assert_eq!(CommandError::from("panne").code(), None);
    }

    #[test]
    fn question_mark_converts_both_ways() {
        fn typed() -> Result<(), CommandError> {
            Err(CommandError::not_found("library_not_found", "Bibliothèque introuvable"))
        }
        fn legacy() -> Result<(), String> {
            typed()?;
            Ok(())
        }
        assert_eq!(legacy(), Err("Bibliothèque introuvable".to_string()));
    }

    #[test]
    fn invalid_form_carries_the_code_next_to_the_message() {
        let Ok(Json(response)) = invalid("password", "password_incorrect", "Mot de passe incorrect.") else { panic!("formulaire refusé attendu") };
        assert_eq!(
            serde_json::to_value(&response).unwrap(),
            serde_json::json!({
                "valid": false,
                "data": null,
                "errors": {"password": "Mot de passe incorrect."},
                "codes": {"password": "password_incorrect"},
            })
        );
    }
}
