use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use karbon::error::AppError;
use serde::Serialize;

use crate::utils::http::command_reply::CommandError;

/// Échec d'une route, rendu au client.
///
/// Une faute du client issue d'une commande part avec un code stable que les
/// interfaces traduisent, le message français servant de repli :
/// `{"error": "conflict", "code": "library_scan_running", "message": "…"}`.
/// Toute autre erreur garde la réponse de Karbon, panne masquée comprise.
#[derive(Debug)]
pub struct ApiError(Repr);

#[derive(Debug)]
enum Repr {
    App(AppError),
    Coded { status: StatusCode, error: &'static str, code: &'static str, message: String },
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.0 {
            Repr::App(error) => write!(f, "{error}"),
            Repr::Coded { code, message, .. } => write!(f, "{message} ({code})"),
        }
    }
}

/// Corps d'une faute du client codée.
#[derive(Serialize)]
struct CodedBody<'a> {
    error: &'a str,
    code: &'a str,
    message: &'a str,
}

/// Résultat d'une route dont l'échec peut porter un code.
pub type ApiResult<T> = Result<T, ApiError>;

impl From<AppError> for ApiError {
    fn from(error: AppError) -> Self {
        Self(Repr::App(error))
    }
}

/// Les `?` sur une requête restent possibles, comme avec [`AppError`].
impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        Self(Repr::App(error.into()))
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(error: serde_json::Error) -> Self {
        Self(Repr::App(error.into()))
    }
}

impl From<CommandError> for ApiError {
    fn from(error: CommandError) -> Self {
        let (status, kind, code, message) = match error {
            CommandError::Invalid { code, message } => (StatusCode::BAD_REQUEST, "bad_request", code, message),
            CommandError::NotFound { code, message } => (StatusCode::NOT_FOUND, "not_found", code, message),
            CommandError::Conflict { code, message } => (StatusCode::CONFLICT, "conflict", code, message),
            CommandError::Unavailable { code, message } => (StatusCode::SERVICE_UNAVAILABLE, "service_unavailable", code, message),
            internal @ CommandError::Internal(_) => return Self(Repr::App(internal.into())),
        };
        Self(Repr::Coded { status, error: kind, code, message })
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        match self.0 {
            Repr::App(error) => error.into_response(),
            Repr::Coded { status, error, code, message } => (status, Json(CodedBody { error, code, message: &message })).into_response(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn rendered(error: ApiError) -> (u16, serde_json::Value) {
        let response = error.into_response();
        let status = response.status().as_u16();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap())
    }

    #[tokio::test]
    async fn client_faults_carry_their_code_and_bare_message() {
        let (status, body) = rendered(CommandError::conflict("library_scan_running", "Une analyse de bibliothèque est déjà en cours.").into()).await;
        assert_eq!(status, 409);
        assert_eq!(
            body,
            serde_json::json!({"error": "conflict", "code": "library_scan_running", "message": "Une analyse de bibliothèque est déjà en cours."})
        );

        for (error, status, kind) in [
            (CommandError::invalid("image_empty", "L'image est vide."), 400, "bad_request"),
            (CommandError::not_found("playlist_not_found", "Playlist introuvable."), 404, "not_found"),
            (CommandError::unavailable("image_download_failed", "Téléchargement de l'image impossible."), 503, "service_unavailable"),
        ] {
            let code = error.code().unwrap_or_default();
            let (got, body) = rendered(error.into()).await;
            assert_eq!(got, status);
            assert_eq!(body["error"], kind);
            assert_eq!(body["code"], code);
        }
    }

    #[tokio::test]
    async fn internal_failures_stay_masked_without_code() {
        let (status, body) = rendered(CommandError::from("SQL: no such table").into()).await;
        assert_eq!(status, 500);
        assert!(body.get("code").is_none(), "{body}");
        assert!(!body.to_string().contains("SQL"), "{body}");
    }

    #[tokio::test]
    async fn karbon_errors_keep_their_response() {
        let (status, body) = rendered(AppError::Forbidden("Accès refusé".into()).into()).await;
        assert_eq!(status, 403);
        assert_eq!(body["error"], "forbidden");
        assert!(body.get("code").is_none(), "{body}");
    }
}
