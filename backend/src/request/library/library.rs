use serde::Deserialize;

/// Payload de POST /api/libraries (création) et PUT /api/libraries/{id} (nom).
#[derive(Debug, Deserialize)]
pub struct LibraryRequest {
    pub name: String,
    /// Dossiers à importer (création seulement).
    #[serde(default)]
    pub paths: Vec<String>,
}

/// Payload de POST /api/libraries/{id}/dirs.
#[derive(Debug, Deserialize)]
pub struct DirRequest {
    pub path: String,
}

/// Payload de POST /api/libraries/relocate : une racine de disque déplacée.
#[derive(Debug, Deserialize)]
pub struct RelocateRequest {
    pub old_root: String,
    pub new_root: String,
}

/// Filtres de la liste des morceaux (GET /api/libraries/{id}/tracks).
#[derive(Debug, Default, Deserialize)]
pub struct TracksQuery {
    #[serde(default)]
    pub offset: i64,
    pub limit: Option<i64>,
    pub sort_by: Option<String>,
    pub sort_dir: Option<String>,
    pub filter: Option<String>,
    pub missing_cover: Option<bool>,
    pub quality: Option<String>,
    pub favorites: Option<bool>,
    pub genre: Option<String>,
    /// Niveau de qualité du morceau, comme dans l'onglet Qualité.
    pub tier: Option<String>,
    /// Une année (`year_from` seule) ou une période (décennie : 1990 à 1999).
    pub year_from: Option<i64>,
    pub year_to: Option<i64>,
    /// Panneau Filtres : plusieurs genres (`Rock|Jazz`), décennies (`1960,1990` ; 0 = avant
    /// 1960), niveaux (`cd,hires`) et formats (`FLAC,MP3`), et les titres sans genre.
    pub genres: Option<String>,
    pub decades: Option<String>,
    pub tiers: Option<String>,
    pub formats: Option<String>,
    pub untagged: Option<bool>,
}

/// Filtres de la page Genres (GET /api/libraries/{id}/genres), listes séparées par des
/// virgules : `decades` (1990… ; 0 = avant 1960), `tiers` (dsd, hires, cd, high,
/// standard), `formats` (FLAC, MP3…).
#[derive(Debug, Default, Deserialize)]
pub struct GenresQuery {
    pub decades: Option<String>,
    pub tiers: Option<String>,
    pub formats: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AlbumsQuery {
    pub missing_cover: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct PagingQuery {
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct PathQuery {
    pub path: String,
}

#[derive(Debug, Deserialize)]
pub struct GenreQuery {
    pub genre: String,
}

#[derive(Debug, Deserialize)]
pub struct NameQuery {
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct YearsQuery {
    pub start: i64,
    pub end: i64,
}

/// Un mix (GET /api/libraries/{id}/mix).
#[derive(Debug, Deserialize)]
pub struct MixQuery {
    pub kind: String,
    pub genre: Option<String>,
    pub decade: Option<i64>,
    pub year: Option<i64>,
    pub limit: Option<i64>,
}

/// Payload de POST /api/libraries/{id}/album-tracks : les albums dont on veut tous les titres.
#[derive(Debug, Deserialize)]
pub struct AlbumTracksRequest {
    pub albums: Vec<String>,
    /// Seulement ces qualités (« 5|FLAC|24|96000 », « 3|MP3 ») ; absent : tous les titres.
    pub sounds: Option<Vec<String>>,
}

/// Payload de POST /api/libraries/{id}/albums/{id}/split : les morceaux de chaque album voulu.
#[derive(Debug, Deserialize)]
pub struct AlbumSplitRequest {
    pub groups: Vec<Vec<String>>,
}

/// Payload de PUT /api/libraries/versions/album : la qualité d'un album (toutes ses fiches), `null` la préférée.
#[derive(Debug, Deserialize)]
pub struct AlbumVersionRequest {
    pub albums: Vec<String>,
    pub sound: Option<String>,
}

/// Payload de PUT /api/libraries/versions/song : les fichiers d'un titre et celui choisi, `null` celui de l'album.
#[derive(Debug, Deserialize)]
pub struct SongVersionRequest {
    pub files: Vec<String>,
    pub picked: Option<String>,
}

/// Payload de POST /api/libraries/{id}/mix/albums : les albums où tirer le mix.
#[derive(Debug, Deserialize)]
pub struct AlbumMixRequest {
    pub albums: Vec<String>,
    pub sounds: Option<Vec<String>>,
    pub limit: Option<i64>,
}

/// Payload de POST /api/libraries/{id}/mix/related : ce autour de quoi tirer le mix, un seul des trois.
#[derive(Debug, Deserialize)]
pub struct RelatedMixRequest {
    pub track: Option<String>,
    /// Les fiches d'un album.
    pub albums: Option<Vec<String>>,
    pub artist: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct LimitQuery {
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    pub q: String,
    pub limit: Option<i64>,
}

/// Payload de PUT …/tracks/{id}/rating : de 0,5 à 5 par demi, `null` efface.
#[derive(Debug, Deserialize)]
pub struct RatingRequest {
    pub rating: Option<f64>,
}

/// Payload de POST /api/libraries/played : un morceau écouté jusqu'au bout.
#[derive(Debug, Deserialize)]
pub struct PlayedRequest {
    pub path: String,
}
