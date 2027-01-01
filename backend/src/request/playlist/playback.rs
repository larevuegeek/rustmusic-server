use serde::Deserialize;

use crate::entity::queue::queue_track::QueueTrack;

/// La file d'attente d'un profil, telle que le lecteur la remplace (même forme
/// que l'état renvoyé par GET, en camelCase comme la 0.5).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueRequest {
    pub tracks: Vec<QueueTrack>,
    #[serde(default)]
    pub current_index: i32,
    #[serde(default)]
    pub is_shuffled: bool,
    /// `off` | `all` | `one`
    #[serde(default = "default_repeat")]
    pub repeat_mode: String,
}

fn default_repeat() -> String {
    "off".to_string()
}

/// La radio ou l'épisode qui occupe le lecteur ; ni l'un ni l'autre : la file.
#[derive(Debug, Deserialize)]
pub struct MediaRequest {
    pub radio_url: Option<String>,
    pub episode_id: Option<i64>,
}

/// Où l'on en est dans un morceau, pour reprendre la lecture.
#[derive(Debug, Deserialize)]
pub struct PositionRequest {
    pub path: String,
    pub position: f64,
}

/// La file qui se termine : ses chemins, le titre en cours en dernier, et sa bibliothèque.
#[derive(Debug, Deserialize)]
pub struct MoreLikeRequest {
    pub paths: Vec<String>,
    pub library_id: Option<i64>,
    pub limit: Option<i64>,
}

/// Une liste de morceaux désignés par leur chemin.
#[derive(Debug, Deserialize)]
pub struct PathsRequest {
    pub paths: Vec<String>,
}
