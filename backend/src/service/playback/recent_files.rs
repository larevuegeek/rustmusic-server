use sqlx::SqlitePool;


use crate::{query::recent::recent_file_list_row::RecentFileListRow, repository::recent::recent_file_repository::RecentFileRepository};

/// L'historique du profil (chaque profil a le sien).
pub async fn get_recent_files(
    pool: &SqlitePool,
    profile_id: i64,
) -> Result<Vec<RecentFileListRow>, String> {

    let recent_files: Vec<RecentFileListRow> = match RecentFileRepository::get_recent_files(pool, profile_id).await {
        Ok(recent_files) => recent_files,
        Err(e) => return Err(format!("Lecture de l'historique impossible : {}", e))
    };

    Ok(recent_files)
}


pub async fn insert_recent_file(
    pool: &SqlitePool,
    profile_id: i64,
    path: String,
) -> Result<(), String> {
    // Les épisodes de podcast ont leur propre suivi (/api/podcasts/episodes/…) : ils n'arrivent pas ici.
    RecentFileRepository::insert_recent_file(pool, profile_id, path)
        .await
        .map_err(|e| format!("Enregistrement de l'historique impossible : {}", e))?;

    Ok(())
}

pub async fn remove_recent_file(
    pool: &SqlitePool,
    profile_id: i64,
    path: String,
) -> Result<(), String> {

    RecentFileRepository::remove_recent_file(pool, profile_id, path)
        .await
        .map_err(|e| format!("Retrait de l'historique impossible : {}", e))?;

    Ok(())
}

pub async fn clear_recent_files(
    pool: &SqlitePool,
    profile_id: i64,
) -> Result<(), String> {

    RecentFileRepository::clear_recent_files(pool, profile_id)
        .await
        .map_err(|e| format!("Effacement de l'historique impossible : {}", e))?;

    Ok(())
}

/// Mémorise où l'on en est dans le morceau en cours, pour pouvoir reprendre.
pub async fn save_playback_position(
    pool: &SqlitePool,
    profile_id: i64,
    path: String,
    position: f64,
    duration: Option<f64>,
) -> Result<(), String> {
    // La position d'un épisode se garde à part (PUT /api/podcasts/episodes/{id}/position).
    let _ = duration;
    RecentFileRepository::save_position(pool, profile_id, &path, position)
        .await
        .map_err(|e| format!("Position d'écoute : {e}"))
}
