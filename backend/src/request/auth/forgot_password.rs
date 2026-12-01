use serde::Deserialize;

/// Payload de POST /api/auth/password/forgot.
#[derive(Debug, Deserialize)]
pub struct ForgotPasswordRequest {
    pub email: String,
}
