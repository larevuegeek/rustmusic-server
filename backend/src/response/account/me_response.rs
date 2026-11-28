use serde::Serialize;
use sqlx::FromRow;

/// Le compte connecté, tel que le frontend a le droit de le voir —
/// jamais de `password_hash` ni de colonnes de sécurité ici.
#[derive(Debug, Serialize, FromRow)]
pub struct UserData {
    pub id: String,
    pub username: String,
    pub email: String,
    pub display_name: Option<String>,
    pub role: Option<String>,
}

/// Un profil d'écoute rattaché au compte.
#[derive(Debug, Serialize, FromRow)]
pub struct ProfilData {
    pub id: i64,
    pub name: String,
    pub avatar: Option<String>,
    pub color: String,
    pub role: String,
    pub is_active: bool,
}

/// Réponse de GET /api/account/me : l'identité du compte et ses profils,
/// séparés — le compte se connecte, le profil écoute.
#[derive(Debug, Serialize)]
pub struct MeResponse {
    pub user: UserData,
    pub profils: Vec<ProfilData>,
}
