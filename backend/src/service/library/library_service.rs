//! Import et rescan d'un dossier : listage, lots d'analyse puis d'écriture, bilan du dossier.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use rayon::prelude::*;
use sqlx::SqlitePool;

use crate::core::cue::sheets::CueSheets;
use crate::entity::library::library_dirs::{LibraryDir, LibraryDirCreate};
pub use crate::utils::files::reader::Listing;
use crate::service::playlist::found_playlists;
use crate::utils::files::reader::read_dir_deep_with_progress;
use crate::utils::files::track_path;
use crate::utils::task::{Task, TaskToken};
use crate::utils::library::thumbnail_helper::migrate_old_thumbnails;
use crate::repository::library::library_album_repository::LibraryAlbumRepository;
use crate::repository::library::library_dirs_repository::LibraryDirRepository;
use crate::repository::library::library_files_repository::LibraryFilesRepository;
use crate::repository::settings::settings_repository::SettingsRepository;
use crate::query::track::track_list_row::TrackListRow;
use crate::service::library::scan_analysis::{FolderCovers, ScanIndex, Step, analyse_or_reuse, analyse_track_sync};
use crate::service::library::scan_progress::{forget_previous_scan, ImportComplete, ImportListing, ImportProgress, ImportStart, RescanProgress};
use crate::service::library::scan_store::store_file;
use crate::service::library::track_store::save_analysed_to_db;

pub struct LibrarySaveContext {
    pub pool: SqlitePool,
    pub covers_dir: PathBuf,
}

pub fn create_context(pool_api: &SqlitePool) -> LibrarySaveContext {
    let covers_dir: PathBuf = crate::app::platform::paths::covers_dir();

    LibrarySaveContext {
        pool: pool_api.clone(),
        covers_dir,
    }
}

/// Durée d'un fichier qui peut être un album entier.
const RECHECK_SECONDS: f64 = 600.0;

/// Import ou rescan : un seul à la fois, arrêtable.
pub static IMPORT: Task = Task::new();

// ============================================================================
// IMPORT D'UN DOSSIER DANS LA BIBLIOTHÈQUE
// ============================================================================
//
// Fonctionnement :
// 1. On scanne le dossier récursivement pour lister tous les fichiers audio
// 2. Par lot de 8 fichiers : analyse d'abord, HORS transaction, puis une
//    transaction courte (BEGIN IMMEDIATE) pour écrire le lot
//    → Le verrou d'écriture ne dure que le temps d'écrire 8 fichiers
// 3. Pour chaque fichier, on émet un event Tauri "import-progress" au frontend
// 4. À la fin, on émet "import-complete"
//
// Pourquoi pas une seule transaction pour tout l'import ?
// - SQLite n'a qu'un écrivain à la fois, même en WAL
// - Une transaction englobant l'analyse (lecture des fichiers, parfois sur un
//   partage réseau) gardait le verrou plusieurs minutes : la file de lecture,
//   l'historique, les compteurs attendaient 5 s (busy_timeout) puis échouaient
//   en « database is locked »
//
// Pourquoi BEGIN IMMEDIATE ?
// - Le lot lit (fichier déjà connu ?) puis écrit : en BEGIN simple, si une
//   autre écriture passe entre les deux, SQLite refuse aussitôt, sans attendre
// - BEGIN IMMEDIATE prend le verrou d'écriture d'emblée et attend son tour
//
// ============================================================================

pub async fn save_dir_to_library(
    pool_api: &SqlitePool,
    library_id: i64,
    directory: String,
    token: &TaskToken,
) -> Result<Vec<TrackListRow>, String> {

    // Enregistré avant le listage pour apparaître tout de suite.
    let library_dir = find_or_create_dir(pool_api, library_id, &directory).await?;
    forget_previous_scan();
    crate::app::events::emit("import-start", ImportStart { library_id, directory: directory.clone() });

    let Some(listing) = list_files(library_id, &directory, 0).await else {
        if let Err(e) = LibraryDirRepository::update_scan_result(
            pool_api, &library_dir.id, 0, 0, "cancelled", None,
        ).await {
            tracing::warn!("📁 État « arrêté » du dossier {directory} non enregistré : {e}");
        }
        crate::app::events::emit("import-complete", ImportComplete {
            library_id, directory, total: 0, cancelled: true, duration_ms: 0, skipped: 0,
        });
        return Ok(Vec::new());
    };

    // Avant le scan : un fichier renommé ou déplacé garde sa piste au lieu d'en recréer une.
    if let Err(e) = crate::service::library::missing_files::relink_renamed(pool_api, library_id, std::slice::from_ref(&directory), &listing.files, &listing.unreadable).await {
        tracing::warn!("📁 Renommages de {directory} non suivis : {e}");
    }
    let tracks = save_files_to_library(pool_api, library_id, directory.clone(), &listing, None, token).await?;
    // Listage complet et scan mené au bout : ce qui manque au disque quitte la bibliothèque.
    if !token.is_cancelled()
        && let Err(e) = crate::service::library::missing_files::remove_missing_files(pool_api, library_id, &directory, &listing.files, &listing.unreadable).await
    {
        tracing::warn!("📁 Fichiers disparus de {directory} non retirés : {e}");
    }
    Ok(tracks)
}

/// Liste les fichiers audio hors du runtime async ; `None` si l'import est arrêté.
pub async fn list_files(
    library_id: i64,
    directory: &str,
    already_found: usize,
) -> Option<Listing> {
    let directory = directory.to_string();
    crate::app::platform::runtime::spawn_blocking(move || {
        let emit = |found: usize| {
            crate::app::events::emit("import-listing", ImportListing {
                library_id, directory: directory.clone(), found: already_found + found,
            });
        };
        let mut listing = Listing::default();
        let mut last_one: Option<Instant> = None;
        let complet = read_dir_deep_with_progress(&directory, &mut listing, &mut |found| {
            if last_one.is_none_or(|t| t.elapsed() >= std::time::Duration::from_millis(100)) {
                last_one = Some(Instant::now());
                emit(found);
            }
            !IMPORT.is_cancel_requested()
        });
        emit(listing.files.len());
        complet.then_some(listing)
    })
    .await
    .ok()
    .flatten()
}

async fn find_or_create_dir(
    pool_api: &SqlitePool,
    library_id: i64,
    directory: &str,
) -> Result<LibraryDir, String> {
    match LibraryDirRepository::find_by_path(pool_api, library_id, directory).await {
        Ok(Some(library_dir)) => Ok(library_dir),
        Ok(None) => {
            LibraryDirRepository::insert_library_dir(pool_api, LibraryDirCreate {
                    library_id,
                    path: directory.to_string(),
                    name: PathBuf::from(directory)
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Unknown")
                        .to_string(),
                    is_recursive: true,
                    is_active: true,
                    watch_enabled: true,
                    include_patterns: None,
                    exclude_patterns: None,
                })
                .await
                .map_err(|e| e.to_string())
        },
        Err(e) => Err(format!("Recherche du dossier impossible : {}", e)),
    }
}

/// Importe les fichiers déjà listés d'un dossier. Le rescan les liste d'avance
/// pour connaître le total de toute la bibliothèque.
pub async fn save_files_to_library(
    pool_api: &SqlitePool,
    library_id: i64,
    directory: String,
    listing: &Listing,
    mut progression: Option<&mut RescanProgress>,
    token: &TaskToken,
) -> Result<Vec<TrackListRow>, String> {

    let start: Instant = Instant::now();

    let mut tracks: Vec<TrackListRow> = Vec::new();

    // declaration de mes repository
    let ctx: LibrarySaveContext = create_context(pool_api);

    // On ajoute le dossier (hors transaction, c'est 1 seule requête)
    let library_dir: LibraryDir = find_or_create_dir(pool_api, library_id, &directory).await?;

    // Migrations miniatures (covers → covers/albums/, artists → covers/artists/)
    migrate_old_thumbnails(&ctx.covers_dir, pool_api, "covers").await?;
    migrate_old_thumbnails(&ctx.covers_dir, pool_api, "artists").await?;

    let files = &listing.files;
    let total: usize = files.len();
    tracing::info!("📁 {} fichiers trouvés dans {}", total, directory);

    // ─── IMPORT PAR BATCH DE 8 (analyse parallèle + DB séquentielle) ───
    //
    // Pour chaque batch de 8 fichiers :
    //   1. rayon analyse les 8 fichiers en parallèle sur tous les cores CPU
    //   2. On récupère les résultats (Vec<Result<FileAnalysisResult>>)
    //   3. On écrit chaque résultat en DB séquentiellement (une transaction par batch)
    //   4. On émet la progression fichier par fichier pendant la phase DB
    //
    // Pourquoi 8 ? C'est un bon compromis entre :
    //   - Utilisation CPU (assez de fichiers pour occuper tous les cores)
    //   - Mémoire (max 8 AudioFile + covers en RAM simultanément)
    //   - Latence de progression (pause max = temps d'analyse de 8 fichiers)

    const BATCH_SIZE: usize = 8;
    let mut processed: usize = 0;
    let mut skipped: Vec<(PathBuf, String)> = Vec::new();
    let covers_dir = ctx.covers_dir.clone();
    let mut cancelled = false;
    let mut added_items: usize = 0;
    // Pistes d'images SACD disparues au cours du lot : albums et compteurs à refaire.
    let mut removed_tracks: usize = 0;
    let covers = FolderCovers::default();
    // Vide au premier import ; au rescan, les fichiers inchangés ne sont pas relus.
    // Les fichiers écartés (`.iso` qui n'est pas un SACD) ne sont pas relus non plus.
    let index = ScanIndex::new(
        LibraryFilesRepository::indexed_by_path(pool_api, library_id)
            .await
            .unwrap_or_default(),
    )
    .with_ignored(
        LibraryFilesRepository::ignored_by_path(pool_api, library_id)
            .await
            .unwrap_or_default(),
    );
    // Bibliothèque d'avant les feuilles CUE intégrées : ses longs fichiers sont relus une fois.
    let recheck_key = format!("cue_embedded_checked:{}", library_dir.id);
    let recheck = match SettingsRepository::get(pool_api, &recheck_key).await {
        Ok(None) if !index.is_empty() => LibraryFilesRepository::find_long_paths(pool_api, library_id, RECHECK_SECONDS).await.unwrap_or_default(),
        _ => HashSet::new(),
    };
    let index = index.with_sheets(CueSheets::new(files, &listing.sheets, &listing.unreadable), recheck.clone());
    // Progression : au plus une toutes les 100 ms (l'interface se redessine à chacune).
    let mut last_emit: Option<Instant> = None;

    for chunk in files.chunks(BATCH_SIZE) {

        // Arrêt entre deux lots : ce qui est fait est validé.
        if token.is_cancelled() {
            cancelled = true;
            break;
        }

        // ── Phase 1 : Analyse parallèle (CPU-bound, sync, rayon) ──
        // Double protection :
        // 1. catch_unwind dans analyse_file_sync (par fichier)
        // 2. catch_unwind autour du batch rayon entier (si un thread crash malgré tout)
        // Si le batch crash → on retente les fichiers un par un (séquentiel)
        let analyses: Vec<(PathBuf, Step)> = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            chunk
                .par_iter()
                .map(|file| {
                    let step = analyse_or_reuse(file, &index, &covers_dir, &covers);
                    (file.clone(), step)
                })
                .collect::<Vec<_>>()
        })) {
            Ok(results) => results,
            Err(_) => {
                tracing::error!("⛔ PANIC batch rayon — fallback séquentiel pour {:?}",
                    chunk.iter().filter_map(|f| f.file_name().map(|n| n.to_string_lossy().to_string())).collect::<Vec<_>>());
                chunk.iter().map(|file| {
                    let step = analyse_or_reuse(file, &index, &covers_dir, &covers);
                    (file.clone(), step)
                }).collect()
            }
        };

        // ── Phase 2 : Écriture DB séquentielle (async, transaction du lot) ──
        // On itère les résultats un par un et on écrit dans la transaction
        // La progression est émise après chaque fichier → UX fluide
        let mut tx = pool_api.begin_with("BEGIN IMMEDIATE").await
            .map_err(|e| format!("Ouverture de la transaction impossible : {}", e))?;

        for (file, step) in analyses {
            processed += 1;

            let file_name = file.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("?")
                .to_string();

            // Rescan : seule la progression de toute la bibliothèque est annoncée. Celle du dossier
            // en plus repartait de zéro à chaque dossier.
            if let Some(p) = progression.as_deref_mut() {
                p.advance(&directory, &file_name);
            } else if last_emit.is_none_or(|t| t.elapsed() >= Duration::from_millis(100)) || processed == total {
                // Le premier et le dernier fichier passent toujours.
                last_emit = Some(Instant::now());
                crate::app::events::emit("import-progress", ImportProgress {
                    library_id,
                    directory: directory.clone(),
                    current: processed,
                    total,
                    percent: (processed * 100).checked_div(total).unwrap_or(0),
                    file_name: file_name.clone(),
                    added: added_items,
                });
            }

            let stored = store_file(
                &mut tx, library_id, &library_dir.id, &file, step, &index, &covers_dir, &covers,
            ).await;
            added_items += stored.added;
            removed_tracks += stored.removed;
            tracks.extend(stored.views);
            skipped.extend(stored.errors.into_iter().map(|e| (file.clone(), e)));
        }

        if removed_tracks > 0 {
            removed_tracks = 0;
            LibraryAlbumRepository::delete_empty(&mut *tx, library_id)
                .await
                .map_err(|e| format!("Suppression des albums vides impossible : {}", e))?;
            crate::service::library::album_merge::recount_library(&mut tx, library_id).await?;
        }

        tx.commit().await
            .map_err(|e| format!("Validation de la transaction impossible : {}", e))?;
    }

    // Un long fichier resté illisible (dossier injoignable, lecture ratée) : on réessaie au prochain scan.
    let to_retry = recheck.iter().map(Path::new).any(|long| {
        listing.unreadable.iter().any(|dir| long.starts_with(dir)) || skipped.iter().any(|(file, _)| file == long)
    });
    if !cancelled && !to_retry && let Err(e) = SettingsRepository::set(pool_api, &recheck_key, "1").await {
        tracing::warn!("📁 Recherche des feuilles CUE intégrées non notée : {e}");
    }

    let elapsed = start.elapsed();
    tracing::info!(
        "✅ Import terminé : {} fichiers en {:.2}s ({:.0} fichiers/sec)\
         {}",
        tracks.len(),
        elapsed.as_secs_f64(),
        tracks.len() as f64 / elapsed.as_secs_f64().max(0.001),
        if skipped.is_empty() {
            String::new()
        } else {
            format!(" — {} fichier(s) ignoré(s)", skipped.len())
        }
    );

    // Mettre à jour les stats du dossier importé (une image SACD compte une fois, pas
    // une fois par piste ; celles d'une feuille CUE se partagent la taille du fichier)
    let mut counted: HashSet<&str> = HashSet::new();
    let total_size: i64 = tracks.iter()
        .filter(|t| !track_path::is_image_track(&t.path) || counted.insert(track_path::fs_path(&t.path)))
        .map(|t| t.size)
        .sum();
    if let Err(e) = LibraryDirRepository::update_scan_result(
        pool_api, &library_dir.id,
        tracks.len() as i64, total_size,
        if cancelled { "cancelled" } else { "completed" }, None,
    ).await {
        tracing::warn!("📁 Statistiques du dossier {directory} non enregistrées : {e}");
    }


    crate::service::library::scan_finish::finish_scan(pool_api, library_id).await;
    if let Err(e) = found_playlists::record(pool_api, library_id, &directory, listing).await {
        tracing::warn!("🎵 Playlists de {directory} non notées : {e}");
    }
    // Dossier seul : sinon l'analyse de toute la bibliothèque le fait à sa fin.
    if progression.is_none() && !cancelled {
        found_playlists::sort_new(pool_api, library_id).await;
    }

    // Émettre l'événement de fin au frontend
    crate::app::events::emit("import-complete", ImportComplete {
        library_id,
        directory,
        total: tracks.len(),
        cancelled,
        duration_ms: elapsed.as_millis(),
        skipped: skipped.len(),
    });

    Ok(tracks)
}

/// Import d'un fichier seul (après une édition de tags) : même analyse et même
/// écriture que le scan, l'analyse sur un fil bloquant pour ne pas geler le serveur.
pub async fn save_track_to_library(
    ctx: &LibrarySaveContext,
    library_id: i64,
    library_dir_id: Option<String>,
    file: String
) -> Result<TrackListRow, String> {
    let covers_dir = ctx.covers_dir.clone();
    let analysis = tokio::task::spawn_blocking(move || analyse_track_sync(&file, &covers_dir, &FolderCovers::default()))
        .await
        .map_err(|e| e.to_string())??;
    let mut conn = ctx.pool.acquire().await.map_err(|e| format!("Connexion à la base impossible : {}", e))?;
    save_analysed_to_db(&mut conn, library_id, library_dir_id, analysis).await.map(|(row, _)| row)
}
