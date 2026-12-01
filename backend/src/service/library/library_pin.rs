use sqlx::SqlitePool;

use crate::entity::library::library_pin::LibraryPinView;
use crate::repository::library::library_pin_repository::LibraryPinRepository;

pub async fn get_library_pins(
    pool: &SqlitePool,
    library_id: i64,
) -> Result<Vec<LibraryPinView>, String> {
    LibraryPinRepository::find_by_library_id(pool, library_id)
        .await
        .map_err(|e| format!("Lecture des épingles impossible : {}", e))
}

pub async fn pin_album(
    pool: &SqlitePool,
    library_id: i64,
    album_id: String,
) -> Result<(), String> {
    // Sans ce contrôle, un id d'une autre bibliothèque s'épinglerait ici sans erreur.
    let present = LibraryPinRepository::album_in_library(pool, library_id, &album_id)
        .await
        .map_err(|e| format!("Vérification de l'album impossible : {}", e))?;
    if !present {
        return Err(format!("Album {} absent de la bibliothèque {}", album_id, library_id));
    }

    LibraryPinRepository::pin_album(pool, library_id, &album_id)
        .await
        .map_err(|e| format!("Épinglage de l'album impossible : {}", e))
}

pub async fn unpin_album(
    pool: &SqlitePool,
    library_id: i64,
    album_id: String,
) -> Result<(), String> {
    LibraryPinRepository::unpin_album(pool, library_id, &album_id)
        .await
        .map_err(|e| format!("Désépinglage de l'album impossible : {}", e))
}

pub async fn pin_artist(
    pool: &SqlitePool,
    library_id: i64,
    artist_id: String,
) -> Result<(), String> {
    // Les artistes sont communs à toutes les bibliothèques : on vérifie le lien.
    let present = LibraryPinRepository::artist_in_library(pool, library_id, &artist_id)
        .await
        .map_err(|e| format!("Vérification de l'artiste impossible : {}", e))?;
    if !present {
        return Err(format!("Artiste {} absent de la bibliothèque {}", artist_id, library_id));
    }

    LibraryPinRepository::pin_artist(pool, library_id, &artist_id)
        .await
        .map_err(|e| format!("Épinglage de l'artiste impossible : {}", e))
}

pub async fn unpin_artist(
    pool: &SqlitePool,
    library_id: i64,
    artist_id: String,
) -> Result<(), String> {
    LibraryPinRepository::unpin_artist(pool, library_id, &artist_id)
        .await
        .map_err(|e| format!("Désépinglage de l'artiste impossible : {}", e))
}
