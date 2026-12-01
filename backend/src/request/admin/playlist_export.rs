use serde::Deserialize;

/// Export automatique des playlists : dossier, format (`m3u8`…), chemins relatifs.
#[derive(Debug, Deserialize)]
pub struct PlaylistExportRequest {
    pub dir: String,
    pub format: String,
    pub relative: bool,
}
