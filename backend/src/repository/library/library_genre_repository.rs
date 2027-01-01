use sqlx::SqlitePool;

/// Genres des pistes de la bibliothèque (`?` = bibliothèque), un nom par genre sans tenir compte
/// de la casse : l'orthographe la plus fréquente, à égalité celle à majuscule (« Classical »
/// plutôt que « classical »). `LOWER` comme le filtre des morceaux, sinon une carte n'ouvrirait
/// pas ce qu'elle annonce.
///
/// `CROSS JOIN` impose l'ordre : les pistes par `idx_lt_scan`, puis leur fiche par la clé.
pub(crate) const GENRE_NAMES: &str = "
    tagged AS MATERIALIZED (
        SELECT lc.genre AS genre, LOWER(lc.genre) AS k, lt.id AS track_id, lt.library_album_id AS album_id,
               lt.artist_id AS artist_id, lt.last_played_at AS last_played_at
        FROM library_tracks lt
        CROSS JOIN library_cache lc ON lc.id = lt.cache_id
        WHERE lt.library_id = ? AND lc.genre IS NOT NULL AND lc.genre != ''
    ),
    names AS (
        SELECT k, genre AS name FROM (
            SELECT k, genre, ROW_NUMBER() OVER (PARTITION BY k ORDER BY COUNT(*) DESC, genre) AS r
            FROM tagged GROUP BY k, genre
        ) WHERE r = 1
    )";

pub struct LibraryGenreRepository;

/// Les titres retenus par une condition des filtres de la page Genres (alias `lt`, `lc`,
/// `la`), en sous-requête : les noms des genres restent ceux de toute la bibliothèque.
fn kept_tracks(library_id: i64, condition: &str) -> String {
    format!(
        "SELECT lt.id FROM library_tracks lt
         INNER JOIN library_cache lc ON lc.id = lt.cache_id
         LEFT JOIN library_albums la ON la.id = lt.library_album_id
         WHERE lt.library_id = {library_id} AND ({condition})"
    )
}

impl LibraryGenreRepository {
    /// Récupère tous les genres d'une bibliothèque avec stats (albums, titres, dernière écoute).
    /// `condition` (filtres de la page Genres, SQL construit par le service) : seuls ses titres
    /// comptent, et un genre sans titre retenu disparaît.
    pub async fn find_all_genres(
        pool: &SqlitePool,
        library_id: i64,
        condition: Option<&str>,
    ) -> Result<Vec<(String, i64, i64, Option<String>)>, sqlx::Error> {
        let kept = condition.map(|c| format!("WHERE g.track_id IN ({})", kept_tracks(library_id, c))).unwrap_or_default();
        sqlx::query_as::<_, (String, i64, i64, Option<String>)>(sqlx::AssertSqlSafe(format!(
            "WITH {GENRE_NAMES}
             SELECT n.name,
                    COUNT(DISTINCT la.id) AS total_albums,
                    COUNT(DISTINCT g.track_id) AS total_tracks,
                    MAX(g.last_played_at) AS last_played_at
             FROM tagged g
             JOIN names n ON n.k = g.k
             LEFT JOIN library_albums la ON la.id = g.album_id
             {kept}
             GROUP BY g.k
             ORDER BY total_tracks DESC"
        )))
        .bind(library_id)
        .fetch_all(pool)
        .await
    }

    /// Les 4 premières pochettes de chaque genre, en une requête (genre en minuscules, pochette).
    /// Avec `condition`, celles des albums qui ont un titre retenu dans le genre.
    pub async fn find_all_covers(pool: &SqlitePool, library_id: i64, condition: Option<&str>) -> Vec<(String, String)> {
        if let Some(c) = condition {
            return sqlx::query_as::<_, (String, String)>(sqlx::AssertSqlSafe(format!(
                "SELECT k, cover_url FROM (
                    SELECT k, cover_url, ROW_NUMBER() OVER (PARTITION BY k ORDER BY premier) AS rang
                    FROM (
                        SELECT LOWER(lc.genre) AS k, la.cover_url, MIN(la.rowid) AS premier
                        FROM library_tracks lt
                        INNER JOIN library_cache lc ON lc.id = lt.cache_id
                        INNER JOIN library_albums la ON la.id = lt.library_album_id
                        WHERE lt.library_id = ? AND lc.genre IS NOT NULL AND lc.genre != ''
                          AND la.cover_url IS NOT NULL AND la.cover_url != '' AND ({c})
                        GROUP BY LOWER(lc.genre), la.cover_url
                    )
                )
                WHERE rang <= 4
                ORDER BY k, rang"
            )))
            .bind(library_id)
            .fetch_all(pool)
            .await
            .unwrap_or_default();
        }
        sqlx::query_as::<_, (String, String)>(
            r#"
            SELECT k, cover_url FROM (
                SELECT k, cover_url, ROW_NUMBER() OVER (PARTITION BY k ORDER BY premier) AS rang
                FROM (
                    SELECT LOWER(genre) AS k, cover_url, MIN(rowid) AS premier
                    FROM library_albums
                    WHERE library_id = ? AND genre IS NOT NULL AND cover_url IS NOT NULL AND cover_url != ''
                    GROUP BY LOWER(genre), cover_url
                )
            )
            WHERE rang <= 4
            ORDER BY k, rang
            "#,
        )
        .bind(library_id)
        .fetch_all(pool)
        .await
        .unwrap_or_default()
    }

    /// Les trois artistes les plus présents de chaque genre (genre en minuscules, artiste),
    /// parmi les titres retenus par `condition` s'il y en a une.
    pub async fn find_top_artists(pool: &SqlitePool, library_id: i64, condition: Option<&str>) -> Vec<(String, String)> {
        let condition = condition.unwrap_or("1");
        sqlx::query_as::<_, (String, String)>(sqlx::AssertSqlSafe(format!(
            r#"
            SELECT k, name FROM (
                SELECT LOWER(lc.genre) AS k, a.name AS name,
                       ROW_NUMBER() OVER (PARTITION BY LOWER(lc.genre) ORDER BY COUNT(*) DESC, a.name) AS rang
                FROM library_tracks lt
                JOIN library_cache lc ON lc.id = lt.cache_id
                JOIN artists a ON a.id = lt.artist_id
                LEFT JOIN library_albums la ON la.id = lt.library_album_id
                WHERE lt.library_id = ? AND lc.genre IS NOT NULL AND lc.genre != '' AND ({condition})
                GROUP BY LOWER(lc.genre), a.id
            )
            WHERE rang <= 3
            ORDER BY k, rang
            "#,
        )))
        .bind(library_id)
        .fetch_all(pool)
        .await
        .unwrap_or_default()
    }
    /// Décennies, rangs de qualité et formats présents dans chaque genre, avec leur nombre de
    /// titres : (genre en minuscules, décennie, rang, format, titres). L'année est celle de
    /// l'album, sinon celle du fichier.
    pub async fn find_genre_facets(pool: &SqlitePool, library_id: i64) -> Vec<(String, Option<i64>, Option<i64>, Option<String>, i64)> {
        let rank = crate::repository::library::library_album_repository::LibraryAlbumRepository::TRACK_QUALITY_RANK;
        sqlx::query_as::<_, (String, Option<i64>, Option<i64>, Option<String>, i64)>(sqlx::AssertSqlSafe(format!(
            "SELECT LOWER(lc.genre) AS k,
                    (COALESCE(la.year, CAST(substr(lc.year, 1, 4) AS INTEGER)) / 10) * 10 AS decade,
                    {rank} AS rank,
                    UPPER(NULLIF(lc.audio_format, '')) AS format,
                    COUNT(*) AS tracks
             FROM library_tracks lt
             INNER JOIN library_cache lc ON lc.id = lt.cache_id
             LEFT JOIN library_albums la ON la.id = lt.library_album_id
             WHERE lt.library_id = ? AND lc.genre IS NOT NULL AND lc.genre != ''
             GROUP BY 1, 2, 3, 4"
        )))
        .bind(library_id)
        .fetch_all(pool)
        .await
        .unwrap_or_default()
    }

    /// Genres assez fournis pour un mix : (genre, titres, artistes), les plus fournis d'abord.
    pub async fn find_mix_genres(pool: &SqlitePool, library_id: i64, min_tracks: i64, min_artists: i64) -> Result<Vec<(String, i64, i64)>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "WITH {GENRE_NAMES},
             per_k AS (
                 SELECT k, COUNT(*) AS c, COUNT(DISTINCT artist_id) AS artists
                 FROM tagged GROUP BY k HAVING c >= ? AND artists >= ?
             )
             SELECT n.name, p.c, p.artists FROM per_k p
             JOIN names n ON n.k = p.k
             ORDER BY p.c DESC, p.k"
        )))
        .bind(library_id)
        .bind(min_tracks)
        .bind(min_artists)
        .fetch_all(pool)
        .await
    }

}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repository::library::library_track_repository::LibraryTrackRepository;
    use crate::utils::string::string::SearchPattern;
    use sqlx::sqlite::SqlitePoolOptions;

    /// « Classical » et « classical » : une seule carte, qui ouvre tous les morceaux (signalement GitHub).
    #[tokio::test]
    async fn genres_differing_by_case_make_one_card() {
        let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
        sqlx::query("INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'T')").execute(&pool).await.unwrap();
        sqlx::query("INSERT OR IGNORE INTO library (id, profil_id, name) VALUES (1, 1, 'L')").execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO artists (id, name, name_normalized, sort_name) VALUES ('a1', 'Bach', 'bach', 'Bach')").execute(&pool).await.unwrap();
        for (n, genre) in [(1, "Classical"), (2, "Classical"), (3, "classical"), (4, "Jazz")] {
            let path = format!("S:/m/{n}.flac");
            sqlx::query("INSERT INTO library_cache (id, path, genre, duration) VALUES (?, ?, ?, 200)").bind(n).bind(&path).bind(genre).execute(&pool).await.unwrap();
            sqlx::query("INSERT INTO library_files (id, library_id, cache_id, path, filename, extension, size, status) VALUES (?, 1, ?, ?, 'x.flac', 'flac', 1, 'ok')")
                .bind(format!("f{n}")).bind(n).bind(&path).execute(&pool).await.unwrap();
            sqlx::query("INSERT INTO library_tracks (id, library_id, file_id, cache_id, artist_id, title, title_normalized, duration) VALUES (?, 1, ?, ?, 'a1', 't', 't', 200)")
                .bind(format!("t{n}")).bind(format!("f{n}")).bind(n).execute(&pool).await.unwrap();
        }

        let genres = LibraryGenreRepository::find_all_genres(&pool, 1, None).await.unwrap();
        let names: Vec<(&str, i64)> = genres.iter().map(|g| (g.0.as_str(), g.2)).collect();
        // L'orthographe la plus fréquente donne le nom ; le compte réunit les deux.
        assert_eq!(names, [("Classical", 3), ("Jazz", 1)]);
        assert_eq!(LibraryTrackRepository::find_tracks_by_genre(&pool, 1, "Classical").await.unwrap().len(), 3);

        let mix = LibraryGenreRepository::find_mix_genres(&pool, 1, 1, 1).await.unwrap();
        assert_eq!(mix.iter().map(|m| m.0.as_str()).collect::<Vec<_>>(), ["Classical", "Jazz"]);
        let top = crate::repository::library::library_stats_repository::LibraryStatsRepository::get_top_genres(&pool, 1).await;
        assert_eq!(top, [("Classical".to_string(), 3), ("Jazz".to_string(), 1)]);
        assert_eq!(crate::repository::library::library_stats_repository::LibraryStatsRepository::count_genres(&pool, 1).await, 2);

        // Filtres de la page Genres : décennies et rangs de qualité de chaque genre.
        for (n, year, format, bits, bitrate) in [(1, "1994", "FLAC", 24, 0), (2, "2003", "FLAC", 16, 0), (3, "2003-05-01", "MP3", 0, 320)] {
            sqlx::query("UPDATE library_cache SET year = ?, audio_format = ?, bits_per_sample = ?, bitrate = ? WHERE id = ?")
                .bind(year).bind(format).bind(bits).bind(bitrate).bind(n).execute(&pool).await.unwrap();
        }
        let mut rows = LibraryGenreRepository::find_genre_facets(&pool, 1).await;
        rows.sort();
        assert_eq!(rows, [
            ("classical".to_string(), Some(1990), Some(5), Some("FLAC".to_string()), 1),
            ("classical".to_string(), Some(2000), Some(3), Some("MP3".to_string()), 1),
            ("classical".to_string(), Some(2000), Some(4), Some("FLAC".to_string()), 1),
            ("jazz".to_string(), None, None, None, 1),
        ]);

        // Filtres de la page : chaque filtre choisi doit passer ; Jazz (sans année ni format) disparaît.
        use crate::service::library::genre_mix::GenreFilter;
        let kept = |decades: &str, tiers: &str, formats: &str| {
            let f = GenreFilter::parse(Some(decades), Some(tiers), Some(formats));
            let pool = pool.clone();
            async move {
                LibraryGenreRepository::find_all_genres(&pool, 1, f.condition().as_deref()).await.unwrap()
                    .into_iter().map(|g| (g.0, g.2)).collect::<Vec<_>>()
            }
        };
        assert_eq!(kept("2000", "", "flac").await, [("Classical".to_string(), 1)]);
        assert_eq!(kept("1990,2000", "hires,high", "").await, [("Classical".to_string(), 2)]);
        assert_eq!(kept("0", "", "").await, []);
        assert_eq!(kept("", "", "").await.len(), 2);

        // Panneau de l'onglet Morceaux : combinaisons de tous les titres, genre tel qu'écrit,
        // avant 1960 sous 0, aimé et sans pochette.
        sqlx::query("UPDATE library_cache SET year = '1955', thumbnail_path = 'x.jpg' WHERE id = 4").execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO track_liked (profil_id, path) VALUES (1, 'S:/m/1.flac')").execute(&pool).await.unwrap();
        let mut combos: Vec<_> = LibraryTrackRepository::find_track_combos(&pool, 1, None).await.unwrap()
            .into_iter().map(|c| (c.genre, c.decade, c.rank, c.format, c.favorite, c.no_cover, c.tracks)).collect();
        combos.sort();
        assert_eq!(combos, [
            (Some("Classical".to_string()), Some(1990), Some(5), Some("FLAC".to_string()), Some(true), Some(true), 1),
            (Some("Classical".to_string()), Some(2000), Some(4), Some("FLAC".to_string()), Some(false), Some(true), 1),
            (Some("Jazz".to_string()), Some(0), None, None, Some(false), Some(false), 1),
            (Some("classical".to_string()), Some(2000), Some(3), Some("MP3".to_string()), Some(false), Some(true), 1),
        ]);
        assert_eq!(LibraryTrackRepository::find_track_combos(&pool, 1, Some("zzz")).await.unwrap().len(), 0);

        // Vue Artistes : les titres de Bach, par combinaison.
        let mut artist = crate::repository::library::library_artist_repository::LibraryArtistRepository::find_artist_combos(&pool, 1).await.unwrap();
        artist.sort();
        assert_eq!(artist.len(), 4);
        assert!(artist.iter().all(|r| r.0 == "a1" && r.5 == 1));
        assert_eq!(artist[0].1.as_deref(), Some("Classical"));
    }

    /// La recherche donne de quoi ouvrir l'artiste, l'album et l'année d'un morceau ou d'un album.
    #[tokio::test]
    async fn search_results_carry_their_links() {
        let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
        sqlx::query("INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'T')").execute(&pool).await.unwrap();
        sqlx::query("INSERT OR IGNORE INTO library (id, profil_id, name) VALUES (1, 1, 'L')").execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO artists (id, name, name_normalized, sort_name) VALUES ('a1', 'Daft Punk', 'daft punk', 'Daft Punk')").execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO library_artists (id, library_id, artist_id) VALUES ('la1', 1, 'a1')").execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO library_albums (id, library_id, artist_id, title, title_normalized, year) VALUES ('al1', 1, 'a1', 'Discovery', 'discovery', 2001)").execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO library_cache (id, path, duration, year) VALUES (1, 'S:/m/1.flac', 320, '2000-12-01')").execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO library_files (id, library_id, cache_id, path, filename, extension, size, status) VALUES ('f1', 1, 1, 'S:/m/1.flac', '1.flac', 'flac', 1, 'ok')").execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO library_tracks (id, library_id, file_id, cache_id, artist_id, library_album_id, title, title_normalized, duration) VALUES ('t1', 1, 'f1', 1, 'a1', 'al1', 'One More Time', 'one more time', 320)")
            .execute(&pool).await.unwrap();

        let tracks = LibraryTrackRepository::search(&pool, &SearchPattern::new("one"), 10, 1).await.unwrap();
        let t = &tracks[0];
        assert_eq!((t.artist_id.as_deref(), t.artist.as_deref(), t.album_id.as_deref(), t.album.as_deref(), t.year), (Some("la1"), Some("Daft Punk"), Some("al1"), Some("Discovery"), Some(2001)));

        let albums = crate::repository::library::library_album_repository::LibraryAlbumRepository::search(&pool, &SearchPattern::new("disc"), 10, 1).await.unwrap();
        let a = &albums[0];
        assert_eq!((a.artist_id.as_deref(), a.artist.as_deref(), a.year, a.album_id.as_deref()), (Some("la1"), Some("Daft Punk"), Some(2001), None));

        // Les artistes n'ont pas ces liens : les champs restent vides.
        let artists = crate::repository::artist::artist_repository::ArtistRepository::search(&pool, &SearchPattern::new("daft"), 10, 1).await.unwrap();
        assert_eq!((artists.len(), artists[0].album_id.as_deref(), artists[0].year), (1, None, None));
    }
}
