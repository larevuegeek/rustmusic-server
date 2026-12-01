//! Rescan automatique des bibliothèques.
//!
//! Deux mécanismes, parce qu'aucun ne suffit seul :
//! - **la surveillance** (`notify` : inotify, ReadDirectoryChangesW, FSEvents) :
//!   un dossier modifié est rescanné (scan incrémental) après 10 s de calme,
//!   le temps qu'une copie d'album se termine ;
//! - **le rescan périodique** (toutes les `library.rescan_hours` heures, 6 par
//!   défaut, 0 pour couper) : les partages réseau (SMB, NFS) ne signalent pas
//!   toujours leurs changements.
//!
//! Rien ne démarre pendant un scan déjà en cours ; la liste des dossiers est
//! relue toutes les 5 minutes (dossiers ajoutés, retirés).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use notify::{RecursiveMode, Watcher};
use sqlx::SqlitePool;

use crate::service::library::library_scan;
use crate::repository::library::library_dirs_repository::LibraryDirRepository;
use crate::repository::settings::settings_repository::SettingsRepository;
use crate::service::library::library_service::IMPORT;

/// Calme exigé après le dernier changement avant de rescanner.
const QUIET: Duration = Duration::from_secs(10);
/// Relecture de la liste des dossiers surveillés.
const REFRESH: Duration = Duration::from_secs(300);
pub const RESCAN_HOURS_KEY: &str = "library.rescan_hours";

/// Un dossier de bibliothèque surveillé.
#[derive(Clone, PartialEq)]
struct WatchedDir {
    id: String,
    library_id: i64,
    path: PathBuf,
}

/// Le dossier surveillé qui contient `changed` (le plus profond s'ils s'emboîtent).
fn owner<'a>(dirs: &'a [WatchedDir], changed: &Path) -> Option<&'a WatchedDir> {
    dirs.iter().filter(|dir| changed.starts_with(&dir.path)).max_by_key(|dir| dir.path.as_os_str().len())
}

pub fn start(pool: SqlitePool) {
    tokio::spawn(async move {
        let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel::<PathBuf>();
        let mut watcher = match notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            if let Ok(event) = event
                && !event.kind.is_access()
            {
                for path in event.paths {
                    let _ = sender.send(path);
                }
            }
        }) {
            Ok(watcher) => watcher,
            Err(e) => {
                tracing::warn!("Surveillance des dossiers indisponible : {e}");
                return;
            }
        };

        let mut dirs: Vec<WatchedDir> = Vec::new();
        let mut dirty: HashMap<String, Instant> = HashMap::new();
        let mut last_refresh = Instant::now() - REFRESH;
        let mut last_full_scan = Instant::now();
        let mut tick = tokio::time::interval(Duration::from_secs(5));

        loop {
            tokio::select! {
                Some(changed) = receiver.recv() => {
                    if let Some(dir) = owner(&dirs, &changed) {
                        dirty.insert(dir.id.clone(), Instant::now());
                    }
                }
                _ = tick.tick() => {
                    if last_refresh.elapsed() >= REFRESH {
                        last_refresh = Instant::now();
                        dirs = rewatch(&pool, &mut watcher, &dirs).await;
                    }

                    if IMPORT.is_running() {
                        continue;
                    }

                    // Un dossier calme depuis 10 s : son scan incrémental
                    if let Some(id) = dirty.iter().find(|(_, at)| at.elapsed() >= QUIET).map(|(id, _)| id.clone()) {
                        dirty.remove(&id);
                        if let Some(dir) = dirs.iter().find(|d| d.id == id).cloned() {
                            tracing::info!("📂 Changements dans {} : rescan", dir.path.display());
                            let pool = pool.clone();
                            tokio::spawn(async move {
                                if let Err(e) = library_scan::rescan_library_dir(&pool, dir.library_id, dir.id).await {
                                    tracing::warn!("Rescan automatique : {e}");
                                }
                            });
                        }
                        continue;
                    }

                    let hours = SettingsRepository::get(&pool, RESCAN_HOURS_KEY).await.ok().flatten().and_then(|v| v.parse::<u64>().ok()).unwrap_or(6);
                    if hours > 0 && last_full_scan.elapsed() >= Duration::from_secs(hours * 3600) {
                        last_full_scan = Instant::now();
                        let libraries: Vec<i64> = {
                            let mut ids: Vec<i64> = dirs.iter().map(|d| d.library_id).collect();
                            ids.sort_unstable();
                            ids.dedup();
                            ids
                        };
                        let pool = pool.clone();
                        tokio::spawn(async move {
                            for library_id in libraries {
                                if let Err(e) = library_scan::rescan_library(&pool, library_id).await {
                                    tracing::warn!("Rescan périodique de la bibliothèque {library_id} : {e}");
                                }
                            }
                        });
                    }
                }
            }
        }
    });
}

/// Aligne la surveillance sur les dossiers actifs en base.
async fn rewatch(pool: &SqlitePool, watcher: &mut notify::RecommendedWatcher, current: &[WatchedDir]) -> Vec<WatchedDir> {
    let wanted: Vec<WatchedDir> = match LibraryDirRepository::all_active(pool).await {
        Ok(rows) => rows.into_iter().map(|(id, library_id, path)| WatchedDir { id, library_id, path: PathBuf::from(path) }).collect(),
        Err(e) => {
            tracing::warn!("Surveillance : lecture des dossiers impossible : {e}");
            return current.to_vec();
        }
    };

    for gone in current.iter().filter(|dir| !wanted.iter().any(|w| w.path == dir.path)) {
        let _ = watcher.unwatch(&gone.path);
    }
    for added in wanted.iter().filter(|dir| !current.iter().any(|c| c.path == dir.path)) {
        // Un partage réseau peut refuser : le rescan périodique prend le relais
        if let Err(e) = watcher.watch(&added.path, RecursiveMode::Recursive) {
            tracing::info!("Surveillance impossible de {} ({e}) : rescan périodique seulement", added.path.display());
        }
    }
    wanted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_belongs_to_the_deepest_watched_dir() {
        let dir = |id: &str, path: &str| WatchedDir { id: id.into(), library_id: 1, path: PathBuf::from(path) };
        let dirs = vec![dir("a", "/musique"), dir("b", "/musique/jazz"), dir("c", "/autre")];
        assert_eq!(owner(&dirs, Path::new("/musique/jazz/album/01.flac")).map(|d| d.id.as_str()), Some("b"));
        assert_eq!(owner(&dirs, Path::new("/musique/rock/01.flac")).map(|d| d.id.as_str()), Some("a"));
        assert!(owner(&dirs, Path::new("/ailleurs/01.flac")).is_none());
        // « /musique2 » n'est pas dans « /musique »
        assert!(owner(&dirs, Path::new("/musique2/01.flac")).is_none());
    }
}
