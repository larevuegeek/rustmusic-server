use serde::Serialize;
use sqlx::FromRow;

/// Un compte, vu depuis l'administration des utilisateurs.
#[derive(Debug, Serialize, FromRow)]
pub struct UserAdminData {
    pub id: String,
    pub username: String,
    pub email: Option<String>,
    pub display_name: Option<String>,
    pub role: Option<String>,
    pub is_active: bool,
    pub must_change_password: bool,
    pub last_login_at: Option<String>,
    pub created_at: String,
}
