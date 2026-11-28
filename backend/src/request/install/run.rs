use serde::Deserialize;

/// Payload complet de POST /api/install/run — tout ce que le wizard a
/// collecté. `profil_name`, `library_name` et `paths` peuvent être vides
/// si l'étape bibliothèque a été passée.
#[derive(Debug, Deserialize)]
pub struct InstallRequest {
    pub server_name: String,
    pub username: String,
    pub email: String,
    pub password: String,
    pub profil_name: String,
    pub library_name: String,
    pub paths: Vec<String>,
}
