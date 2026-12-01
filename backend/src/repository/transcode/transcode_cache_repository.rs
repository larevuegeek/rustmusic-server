//! Index du cache des conversions (`transcode_cache`) : une ligne par fichier converti
//! présent dans le dossier du cache.

use crate::entity::transcode::transcode_cache_entry::{TranscodeCacheEntry, TranscodeCacheFile};

/// Une ligne à enregistrer après une conversion.
pub struct NewCacheRow<'a> {
    pub key: &'a str,
    pub track_id: Option<&'a str>,
    pub source_path: &'a str,
    pub format: &'a str,
    pub bitrate: Option<u32>,
    pub size: u64,
}

pub struct TranscodeCacheRepository;

impl TranscodeCacheRepository {

    /// Le fichier d'une clé, s'il est indexé.
    pub async fn find<'e, E>(exec: E, key: &str) -> Result<Option<TranscodeCacheFile>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_as("SELECT key, format, size FROM transcode_cache WHERE key = ?")
            .bind(key)
            .fetch_optional(exec)
            .await
    }

    /// Servi une fois de plus : date de dernier usage et compteur.
    pub async fn touch<'e, E>(exec: E, key: &str) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query(
            r#"
            UPDATE transcode_cache
            SET last_used_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), hits = hits + 1
            WHERE key = ?
            "#,
        )
        .bind(key)
        .execute(exec)
        .await?;

        Ok(())
    }

    /// Enregistre (ou remplace) un fichier tout juste converti, compté comme servi une fois.
    pub async fn insert<'e, E>(exec: E, row: &NewCacheRow<'_>) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query(
            r#"
            INSERT OR REPLACE INTO transcode_cache (key, track_id, source_path, format, bitrate, size, hits)
            VALUES (?, ?, ?, ?, ?, ?, 1)
            "#,
        )
        .bind(row.key)
        .bind(row.track_id)
        .bind(row.source_path)
        .bind(row.format)
        .bind(row.bitrate.map(i64::from))
        .bind(row.size as i64)
        .execute(exec)
        .await?;

        Ok(())
    }

    pub async fn delete<'e, E>(exec: E, key: &str) -> Result<bool, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        let done = sqlx::query("DELETE FROM transcode_cache WHERE key = ?").bind(key).execute(exec).await?;
        Ok(done.rows_affected() > 0)
    }

    pub async fn delete_all<'e, E>(exec: E) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query("DELETE FROM transcode_cache").execute(exec).await?;
        Ok(())
    }

    /// Tous les fichiers indexés, le moins récemment servi d'abord (ordre de la purge).
    pub async fn least_recently_used<'e, E>(exec: E) -> Result<Vec<TranscodeCacheFile>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_as("SELECT key, format, size FROM transcode_cache ORDER BY last_used_at ASC, created_at ASC, key ASC")
            .fetch_all(exec)
            .await
    }

    /// Taille totale et nombre de fichiers indexés.
    pub async fn usage<'e, E>(exec: E) -> Result<(u64, u64), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        let (bytes, files): (i64, i64) = sqlx::query_as("SELECT COALESCE(SUM(size), 0), COUNT(*) FROM transcode_cache")
            .fetch_one(exec)
            .await?;

        Ok((bytes.max(0) as u64, files.max(0) as u64))
    }

    /// Une page de la liste, le plus récemment servi d'abord, avec le morceau quand il
    /// est connu (sa fiche, sinon les tags lus au scan).
    pub async fn page<'e, E>(exec: E, limit: u32, offset: u32) -> Result<Vec<TranscodeCacheEntry>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_as(
            r#"
            SELECT tc.key, tc.track_id, tc.source_path, tc.format, tc.bitrate, tc.size,
                   tc.created_at, tc.last_used_at, tc.hits,
                   COALESCE(lt.title, lc.title) AS title,
                   COALESCE(a.name, lc.artist) AS artist,
                   COALESCE(la.title, lc.album) AS album
            FROM transcode_cache tc
            LEFT JOIN library_tracks lt ON lt.id = tc.track_id
            LEFT JOIN artists a ON a.id = lt.artist_id
            LEFT JOIN library_albums la ON la.id = lt.library_album_id
            LEFT JOIN library_cache lc ON lc.path = tc.source_path
            ORDER BY tc.last_used_at DESC, tc.key ASC
            LIMIT ? OFFSET ?
            "#,
        )
        .bind(i64::from(limit))
        .bind(i64::from(offset))
        .fetch_all(exec)
        .await
    }
}
