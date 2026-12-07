use serde::Deserialize;

use crate::service::tags::metadata_lookup::LocalTrackPayload;
use crate::service::tags::rename_service::RenameInput;
use crate::service::tags::tag_batch::TagEditItem;
use crate::service::tags::tag_editor::TagEditPayload;
use crate::core::metadata_source::model::Source;
use crate::service::library::move_service::MoveOptions;

/// `?path=` d'un fichier de la bibliothèque.
#[derive(Debug, Deserialize)]
pub struct PathQuery {
    pub path: String,
}

/// Payload de POST /api/tags/lyrics/save : `format` vaut `lrc`, `lyricsfile` ou `both`.
#[derive(Debug, Deserialize)]
pub struct LyricsSaveRequest {
    pub path: String,
    pub format: String,
}

/// Payload de POST /api/tags/workshop : les fichiers à charger dans l'atelier.
#[derive(Debug, Deserialize)]
pub struct PathsRequest {
    pub paths: Vec<String>,
}

/// Payload de PUT /api/tags : un fichier, ses nouveaux tags.
#[derive(Debug, Deserialize)]
pub struct WriteTagsRequest {
    pub path: String,
    pub edit: TagEditPayload,
}

/// Payload de PUT /api/tags/batch : les mêmes tags sur plusieurs fichiers.
#[derive(Debug, Deserialize)]
pub struct WriteBatchRequest {
    pub paths: Vec<String>,
    pub edit: TagEditPayload,
}

/// Payload de PUT /api/tags/each : des tags propres à chaque fichier.
#[derive(Debug, Deserialize)]
pub struct WriteEachRequest {
    pub items: Vec<TagEditItem>,
}

/// Payload de POST /api/tags/image/url : une pochette proposée par une source.
#[derive(Debug, Deserialize)]
pub struct ImageUrlRequest {
    pub url: String,
}

/// Payload de POST /api/tags/pattern : un motif de renommage à vérifier.
#[derive(Debug, Deserialize)]
pub struct PatternRequest {
    pub pattern: String,
}

/// Payload de POST /api/tags/rename/preview.
#[derive(Debug, Deserialize)]
pub struct RenamePreviewRequest {
    pub library_id: i64,
    pub files: Vec<RenameInput>,
    pub pattern: String,
    #[serde(default)]
    pub restructure: bool,
}

/// Payload de POST /api/tags/rename : les déplacements validés de l'aperçu.
#[derive(Debug, Deserialize)]
pub struct RenameApplyRequest {
    pub library_id: i64,
    pub pattern: String,
    #[serde(default)]
    pub restructure: bool,
    pub moves: Vec<(String, String)>,
    pub options: Option<MoveOptions>,
}

/// Payload de POST /api/tags/clean : des valeurs et les règles à leur appliquer.
#[derive(Debug, Deserialize)]
pub struct CleanRequest {
    pub values: Vec<(String, String)>,
    pub rules: Vec<String>,
}

/// `?limit=` du journal des lots.
#[derive(Debug, Deserialize)]
pub struct JournalQuery {
    pub limit: Option<i64>,
}

/// Recherche dans une source de métadonnées (GET /api/tags/metadata/albums…).
#[derive(Debug, Deserialize)]
pub struct MetadataSearchQuery {
    pub source: Source,
    pub q: String,
    pub limit: Option<u32>,
}

/// `?source=` d'une fiche de la source.
#[derive(Debug, Deserialize)]
pub struct SourceQuery {
    pub source: Source,
}

/// Payload de POST /api/tags/metadata/albums/{album_id}/match.
#[derive(Debug, Deserialize)]
pub struct MatchAlbumRequest {
    pub source: Source,
    pub tracks: Vec<LocalTrackPayload>,
}
