use std::collections::HashSet;

use sqlx::SqlitePool;

use crate::core::smart_playlist::related_mix::{MixPick, MixSeed, OWN_TRACKS, arrange, genre_scores};
use crate::query::track::track_list_row::{TrackListRow, track_view_sql};
use crate::utils::string::string::json_list as json;

/// Mix tiré autour d'un morceau, d'un album ou d'un artiste.
pub struct LibraryMixRepository;

/// L'année de l'album, sinon celle du fichier.
const YEAR: &str = "COALESCE(la.year, CAST(substr(lc.year, 1, 4) AS INTEGER))";
/// Les titres de la bibliothèque (`?1`) et leur note, d'après celle de leur champ genre (`?2` :
/// `[[genre, note], …]`). Les fichiers des genres d'abord, leurs titres ensuite ; le `+` écarte
/// `idx_lt_scan`, qui relirait toute la bibliothèque pour chaque fichier.
const BY_GENRE: &str = "SELECT lt.id AS id, json_extract(w.value, '$[1]') AS score
   FROM json_each(?2) w
   CROSS JOIN library_cache lc ON lc.genre = json_extract(w.value, '$[0]')
   CROSS JOIN library_tracks lt ON lt.cache_id = lc.id AND +lt.library_id = ?1";
/// Sans genre à comparer : les titres de la même époque (`?3`, à `?6` ans près), tous à égalité.
const BY_ERA: &str = "SELECT lt.id AS id, 0.0 AS score
   FROM library_albums la
   CROSS JOIN library_tracks lt ON lt.library_album_id = la.id
  WHERE la.library_id = ?1 AND la.year BETWEEN ?3 - ?6 AND ?3 + ?6 AND ?2 IS NOT NULL";
/// Années d'écart : la même époque, puis la voisine.
const SAME_ERA: i64 = 5;
const NEAR_ERA: i64 = 10;
/// Ce que l'époque ajoute à la note des genres, qui va de 0 à 1.
const SAME_ERA_BONUS: f64 = 0.3;
const NEAR_ERA_BONUS: f64 = 0.15;
/// Ce qui reste de la note d'un titre entendu dans la semaine.
const HEARD_FACTOR: f64 = 0.5;
/// Titres tirés pour un titre demandé : de quoi varier les artistes.
const DRAWN_PER_TRACK: usize = 6;
/// Derniers titres de la file dont la suite s'inspire, et ceux qu'elle ne redonne pas.
const RECENT: i64 = 10;
const QUEUE_SEEN: usize = 500;

/// Un titre de la file et son rang.
#[derive(sqlx::FromRow)]
struct QueuedPick {
    rank: i64,
    library_id: i64,
    #[sqlx(flatten)]
    pick: MixPick,
}

/// Ce autour de quoi tirer des titres, en listes JSON d'identifiants.
struct Around {
    library_id: i64,
    /// Les titres dont on cherche les proches.
    seeds: String,
    /// Leurs artistes, tirés à part.
    artists: String,
    /// Les titres à ne pas redonner.
    skip: String,
}

fn ids<'a>(picks: impl IntoIterator<Item = &'a MixPick>) -> String {
    json(&picks.into_iter().map(|p| p.id.as_str()).collect::<Vec<_>>())
}

/// Un même titre, sur un album et sur une compilation.
fn song(pick: &MixPick) -> (Option<&str>, &str) {
    (pick.artist_id.as_deref(), &pick.title_normalized)
}

impl LibraryMixRepository {
    /// Au plus `limit` titres, celui de départ en tête ; vide si rien ne lui ressemble.
    pub async fn find_related_mix(pool: &SqlitePool, library_id: i64, seed: &MixSeed, limit: usize) -> Result<Vec<TrackListRow>, sqlx::Error> {
        let seeds = Self::seed_tracks(pool, library_id, seed).await?;
        if seeds.is_empty() {
            return Ok(Vec::new());
        }
        let mut artists: Vec<String> = match seed {
            MixSeed::Artist(id) => vec![id.clone()],
            _ => seeds.iter().filter_map(|s| s.artist_id.clone()).collect(),
        };
        artists.sort();
        artists.dedup();
        let around = Around { library_id, seeds: ids(&seeds), artists: json(&artists), skip: ids(&seeds) };

        // Le titre de départ : le morceau choisi, ou l'un de ceux de l'album ou de l'artiste.
        let first = seeds[0].clone();
        let mut own = Self::tracks_of_artists(pool, library_id, &around.artists, &ids([&first]), limit).await?;
        own.insert(0, first);
        let close = Self::close_tracks(pool, &around, true, limit).await?;
        let picked = arrange(own, close, limit, OWN_TRACKS.min(limit.div_ceil(4)));
        if picked.len() < 2 {
            return Ok(Vec::new());
        }
        Self::rows(pool, &picked).await
    }

    /// La suite d'une file de lecture (`queue` : ses chemins, le titre en cours en dernier) :
    /// des titres proches des derniers, sans ceux qu'elle a déjà. Quand plus rien n'est proche,
    /// toute la bibliothèque ; vide si la file ne vient pas d'une bibliothèque du profil.
    pub async fn find_more_like(pool: &SqlitePool, profile_id: i64, current: Option<i64>, queue: &[String], limit: usize) -> Result<Vec<TrackListRow>, sqlx::Error> {
        let queue = &queue[queue.len().saturating_sub(QUEUE_SEEN)..];
        let queued = Self::queued_tracks(pool, profile_id, current, queue).await?;
        let recent: Vec<&MixPick> = queued.iter().filter(|q| q.rank + RECENT >= queue.len() as i64).map(|q| &q.pick).collect();
        let Some(playing) = recent.first() else { return Ok(Vec::new()) };
        let library_id = queued[0].library_id;
        let around = Around {
            library_id,
            seeds: ids(recent.iter().copied()),
            // Seul l'artiste en cours est à part : les autres derniers restent parmi les titres proches.
            artists: json(playing.artist_id.as_slice()),
            skip: ids(queued.iter().map(|q| &q.pick)),
        };
        // Le même titre sur un autre disque est déjà passé.
        let heard: HashSet<_> = queued.iter().map(|q| song(&q.pick)).collect();
        let is_new = |pick: &MixPick| !heard.contains(&song(pick));

        let mut close = Self::close_tracks(pool, &around, true, limit).await?;
        close.retain(is_new);
        if close.is_empty() {
            close = Self::close_tracks(pool, &around, false, limit).await?;
            close.retain(is_new);
        }
        let mut own = Self::tracks_of_artists(pool, library_id, &around.artists, &around.skip, limit).await?;
        own.retain(is_new);
        let mut picked = arrange(own, close, limit, limit / 4);
        if picked.is_empty() {
            // Sans les titres de la file ; s'il ne reste rien, sans les derniers ; sinon sans celui en cours.
            let skips = [around.skip, around.seeds, ids([*playing])];
            picked = arrange(Vec::new(), Self::any_tracks(pool, library_id, &skips, limit).await?, limit, 0);
        }
        Self::rows(pool, &picked).await
    }

    /// Les titres de la file, le dernier d'abord, pris dans une seule bibliothèque du profil :
    /// celle du dernier titre, `current` s'il est dans plusieurs.
    async fn queued_tracks(pool: &SqlitePool, profile_id: i64, current: Option<i64>, queue: &[String]) -> Result<Vec<QueuedPick>, sqlx::Error> {
        let mut queued: Vec<QueuedPick> = sqlx::query_as(
            "SELECT q.key AS rank, lt.library_id, lt.id, lt.artist_id, lt.title_normalized
               FROM json_each(?1) q
               CROSS JOIN library_files f ON f.path = q.value
               CROSS JOIN library_tracks lt ON lt.file_id = f.id
               JOIN library l ON l.id = lt.library_id AND l.profil_id = ?2
              ORDER BY q.key DESC, lt.library_id IS NOT ?3",
        )
        .bind(json(queue))
        .bind(profile_id)
        .bind(current)
        .fetch_all(pool)
        .await?;
        if let Some(library_id) = queued.first().map(|q| q.library_id) {
            queued.retain(|q| q.library_id == library_id);
        }
        Ok(queued)
    }

    /// Les fiches de ces titres, dans leur ordre.
    async fn rows(pool: &SqlitePool, picked: &[String]) -> Result<Vec<TrackListRow>, sqlx::Error> {
        let sql = track_view_sql("WHERE lt.id IN (SELECT value FROM json_each(?))");
        let mut rows = sqlx::query_as::<_, TrackListRow>(sql).bind(json(picked)).fetch_all(pool).await?;
        rows.sort_by_key(|r| picked.iter().position(|id| *id == r.id));
        Ok(rows)
    }

    /// Des titres au hasard, sans ceux de la première liste de `skips` qui en laisse ; le tirage
    /// se fait dans l'index.
    async fn any_tracks(pool: &SqlitePool, library_id: i64, skips: &[String], limit: usize) -> Result<Vec<MixPick>, sqlx::Error> {
        for skip in skips {
            let drawn: Vec<MixPick> = sqlx::query_as(
                "WITH drawn AS MATERIALIZED (
                     SELECT id FROM library_tracks
                      WHERE library_id = ? AND id NOT IN (SELECT value FROM json_each(?))
                      ORDER BY RANDOM() LIMIT ?)
                 SELECT lt.id, lt.artist_id, lt.title_normalized FROM drawn CROSS JOIN library_tracks lt ON lt.id = drawn.id",
            )
            .bind(library_id)
            .bind(skip)
            .bind((limit * DRAWN_PER_TRACK) as i64)
            .fetch_all(pool)
            .await?;
            if !drawn.is_empty() {
                return Ok(drawn);
            }
        }
        Ok(Vec::new())
    }

    /// Les titres de départ, dans un ordre tiré au hasard.
    async fn seed_tracks(pool: &SqlitePool, library_id: i64, seed: &MixSeed) -> Result<Vec<MixPick>, sqlx::Error> {
        let (ids, value) = match seed {
            MixSeed::Track(id) => ("SELECT value FROM json_each(?2)", json(std::slice::from_ref(id))),
            MixSeed::Album(cards) => ("SELECT id FROM library_tracks WHERE library_album_id IN (SELECT value FROM json_each(?2))", json(cards)),
            MixSeed::Artist(id) => (
                "SELECT id FROM library_tracks WHERE artist_id IN (SELECT value FROM json_each(?2))
                 UNION SELECT library_track_id FROM library_track_artists WHERE artist_id IN (SELECT value FROM json_each(?2))",
                json(std::slice::from_ref(id)),
            ),
        };
        let sql = format!("SELECT lt.id, lt.artist_id, lt.title_normalized FROM library_tracks lt WHERE lt.id IN ({ids}) AND lt.library_id = ?1 ORDER BY RANDOM()");
        sqlx::query_as(sqlx::AssertSqlSafe(sql)).bind(library_id).bind(value).fetch_all(pool).await
    }

    async fn tracks_of_artists(pool: &SqlitePool, library_id: i64, artists: &str, skip: &str, limit: usize) -> Result<Vec<MixPick>, sqlx::Error> {
        sqlx::query_as(
            "SELECT id, artist_id, title_normalized FROM library_tracks
              WHERE library_id = ? AND artist_id IN (SELECT value FROM json_each(?)) AND id NOT IN (SELECT value FROM json_each(?))
              ORDER BY RANDOM() LIMIT ?",
        )
        .bind(library_id)
        .bind(artists)
        .bind(skip)
        .bind(limit as i64)
        .fetch_all(pool)
        .await
    }

    /// Les titres d'autres artistes, les plus proches d'abord : par genre et par époque, ou par
    /// l'époque seule sans `by_genre` ou sans aucun genre. Vide si rien ne permet de comparer.
    async fn close_tracks(pool: &SqlitePool, around: &Around, by_genre: bool, limit: usize) -> Result<Vec<MixPick>, sqlx::Error> {
        let genres = if by_genre { Self::close_genres(pool, &around.seeds).await? } else { Vec::new() };
        let year = Self::mean_year(pool, &around.seeds).await?;
        if genres.is_empty() && year.is_none() {
            return Ok(Vec::new());
        }
        Self::draw_close(pool, around, &genres, year, limit * DRAWN_PER_TRACK).await
    }

    /// Les champs genre qui ont un genre en commun avec ces titres, et leur note.
    async fn close_genres(pool: &SqlitePool, seeds: &str) -> Result<Vec<(String, f64)>, sqlx::Error> {
        let seeded: Vec<(String, i64)> = sqlx::query_as(
            "SELECT lc.genre, COUNT(*) FROM library_tracks lt JOIN library_cache lc ON lc.id = lt.cache_id
              WHERE lt.id IN (SELECT value FROM json_each(?)) AND lc.genre > '' GROUP BY lc.genre",
        )
        .bind(seeds)
        .fetch_all(pool)
        .await?;
        if seeded.is_empty() {
            return Ok(Vec::new());
        }
        // Lu dans `idx_lc_genre` : les fichiers de tout le serveur, assez pour dire un genre rare.
        let written: Vec<(String, i64)> = sqlx::query_as("SELECT genre, COUNT(*) FROM library_cache WHERE genre > '' GROUP BY genre").fetch_all(pool).await?;
        Ok(genre_scores(&seeded, &written))
    }

    async fn mean_year(pool: &SqlitePool, seeds: &str) -> Result<Option<f64>, sqlx::Error> {
        let sql = format!(
            "SELECT AVG({YEAR}) FROM library_tracks lt LEFT JOIN library_cache lc ON lc.id = lt.cache_id LEFT JOIN library_albums la ON la.id = lt.library_album_id
              WHERE lt.id IN (SELECT value FROM json_each(?)) AND {YEAR} > 0"
        );
        sqlx::query_scalar(sqlx::AssertSqlSafe(sql)).bind(seeds).fetch_one(pool).await
    }

    /// Le tirage : la note des genres et celle de l'époque, avec une part de hasard ; les titres
    /// entendus dans la semaine reculent.
    async fn draw_close(pool: &SqlitePool, around: &Around, genres: &[(String, f64)], year: Option<f64>, limit: usize) -> Result<Vec<MixPick>, sqlx::Error> {
        let scored = if genres.is_empty() { BY_ERA } else { BY_GENRE };
        let sql = format!(
            "WITH scored AS MATERIALIZED ({scored}),
                  heard AS MATERIALIZED (SELECT id FROM library_tracks WHERE library_id = ?1 AND last_played_at > datetime('now', '-7 days'))
             SELECT lt.id, lt.artist_id, lt.title_normalized
               FROM scored s
               CROSS JOIN library_tracks lt ON lt.id = s.id
               LEFT JOIN library_cache lc ON lc.id = lt.cache_id
               LEFT JOIN library_albums la ON la.id = lt.library_album_id
              WHERE COALESCE(lt.artist_id, '') NOT IN (SELECT value FROM json_each(?4))
                AND lt.id NOT IN (SELECT value FROM json_each(?8))
              ORDER BY (s.score + CASE WHEN ABS({YEAR} - ?3) <= ?5 THEN {SAME_ERA_BONUS} WHEN ABS({YEAR} - ?3) <= ?6 THEN {NEAR_ERA_BONUS} ELSE 0 END)
                       * (0.5 + ABS(RANDOM() % 1000) / 2000.0)
                       * CASE WHEN lt.id IN (SELECT id FROM heard) THEN {HEARD_FACTOR} ELSE 1 END DESC
              LIMIT ?7"
        );
        sqlx::query_as(sqlx::AssertSqlSafe(sql))
            .bind(around.library_id)
            .bind(json(genres))
            .bind(year)
            .bind(&around.artists)
            .bind(SAME_ERA)
            .bind(NEAR_ERA)
            .bind(limit as i64)
            .bind(&around.skip)
            .fetch_all(pool)
            .await
    }
}

#[cfg(test)]
mod tests;
