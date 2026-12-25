//! Import et rescan d'une bibliothèque : ajout d'un dossier, rescan complet ou d'un dossier,
//! dossiers inaccessibles, relocalisation d'un partage remonté ailleurs, réparation des liaisons d'artistes.

use sqlx::SqlitePool;
use std::path::PathBuf;

use crate::query::track::track_list_row::TrackListRow;
use crate::repository::library::library_dirs_repository::LibraryDirRepository;
use crate::repository::library::library_repository::LibraryRepository;
use crate::service::library::artist_link_repair::ArtistLinkReport;
use crate::service::library::library_service::{IMPORT, list_files, save_dir_to_library, save_files_to_library};
use crate::service::library::scan_progress::{RescanProgress, forget_previous_scan};
use crate::utils::http::command_reply::CommandError;

pub async fn add_directory(
    pool: &SqlitePool, 
    library_id: i64,
    directory: String
) -> Result<Vec<TrackListRow>, CommandError> {
    
    let Some(token) = IMPORT.start() else { return Err(CommandError::conflict("library_scan_running", "Une analyse de bibliothèque est déjà en cours.")) };
    let tracks: Vec<TrackListRow> = save_dir_to_library(pool, library_id, directory, &token).await?;

    Ok(tracks)
}

/// Rejoue les liaisons piste ↔ artiste. Voir `artist_link_repair`.
pub async fn repair_artist_links(
    pool: &SqlitePool,
    library_id: Option<i64>,
) -> Result<ArtistLinkReport, String> {
    crate::service::library::artist_link_repair::repair(pool, library_id).await
}

/// Dossier de bibliothèque introuvable au scan, et le montage où il a été retrouvé.
#[derive(Clone, serde::Serialize)]
pub struct UnavailableDir {
    pub dir_id: String,
    pub path: String,
    pub remount: Option<crate::core::system::remount::Remount>,
}

/// Un dossier absent (partage réseau non monté, ou monté sous un autre nom) n'est
/// pas scanné : le lister donnait « 0 fichier » et remettait ses totaux à zéro.
async fn check_dir_available(
    pool: &sqlx::SqlitePool,
    dir: &crate::entity::library::library_dirs::LibraryDir,
) -> Option<UnavailableDir> {
    if std::path::Path::new(&dir.path).is_dir() {
        return None;
    }
    tracing::warn!("📁 Dossier inaccessible, non scanné : {}", dir.path);
    if let Err(e) = LibraryDirRepository::mark_unavailable(pool, &dir.id, "unavailable").await {
        tracing::warn!("📁 Dossier {} non marqué inaccessible : {e}", dir.path);
    }
    Some(UnavailableDir {
        dir_id: dir.id.clone(),
        path: dir.path.clone(),
        remount: crate::core::system::remount::find_remount(std::path::Path::new(&dir.path)),
    })
}

fn emit_unavailable(library_id: i64, dirs: Vec<UnavailableDir>) {
    if !dirs.is_empty() {
        crate::app::events::emit("library-dirs-unavailable", serde_json::json!({
            "library_id": library_id,
            "dirs": dirs,
        }));
    }
}

/// Réécrit les chemins de `old_root` vers `new_root` (le même partage, monté sous un
/// autre nom). Rend le nombre de fichiers déplacés ; un rescan doit suivre.
pub async fn relocate_library_root(
    pool: &SqlitePool,
    old_root: String,
    new_root: String,
) -> Result<u64, CommandError> {
    if !std::path::Path::new(&new_root).is_dir() {
        return Err(CommandError::not_found("folder_not_found", "Le nouveau dossier est introuvable."));
    }
    // Pas pendant un import : il écrirait des chemins que la réécriture ne verrait pas.
    let Some(_token) = IMPORT.start() else { return Err(CommandError::conflict("library_scan_running", "Une analyse de bibliothèque est déjà en cours.")) };
    let n = crate::service::library::relocate::relocate_prefix(pool, &old_root, &new_root).await?;
    tracing::info!("📁 Bibliothèque déplacée : {old_root} → {new_root} ({n} fichiers)");
    Ok(n)
}

pub async fn rescan_library(
    pool: &SqlitePool,
    library_id: i64,
) -> Result<Vec<TrackListRow>, CommandError> {
    // Récupérer tous les dossiers actifs de la bibliothèque
    let dirs = LibraryDirRepository::find_active(pool, library_id)
        .await
        .map_err(|e| format!("Lecture des dossiers de la bibliothèque impossible : {}", e))?;

    if dirs.is_empty() {
        return Err(CommandError::conflict("library_no_folder", "Aucun dossier enregistré dans cette bibliothèque."));
    }

    let Some(token) = IMPORT.start() else { return Err(CommandError::conflict("library_scan_running", "Une analyse de bibliothèque est déjà en cours.")) };

    let library_name = LibraryRepository::find_library_by_id(pool, library_id)
        .await
        .map(|library| library.name)
        .unwrap_or_default();

    forget_previous_scan();
    crate::app::events::emit("rescan-start", serde_json::json!({
        "library_id": library_id,
        "library_name": library_name,
    }));

    // Tout est listé d'abord : la progression porte sur la bibliothèque entière.
    let mut lots: Vec<_> = Vec::with_capacity(dirs.len());
    let mut inaccessible: Vec<UnavailableDir> = Vec::new();
    let mut found = 0;
    for dir in dirs {
        if let Some(absent) = check_dir_available(pool, &dir).await {
            inaccessible.push(absent);
            continue;
        }
        let Some(listing) = list_files(library_id, &dir.path, found).await else { break };
        found += listing.files.len();
        lots.push((dir, listing));
    }

    // Avant le scan, sur toute la bibliothèque (un fichier peut changer de dossier) : renommé ou
    // déplacé, il garde sa piste au lieu d'en recréer une.
    if !token.is_cancelled() && !lots.is_empty() {
        let dirs: Vec<String> = lots.iter().map(|(dir, _)| dir.path.clone()).collect();
        let listed: Vec<PathBuf> = lots.iter().flat_map(|(_, l)| l.files.iter().cloned()).collect();
        let unreadable: Vec<PathBuf> = lots.iter().flat_map(|(_, l)| l.unreadable.iter().cloned()).collect();
        if let Err(e) = crate::service::library::missing_files::relink_renamed(pool, library_id, &dirs, &listed, &unreadable).await {
            tracing::warn!("📁 Renommages non suivis : {e}");
        }
    }

    let total: usize = lots.iter().map(|(_, listing)| listing.files.len()).sum();
    let mut progression = RescanProgress::new(library_id, total);
    progression.emit_progress("", "");

    let mut all_tracks: Vec<TrackListRow> = Vec::new();

    // Re-scanner chaque dossier (les fichiers inchangés sont sautés via le cache)
    for (dir, listing) in lots {
        if token.is_cancelled() {
            break;
        }
        match save_files_to_library(pool, library_id, dir.path.clone(), &listing, Some(&mut progression), &token).await {
            Ok(tracks) => all_tracks.extend(tracks),
            Err(e) => {
                tracing::error!("Erreur rescan dossier {}: {}", dir.name, e);
                continue;
            }
        }
        // Listage complet et scan mené au bout : ce qui manque au disque quitte la bibliothèque.
        if !token.is_cancelled() {
            if let Err(e) = crate::service::library::missing_files::remove_missing_files(pool, library_id, &dir.path, &listing.files, &listing.unreadable).await {
                tracing::warn!("📁 Fichiers disparus de {} non retirés : {e}", dir.path);
            }
        }
    }

    // Après le scan : la relocalisation proposée doit pouvoir relancer le sien.
    emit_unavailable(library_id, inaccessible);
    crate::service::library::scan_finish::finish_scan(pool, library_id).await;
    if !token.is_cancelled() {
        crate::service::playlist::found_playlists::sort_new(pool, library_id).await;
    }

    crate::app::events::emit("rescan-complete", serde_json::json!({
        "library_id": library_id,
        "library_name": library_name,
        "cancelled": token.is_cancelled(),
    }));

    Ok(all_tracks)
}

pub async fn rescan_library_dir(
    pool: &SqlitePool,
    library_id: i64,
    dir_id: String,
) -> Result<Vec<TrackListRow>, CommandError> {
    let dirs = LibraryDirRepository::find_all_by_library_id(pool, library_id)
        .await
        .map_err(|e| format!("Lecture des dossiers impossible : {}", e))?;

    let dir = dirs.into_iter().find(|d| d.id == dir_id)
        .ok_or_else(|| "Directory not found".to_string())?;

    if let Some(absent) = check_dir_available(pool, &dir).await {
        emit_unavailable(library_id, vec![absent]);
        return Ok(Vec::new());
    }

    let Some(token) = IMPORT.start() else { return Err(CommandError::conflict("library_scan_running", "Une analyse de bibliothèque est déjà en cours.")) };
    Ok(save_dir_to_library(pool, library_id, dir.path, &token).await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::events::latest;
    use crate::repository::library::library_album_repository::INDEX_COMPAT_0_2_4;
    use sqlx::sqlite::SqlitePoolOptions;

    /// Deux dossiers : l'avancement va jusqu'au total de la bibliothèque, jamais dossier par dossier.
    #[tokio::test]
    async fn a_rescan_reports_the_progress_of_the_whole_library() {
        let base = std::env::temp_dir().join(format!("rustmusic-rescan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
        for sql in ["INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'T')", "INSERT OR IGNORE INTO library (id, profil_id, name) VALUES (1, 1, 'L')", INDEX_COMPAT_0_2_4] {
            sqlx::query(sql).execute(&pool).await.unwrap();
        }
        for (name, count) in [("one", 3), ("two", 2)] {
            let dir = base.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            for i in 0..count {
                std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/flac16.flac"), dir.join(format!("{name} {i}.flac"))).unwrap();
            }
            sqlx::query("INSERT INTO library_dirs (id, library_id, path, name) VALUES (?, 1, ?, ?)").bind(name).bind(dir.to_str().unwrap()).bind(name).execute(&pool).await.unwrap();
        }
        // Avancement laissé par un scan précédent : il ne doit pas survivre.
        crate::app::events::emit("rescan-progress", serde_json::json!({ "library_id": 1, "current": 90, "total": 90 }));

        let tracks = rescan_library(&pool, 1).await.unwrap();

        assert_eq!(tracks.len(), 5);
        let progress = latest("rescan-progress").unwrap();
        assert_eq!((&progress["current"], &progress["total"]), (&5.into(), &5.into()));
        assert!(progress["file_name"].as_str().unwrap().ends_with(".flac"));
        let folder_progress = latest("import-progress").and_then(|p| p["directory"].as_str().map(String::from)).unwrap_or_default();
        assert!(!folder_progress.starts_with(base.to_str().unwrap()));
        assert_eq!(latest("rescan-complete").unwrap()["cancelled"], false);
        let _ = std::fs::remove_dir_all(&base);
    }
}
