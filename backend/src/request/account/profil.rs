use serde::Deserialize;

/// Payload de POST et PUT /api/account/profils.
#[derive(Debug, Deserialize)]
pub struct ProfilRequest {
    pub name: String,
    pub color: String,
}
