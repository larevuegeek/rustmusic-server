use serde::Deserialize;

/// Payload de POST /api/auth/password/reset : le jeton du lien reçu par
/// email et le nouveau mot de passe.
#[derive(Debug, Deserialize)]
pub struct ResetPasswordRequest {
    pub token: String,
    pub password: String,
}
