use crate::entity::playlist::playlist::TrackRefRow;
use crate::{entity::playlist::track_liked::TrackLiked, query::playlist::track_liked_row::TrackLikedRow};

pub struct TrackLikedRepository;

impl TrackLikedRepository {

    pub async fn insert_track_liked<'e, E>(
        exec: E,
        path: &str,
        profile_id: i64,
        library_cache_id: Option<i64>
    ) -> Result<TrackLiked, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {

        let result: TrackLiked = sqlx::query_as::<_, TrackLiked>(
            r#"
            INSERT INTO track_liked (
                path,
                profil_id,
                library_cache_id,
                created_at
            )
            VALUES (?1, ?2, ?3, CURRENT_TIMESTAMP)

            ON CONFLICT(path, profil_id)
            DO NOTHING

            RETURNING *
            "#
        )
        .bind(path)
        .bind(profile_id)
        .bind(library_cache_id)
        .fetch_one(exec)
        .await?;

        Ok(result)

    }


    pub async fn find_all_by_profile<'e, E>(
        exec: E,
        profile_id: i64,
    ) -> Result<Vec<TrackLikedRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        let results = sqlx::query_as::<_, TrackLikedRow>(
            r#"
                SELECT
                tl.id,
                tl.created_at  AS liked_at,
                tl.path,
                lc.id          AS library_cache_id,
                lc.title,
                lc.artist,
                lc.album,
                lc.duration,
                lc.thumbnail_path,
                lc.bits_per_sample,
                lc.audio_format,
                lc.mime_type
                FROM track_liked tl
                LEFT JOIN library_cache lc ON lc.id = tl.library_cache_id
                WHERE profil_id = ?1
                ORDER BY tl.created_at DESC
            "#,
        )
        .bind(profile_id)
        .fetch_all(exec)
        .await?;

        Ok(results)
    }

    pub async fn remove_track_liked<'e, E>(
        exec: E,
        path: &str,
        profile_id: i64
    ) -> Result<u64, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {

        let done = sqlx::query(
                    r#"
                    DELETE FROM track_liked
                    WHERE path = ?1
                    AND profil_id = ?2
                    "#
                )
                .bind(path)
                .bind(profile_id)
                .execute(exec)
                .await?;

        Ok(done.rows_affected())
    }

    /// Titres aimés du profil pour un export, chemin toujours présent (le fichier peut avoir disparu).
    pub async fn track_refs<'e, E>(exec: E, profile_id: i64) -> Result<Vec<TrackRefRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_as(
            "SELECT tl.path, lc.title, lc.artist, lc.album, lc.duration
               FROM track_liked tl
          LEFT JOIN library_cache lc ON lc.id = tl.library_cache_id
              WHERE tl.profil_id = ?
           ORDER BY tl.created_at, tl.id",
        )
        .bind(profile_id)
        .fetch_all(exec)
        .await
    }

    /// Comme `insert_track_liked`, sans erreur si le titre est déjà aimé.
    pub async fn insert_if_absent<'e, E>(exec: E, path: &str, profile_id: i64, library_cache_id: Option<i64>) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query("INSERT OR IGNORE INTO track_liked (profil_id, path, library_cache_id) VALUES (?, ?, ?)")
            .bind(profile_id)
            .bind(path)
            .bind(library_cache_id)
            .execute(exec)
            .await
            .map(|_| ())
    }

}

#[cfg(test)]
mod tests {
    use sqlx::SqlitePool;
    use sqlx::sqlite::SqlitePoolOptions;

    async fn base() -> SqlitePool {
        let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
        for sql in [
            "INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'A'), (2, 'B')",
            "INSERT OR IGNORE INTO library (id, profil_id, name) VALUES (1, 1, 'L1'), (2, 2, 'L2')",
            // Le même fichier dans la bibliothèque de chaque profil.
            "INSERT INTO library_files (id, library_id, path, filename) VALUES ('f1', 1, '/m/a.flac', 'a.flac'), ('f2', 2, '/m/a.flac', 'a.flac')",
            "INSERT INTO library_tracks (id, library_id, file_id, title, title_normalized) VALUES ('t1', 1, 'f1', 'a', 'a'), ('t2', 2, 'f2', 'a', 'a')",
        ] {
            sqlx::query(sql).execute(&pool).await.unwrap();
        }
        pool
    }

    async fn favorite(pool: &SqlitePool, id: &str) -> bool {
        sqlx::query_scalar("SELECT favorite FROM library_tracks WHERE id = ?").bind(id).fetch_one(pool).await.unwrap()
    }

    #[tokio::test]
    async fn a_heart_marks_the_track_of_that_profile_only() {
        let pool = base().await;
        sqlx::query("INSERT INTO track_liked (profil_id, path) VALUES (1, '/m/a.flac')").execute(&pool).await.unwrap();
        assert!(favorite(&pool, "t1").await);
        assert!(!favorite(&pool, "t2").await, "l'autre profil n'a rien aimé");

        sqlx::query("DELETE FROM track_liked WHERE profil_id = 1").execute(&pool).await.unwrap();
        assert!(!favorite(&pool, "t1").await);
    }

    #[tokio::test]
    async fn the_heart_follows_rescans_and_moves() {
        let pool = base().await;
        sqlx::query("INSERT INTO track_liked (profil_id, path) VALUES (1, '/m/a.flac')").execute(&pool).await.unwrap();

        // Piste recréée par un rescan : toujours aimée.
        sqlx::query("DELETE FROM library_tracks WHERE id = 't1'").execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO library_tracks (id, library_id, file_id, title, title_normalized) VALUES ('t3', 1, 'f1', 'a', 'a')").execute(&pool).await.unwrap();
        assert!(favorite(&pool, "t3").await);

        // Fichier déplacé, coup de cœur déplacé avec lui (dans cet ordre ou l'autre).
        sqlx::query("UPDATE library_files SET path = '/m/b.flac' WHERE id = 'f1'").execute(&pool).await.unwrap();
        assert!(!favorite(&pool, "t3").await);
        sqlx::query("UPDATE track_liked SET path = '/m/b.flac' WHERE profil_id = 1").execute(&pool).await.unwrap();
        assert!(favorite(&pool, "t3").await);
    }
}
