//! Les morceaux de la bibliothèque dans la file du lecteur (carte son, AirPlay) : une piste
//! CUE y devient son fichier et sa plage, une piste SACD son image et son numéro. L'interface,
//! elle, ne connaît que les chemins de la bibliothèque.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};

use karbon_audio::decoder::TrackRange;
use karbon_audio::library::TrackRef;
use karbon_audio::player::QueueItem;

use crate::core::cue::virtual_path;
use crate::service::library::cue_bounds;
use crate::utils::files::track_path::{library_path, track_ref};

/// Pistes CUE données au lecteur : leur chemin de bibliothèque, d'après leur fichier et leur plage.
fn cue_tracks() -> &'static Mutex<HashMap<(PathBuf, TrackRange), PathBuf>> {
    static TRACKS: OnceLock<Mutex<HashMap<(PathBuf, TrackRange), PathBuf>>> = OnceLock::new();
    TRACKS.get_or_init(Mutex::default)
}

/// Ce que le lecteur doit lire pour `path`. Sans bornes connues, la piste garde son chemin
/// virtuel : le lecteur la refuse et passe à la suivante, au lieu de jouer tout l'album.
pub async fn player_track(path: &str) -> TrackRef {
    let Some((file, _)) = virtual_path::parse(path) else { return track_ref(path) };
    match cue_bounds::load(path).await {
        Ok(bounds) => {
            let (file, range) = (PathBuf::from(file), TrackRange::from(bounds));
            cue_tracks().lock().unwrap_or_else(PoisonError::into_inner).insert((file.clone(), range), PathBuf::from(path));
            TrackRef::with_range(file, range)
        }
        Err(e) => {
            tracing::warn!("🎵 Piste CUE non lue : {e}");
            TrackRef::from(Path::new(path))
        }
    }
}

pub async fn player_tracks(paths: impl IntoIterator<Item = impl AsRef<Path>>) -> Vec<TrackRef> {
    let mut tracks = Vec::new();
    for path in paths {
        tracks.push(player_track(&path.as_ref().to_string_lossy()).await);
    }
    tracks
}

/// Le chemin de bibliothèque d'une entrée de la file.
pub fn library_path_of(item: &QueueItem) -> PathBuf {
    match item.range {
        Some(range) => {
            let known = cue_tracks().lock().unwrap_or_else(PoisonError::into_inner).get(&(item.path.clone(), range)).cloned();
            known.unwrap_or_else(|| item.path.clone())
        }
        None => PathBuf::from(library_path(&item.path.to_string_lossy(), item.track)),
    }
}

#[cfg(test)]
#[path = "player_tracks_tests.rs"]
mod tests;
