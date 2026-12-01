use serde::Deserialize;

/// Payload de PUT /api/account/me.
#[derive(Debug, Deserialize)]
pub struct UpdateAccountRequest {
    pub display_name: String,
    pub email: String,
}

/// Payload de PUT /api/account/password.
#[derive(Debug, Deserialize)]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub password: String,
}
