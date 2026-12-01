//! Phase d'écriture d'un scan : chaque fichier du disque, dans la transaction de son lot
//! (morceaux repris, écrits, ou fichier écarté).

use std::path::{Path, PathBuf};

use crate::query::track::track_list_row::TrackListRow;
use crate::repository::library::library_files_repository::LibraryFilesRepository;
use crate::repository::library::library_track_repository::LibraryTrackRepository;
use crate::service::library::sacd_image::reconcile_image;
use crate::service::library::scan_analysis::{FolderCovers, ScanIndex, Step, analyse_file_sync};
use crate::service::library::track_store::save_analysed_to_db;
use crate::utils::files::track_path;

/// Statut d'un fichier écarté de la bibliothèque : il n'a pas de morceau.
const IGNORED_REASON: &str = "pas une image SACD";

/// Ce que l'écriture d'un fichier du disque a donné.
#[derive(Default)]
pub(super) struct Stored {
    /// Ses morceaux (un par piste pour une image SACD).
    pub(super) views: Vec<TrackListRow>,
    /// Morceaux nouveaux en bibliothèque.
    pub(super) added: usize,
    /// Pistes d'image SACD retirées : albums et compteurs à refaire.
    pub(super) removed: usize,
    /// Analyse ou écriture refusée.
    pub(super) errors: Vec<String>,
}

/// Phase DB d'un fichier, dans la transaction du lot : reprise des morceaux d'un fichier
/// inchangé, sinon écriture de chaque morceau analysé.
#[allow(clippy::too_many_arguments)]
pub(super) async fn store_file(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    library_id: i64,
    library_dir_id: &str,
    file: &Path,
    step: Step,
    index: &ScanIndex,
    covers_dir: &PathBuf,
    covers: &FolderCovers,
) -> Stored {
    let mut stored = Stored::default();
    let file_name = file.file_name().and_then(|n| n.to_str()).unwrap_or("?").to_string();

    let analysis_result = match step {
        Step::Unchanged(file_ids) => {
            for file_id in &file_ids {
                match LibraryTrackRepository::find_track_view_by_file_id(&mut **tx, file_id).await {
                    Ok(Some(view)) => stored.views.push(view),
                    _ => break,
                }
            }
            if stored.views.len() == file_ids.len() {
                return stored;
            }
            // Fichier en base sans morceau : incohérence, on le réanalyse.
            stored.views.clear();
            analyse_file_sync(file, covers_dir, covers)
        }
        Step::Analyse(result) => result,
        Step::StillIgnored => return stored,
        Step::NotAudio { size, modified } => {
            ignore_file(tx, library_id, library_dir_id, file, size, modified.as_deref(), index, &mut stored).await;
            return stored;
        }
    };

    let analyses = match analysis_result {
        Ok(a) => a,
        Err(e) => {
            tracing::warn!("⚠️ Analyse ignorée {} : {}", file_name, e);
            stored.errors.push(e);
            return stored;
        }
    };

    // Image SACD relue : l'ancienne fiche de l'image entière devient sa première
    // piste, les pistes qu'elle n'a plus quittent la bibliothèque.
    if let Some(image) = file.to_str().filter(|p| track_path::is_image_file(p)) {
        let fresh: Vec<&str> = analyses.iter().map(|a| a.path.as_str()).collect();
        match reconcile_image(tx, library_id, image, &fresh, index).await {
            Ok(removed) => stored.removed += removed,
            Err(e) => tracing::warn!("⚠️ Pistes de l'image {} non rapprochées : {}", file_name, e),
        }
        // Écartée autrefois, c'est maintenant une image SACD lisible : la trace part.
        if let Some((ignored_id, _, _)) = index.ignored.get(image)
            && let Err(e) = LibraryFilesRepository::delete_by_id(&mut **tx, ignored_id).await
        {
            tracing::warn!("⚠️ Trace de l'image écartée {} non retirée : {}", file_name, e);
        }
    }

    for analysis in analyses {
        match save_analysed_to_db(tx, library_id, Some(library_dir_id.to_string()), analysis).await {
            Ok((track, new_one)) => {
                stored.added += new_one as usize;
                stored.views.push(track);
            }
            Err(e) => {
                tracing::warn!("⚠️ DB ignoré {} : {}", file_name, e);
                stored.errors.push(e);
            }
        }
    }
    stored
}

/// Un fichier qui n'est pas de la musique (`.iso` d'un CD-ROM, d'un DVD) est noté
/// `ignored` avec sa taille et sa date : les scans suivants le sautent sans le relire ni le
/// signaler, jusqu'à ce qu'il change. Sans morceau, il n'apparaît nulle part. Les pistes
/// qu'il portait encore (image SACD remplacée par autre chose) quittent la bibliothèque.
#[allow(clippy::too_many_arguments)]
async fn ignore_file(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    library_id: i64,
    library_dir_id: &str,
    file: &Path,
    size: i64,
    modified: Option<&str>,
    index: &ScanIndex,
    stored: &mut Stored,
) {
    let Some(path) = file.to_str() else { return };
    let file_name = file.file_name().and_then(|n| n.to_str()).unwrap_or("?");
    let extension = file.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase()).unwrap_or_default();

    let previous: Vec<&str> = index
        .known(path)
        .into_iter()
        .map(|(id, _)| id)
        .chain(index.files.get(path).map(|(id, _)| id.as_str()))
        .collect();
    for id in previous {
        match LibraryFilesRepository::delete_by_id(&mut **tx, id).await {
            Ok(()) => stored.removed += 1,
            Err(e) => tracing::warn!("⚠️ Ancienne piste de {} non retirée : {}", file_name, e),
        }
    }

    match LibraryFilesRepository::mark_ignored(
        &mut **tx, library_id, Some(library_dir_id), path, file_name, &extension, size, modified, IGNORED_REASON,
    ).await {
        Ok(()) => tracing::info!("💿 {} n'est pas une image SACD : ignorée jusqu'à sa prochaine modification", path),
        Err(e) => {
            tracing::warn!("⚠️ {} n'est pas une image SACD, et n'a pas pu être notée : {}", file_name, e);
            stored.errors.push(e.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use sqlx::SqlitePool;
    use sqlx::sqlite::SqlitePoolOptions;
    use crate::service::library::scan_analysis::analyse_or_reuse;
    use crate::service::library::scan_analysis::test_folder::SacdFolder;

    async fn library_pool() -> SqlitePool {
        let pool = SqlitePoolOptions::new().max_connections(1)
            .connect("sqlite::memory:").await.expect("base mémoire");
        sqlx::migrate!("./SQL/").run(&pool).await.expect("migrations");
        sqlx::query("INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'Socle')").execute(&pool).await.unwrap();
        sqlx::query("INSERT OR IGNORE INTO library (id, profil_id, name) VALUES (1, 1, 'test')").execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO library_dirs (id, library_id, path, name) VALUES ('d1', 1, '/m', 'm')").execute(&pool).await.unwrap();
        pool
    }

    /// Bout en bout sur la base : l'ancienne fiche de l'image entière devient la piste 1
    /// (note, « j'aime » gardés), une piste disparue du disque part, puis le rescan reprend tout.
    #[tokio::test]
    async fn a_rescanned_image_takes_over_its_old_record_and_is_then_reused() {
        let folder = SacdFolder::new();
        let pool = library_pool().await;
        sqlx::query("INSERT INTO library_files (id, library_id, path, filename, extension, size, status, modified_at) VALUES ('old', 1, ?, 'Disque.iso', 'iso', 1, 'indexed', '1')")
            .bind(folder.image()).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO library_tracks (id, library_id, file_id, title, title_normalized, duration, rating) VALUES ('t-old', 1, 'old', 'x', 'x', 1, 4.5)")
            .execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO track_liked (path, profil_id) VALUES (?, 1)").bind(folder.image()).execute(&pool).await.unwrap();
        // Une piste 3 indexée autrefois, absente du disque d'aujourd'hui.
        sqlx::query("INSERT INTO library_files (id, library_id, path, filename, extension, size, status, modified_at) VALUES ('gone', 1, ?, 'Disque.iso', 'iso', 1, 'indexed', '1')")
            .bind(folder.track(3)).execute(&pool).await.unwrap();

        let scan = async |pool: &SqlitePool| {
            let index = ScanIndex::new(LibraryFilesRepository::indexed_by_path(pool, 1).await.unwrap());
            let covers = FolderCovers::default();
            let step = analyse_or_reuse(&folder.image, &index, &folder.covers, &covers);
            let mut tx = pool.begin().await.unwrap();
            let stored = store_file(&mut tx, 1, "d1", &folder.image, step, &index, &folder.covers, &covers).await;
            tx.commit().await.unwrap();
            stored
        };

        let stored = scan(&pool).await;
        assert!(stored.errors.is_empty(), "{:?}", stored.errors);
        assert_eq!((stored.views.len(), stored.removed), (2, 1));
        let paths: Vec<String> = stored.views.iter().map(|v| v.path.clone()).collect();
        assert_eq!(paths, [folder.track(1), folder.track(2)]);

        let files: Vec<(String, String)> = sqlx::query_as("SELECT id, path FROM library_files ORDER BY path").fetch_all(&pool).await.unwrap();
        assert_eq!(files.len(), 2);
        assert_eq!(files[0], ("old".to_string(), folder.track(1)), "l'ancienne fiche est devenue la piste 1");
        let rating: f64 = sqlx::query_scalar("SELECT rating FROM library_tracks WHERE file_id = 'old'").fetch_one(&pool).await.unwrap();
        assert_eq!(rating, 4.5);
        let liked: String = sqlx::query_scalar("SELECT path FROM track_liked").fetch_one(&pool).await.unwrap();
        assert_eq!(liked, folder.track(1));
        let titles: Vec<String> = sqlx::query_scalar("SELECT title FROM library_tracks ORDER BY track_number").fetch_all(&pool).await.unwrap();
        assert_eq!(titles, ["Piste 1", "Piste 2"]);

        // Rien n'a bougé : le rescan reprend les deux pistes sans relire l'image.
        let index = ScanIndex::new(LibraryFilesRepository::indexed_by_path(&pool, 1).await.unwrap());
        assert!(matches!(analyse_or_reuse(&folder.image, &index, &folder.covers, &FolderCovers::default()), Step::Unchanged(ids) if ids.len() == 2));
        let again = scan(&pool).await;
        assert_eq!((again.views.len(), again.added, again.removed), (2, 0, 0));
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM library_tracks").fetch_one(&pool).await.unwrap();
        assert_eq!(count, 2);
    }

    /// Un `.iso` de CD-ROM ou de DVD : noté une fois, sauté ensuite sans relecture tant
    /// qu'il ne change pas, invisible partout, réessayé quand il change, et oublié quand il
    /// disparaît du disque.
    #[tokio::test]
    async fn an_iso_that_is_not_a_sacd_is_remembered_and_skipped() {
        use crate::repository::library::library_access_repository::LibraryAccessRepository;
        use crate::repository::library::library_dirs_repository::LibraryDirRepository;

        let folder = SacdFolder::new();
        let pool = library_pool().await;
        // Chaque version du fichier a sa date (à la seconde près, comme en base).
        let write = |bytes: &[u8], secs: u64| {
            std::fs::write(&folder.image, bytes).unwrap();
            let file = std::fs::File::options().write(true).open(&folder.image).unwrap();
            file.set_modified(std::time::UNIX_EPOCH + Duration::from_secs(secs)).unwrap();
        };
        // Image ISO 9660 ordinaire : rien d'un SACD.
        let mut data = vec![0u8; 64 * 1024];
        data[0x8001..0x8006].copy_from_slice(b"CD001");
        write(&data, 1_700_000_000);
        let ignored_rows = async |pool: &SqlitePool| -> Vec<(String, i64)> {
            sqlx::query_as("SELECT path, size FROM library_files WHERE status = 'ignored'").fetch_all(pool).await.unwrap()
        };
        let scan = async |pool: &SqlitePool| {
            let index = ScanIndex::new(LibraryFilesRepository::indexed_by_path(pool, 1).await.unwrap())
                .with_ignored(LibraryFilesRepository::ignored_by_path(pool, 1).await.unwrap());
            let covers = FolderCovers::default();
            let step = analyse_or_reuse(&folder.image, &index, &folder.covers, &covers);
            let kind = match &step {
                Step::NotAudio { .. } => "écarté",
                Step::StillIgnored => "déjà écarté",
                Step::Analyse(Ok(_)) => "analysé",
                Step::Analyse(Err(_)) => "erreur",
                Step::Unchanged(_) => "inchangé",
            };
            let mut tx = pool.begin().await.unwrap();
            let stored = store_file(&mut tx, 1, "d1", &folder.image, step, &index, &folder.covers, &covers).await;
            tx.commit().await.unwrap();
            (kind, stored)
        };

        // Premier scan : écarté, sans erreur ni morceau.
        let (kind, stored) = scan(&pool).await;
        assert_eq!(kind, "écarté");
        assert!(stored.errors.is_empty() && stored.views.is_empty(), "{:?}", stored.errors);
        assert_eq!(ignored_rows(&pool).await, [(folder.image().to_string(), data.len() as i64)]);

        // Invisible : aucun morceau, ni dans les statistiques du dossier, ni accessible par son chemin.
        let tracks: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM library_tracks").fetch_one(&pool).await.unwrap();
        assert_eq!(tracks, 0);
        let dirs = LibraryDirRepository::find_all_by_library_id(&pool, 1).await.unwrap();
        assert_eq!((dirs[0].total_files, dirs[0].total_size), (0, 0));
        assert!(!LibraryAccessRepository::path_in_profile(&pool, folder.image(), 1).await.unwrap());

        // Rescan, rien n'a bougé : sauté sans être relu.
        let (kind, stored) = scan(&pool).await;
        assert_eq!(kind, "déjà écarté");
        assert!(stored.errors.is_empty() && stored.views.is_empty());

        // Modifié (taille) : réessayé, et toujours écarté avec sa nouvelle taille.
        data.extend_from_slice(&[0u8; 2048]);
        write(&data, 1_700_000_010);
        let (kind, _) = scan(&pool).await;
        assert_eq!(kind, "écarté");
        assert_eq!(ignored_rows(&pool).await, [(folder.image().to_string(), data.len() as i64)]);

        // Remplacé par une vraie image SACD : ses pistes arrivent, la trace part.
        write(&crate::core::audio_analyser::sacd_test_image::stereo_image(6), 1_700_000_020);
        let (kind, stored) = scan(&pool).await;
        assert_eq!(kind, "analysé");
        assert_eq!(stored.views.len(), 2, "{:?}", stored.errors);
        assert!(ignored_rows(&pool).await.is_empty());

        // De nouveau une image de données : ses pistes quittent la bibliothèque.
        write(&data, 1_700_000_030);
        let (kind, stored) = scan(&pool).await;
        assert_eq!((kind, stored.removed), ("écarté", 2));
        let tracks: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM library_tracks").fetch_one(&pool).await.unwrap();
        assert_eq!(tracks, 0);
        assert_eq!(ignored_rows(&pool).await.len(), 1);

        // Disparu du disque : la trace est retirée avec les autres fichiers manquants.
        let dir = folder.image.parent().unwrap();
        let listed = [dir.join("autre.flac")];
        let removed = crate::service::library::missing_files::remove_missing_files(&pool, 1, dir.to_str().unwrap(), &listed, &[]).await.unwrap();
        assert_eq!(removed, 1);
        assert!(ignored_rows(&pool).await.is_empty());
    }
}
