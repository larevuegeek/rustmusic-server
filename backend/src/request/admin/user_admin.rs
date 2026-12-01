use serde::Deserialize;

/// Payload de POST /api/admin/users. Sans mot de passe, le compte reçoit une
/// invitation par email pour choisir le sien.
#[derive(Debug, Deserialize)]
pub struct CreateUserRequest {
    pub username: String,
    pub email: String,
    #[serde(default)]
    pub password: String,
    /// `admin` ou `user`.
    pub role: String,
}

/// Payload de PUT /api/admin/users/{id}.
#[derive(Debug, Deserialize)]
pub struct UpdateUserRequest {
    pub display_name: String,
    pub email: String,
    pub role: String,
    pub is_active: bool,
}
