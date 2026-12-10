use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::core::audio_lyrics::lyricsfile::Line;

/// D'où viennent les paroles. Stocké en TEXT, sérialisé en lowercase.
/// `None` = on a cherché et rien trouvé (évite de re-spammer LRCLIB).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum LyricsSource {
    /// Tags du fichier (USLT, LYRICS, ©lyr…).
    Embedded,
    Sidecar,
    Lrclib,
    Manual,
    Server,
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Lyrics {
    pub track_id: String,
    pub plain: Option<String>,
    pub synced: Option<String>,
    pub source: LyricsSource,
    pub fetched_at: i64,
    pub lrclib_id: Option<i64>,
    /// Lyricsfile brut (YAML) ; le navigateur reçoit `word_lines`, déjà lu.
    #[serde(skip_serializing, default)]
    pub lyricsfile: Option<String>,
    /// Lignes découpées en mots, quand le Lyricsfile en a.
    #[sqlx(skip)]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub word_lines: Vec<Line>,
    /// Fichier posé à côté du morceau d'où sortent les lignes, par son extension
    /// (`lrc`, `lyricsfile.yaml`) ; rien quand elles viennent d'ailleurs (tags, LRCLIB…).
    #[sqlx(skip)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines_file: Option<String>,
    /// Même chose pour les mots (`word_lines`).
    #[sqlx(skip)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words_file: Option<String>,
    /// Lyricsfile mot à mot de LRCLIB, pour des paroles lues dans les fichiers qui n'en
    /// ont pas (#70) ; leurs lignes restent celles du fichier.
    #[sqlx(default)]
    #[serde(skip_serializing, default)]
    pub online_words: Option<String>,
    /// LRCLIB consulté pour ces mots (trouvés ou non) : pas à chaque écoute.
    #[sqlx(default)]
    #[serde(skip_serializing, default)]
    pub online_words_checked_at: Option<i64>,
    /// Les mots (`word_lines`) viennent de LRCLIB, les lignes du fichier.
    #[sqlx(skip)]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub words_online: bool,
    /// Paroles du fichier sans mots, LRCLIB pas encore consulté : le navigateur demande
    /// les mots à part (`POST /api/tags/lyrics/words`), sans retarder l'affichage.
    #[sqlx(skip)]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub words_lookup: bool,
}

/// Fichiers écrits à côté du morceau par « Enregistrer les paroles ».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveFormat {
    /// `.lrc` ligne à ligne, lu par tous les lecteurs.
    Lrc,
    /// `.lyricsfile.yaml` mot à mot ; `.lrc` si LRCLIB n'a pas les mots.
    Lyricsfile,
    /// Les deux.
    Both,
}

impl SaveFormat {
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "lrc" => Some(Self::Lrc),
            "lyricsfile" => Some(Self::Lyricsfile),
            "both" => Some(Self::Both),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricsUpsert {
    pub track_id: String,
    pub plain: Option<String>,
    pub synced: Option<String>,
    pub source: LyricsSource,
    pub lrclib_id: Option<i64>,
    pub lyricsfile: Option<String>,
}
