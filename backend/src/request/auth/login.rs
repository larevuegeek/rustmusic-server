use serde::Deserialize;

/// Payload de POST /api/auth/login. `login` accepte le nom d'utilisateur
/// ou l'adresse email.
#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub login: String,
    pub password: String,
}

/// Corps de POST /api/auth/refresh et /api/auth/logout pour une application
/// RustMusic : son refresh token. Un navigateur n'envoie pas de corps, le
/// sien est dans un cookie.
#[derive(Debug, Deserialize)]
pub struct RefreshRequest {
    pub refresh_token: String,
}

impl RefreshRequest {
    /// Le refresh token d'un corps JSON, s'il y en a un. Un corps vide ou
    /// d'une autre forme n'en contient pas : le navigateur garde son cookie.
    pub fn from_body(body: &[u8]) -> Option<Self> {
        serde_json::from_slice::<Self>(body).ok().filter(|request| !request.refresh_token.is_empty())
    }
}
