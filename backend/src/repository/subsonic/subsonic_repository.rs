use serde::Serialize;
use sqlx::SqlitePool;

use crate::query::track::track_list_row::{TRACK_VIEW_FROM, TRACK_VIEW_SELECT, TrackListRow};

/// Accès Subsonic d'un profil.
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct SubsonicCredential {
    pub profil_id: i64,
    pub login: String,
    #[serde(skip_serializing)]
    pub password: String,
    pub created_at: String,
    pub last_used_at: Option<String>,
}

pub struct SubsonicRepository;

impl SubsonicRepository {

    pub async fn find_by_login(pool: &SqlitePool, login: &str) -> Result<Option<SubsonicCredential>, sqlx::Error> {
        sqlx::query_as("SELECT profil_id, login, password, created_at, last_used_at FROM subsonic_credentials WHERE login = ?")
            .bind(login)
            .fetch_optional(pool)
            .await
    }

    pub async fn find_by_profile(pool: &SqlitePool, profile_id: i64) -> Result<Option<SubsonicCredential>, sqlx::Error> {
        sqlx::query_as("SELECT profil_id, login, password, created_at, last_used_at FROM subsonic_credentials WHERE profil_id = ?")
            .bind(profile_id)
            .fetch_optional(pool)
            .await
    }

    pub async fn login_taken(pool: &SqlitePool, login: &str, profile_id: i64) -> Result<bool, sqlx::Error> {
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM subsonic_credentials WHERE login = ? AND profil_id != ?")
            .bind(login)
            .bind(profile_id)
            .fetch_one(pool)
            .await?;
        Ok(count > 0)
    }

    /// Crée ou remplace l'accès du profil (nouveau mot de passe).
    pub async fn upsert(pool: &SqlitePool, profile_id: i64, login: &str, password: &str) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO subsonic_credentials (profil_id, login, password) VALUES (?, ?, ?)
             ON CONFLICT(profil_id) DO UPDATE SET login = excluded.login, password = excluded.password,
             created_at = CURRENT_TIMESTAMP, last_used_at = NULL",
        )
        .bind(profile_id)
        .bind(login)
        .bind(password)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn delete(pool: &SqlitePool, profile_id: i64) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM subsonic_credentials WHERE profil_id = ?").bind(profile_id).execute(pool).await?;
        Ok(())
    }

    pub async fn touch(pool: &SqlitePool, profile_id: i64) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE subsonic_credentials SET last_used_at = CURRENT_TIMESTAMP WHERE profil_id = ?")
            .bind(profile_id)
            .execute(pool)
            .await?;
        Ok(())
    }

    /// Des morceaux par identifiant, dans l'ordre demandé.
    pub async fn tracks_by_ids(pool: &SqlitePool, ids: &[String]) -> Result<Vec<TrackListRow>, sqlx::Error> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let marks = vec!["?"; ids.len()].join(",");
        let sql = format!("{TRACK_VIEW_SELECT} {TRACK_VIEW_FROM} WHERE lt.id IN ({marks})");
        // Seuls des « ? » sont insérés : les identifiants passent par bind
        let mut query = sqlx::query_as::<_, TrackListRow>(sqlx::AssertSqlSafe(sql));
        for id in ids {
            query = query.bind(id);
        }
        let rows = query.fetch_all(pool).await?;
        Ok(ids.iter().filter_map(|id| rows.iter().find(|row| &row.id == id).cloned()).collect())
    }

    /// Écoutes par album d'une bibliothèque : (album, écoutes, dernière écoute).
    pub async fn album_plays(pool: &SqlitePool, library_id: i64) -> Result<Vec<(String, i64, Option<String>)>, sqlx::Error> {
        sqlx::query_as(
            "SELECT library_album_id, SUM(play_count), MAX(last_played_at) FROM library_tracks
             WHERE library_id = ? AND library_album_id IS NOT NULL GROUP BY library_album_id",
        )
        .bind(library_id)
        .fetch_all(pool)
        .await
    }
}
