use serde::Serialize;

/// Mise en place de la double authentification : le secret à saisir à la
/// main, ou le QR code à scanner.
#[derive(Debug, Serialize)]
pub struct TwoFactorSetupData {
    pub secret: String,
    pub uri: String,
    pub qr_svg: String,
}

/// État de la double authentification d'un compte.
#[derive(Debug, Serialize)]
pub struct TwoFactorStatusData {
    pub enabled: bool,
    pub recovery_codes_left: i64,
}

/// Réponse d'une connexion : `two_factor` = le code TOTP est attendu, à
/// renvoyer avec `challenge` sur POST /api/auth/2fa/verify.
#[derive(Debug, Serialize)]
pub struct LoginData {
    pub two_factor: bool,
    pub challenge: Option<String>,
    /// Les jetons, pour une application RustMusic seulement.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session: Option<super::AppSessionData>,
}
