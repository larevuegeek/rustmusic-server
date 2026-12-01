//! Bibliothèques d'un profil : création, retrait, renommage, bibliothèque par défaut, et leurs dossiers.

use sqlx::SqlitePool;

use crate::entity::library::library::{Library, LibraryCreate};
use crate::repository::library::library_dirs_repository::LibraryDirRepository;
use crate::repository::library::library_repository::LibraryRepository;
use crate::utils::http::command_reply::CommandError;

pub async fn create_library(
    pool: &SqlitePool, 
    payload: LibraryCreate
) -> Result<Library, String> {

    let library: Library = match LibraryRepository::insert_library(pool, &payload).await {
        Ok(library) => library,
        Err(e) => return Err(format!("Enregistrement de la bibliothèque impossible : {}", e))
    };

    // La toute première bibliothèque d'un profil devient sa bibliothèque par
    // défaut : demander à l'utilisateur de désigner la seule qu'il possède
    // n'aurait aucun sens. Sans effet si le profil en a déjà une.
    if let Err(e) = LibraryRepository::ensure_default(pool, library.profile_id).await {
        tracing::warn!("📚 Bibliothèque par défaut du profil {} non désignée : {e}", library.profile_id);
    }

    // Relecture : la promotion vient peut-être de changer `is_default`, et
    // l'interface s'appuie dessus pour afficher le repère.
    Ok(LibraryRepository::find_library_by_id(pool, library.id)
        .await
        .unwrap_or(library))
}

pub async fn remove_library(
    pool: &SqlitePool,
    library_id: i64
) -> Result<(), String> {

    // Le profil est lu AVANT la suppression : après, la ligne n'existe plus et
    // on ne saurait plus à qui redonner un défaut.
    let profile_id = LibraryRepository::find_library_by_id(pool, library_id)
        .await
        .map(|library| library.profile_id)
        .ok();

    LibraryRepository::remove_library(pool, library_id)
        .await
        .map_err(|e| format!("Retrait de la bibliothèque impossible : {}", e))?;

    // Supprimer la bibliothèque par défaut laisserait le profil sans point
    // d'entrée au démarrage : on en promeut une autre.
    if let Some(profile_id) = profile_id
        && let Err(e) = LibraryRepository::ensure_default(pool, profile_id).await
    {
        tracing::warn!("📚 Nouvelle bibliothèque par défaut du profil {profile_id} non désignée : {e}");
    }

    Ok(())
}

/// Désigne la bibliothèque ouverte au démarrage, pour le profil concerné.
pub async fn set_default_library(
    pool: &SqlitePool,
    library_id: i64
) -> Result<(), String> {

    LibraryRepository::set_default(pool, library_id)
        .await
        .map_err(|e| format!("Choix de la bibliothèque par défaut impossible : {}", e))
}

/// Renomme une bibliothèque ; un nom déjà pris dans le profil est refusé (UNIQUE).
pub async fn rename_library(
    pool: &SqlitePool,
    library_id: i64,
    name: String,
) -> Result<(), CommandError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(CommandError::invalid("name_empty", "Le nom ne peut pas être vide."));
    }
    LibraryRepository::rename(pool, library_id, name)
        .await
        .map_err(|e| format!("Renommage de la bibliothèque impossible : {}", e).into())
}

pub async fn get_library(
    pool: &SqlitePool, 
    library_id: i64
) -> Result<Library, String> {

    let library: Library = match LibraryRepository::find_library_by_id(pool, library_id).await {
        Ok(library) => library,
        Err(e) => return Err(format!("Lecture de la bibliothèque impossible : {}", e))
    };

    Ok(library)
}

pub async fn get_libraries(
    pool: &SqlitePool, 
    profile_id: i64
) -> Result<Vec<Library>, String> {

    let libraries: Vec<Library> = match LibraryRepository::find_libraries_by_profile_id(pool, profile_id).await {
        Ok(libraries) => libraries,
        Err(e) => return Err(format!("Lecture des bibliothèques impossible : {}", e))
    };

    Ok(libraries)
}

/// Date du dernier scan, rendue comme serde rend nos `DateTime<Utc>` : `2026-09-30T12:34:56Z`.
pub async fn get_library_last_scan(
    pool: &SqlitePool,
    library_id: i64,
) -> Result<Option<String>, String> {
    let last_scan = LibraryDirRepository::find_last_scan_at(pool, library_id)
        .await
        .map_err(|e| format!("Lecture de la dernière analyse impossible : {}", e))?;

    Ok(last_scan.map(|d| d.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true)))
}

pub async fn get_library_dirs(
    pool: &SqlitePool,
    library_id: i64,
) -> Result<Vec<crate::entity::library::library_dirs::LibraryDir>, String> {
    LibraryDirRepository::find_all_by_library_id(pool, library_id)
        .await
        .map_err(|e| format!("Lecture des dossiers de la bibliothèque impossible : {}", e))
}

pub async fn remove_library_dir(
    pool: &SqlitePool,
    dir_id: String,
) -> Result<(), String> {
    LibraryDirRepository::delete_library_dir(pool, &dir_id)
        .await
        .map_err(|e| format!("Retrait du dossier de la bibliothèque impossible : {}", e))
}
