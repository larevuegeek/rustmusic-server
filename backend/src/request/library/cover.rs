use serde::Deserialize;

/// GET /api/covers : une image du dossier des pochettes.
#[derive(Debug, Deserialize)]
pub struct CoverQuery {
    pub path: String,
    /// `thumb` (miniature), `blur` (fond flouté) ; absent = l'image entière.
    pub size: Option<String>,
    /// Fond flouté : saturation (1 = inchangée) et rayon du flou, comme la 0.4.
    pub saturation: Option<f32>,
    pub flou: Option<f32>,
}

/// Recherche de pochettes ou de portraits.
#[derive(Debug, Deserialize)]
pub struct ImageSearchQuery {
    pub q: String,
    pub limit: Option<i64>,
    pub lang: Option<String>,
}

/// Une image désignée par son adresse (Deezer, portrait trouvé…).
#[derive(Debug, Deserialize)]
pub struct ImageUrlRequest {
    pub url: String,
}

/// Recherche automatique de la pochette d'un album.
#[derive(Debug, Deserialize)]
pub struct AlbumCoverFetchRequest {
    pub album_title: String,
    pub artist_name: Option<String>,
}

/// Recherche automatique d'une image par nom (artiste, compositeur).
#[derive(Debug, Deserialize)]
pub struct NameRequest {
    pub name: String,
}

/// GET /api/libraries/artists/check/report : un bilan (absent = le dernier).
#[derive(Debug, Deserialize)]
pub struct RunQuery {
    pub run_id: Option<i64>,
}

/// POST /api/covers/artists/{id}/fetch : le nom à chercher ; `library_id` (une
/// bibliothèque du profil qui contient l'artiste) ouvre la recherche aux non-administrateurs.
#[derive(Debug, Deserialize)]
pub struct ArtistFetchRequest {
    pub name: String,
    pub library_id: Option<i64>,
}

/// PUT /api/libraries/artists/auto : vérifier les artistes multiples après chaque scan.
#[derive(Debug, Deserialize)]
pub struct ArtistCheckAutoRequest {
    pub auto: bool,
}

/// Règle de séparation d'un nom d'artistes multiples.
#[derive(Debug, Deserialize)]
pub struct ArtistRuleRequest {
    pub name: String,
    /// `whole` (garder entier) ou `split` (séparer en `parts`).
    pub decision: String,
    #[serde(default)]
    pub parts: Vec<String>,
}
