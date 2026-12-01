use serde::Deserialize;

/// Payload de PUT /api/admin/server : le nom affiché du serveur.
#[derive(Debug, Deserialize)]
pub struct ServerSettingsRequest {
    pub name: String,
}

/// Payload de POST /api/admin/server/reset : le mot de passe de l'administrateur.
#[derive(Debug, Deserialize)]
pub struct ResetRequest {
    pub password: String,
}

/// `?lines=` : les dernières lignes du journal (500 par défaut).
#[derive(Debug, Deserialize)]
pub struct LogsQuery {
    pub lines: Option<usize>,
}
