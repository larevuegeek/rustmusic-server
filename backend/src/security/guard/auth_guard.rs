//! Condition d'accès aux endpoints authentifiés.
//!
//! Le porteur d'un cookie de session valide (non révoquée, non expirée)
//! est authentifié ; tout le reste est 401. Le 403 reste réservé aux
//! futurs contrôles de rôles — « connecté mais pas le droit ».

use axum::http::{HeaderMap, StatusCode, header::COOKIE};
use simplelog::{error, warn};

use crate::repository::session::SessionRepository;
use crate::security::token::token_hasher::sha256_hex;
use crate::state::AppState;

/// Nom du cookie de session — posé par l'installation, et par le futur login.
pub const SESSION_COOKIE: &str = "rustmusic_session";

/// L'user_id du porteur du cookie de session — 401 sinon.
pub async fn ensure_authenticated(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<String, StatusCode> {

    let Some(token) = session_token_from_headers(headers) else {
        return Err(StatusCode::UNAUTHORIZED);
    };

    let token_hash = sha256_hex(token);

    let user_id = SessionRepository::find_active_user(state, &token_hash)
        .await
        .map_err(|e| {
            error!("Erreur SQLX lors de la vérification de session : {}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        })?
        .ok_or(StatusCode::UNAUTHORIZED)?;

    //Trace d'usage : un échec ici ne doit surtout pas déconnecter
    //l'utilisateur pour un simple UPDATE raté — on logge et on continue
    if let Err(e) = SessionRepository::set_used(state, &token_hash).await {
        warn!("Impossible de marquer la session comme utilisée : {}", e);
    }

    Ok(user_id)
}

/// Extrait le jeton de session du header `Cookie` — fonction pure,
/// testable sans base : le header arrive en vrac
/// (`"theme=dark; rustmusic_session=xyz; lang=fr"`).
fn session_token_from_headers(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .map(str::trim)
        .find_map(|cookie| {
            cookie
                .strip_prefix(SESSION_COOKIE)
                .and_then(|rest| rest.strip_prefix('='))
        })
}


#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn extracts_token_among_other_cookies() {
        let mut headers = HeaderMap::new();
        headers.insert(
            COOKIE,
            HeaderValue::from_static("theme=dark; rustmusic_session=abc123; lang=fr"),
        );

        assert_eq!(session_token_from_headers(&headers), Some("abc123"));
    }

    #[test]
    fn no_cookie_or_wrong_cookie_yields_none() {
        assert_eq!(session_token_from_headers(&HeaderMap::new()), None);

        let mut headers = HeaderMap::new();
        headers.insert(COOKIE, HeaderValue::from_static("theme=dark"));

        assert_eq!(session_token_from_headers(&headers), None);
    }
}
