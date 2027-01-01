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
            "WITH {GENRE_NAMES},
             per_k AS (SELECT k, COUNT(*) AS cnt FROM tagged GROUP BY k ORDER BY cnt DESC, k LIMIT 10)
             SELECT n.name, p.cnt FROM per_k p
             JOIN names n ON n.k = p.k
             ORDER BY p.cnt DESC, p.k"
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

                   SELECT lta.artist_id, lta.library_track_id
                   FROM library_track_artists lta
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
                COALESCE(a.name, '') AS artist,
                lt.play_count,
                lc.thumbnail_path
               FROM library_tracks lt
               LEFT JOIN artists a ON a.id = lt.artist_id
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

    /// Deux albums de deux titres : « a » par Ana (jazz), « b » par Bo (rock).
    async fn library() -> SqlitePool {
        let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
        for sql in [
            "INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'T')",
            "INSERT OR IGNORE INTO library (id, profil_id, name) VALUES (1, 1, 'L')",
            "INSERT INTO artists (id, name, name_normalized, sort_name) VALUES ('a', 'Ana', 'ana', 'Ana'), ('b', 'Bo', 'bo', 'Bo')",
            "INSERT INTO library_albums (id, library_id, artist_id, title, title_normalized, album_dir) VALUES ('a', 1, 'a', 'A', 'a', '/a'), ('b', 1, 'b', 'B', 'b', '/b'), ('vide', 1, 'b', 'C', 'c', '/c')",
        ] {
            sqlx::query(sql).execute(&pool).await.unwrap();
        }
        for (i, (album, genre, bits, plays)) in [("a", "Jazz", 16, 2), ("a", "Jazz", 24, 0), ("b", "Rock", 16, 7), ("b", "Rock", 16, 0)].into_iter().enumerate() {
            let i = i as i64 + 1;
            sqlx::query("INSERT INTO library_cache (id, path, genre, audio_format, bits_per_sample, sample_rate, bitrate) VALUES (?, '/' || ?, ?, 'FLAC', ?, 44100, 900)")
                .bind(i).bind(i).bind(genre).bind(bits).execute(&pool).await.unwrap();
            sqlx::query("INSERT INTO library_files (id, library_id, cache_id, path, filename, extension, size, status) VALUES ('f' || ?1, 1, ?1, '/' || ?1, 'x', 'flac', 10, 'ok')").bind(i).execute(&pool).await.unwrap();
            sqlx::query("INSERT INTO library_tracks (id, library_id, file_id, cache_id, artist_id, library_album_id, title, title_normalized, duration, play_count) VALUES ('t' || ?1, 1, 'f' || ?1, ?1, ?2, ?2, 'Titre ' || ?1, 'x', 100, ?3)")
                .bind(i).bind(album).bind(plays).execute(&pool).await.unwrap();
        }
        pool
    }

    #[tokio::test]
    async fn the_most_played_tracks_come_with_their_artist() {
        let pool = library().await;
        let top = LibraryStatsRepository::get_top_played(&pool, 1).await;
        let top: Vec<_> = top.iter().map(|(title, artist, plays, _)| (title.as_str(), artist.as_str(), *plays)).collect();
        assert_eq!(top, [("Titre 3", "Bo", 7), ("Titre 1", "Ana", 2)]);
    }

    /// Les totaux de l'accueil ne lisent que l'index, jamais les tags.
    #[tokio::test]
    async fn whole_library_reads_stay_in_the_scan_index() {
        let pool = library().await;
        let plan: Vec<(i64, i64, i64, String)> = sqlx::query_as(
            "EXPLAIN QUERY PLAN SELECT id, library_album_id, cache_id, file_id, artist_id, duration, bitrate, sample_rate, play_count, last_played_at FROM library_tracks WHERE library_id = 1",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert!(plan[0].3.contains("COVERING INDEX idx_lt_scan"), "{plan:?}");
    }

    #[tokio::test]
    async fn albums_and_genres_keep_their_totals() {
        let pool = library().await;
        let albums = crate::repository::library::library_album_repository::LibraryAlbumRepository::find_all_albums_by_library_id(&pool, 1, None).await.unwrap();
        let totals: Vec<_> = albums.iter().map(|a| (a.id.as_str(), a.total_tracks, a.total_duration, a.max_bits)).collect();
        assert_eq!(totals, [("a", 2, 200.0, Some(24)), ("b", 2, 200.0, Some(16)), ("vide", 0, 0.0, None)]);
        assert_eq!(albums[0].qualities.split(';').filter(|q| q.ends_with("|1")).count(), 2, "un titre par qualité");
        let two = |name: &str| (name.to_string(), 2);
        assert_eq!(LibraryStatsRepository::get_top_genres(&pool, 1).await, [two("Jazz"), two("Rock")]);
        assert_eq!(LibraryStatsRepository::get_top_artists(&pool, 1).await.len(), 2);
        assert_eq!(crate::repository::library::library_genre_repository::LibraryGenreRepository::find_mix_genres(&pool, 1, 2, 1).await.unwrap(), [("Jazz".to_string(), 2, 1), ("Rock".to_string(), 2, 1)]);
    }
}
