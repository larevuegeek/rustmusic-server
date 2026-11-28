use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct ValidateLibraryRequest {
    pub profil_name: String,
    pub library_name: String,
    pub paths: Vec<String>,
}
