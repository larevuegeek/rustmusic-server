//! Images SACD au rescan : l'ancienne fiche de l'image entière passe à sa première piste,
//! les pistes que l'image n'a plus quittent la bibliothèque.

use crate::repository::library::library_files_repository::LibraryFilesRepository;
use crate::repository::library::track_path_repository::TrackPathRepository;
use crate::service::library::scan_analysis::ScanIndex;

/// Avant d'enregistrer les pistes relues d'une image SACD (`fresh`, leurs chemins) :
/// la fiche de l'image entière laissée par un ancien index (sa première piste seulement)
/// passe à la première piste, notes, écoutes et playlists comprises ; les pistes connues
/// que l'image n'a plus sont retirées. Rend le nombre de pistes retirées.
pub(super) async fn reconcile_image(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    library_id: i64,
    image: &str,
    fresh: &[&str],
    index: &ScanIndex,
) -> Result<usize, String> {
    if let (Some((old_id, _)), Some(first)) = (index.files.get(image), fresh.first()) {
        // Dans un point de sauvegarde : un chemin déjà connu ailleurs (historique) ferait
        // échouer la reprise à mi-chemin ; la vieille fiche est alors simplement retirée.
        let mut savepoint = sqlx::Acquire::begin(&mut **tx).await.map_err(|e| e.to_string())?;
        let followed = !index.files.contains_key(*first) && TrackPathRepository::repoint(&mut savepoint, image, first).await.is_ok();
        if followed {
            savepoint.commit().await.map_err(|e| e.to_string())?;
        } else {
            savepoint.rollback().await.map_err(|e| e.to_string())?;
            LibraryFilesRepository::delete_by_id(&mut **tx, old_id).await.map_err(|e| e.to_string())?;
        }
    }

    let mut removed = 0;
    for (path, id, _) in index.images.get(image).into_iter().flatten() {
        if !fresh.contains(&path.as_str()) {
            LibraryFilesRepository::delete_by_id(&mut **tx, id).await.map_err(|e| e.to_string())?;
            removed += 1;
        }
    }
    if removed > 0 {
        tracing::info!("📀 {removed} piste(s) disparue(s) de l'image {image} (bibliothèque {library_id})");
    }
    Ok(removed)
}
