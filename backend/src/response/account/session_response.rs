use serde::Serialize;
use sqlx::FromRow;

/// Une session ouverte, telle que la page « Appareils connectés » la montre.
#[derive(Debug, Serialize, FromRow)]
pub struct SessionData {
    pub id: String,
    /// `web` | `desktop` | `mobile` : navigateur ou application RustMusic.
    pub client_type: Option<String>,
    pub client_name: Option<String>,
    pub browser: Option<String>,
    pub os: Option<String>,
    pub device_type: Option<String>,
    pub ip_address: Option<String>,
    pub created_at: String,
    pub last_used_at: Option<String>,
    /// La session de l'appareil qui fait la requête.
    #[sqlx(skip)]
    pub current: bool,
    /// Empreinte du refresh token : sert à reconnaître la session courante,
    /// ne sort jamais du serveur.
    #[serde(skip)]
    pub token_hash: String,
}

/// Une tentative de connexion, réussie ou non.
#[derive(Debug, Serialize, FromRow)]
pub struct LoginHistoryData {
    pub attempted_name: Option<String>,
    pub status: String,
    pub failure_reason: Option<String>,
    pub ip_address: Option<String>,
    pub browser: Option<String>,
    pub os: Option<String>,
    pub created_at: String,
}

/// Les jetons d'une application RustMusic (Desktop, mobile), qui les garde
/// elle-même : l'access token part dans `Authorization: Bearer`, le refresh
/// token dans le corps de POST /api/auth/refresh et /api/auth/logout. Un
/// navigateur ne les voit jamais : il les reçoit en cookies HttpOnly.
#[derive(Debug, Serialize)]
pub struct AppSessionData {
    /// L'appareil dans « Appareils connectés » (GET /api/auth/sessions : `id`). Le même
    /// au fil des renouvellements ; envoyé en `X-RustMusic-Session`, il marque la session
    /// courante dans cette liste.
    pub session_id: String,
    pub token_type: &'static str,
    pub access_token: String,
    /// Secondes avant l'expiration de l'access token.
    pub expires_in: i64,
    pub refresh_token: String,
    /// Secondes avant l'expiration du refresh token.
    pub refresh_expires_in: i64,
}

/// Un code d'appairage ouvert : à afficher en clair et en QR code.
#[derive(Debug, Serialize)]
pub struct PairingData {
    /// Pour suivre l'appairage (GET /api/auth/pairing/{id}).
    pub id: String,
    /// Code court, « ABCDE-FGHJK », à saisir dans le Desktop.
    pub code: String,
    /// Secondes avant expiration.
    pub expires_in: i64,
    /// `rustmusic://pair?url=…&id=…&code=…`, contenu du QR code.
    pub uri: String,
    pub qr_svg: String,
}

/// Où en est un appairage : `pending`, `paired` ou `expired`.
#[derive(Debug, Serialize)]
pub struct PairingStatusData {
    pub status: &'static str,
}
