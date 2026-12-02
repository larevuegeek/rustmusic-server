use sqlx::SqlitePool;

use crate::repository::library::library_genre_repository::GENRE_NAMES;

pub struct LibraryStatsRepository;

impl LibraryStatsRepository {
    pub async fn get_main_counters(
        pool: &SqlitePool,
        library_id: i64,
    ) -> Result<(i64, f64, i64, f64, i64), sqlx::Error> {
        // Taille : chaque fichier du disque une fois ; les pistes d'une image SACD
        // (`album.iso#sacd:stereo/3`) portent toutes la taille de l'image.
        sqlx::query_as::<_, (i64, f64, i64, f64, i64)>(
            r#"SELECT
                COUNT(*) AS total_tracks,
                CAST(COALESCE(SUM(COALESCE(lt.duration, 0)), 0) AS REAL) AS total_duration,
                (SELECT COALESCE(SUM(size), 0) FROM (
                    SELECT DISTINCT
                        CASE WHEN instr(f.path, '#sacd:') > 0 AND lower(substr(f.path, 1, instr(f.path, '#sacd:') - 1)) LIKE '%.iso'
                             THEN substr(f.path, 1, instr(f.path, '#sacd:') - 1) ELSE f.path END AS disk_path,
                        f.size AS size
                    FROM library_tracks t
                    INNER JOIN library_files f ON f.id = t.file_id
                    WHERE t.library_id = ?1
                )) AS total_size,
                CAST(COALESCE(AVG(NULLIF(lt.bitrate, 0)), 0) AS REAL) AS avg_bitrate,
                COALESCE(SUM(lt.play_count), 0) AS total_play_count
            FROM library_tracks lt
            INNER JOIN library_files lf ON lf.id = lt.file_id
            WHERE lt.library_id = ?1"#,
        )
        .bind(library_id)
        .fetch_one(pool)
        .await
    }

    pub async fn count_albums(pool: &SqlitePool, library_id: i64) -> i64 {
        sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM library_albums WHERE library_id = ?",
        )
        .bind(library_id)
        .fetch_one(pool)
        .await
        .unwrap_or(0)
    }

    /// Les artistes qui ont réellement quelque chose ici. `library_artists`
    /// seule en garde qui n'ont plus ni piste ni album.
    pub async fn count_artists(pool: &SqlitePool, library_id: i64) -> i64 {
        sqlx::query_scalar::<_, i64>(
            // Comptage ensembliste, voir `LibraryRepository`.
            r#"SELECT COUNT(*) FROM (
                   SELECT la.artist_id FROM library_artists la
                   WHERE la.library_id = ?1
                   INTERSECT
                   SELECT artist_id FROM (
                       SELECT lt.artist_id FROM library_tracks lt
                       WHERE lt.library_id = ?1 AND lt.artist_id IS NOT NULL
                       UNION
                       SELECT lta.artist_id FROM library_track_artists lta
                       WHERE lta.library_id = ?1
                       UNION
                       SELECT lb.artist_id FROM library_albums lb
                       WHERE lb.library_id = ?1 AND lb.artist_id IS NOT NULL
                   )
               )"#,
        )
        .bind(library_id)
        .fetch_one(pool)
        .await
        .unwrap_or(0)
    }

    pub async fn count_genres(pool: &SqlitePool, library_id: i64) -> i64 {
        sqlx::query_scalar::<_, i64>(
            r#"SELECT COUNT(DISTINCT LOWER(lc.genre)) FROM library_cache lc
               INNER JOIN library_tracks lt ON lt.cache_id = lc.id
               WHERE lt.library_id = ? AND lc.genre IS NOT NULL AND lc.genre != ''"#,
        )
        .bind(library_id)
        .fetch_one(pool)
        .await
        .unwrap_or(0)
    }

    pub async fn get_format_stats(
        pool: &SqlitePool,
        library_id: i64,
    ) -> Vec<(String, i64)> {
        sqlx::query_as::<_, (String, i64)>(
            r#"SELECT UPPER(COALESCE(lc.audio_format, lf.extension)) AS fmt, COUNT(*) AS cnt
               FROM library_tracks lt
               INNER JOIN library_files lf ON lf.id = lt.file_id
               LEFT JOIN library_cache lc ON lc.id = lt.cache_id
               WHERE lt.library_id = ?
               GROUP BY fmt ORDER BY cnt DESC"#,
        )
        .bind(library_id)
        .fetch_all(pool)
        .await
        .unwrap_or_default()
    }

    pub async fn count_quality_hires(pool: &SqlitePool, library_id: i64) -> i64 {
        sqlx::query_scalar::<_, i64>(
            r#"SELECT COUNT(*) FROM library_tracks lt
               LEFT JOIN library_cache lc ON lc.id = lt.cache_id
               WHERE lt.library_id = ? AND lc.bits_per_sample >= 24"#,
        )
        .bind(library_id)
        .fetch_one(pool)
        .await
        .unwrap_or(0)
    }

    pub async fn count_quality_lossless(pool: &SqlitePool, library_id: i64) -> i64 {
        sqlx::query_scalar::<_, i64>(
            r#"SELECT COUNT(*) FROM library_tracks lt
               LEFT JOIN library_cache lc ON lc.id = lt.cache_id
               WHERE lt.library_id = ? AND lc.bits_per_sample = 16
               AND LOWER(lc.audio_format) IN ('flac', 'wav', 'alac', 'aiff')"#,
        )
        .bind(library_id)
        .fetch_one(pool)
        .await
        .unwrap_or(0)
    }

    pub async fn get_top_genres(pool: &SqlitePool, library_id: i64) -> Vec<(String, i64)> {
        sqlx::query_as::<_, (String, i64)>(sqlx::AssertSqlSafe(format!(
            "WITH {GENRE_NAMES}
             SELECT n.name, COUNT(*) AS cnt FROM tagged g
             JOIN names n ON n.k = g.k
             GROUP BY g.k ORDER BY cnt DESC LIMIT 10"
        )))
        .bind(library_id)
        .fetch_all(pool)
        .await
        .unwrap_or_default()
    }

    pub async fn get_top_artists(pool: &SqlitePool, library_id: i64) -> Vec<(String, i64)> {
        sqlx::query_as::<_, (String, i64)>(
            // Les deux sources : l'artiste porté par la piste, et ceux de la
            // table de liaison, souvent vide.
            r#"SELECT a.name, COUNT(*) AS cnt
               FROM (
                   SELECT lt.artist_id AS artist_id, lt.id AS track_id
                   FROM library_tracks lt
                   WHERE lt.library_id = ?1 AND lt.artist_id IS NOT NULL

                   UNION

                   SELECT lta.artist_id, lt.id
                   FROM library_track_artists lta
                   INNER JOIN library_tracks lt ON lt.id = lta.library_track_id
                   WHERE lta.library_id = ?1
               ) paires
               INNER JOIN artists a ON a.id = paires.artist_id
               GROUP BY a.id ORDER BY cnt DESC LIMIT 10"#,
        )
        .bind(library_id)
        .fetch_all(pool)
        .await
        .unwrap_or_default()
    }

    pub async fn get_top_played(
        pool: &SqlitePool,
        library_id: i64,
    ) -> Vec<(String, String, i64, Option<String>)> {
        sqlx::query_as::<_, (String, String, i64, Option<String>)>(
            r#"SELECT
                COALESCE(lt.title, '') AS title,
                COALESCE(lt.artist, '') AS artist,
                lt.play_count,
                lc.thumbnail_path
               FROM library_tracks lt
               LEFT JOIN library_cache lc ON lc.id = lt.cache_id
               WHERE lt.library_id = ? AND lt.play_count > 0
               ORDER BY lt.play_count DESC LIMIT 10"#,
        )
        .bind(library_id)
        .fetch_all(pool)
        .await
        .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Les pistes d'une image SACD portent toutes sa taille : elle compte une fois.
    #[tokio::test]
    async fn an_image_size_is_counted_once() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
        sqlx::query("INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'T')").execute(&pool).await.unwrap();
        sqlx::query("INSERT OR IGNORE INTO library (id, profil_id, name) VALUES (1, 1, 'L')").execute(&pool).await.unwrap();
        for (n, path, size) in [(1, "/m/d.iso#sacd:stereo/1", 100), (2, "/m/d.iso#sacd:stereo/2", 100), (3, "/m/a.flac", 5), (4, "/m/b.flac", 5)] {
            sqlx::query("INSERT INTO library_files (id, library_id, path, filename, size) VALUES (?, 1, ?, 'x', ?)")
                .bind(format!("f{n}")).bind(path).bind(size).execute(&pool).await.unwrap();
            sqlx::query("INSERT INTO library_tracks (id, library_id, file_id, title, title_normalized, duration, bitrate) VALUES (?, 1, ?, 't', 't', 10.5, 900)")
                .bind(format!("t{n}")).bind(format!("f{n}")).execute(&pool).await.unwrap();
        }
        let (tracks, duration, size, _, _) = LibraryStatsRepository::get_main_counters(&pool, 1).await.unwrap();
        assert_eq!((tracks, duration, size), (4, 42.0, 110));
    }
}
