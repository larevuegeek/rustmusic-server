
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct ValidateAdminRequest {
    pub server_name: String,
    pub username: String,
    pub email: String,
    pub password: String,
}