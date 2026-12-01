use serde::Deserialize;

/// Un code TOTP (activation).
#[derive(Debug, Deserialize)]
pub struct TwoFactorCodeRequest {
    pub code: String,
}

/// Le code de l'étape de connexion, avec le défi reçu après le mot de passe.
#[derive(Debug, Deserialize)]
pub struct TwoFactorLoginRequest {
    pub challenge: String,
    pub code: String,
}

/// Désactivation, sur preuve du mot de passe.
#[derive(Debug, Deserialize)]
pub struct TwoFactorDisableRequest {
    pub password: String,
}
