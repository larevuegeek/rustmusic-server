use serde::Deserialize;

/// Query de GET /api/install/browse — `path` absent ou vide = la racine
/// (les lecteurs sous Windows, `/` sous Unix).
#[derive(Debug, Deserialize)]
pub struct BrowseQuery {
    pub path: Option<String>,
}
