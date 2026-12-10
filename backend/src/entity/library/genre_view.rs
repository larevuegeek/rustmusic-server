use serde::Serialize;

/// Une combinaison présente dans un genre : (décennie, niveau, format, titres).
pub type GenreCombo = (Option<i64>, Option<&'static str>, Option<String>, i64);

#[derive(Default, Serialize)]
pub struct GenreView {
    pub name: String,
    pub total_albums: i64,
    pub total_tracks: i64,
    pub covers: Vec<String>,
    /// Les trois artistes les plus présents dans le genre.
    pub top_artists: Vec<String>,
    /// Dernière écoute d'un titre du genre.
    pub last_played_at: Option<String>,
    /// Décennies où le genre a des titres (1990, 2000…), dans l'ordre.
    pub decades: Vec<i64>,
    /// Niveaux de qualité de ses titres : `dsd`, `hires`, `cd`, `high`, `standard`.
    pub tiers: Vec<&'static str>,
    /// Formats de ses fichiers (FLAC, MP3…), en majuscules.
    pub formats: Vec<String>,
    /// Ses titres par décennie, niveau et format : le panneau Filtres en tire le nombre
    /// exact de genres et de titres que garde une combinaison de filtres.
    pub combos: Vec<GenreCombo>,
}
