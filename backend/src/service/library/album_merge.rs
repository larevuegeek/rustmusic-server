//! Compteurs d'une bibliothèque (albums et pistes, par artiste et au total), remis
//! d'aplomb après des suppressions ou des changements d'artiste.

use crate::repository::library::library_artist_repository::LibraryArtistRepository;
use crate::repository::library::library_repository::LibraryRepository;

/// Compteurs d'albums et de pistes d'une bibliothèque, après suppressions et changements d'artiste
/// (aucun déclencheur ne couvre le second cas).
pub(crate) async fn recount_library(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, library_id: i64) -> Result<(), String> {
    LibraryArtistRepository::recount_albums(&mut **tx, library_id)
        .await
        .map_err(|e| format!("Compteur d'albums par artiste : {e}"))?;

    LibraryArtistRepository::recount_tracks(&mut **tx, library_id)
        .await
        .map_err(|e| format!("Compteur de pistes par artiste : {e}"))?;

    LibraryRepository::recount_albums(&mut **tx, library_id)
        .await
        .map_err(|e| format!("Compteur d'albums : {e}"))?;
    Ok(())
}

