//! Commandes du suivi d'écoute (ListenBrainz, Last.fm).
use sqlx::SqlitePool;

use std::path::Path;


use crate::service::scrobble::scrobble_service::{self, ScrobbleStatus, LASTFM, LISTENBRAINZ};

fn db(e: sqlx::Error) -> String {
    e.to_string()
}

pub async fn listenbrainz_connect(pool: &SqlitePool, profile_id: i64, token: String) -> Result<String, String> {
    scrobble_service::connect(pool, profile_id, &token).await
}

pub async fn listenbrainz_disconnect(pool: &SqlitePool, profile_id: i64) -> Result<(), String> {
    scrobble_service::disconnect(pool, profile_id, LISTENBRAINZ).await.map_err(db)
}

pub async fn listenbrainz_status(pool: &SqlitePool, profile_id: i64) -> Result<Option<ScrobbleStatus>, String> {
    scrobble_service::status(pool, profile_id, LISTENBRAINZ).await.map_err(db)
}

pub async fn listenbrainz_set_now_playing(pool: &SqlitePool, profile_id: i64, on: bool) -> Result<(), String> {
    scrobble_service::set_now_playing(pool, profile_id, LISTENBRAINZ, on).await.map_err(db)
}

/// Cette compilation a-t-elle la clé d'API de RustMusic ? Sinon, chacun met la sienne.
pub fn lastfm_has_builtin_key() -> bool {
    crate::core::scrobble::lastfm::builtin().is_some()
}

/// Rend la page Last.fm où autoriser RustMusic ; `api_key` et `api_secret` : la clé personnelle, facultative.
pub async fn lastfm_begin(profile_id: i64, api_key: Option<String>, api_secret: Option<String>) -> Result<String, String> {
    scrobble_service::lastfm_begin(profile_id, api_key.zip(api_secret)).await
}

/// À rappeler tant qu'il rend `None` : l'utilisateur n'a pas encore autorisé.
pub async fn lastfm_finish(pool: &SqlitePool, profile_id: i64) -> Result<Option<String>, String> {
    scrobble_service::lastfm_finish(pool, profile_id).await
}

pub fn lastfm_cancel(profile_id: i64) {
    scrobble_service::lastfm_cancel(profile_id);
}

pub async fn lastfm_disconnect(pool: &SqlitePool, profile_id: i64) -> Result<(), String> {
    scrobble_service::disconnect(pool, profile_id, LASTFM).await.map_err(db)
}

pub async fn lastfm_status(pool: &SqlitePool, profile_id: i64) -> Result<Option<ScrobbleStatus>, String> {
    scrobble_service::status(pool, profile_id, LASTFM).await.map_err(db)
}

pub async fn lastfm_set_now_playing(pool: &SqlitePool, profile_id: i64, on: bool) -> Result<(), String> {
    scrobble_service::set_now_playing(pool, profile_id, LASTFM, on).await.map_err(db)
}

/// Une écoute comptée (moitié du morceau ou 4 min) ; `listened_at` : son début, en secondes Unix.
pub async fn scrobble_listen(pool: &SqlitePool, profile_id: i64, path: String, listened_at: i64) -> Result<(), String> {
    if crate::core::podcast::download::is_episode_path(Path::new(&path)) {
        return Ok(());
    }
    scrobble_service::listen(pool, profile_id, &path, listened_at).await;
    Ok(())
}

/// Le morceau qui commence.
pub async fn scrobble_now_playing(pool: &SqlitePool, profile_id: i64, path: String) -> Result<(), String> {
    if crate::core::podcast::download::is_episode_path(Path::new(&path)) {
        return Ok(());
    }
    scrobble_service::now_playing(pool, profile_id, &path).await;
    Ok(())
}

/// Au lancement : les écoutes restées en attente partent.
pub async fn init(pool: &SqlitePool) {
    scrobble_service::flush_all(pool).await;
}
