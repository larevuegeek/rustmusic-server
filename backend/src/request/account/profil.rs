use serde::Deserialize;

/// Payload de POST et PUT /api/account/profils.
#[derive(Debug, Deserialize)]
pub struct ProfilRequest {
    pub name: String,
    pub color: String,
    /// Icône d'avatar (`casque`, `vinyle`…) ; absente ou vide : l'initiale du nom.
    #[serde(default)]
    pub icon: Option<String>,
}
