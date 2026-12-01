//! Podcasts et radios du profil actif : un identifiant d'un autre profil est
//! introuvable, comme pour les bibliothèques.

use karbon::error::{AppError, AppResult};
use karbon::http::AppState;

use crate::repository::library::library_access_repository::LibraryAccessRepository;
use crate::security::guard::ActiveProfil;

fn not_found() -> AppError {
    AppError::NotFound("Élément introuvable.".into())
}

fn owned(owner: Option<i64>, profil: &ActiveProfil) -> AppResult<()> {
    if owner != Some(profil.id) {
        return Err(not_found());
    }
    Ok(())
}

pub async fn ensure_podcast(state: &AppState, profil: &ActiveProfil, podcast_id: i64) -> AppResult<()> {
    owned(LibraryAccessRepository::profile_of_podcast(state.db.pool(), podcast_id).await?, profil)
}

pub async fn ensure_episode(state: &AppState, profil: &ActiveProfil, episode_id: i64) -> AppResult<()> {
    owned(LibraryAccessRepository::profile_of_episode(state.db.pool(), episode_id).await?, profil)
}

pub async fn ensure_radio(state: &AppState, profil: &ActiveProfil, radio_id: i64) -> AppResult<()> {
    owned(LibraryAccessRepository::profile_of_radio(state.db.pool(), radio_id).await?, profil)
}
