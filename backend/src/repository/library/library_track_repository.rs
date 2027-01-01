use sqlx::SqlitePool;
use uuid::Uuid;

use crate::query::track::track_detail_row::TrackDetailRow;
use crate::query::track::track_list_row::track_view_sql;
use crate::core::audio_analyser::audio_analyser::ARTISTS_TAG;
use crate::entity::library::artist_split::ArtistRelinkRow;
use crate::utils::string::string::{SearchPattern, json_list};
use crate::{entity::library::library_track::{LibraryTrack, LibraryTrackCreate, TrackLocation}, query::track::track_list_row::TrackListRow};


/// Filtres de l'onglet Morceaux au-delà de la recherche texte.
#[derive(Default)]
pub struct TrackFilters<'a> {
    /// Condition des filtres du panneau (service `track_facets`), déjà construite.
    pub facets: Option<String>,
    /// « hires » ou « lossless » (qui inclut le Hi-Res).
    pub quality: Option<&'a str>,
    /// Seulement les titres aimés du profil de la bibliothèque.
    pub favorites: bool,
    pub genre: Option<&'a str>,
    /// Niveau de l'onglet Qualité (`dsd`, `hires`, `cd`, `high`, `standard`, `unknown`).
    pub tier: Option<&'a str>,
    /// Années de l'album (ou du fichier), bornes comprises : une année ou une décennie.
    pub years: Option<(i64, i64)>,
}

/// Formats sans perte, pour le filtre « Lossless ».
const LOSSLESS_FORMATS: &str = "'FLAC','ALAC','WAV','AIFF','AIF','APE','WV','WAVPACK','TTA','DSF','DFF'";

/// Clauses WHERE de l'onglet Morceaux : recherche (5 `?`), couverture, qualité, niveau,
/// favoris, genre (1 `?`), années (2 `?`).
/// Les liaisons suivent cet ordre : `bind_search`, puis genre et années (`bind_extra`).
fn filter_clauses(filter: Option<&str>, missing_cover: bool, extra: &TrackFilters<'_>) -> (&'static str, String, Option<SearchPattern>) {
    let like_pattern = filter.map(SearchPattern::new);
    let filter_clause = if like_pattern.is_some() {
        "AND (lt.title_normalized LIKE ? OR LOWER(a.name) LIKE ? OR LOWER(la.title) LIKE ? OR a.name_normalized LIKE ? OR la.title_normalized LIKE ?)"
    } else {
        ""
    };
    let mut cover_clause = String::from(if missing_cover {
        "AND (lc.thumbnail_path IS NULL OR lc.thumbnail_path = '')"
    } else {
        ""
    });
    // Qualité, favoris, genre : critères d'une liste close, seul le genre est lié.
    match extra.quality {
        Some("hires") => cover_clause.push_str(" AND (lc.bits_per_sample > 16 OR COALESCE(lt.sample_rate, lc.sample_rate) > 48000)"),
        Some("lossless") => cover_clause.push_str(&format!(" AND UPPER(lc.audio_format) IN ({})", LOSSLESS_FORMATS)),
        _ => {}
    }
    if extra.favorites {
        cover_clause.push_str(" AND lf.path IN (SELECT tl.path FROM track_liked tl WHERE tl.profil_id = (SELECT l.profil_id FROM library l WHERE l.id = lt.library_id))");
    }
    // Même rang que l'onglet Qualité, mais par morceau (l'album se range sous son plus faible).
    let rank = crate::repository::library::library_album_repository::LibraryAlbumRepository::TRACK_QUALITY_RANK;
    let tier = match extra.tier {
        Some("dsd") => Some("= 6"),
        Some("hires") => Some("= 5"),
        Some("cd") => Some("= 4"),
        Some("high") => Some("= 3"),
        Some("standard") => Some("= 2"),
        Some("unknown") => Some("IS NULL"),
        _ => None,
    };
    if let Some(test) = tier {
        cover_clause.push_str(&format!(" AND {rank} {test}"));
    }
    if extra.genre.is_some() {
        cover_clause.push_str(" AND LOWER(lc.genre) = LOWER(?)");
    }
    if let Some(c) = &extra.facets {
        cover_clause.push_str(&format!(" AND ({c})"));
    }
    if extra.years.is_some() {
        cover_clause.push_str(" AND COALESCE(la.year, CAST(substr(lc.year, 1, 4) AS INTEGER)) BETWEEN ? AND ?");
    }
    (filter_clause, cover_clause, like_pattern)
}

/// Lie le motif de recherche, s'il y en a un, dans l'ordre des `?` de `filter_clauses`.
macro_rules! bind_search {
    ($query:expr, $pattern:expr) => {{
        let mut q = $query;
        if let Some(p) = $pattern.as_ref() {
            q = q.bind(&p.text).bind(&p.text).bind(&p.text).bind(&p.letters).bind(&p.letters);
        }
        q
    }};
}

/// Lie le genre puis les années, dans l'ordre de leurs `?` (après le motif de recherche).
macro_rules! bind_extra {
    ($query:expr, $extra:expr) => {{
        let mut q = $query;
        if let Some(g) = $extra.genre {
            q = q.bind(g);
        }
        if let Some((from, to)) = $extra.years {
            q = q.bind(from).bind(to);
        }
        q
    }};
}

/// Jointures facultatives d'un comptage : seulement celles que les clauses lisent. Le fichier
/// reste joint (une piste sans fichier n'est pas listée) ; joindre aussi cache, album et
/// artiste pour chaque piste rendait le comptage vingt fois plus lent sur 160 000 pistes.
fn count_joins(clauses: &[&str]) -> String {
    let reads = |alias: &str| clauses.iter().any(|c| c.contains(alias));
    let mut joins = String::new();
    if reads("lc.") {
        joins.push_str(" LEFT JOIN library_cache lc ON lc.id = lt.cache_id");
    }
    if reads("la.") {
        joins.push_str(" LEFT JOIN library_albums la ON la.id = lt.library_album_id");
    }
    if reads("a.name") {
        joins.push_str(" LEFT JOIN artists a ON a.id = lt.artist_id");
    }
    joins
}

/// Une combinaison de titres (voir `find_track_combos`).
#[derive(sqlx::FromRow, Debug)]
pub struct TrackComboRow {
    pub genre: Option<String>,
    pub decade: Option<i64>,
    pub rank: Option<i64>,
    pub format: Option<String>,
    pub favorite: Option<bool>,
    pub no_cover: Option<bool>,
    pub tracks: i64,
}

/// Ce que la bibliothèque sait d'un fichier, retrouvé par son chemin.
#[derive(sqlx::FromRow)]
pub struct PathRecord {
    pub path: String,
    pub track_id: Option<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub duration: Option<f64>,
    pub thumbnail_path: Option<String>,
}

/// Compteur d'écoutes d'une piste, juste après une écoute.
#[derive(sqlx::FromRow, serde::Serialize)]
pub struct PlayStats {
    pub play_count: i64,
    pub last_played_at: Option<String>,
}

/// Une piste sous un dossier : de quoi résumer ses sous-dossiers (pochettes, qualité).
#[derive(sqlx::FromRow)]
pub struct FolderTrackRow {
    pub path: String,
    pub album_id: Option<String>,
    pub cover: Option<String>,
    pub audio_format: Option<String>,
    pub bits_per_sample: Option<i64>,
    pub sample_rate: Option<i64>,
}

pub struct LibraryTrackRepository;

impl LibraryTrackRepository {
    /// Titre, artiste, durée et pochette par chemin (toutes bibliothèques si `library_id` est absent).
    pub async fn find_entries_by_paths(
        pool: &SqlitePool,
        library_id: Option<i64>,
        paths: &[String],
    ) -> std::collections::HashMap<String, PathRecord> {
        let mut records = std::collections::HashMap::new();
        let result = sqlx::query_as::<_, PathRecord>(
            "SELECT f.path AS path,
                    t.id AS track_id,
                    COALESCE(t.title, c.title) AS title,
                    a.name AS artist,
                    COALESCE(t.duration, c.duration) AS duration,
                    COALESCE(c.thumbnail_path, la.cover_url) AS thumbnail_path
             FROM library_files f
             LEFT JOIN library_tracks t ON t.file_id = f.id
             LEFT JOIN library_cache c ON c.id = COALESCE(t.cache_id, f.cache_id)
             LEFT JOIN library_albums la ON la.id = t.library_album_id
             LEFT JOIN artists a ON a.id = t.artist_id
             WHERE (?1 IS NULL OR f.library_id = ?1) AND f.path IN (SELECT value FROM json_each(?2))",
        )
        .bind(library_id)
        .bind(json_list(paths))
        .fetch_all(pool)
        .await;
        match result {
            Ok(lines) => for l in lines { records.entry(l.path.clone()).or_insert(l); },
            Err(e) => tracing::warn!("[bibliothèque] fiches par chemin : {e}"),
        }
        records
    }

    /// Pistes dont le chemin commence par `prefix` (séparateur final compris), dans l'ordre des chemins.
    pub async fn find_under_prefix(pool: &SqlitePool, library_id: i64, prefix: &str) -> Result<Vec<FolderTrackRow>, sqlx::Error> {
        sqlx::query_as::<_, FolderTrackRow>(
            "SELECT f.path AS path, t.library_album_id AS album_id,
                    COALESCE(la.cover_url, c.thumbnail_path) AS cover,
                    c.audio_format AS audio_format, c.bits_per_sample AS bits_per_sample, c.sample_rate AS sample_rate
             FROM library_files f
             JOIN library_tracks t ON t.file_id = f.id
             LEFT JOIN library_cache c ON c.id = COALESCE(t.cache_id, f.cache_id)
             LEFT JOIN library_albums la ON la.id = t.library_album_id
             WHERE f.library_id = ? AND SUBSTR(f.path, 1, ?) = ?
             ORDER BY f.path",
        )
        .bind(library_id)
        .bind(prefix.chars().count() as i64)
        .bind(prefix)
        .fetch_all(pool)
        .await
    }

    pub async fn insert_library_track<'e, E>(
        exec: E,
        track_data: LibraryTrackCreate
    ) -> Result<LibraryTrack, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {

        let id: String = Uuid::new_v4().to_string();

        let result: LibraryTrack = sqlx::query_as::<_, LibraryTrack>(
            r#"
            INSERT INTO library_tracks (
                id,
                library_id,
                file_id,
                cache_id,
                artist_id,
                library_album_id,
                title,
                title_normalized,
                track_number,
                disc_number,
                tags,
                duration,
                bitrate,
                sample_rate,
                rating,
                play_count,
                favorite,
                created_at,
                updated_at
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0, 0, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)
            -- Fichier déjà connu (rescan, tags écrits) : ce que dit le fichier remplace l'ancien.
            -- Restent ceux de l'utilisateur : écoutes, favori, date d'ajout, et la note s'il l'a changée
            -- (elle diffère alors de celle lue dans le fichier au passage précédent).
            ON CONFLICT(library_id, file_id) DO UPDATE SET
                cache_id = excluded.cache_id,
                artist_id = excluded.artist_id,
                library_album_id = excluded.library_album_id,
                title = excluded.title,
                title_normalized = excluded.title_normalized,
                track_number = excluded.track_number,
                disc_number = excluded.disc_number,
                tags = excluded.tags,
                duration = excluded.duration,
                bitrate = excluded.bitrate,
                sample_rate = excluded.sample_rate,
                rating = CASE WHEN library_tracks.rating IS json_extract(library_tracks.tags, '$.rating')
                              THEN excluded.rating ELSE library_tracks.rating END,
                updated_at = CURRENT_TIMESTAMP
            RETURNING *
            "#
        )
        .bind(&id)
        .bind(&track_data.library_id)
        .bind(&track_data.file_id)
        .bind(&track_data.cache_id)
        .bind(&track_data.artist_id)
        .bind(&track_data.library_album_id)
        .bind(&track_data.title)
        .bind(&track_data.title_normalized)
        .bind(&track_data.track_number)
        .bind(&track_data.disc_number)
        .bind(&track_data.tags)
        .bind(&track_data.duration)
        .bind(&track_data.bitrate)
        .bind(&track_data.sample_rate)
        .bind(&track_data.rating)
        .fetch_one(exec)
        .await?;

        Ok(result)
    }

    /// L'album d'une piste déjà connue, avant de la relire (pour retirer l'ancien s'il se vide).
    pub async fn album_of_file<'e, E>(exec: E, library_id: i64, file_id: &str) -> Result<Option<String>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        Ok(sqlx::query_scalar::<_, Option<String>>("SELECT library_album_id FROM library_tracks WHERE library_id = ? AND file_id = ?")
            .bind(library_id)
            .bind(file_id)
            .fetch_optional(exec)
            .await?
            .flatten())
    }

    /// Range une piste dans un album.
    pub async fn set_album<'e, E>(exec: E, track_id: &str, album_id: &str) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query("UPDATE library_tracks SET library_album_id = ? WHERE id = ?").bind(album_id).bind(track_id).execute(exec).await.map(|_| ())
    }

    /// Rattache toutes les pistes d'un album à un autre.
    pub async fn move_to_album<'e, E>(exec: E, from_album: &str, to_album: &str) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query("UPDATE library_tracks SET library_album_id = ? WHERE library_album_id = ?")
            .bind(to_album)
            .bind(from_album)
            .execute(exec)
            .await
            .map(|_| ())
    }

    /// La note de `from`, donnée à `to` s'il n'en a pas.
    pub async fn copy_rating<'e, E>(exec: E, from: &str, to: &str) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query("UPDATE library_tracks SET rating = (SELECT rating FROM library_tracks WHERE id = ?1) WHERE id = ?2 AND rating IS NULL")
            .bind(from)
            .bind(to)
            .execute(exec)
            .await
            .map(|_| ())
    }

    /// Tags libres (JSON) des morceaux sans note, quand l'un d'eux peut en être une.
    pub async fn find_unrated_custom_tags<'e, E>(exec: E) -> Result<Vec<(String, String)>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_as(
            "SELECT id, json_extract(tags, '$.custom_tags') FROM library_tracks
             WHERE rating IS NULL AND json_extract(tags, '$.rating') IS NULL
               AND EXISTS (SELECT 1 FROM json_each(tags, '$.custom_tags') tag
                           WHERE UPPER(json_extract(tag.value, '$[0]')) IN ('RATING', 'FMPS_RATING', 'RATE', 'WM/SHAREDUSERRATING')
                              OR json_extract(tag.value, '$[0]') LIKE 'POPM:%')",
        )
        .fetch_all(exec)
        .await
    }

    /// La note du fichier, si le morceau n'en a toujours pas.
    pub async fn set_file_rating<'e, E>(exec: E, track_id: &str, rating: f64) -> Result<u64, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query(
            "UPDATE library_tracks SET rating = ?1, tags = json_set(tags, '$.rating', ?1), updated_at = CURRENT_TIMESTAMP
             WHERE id = ?2 AND rating IS NULL",
        )
        .bind(rating)
        .bind(track_id)
        .execute(exec)
        .await
        .map(|done| done.rows_affected())
    }

    pub async fn update_rating<'e, E>(
        exec: E,
        track_id: &str,
        rating: Option<f64>,
    ) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        sqlx::query("UPDATE library_tracks SET rating = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(rating)
            .bind(track_id)
            .execute(exec)
            .await?;
        Ok(())
    }

    /// Où commence chaque lettre dans la liste triée par titre (mêmes filtres que la pagination).
    ///
    /// Groupe par premier caractère du titre normalisé, dans l'ordre du tri (binaire) :
    /// le cumul des groupes donne la position de la première piste de chacun.
    pub async fn find_title_letter_offsets(
        pool: &SqlitePool,
        library_id: i64,
        descending: bool,
        filter: Option<&str>,
        missing_cover: bool,
        extra: &TrackFilters<'_>,
    ) -> Result<Vec<(String, i64)>, sqlx::Error> {
        let (filter_clause, cover_clause, like_pattern) = filter_clauses(filter, missing_cover, extra);
        let sql = format!(
            r#"SELECT SUBSTR(lt.title_normalized, 1, 1) AS c, COUNT(*) AS n
               FROM library_tracks lt
               INNER JOIN library_files lf ON lf.id = lt.file_id
               {}
               WHERE lt.library_id = ?
               {}
               {}
               GROUP BY c ORDER BY c {}"#,
            count_joins(&[filter_clause, &cover_clause]), filter_clause, cover_clause, if descending { "DESC" } else { "ASC" }
        );
        let query = sqlx::query_as::<_, (Option<String>, i64)>(sqlx::AssertSqlSafe(sql)).bind(library_id);
        let query = bind_extra!(bind_search!(query, like_pattern), extra);
        let groups = query.fetch_all(pool).await?;

        // « é » se range sous E ; chiffres et ponctuation sous « # ». Première occurrence seulement.
        let mut letters: Vec<(String, i64)> = Vec::new();
        let mut position = 0i64;
        for (c, n) in groups {
            let raw = c.unwrap_or_default();
            let first_one = unidecode::unidecode(&raw).chars().next().unwrap_or('#').to_ascii_uppercase();
            let letter = if first_one.is_ascii_uppercase() { first_one.to_string() } else { "#".to_string() };
            if !letters.iter().any(|(l, _)| *l == letter) {
                letters.push((letter, position));
            }
            position += n;
        }
        Ok(letters)
    }

    /// Combinaisons des titres pour le panneau Filtres de l'onglet Morceaux : genre (tel
    /// qu'écrit), décennie (0 = avant 1960), rang de qualité, format, aimé, sans pochette,
    /// nombre de titres. Seule la recherche texte s'applique : le panneau compte le reste.
    pub async fn find_track_combos(pool: &SqlitePool, library_id: i64, filter: Option<&str>) -> Result<Vec<TrackComboRow>, sqlx::Error> {
        let (filter_clause, _, like_pattern) = filter_clauses(filter, false, &TrackFilters::default());
        let rank = crate::repository::library::library_album_repository::LibraryAlbumRepository::TRACK_QUALITY_RANK;
        let year = "COALESCE(la.year, CAST(substr(lc.year, 1, 4) AS INTEGER))";
        let sql = format!(
            r#"SELECT NULLIF(TRIM(lc.genre), '') AS genre,
                      CASE WHEN {year} >= 1960 THEN ({year} / 10) * 10 WHEN {year} >= 1900 THEN 0 END AS decade,
                      {rank} AS rank,
                      UPPER(NULLIF(lc.audio_format, '')) AS format,
                      lf.path IN (SELECT tl.path FROM track_liked tl WHERE tl.profil_id = (SELECT l.profil_id FROM library l WHERE l.id = lt.library_id)) AS favorite,
                      (lc.thumbnail_path IS NULL OR lc.thumbnail_path = '') AS no_cover,
                      COUNT(*) AS tracks
               FROM library_tracks lt
               INNER JOIN library_files lf ON lf.id = lt.file_id
               LEFT JOIN library_cache lc ON lc.id = lt.cache_id
               LEFT JOIN library_albums la ON la.id = lt.library_album_id
               {}
               WHERE lt.library_id = ?
               {}
               GROUP BY 1, 2, 3, 4, 5, 6"#,
            if filter_clause.contains("a.name") { "LEFT JOIN artists a ON a.id = lt.artist_id" } else { "" },
            filter_clause
        );
        let query = sqlx::query_as::<_, TrackComboRow>(sqlx::AssertSqlSafe(sql)).bind(library_id);
        bind_search!(query, like_pattern).fetch_all(pool).await
    }

    /// Tracks paginés avec filtre et tri dynamique
    #[allow(clippy::too_many_arguments)]
    pub async fn find_tracks_paginated(
        pool: &SqlitePool,
        library_id: i64,
        offset: i64,
        limit: i64,
        // Contenu de l'ORDER BY, construit par le service à partir d'une liste close.
        order: &str,
        // Valeur à lier au `?` que `order` peut contenir — le nom d'un tag,
        // tenu hors du texte de la requête. Voir `resolve_sort`.
        sort_bind: Option<&str>,
        filter: Option<&str>,
        missing_cover: bool,
        extra: &TrackFilters<'_>,
    ) -> Result<(Vec<TrackListRow>, i64), sqlx::Error> {

        let (filter_clause, cover_clause, like_pattern) = filter_clauses(filter, missing_cover, extra);

        // Count total
        let count_sql = format!(
            r#"SELECT COUNT(*)
               FROM library_tracks lt
               INNER JOIN library_files lf ON lf.id = lt.file_id
               {}
               WHERE lt.library_id = ?
               {}
               {}"#,
            count_joins(&[filter_clause, &cover_clause]), filter_clause, cover_clause
        );

        let count_query = sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(count_sql))
            .bind(library_id);
        let total = bind_extra!(bind_search!(count_query, like_pattern), extra).fetch_one(pool).await?;

        // Data query
        let data_sql = track_view_sql(&format!(
            "WHERE lt.library_id = ? {filter_clause} {cover_clause} ORDER BY {order} LIMIT ? OFFSET ?"
        ));

        // L'ordre des liaisons suit celui des `?` dans le texte : la clause
        // WHERE, puis l'expression de tri qui la suit dans l'ORDER BY, puis
        // LIMIT et OFFSET. Intervertir ces deux-là ferait trier sur « 100 ».
        let data_query = sqlx::query_as::<_, TrackListRow>(data_sql).bind(library_id);
        let mut data_query = bind_extra!(bind_search!(data_query, like_pattern), extra);
        if let Some(name) = sort_bind {
            data_query = data_query.bind(name);
        }
        let data_query = data_query.bind(limit).bind(offset);
        let tracks = data_query.fetch_all(pool).await?;

        Ok((tracks, total))
    }

    pub async fn find_tracks_view_by_artist_id_paginated<'e, E>(
        exec: E,
        library_id: i64,
        artist_id: &str,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<TrackListRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        sqlx::query_as::<_, TrackListRow>(track_view_sql(
            r#"
            WHERE +lt.library_id = ?1
              AND (lt.artist_id = ?2 OR lt.id IN (
                SELECT lta.library_track_id FROM library_track_artists lta WHERE lta.artist_id = ?2
              ))
            ORDER BY la.title, lt.disc_number, lt.track_number, lt.id
            LIMIT ?3 OFFSET ?4
            "#,
        ))
        .bind(library_id)
        .bind(artist_id)
        .bind(limit)
        .bind(offset)
        .fetch_all(exec)
        .await
    }

    pub async fn count_tracks_by_artist_id<'e, E>(
        exec: E,
        library_id: i64,
        artist_id: &str,
    ) -> Result<i64, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        let row: (i64,) = sqlx::query_as(
            r#"
            SELECT COUNT(DISTINCT lt.id)
            FROM library_tracks lt
            WHERE +lt.library_id = ?1
              AND (lt.artist_id = ?2 OR lt.id IN (
                SELECT lta.library_track_id FROM library_track_artists lta WHERE lta.artist_id = ?2
              ))
            "#
        )
        .bind(library_id)
        .bind(artist_id)
        .fetch_one(exec)
        .await?;
        Ok(row.0)
    }

    /// Les pistes rangées sous un dossier quelconque (sous-dossiers compris), par son chemin.
    pub async fn find_tracks_under_path<'e, E>(
        exec: E,
        library_id: i64,
        folder: &str,
    ) -> Result<Vec<TrackListRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        // Préfixe exact suivi d'un séparateur : « Muse » n'attrape pas « Muse 2 », et LIKE n'aurait rien à échapper.
        let base = folder.trim_end_matches(['/', '\\']);
        let (windows, unix) = (format!("{base}\\"), format!("{base}/"));
        sqlx::query_as::<_, TrackListRow>(track_view_sql(
            "WHERE lt.library_id = ?1 AND (substr(lf.path, 1, length(?2)) = ?2 OR substr(lf.path, 1, length(?3)) = ?3)
             ORDER BY lf.path, lt.disc_number, lt.track_number",
        ))
        .bind(library_id)
        .bind(&windows)
        .bind(&unix)
        .fetch_all(exec)
        .await
    }

    // Retourne un TrackListRow complet pour un file_id donné
    // Utilisé pour récupérer la vue d'un track déjà importé sans re-analyser le fichier
    pub async fn find_track_view_by_file_id<'e, E>(
        exec: E,
        file_id: &str,
    ) -> Result<Option<TrackListRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        sqlx::query_as::<_, TrackListRow>(track_view_sql(
            r#"
            WHERE lt.file_id = ?
            LIMIT 1
            "#,
        ))
        .bind(file_id)
        .fetch_optional(exec)
        .await
    }

    pub async fn find_all_tracks_album_by_library_id<'e, E>(
        exec: E,
        library_id: i64,
        library_album_id: String
    ) -> Result<Vec<TrackListRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {

        let tracks: Vec<TrackListRow> = sqlx::query_as::<_, TrackListRow>(track_view_sql(
            r#"
            WHERE lt.library_id = ? AND lt.library_album_id = ?
            ORDER BY disc_number, track_number, lf.filename
            "#,
        ))
        .bind(library_id)
        .bind(library_album_id)
        .fetch_all(exec)
        .await?;

        Ok(tracks)
    }

    pub async fn find_track_by_id<'e, E>(
        exec: E,
        library_track_id: String, // ⚠️ id = String chez toi
    ) -> Result<TrackDetailRow, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {

        let track: TrackDetailRow = sqlx::query_as::<_, TrackDetailRow>(
            r#"
            SELECT
                -- =========================
                -- IDENTITÉ
                -- =========================
                lt.id                               AS id,
                lt.library_id                       AS library_id,

                -- =========================
                -- TRACK
                -- =========================
                lt.title                            AS title,
                lt.title_normalized                 AS title_normalized,

                COALESCE(lt.track_number, lc.track_number)
                                                    AS track_number,

                COALESCE(lt.disc_number, lc.disc_number, 1)
                                                    AS disc_number,

                CAST(COALESCE(lt.duration, lc.duration) AS REAL)
                                                    AS duration,

                COALESCE(lt.bitrate, lc.bitrate)     AS bitrate,

                COALESCE(lt.sample_rate, lc.sample_rate)
                                                    AS sample_rate,

                lt.play_count                       AS play_count,
                lt.last_played_at                   AS last_played_at,
                lt.rating                           AS rating,
                lt.favorite                         AS favorite,
                lt.created_at                       AS created_at,
                lt.updated_at                       AS updated_at,

                -- =========================
                -- FILE
                -- =========================
                lf.path                             AS path,
                lf.filename                         AS filename,
                lf.extension                        AS extension,
                lf.size                             AS size,
                lf.status                           AS status,
                lf.is_available                     AS is_available,
                lf.error_message                    AS error_message,

                -- =========================
                -- ARTIST / ALBUM
                -- =========================
                a.name                              AS artist,
                lart.id                             AS library_artist_id,
                la.title                            AS album,
                la.id                               AS album_id,
                la.cover_url                        AS cover_url,

                -- =========================
                -- CACHE
                -- =========================
                lc.album_artist                     AS album_artist,
                lc.year                             AS year,
                lc.genre                            AS genre,

                lc.bits_per_sample                  AS bits_per_sample,
                lc.channels                         AS channels,
                lc.audio_format                     AS audio_format,
                lc.mime_type                        AS mime_type,
                lc.file_size                        AS file_size,
                lc.extra_tags                       AS extra_tags,
                lc.thumbnail_path                   AS thumbnail_path,
                lc.last_scanned_at                  AS last_scanned_at

            FROM library_tracks lt
            INNER JOIN library_files lf
                ON lf.id = lt.file_id

            LEFT JOIN library_cache lc
                ON lc.id = lt.cache_id

            LEFT JOIN library_albums la
                ON la.id = lt.library_album_id

            LEFT JOIN artists a
                ON a.id = lt.artist_id

            LEFT JOIN library_artists lart
                ON lart.artist_id = lt.artist_id
                AND lart.library_id = lt.library_id

            WHERE lt.id = ?
            LIMIT 1
            "#
        )
        .bind(library_track_id)
        .fetch_one(exec)
        .await?;

        Ok(track)
    }

    pub async fn search<'e, E>(
        exec: E,
        search_term: &SearchPattern,
        limit: i64,
        profile_id: i64,
    ) -> Result<Vec<crate::entity::search::search_result::SearchResult>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        let ranks = crate::repository::search_rank::terms(&search_term.text);
        sqlx::query_as::<_, crate::entity::search::search_result::SearchResult>(
            r#"
            SELECT
                lt.id AS id,
                'track' AS result_type,
                lt.title AS title,
                lc.artist AS subtitle,
                lc.thumbnail_path AS thumbnail_path,
                lf.path AS path,
                lt.library_id AS library_id,
                lat.id AS artist_id, a.name AS artist,
                la.id AS album_id, la.title AS album,
                COALESCE(la.year, CAST(substr(lc.year, 1, 4) AS INTEGER)) AS year
            FROM library_tracks lt
            LEFT JOIN library_cache lc ON lt.cache_id = lc.id
            LEFT JOIN library_files lf ON lt.file_id = lf.id
            LEFT JOIN library_albums la ON la.id = lt.library_album_id
            LEFT JOIN artists a ON a.id = lt.artist_id
            LEFT JOIN library_artists lat ON lat.artist_id = a.id AND lat.library_id = lt.library_id
            WHERE (lt.title_normalized LIKE ?1
               OR LOWER(COALESCE(lc.artist, '')) LIKE ?1
               OR a.name_normalized LIKE ?7)
              AND lt.library_id IN (SELECT id FROM library WHERE profil_id = ?3)
            -- Titre exact, puis qui commence par la recherche, puis un mot qui commence
            -- par elle, puis qui la contient ; enfin les morceaux trouvés par l'artiste.
            ORDER BY CASE
                    WHEN lt.title_normalized LIKE ?4 THEN 0
                    WHEN lt.title_normalized LIKE ?5 THEN 1
                    WHEN lt.title_normalized LIKE ?6 THEN 2
                    WHEN lt.title_normalized LIKE ?1 THEN 3
                    ELSE 4
                END,
                LENGTH(lt.title), lt.title
            LIMIT ?2
            "#
        )
        .bind(&search_term.text)
        .bind(limit)
        .bind(profile_id)
        .bind(ranks.0)
        .bind(ranks.1)
        .bind(ranks.2)
        .bind(&search_term.letters)
        .fetch_all(exec)
        .await
    }

    /// Un mix tiré au hasard. `oublies` : pas écoutés depuis six mois, ou
    /// jamais. `hires` : plus de 16 bits ou plus de 48 kHz. `hasard` : tout.
    /// `genre` : ceux du genre donné.
    /// `decade` / `year` : par date de l'album. Au plus quelques titres par artiste.
    #[allow(clippy::too_many_arguments)]
    pub async fn find_mix_tracks(
        pool: &sqlx::SqlitePool,
        library_id: i64,
        kind: &str,
        genre: Option<&str>,
        decade: Option<i64>,
        year: Option<i64>,
        limit: i64,
    ) -> Result<Vec<TrackListRow>, sqlx::Error> {
        // Le critère vient d'une liste fermée, jamais de l'appelant.
        let mut texts: Vec<String> = Vec::new();
        let criterion: String = match kind {
            "oublies" => "(lt.last_played_at IS NULL OR lt.last_played_at < datetime('now', '-6 months'))".into(),
            "hires" => "(lc.bits_per_sample > 16 OR COALESCE(lt.sample_rate, lc.sample_rate) > 48000)".into(),
            "hasard" => "1 = 1".into(),
            "genre" if genre.is_some() => {
                texts.push(genre.unwrap_or_default().to_string());
                "LOWER(lc.genre) = LOWER(?)".into()
            }
            // L'année de l'album d'abord : c'est elle qui range les albums par décennie.
            "decennie" if decade.is_some() => "COALESCE(la.year, CAST(substr(lc.year, 1, 4) AS INTEGER)) BETWEEN ? AND ? + 9".into(),
            "annee" if year.is_some() => "COALESCE(la.year, CAST(substr(lc.year, 1, 4) AS INTEGER)) = ?".into(),
            _ => return Ok(Vec::new()),
        };

        let mut numbers: Vec<i64> = Vec::new();
        if kind == "decennie" {
            numbers.extend([decade.unwrap_or_default(), decade.unwrap_or_default()]);
        }
        if kind == "annee" {
            numbers.push(year.unwrap_or_default());
        }
        Self::draw_mix(pool, library_id, &criterion, &texts, &numbers, limit).await
    }

    /// Tous les titres d'une liste d'albums (un niveau de qualité, un de ses groupes),
    /// album par album, dans l'ordre des disques.
    pub async fn find_tracks_by_albums(
        pool: &sqlx::SqlitePool,
        library_id: i64,
        albums_json: &str,
        sounds_json: Option<&str>,
    ) -> Result<Vec<TrackListRow>, sqlx::Error> {
        let sql = track_view_sql(&format!(
            "WHERE lt.library_id = ? AND {} ORDER BY la.title, la.id, disc_number, track_number",
            Self::album_tracks_clause()
        ));
        sqlx::query_as::<_, TrackListRow>(sql)
            .bind(library_id)
            .bind(albums_json)
            .bind(sounds_json.unwrap_or_default())
            .bind(sounds_json.unwrap_or("[]"))
            .fetch_all(pool)
            .await
    }

    /// Titres d'une liste d'albums, dans les qualités données (« 5|FLAC|24|96000 », « 3|MP3 ») ;
    /// trois paramètres : les albums, puis deux fois les qualités (vide : toutes).
    fn album_tracks_clause() -> String {
        let rank = crate::repository::library::library_album_repository::LibraryAlbumRepository::TRACK_QUALITY_RANK;
        format!(
            "lt.library_album_id IN (SELECT value FROM json_each(?))
             AND (? = '' OR COALESCE({rank}, 0) || '|' || UPPER(COALESCE(lc.audio_format, ''))
                  || CASE WHEN {rank} IN (2, 3) THEN ''
                          ELSE '|' || COALESCE(lc.bits_per_sample, 0) || '|' || COALESCE(lt.sample_rate, lc.sample_rate, 0) END
                  IN (SELECT value FROM json_each(?)))"
        )
    }

    /// Un mix pris dans une liste d'albums (un niveau de l'onglet Qualité, un de ses
    /// groupes), varié en artistes comme les autres. `albums_json` : `["id", …]`.
    pub async fn find_album_mix_tracks(
        pool: &sqlx::SqlitePool,
        library_id: i64,
        albums_json: &str,
        sounds_json: Option<&str>,
        limit: i64,
    ) -> Result<Vec<TrackListRow>, sqlx::Error> {
        let texts = [albums_json.to_string(), sounds_json.unwrap_or_default().to_string(), sounds_json.unwrap_or("[]").to_string()];
        Self::draw_mix(pool, library_id, &Self::album_tracks_clause(), &texts, &[], limit).await
    }

    /// Tirage au hasard des titres qui répondent à `criterion` (ses paramètres : les
    /// textes, puis les nombres), puis variété des artistes.
    async fn draw_mix(
        pool: &sqlx::SqlitePool,
        library_id: i64,
        criterion: &str,
        texts: &[String],
        numbers: &[i64],
        limit: i64,
    ) -> Result<Vec<TrackListRow>, sqlx::Error> {
        // Le tirage d'abord, sur les seuls identifiants : tirer des lignes entières relisait les
        // tags de toute la bibliothèque pour chaque mix.
        let sql = track_view_sql(&format!(
            "WHERE lt.id IN (
                 SELECT lt.id FROM library_tracks lt
                 LEFT JOIN library_cache lc ON lc.id = lt.cache_id
                 LEFT JOIN library_albums la ON la.id = lt.library_album_id
                 WHERE lt.library_id = ? AND {criterion}
                 ORDER BY RANDOM() LIMIT ?
             )
             ORDER BY RANDOM()"
        ));

        let mut query = sqlx::query_as::<_, TrackListRow>(sql).bind(library_id);
        for t in texts {
            query = query.bind(t);
        }
        for n in numbers {
            query = query.bind(n);
        }
        // Tirage large, puis variété : un artiste ne remplit pas le mix à lui seul.
        let draw = query.bind((limit * 6).min(1200)).fetch_all(pool).await?;
        Ok(crate::core::smart_playlist::mix_variety::diversify(draw, limit as usize, |p| p.artist_id.clone()))
    }

    pub async fn find_tracks_by_genre<'e, E>(
        exec: E,
        library_id: i64,
        genre: &str,
    ) -> Result<Vec<TrackListRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        let tracks = sqlx::query_as::<_, TrackListRow>(track_view_sql(
            r#"
            WHERE lt.library_id = ? AND LOWER(lc.genre) = LOWER(?)
            ORDER BY la.title, disc_number, track_number
            "#,
        ))
        .bind(library_id)
        .bind(genre)
        .fetch_all(exec)
        .await?;

        Ok(tracks)
    }

    /// Les titres sortis entre deux années (incluses) : l'année de l'album
    /// d'abord, comme pour les mix et la page Années.
    pub async fn find_tracks_by_years<'e, E>(
        exec: E,
        library_id: i64,
        start: i64,
        end: i64,
    ) -> Result<Vec<TrackListRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        sqlx::query_as::<_, TrackListRow>(track_view_sql(
            r#"
            WHERE lt.library_id = ?
              AND COALESCE(la.year, CAST(substr(lc.year, 1, 4) AS INTEGER)) BETWEEN ? AND ?
            ORDER BY la.title, la.id, disc_number, track_number
            "#,
        ))
        .bind(library_id)
        .bind(start)
        .bind(end)
        .fetch_all(exec)
        .await
    }

    /// Les pistes d'un profil : (id, chemin, titre, artiste, album), pour apparier un import.
    #[allow(clippy::type_complexity)]
    pub async fn find_refs_by_profile<'e, E>(exec: E, profile_id: i64) -> Result<Vec<(String, String, Option<String>, Option<String>, Option<String>)>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_as(
            "SELECT lt.id, lf.path, lt.title, a.name, la.title
               FROM library_tracks lt
               JOIN library_files lf ON lf.id = lt.file_id
          LEFT JOIN library_albums la ON la.id = lt.library_album_id
          LEFT JOIN artists a ON a.id = lt.artist_id
              WHERE lt.library_id IN (SELECT id FROM library WHERE profil_id = ?)",
        )
        .bind(profile_id)
        .fetch_all(exec)
        .await
    }

    /// Pistes et leur tag « artiste » ; toutes les bibliothèques si `library_id` est `None`.
    /// Les tags complets ne viennent que s'ils portent un `ARTISTS`, seul lu ici.
    pub async fn find_artist_tags<'e, E>(exec: E, library_id: Option<i64>) -> Result<Vec<ArtistRelinkRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_as(
            "SELECT lt.id AS id, lt.library_id AS library_id,
                    lt.artist_id AS artist_id, lc.artist AS artist,
                    CASE WHEN INSTR(lt.tags, ?2) > 0 THEN lt.tags END AS tags, lc.path AS path
             FROM library_tracks lt
             LEFT JOIN library_cache lc ON lc.id = lt.cache_id
             WHERE (?1 IS NULL OR lt.library_id = ?1)",
        )
        .bind(library_id)
        .bind(format!("\"{ARTISTS_TAG}\""))
        .fetch_all(exec)
        .await
    }

    pub async fn set_artist<'e, E>(exec: E, track_id: &str, artist_id: &str) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query("UPDATE library_tracks SET artist_id = ? WHERE id = ?")
            .bind(artist_id)
            .bind(track_id)
            .execute(exec)
            .await
            .map(|_| ())
    }

    /// Morceaux des bibliothèques du profil : (chemin, id de piste).
    pub async fn find_local_paths_by_profile<'e, E>(exec: E, profile_id: i64) -> Result<Vec<(String, String)>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_as(
            "SELECT lf.path, lt.id FROM library_files lf
             JOIN library_tracks lt ON lt.file_id = lf.id
             JOIN library l ON l.id = lf.library_id
             WHERE l.profil_id = ?",
        )
        .bind(profile_id)
        .fetch_all(exec)
        .await
    }

    /// Piste, bibliothèque, artiste et album de chaque chemin connu dans les bibliothèques du profil.
    pub async fn find_locations<'e, E>(exec: E, profile_id: i64, paths: &[String]) -> Result<Vec<TrackLocation>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_as::<_, TrackLocation>(
            "SELECT f.path AS path,
                    t.library_id AS library_id,
                    t.id AS library_track_id,
                    t.artist_id AS artist_id,
                    t.library_album_id AS library_album_id
             FROM library_tracks t
             JOIN library_files f ON f.id = t.file_id
             WHERE f.path IN (SELECT value FROM json_each(?))
               AND t.library_id IN (SELECT id FROM library WHERE profil_id = ?)",
        )
        .bind(json_list(paths))
        .bind(profile_id)
        .fetch_all(exec)
        .await
    }

    /// Une écoute de plus pour le fichier à ce chemin, dans les bibliothèques du profil : un
    /// autre profil qui a le même dossier garde son propre compteur. Rend le nombre de pistes.
    pub async fn mark_played<'e, E>(exec: E, profile_id: i64, path: &str) -> Result<u64, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query(
            "UPDATE library_tracks
                SET play_count = play_count + 1,
                    last_played_at = CURRENT_TIMESTAMP,
                    updated_at = CURRENT_TIMESTAMP
              WHERE file_id IN (SELECT id FROM library_files WHERE path = ?)
                AND library_id IN (SELECT id FROM library WHERE profil_id = ?)",
        )
        .bind(path)
        .bind(profile_id)
        .execute(exec)
        .await
        .map(|r| r.rows_affected())
    }

    /// Compteur et dernière écoute du fichier à ce chemin chez ce profil, pour l'affichage en direct.
    pub async fn find_play_stats<'e, E>(exec: E, profile_id: i64, path: &str) -> Result<Option<PlayStats>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_as::<_, PlayStats>(
            "SELECT play_count, last_played_at FROM library_tracks
              WHERE file_id IN (SELECT id FROM library_files WHERE path = ?)
                AND +library_id IN (SELECT id FROM library WHERE profil_id = ?) LIMIT 1",
        )
        .bind(path)
        .bind(profile_id)
        .fetch_optional(exec)
        .await
    }

    /// La piste du profil à ce chemin.
    pub async fn find_id_by_path<'e, E>(exec: E, profile_id: i64, path: &str) -> Result<Option<String>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar(
            "SELECT lt.id FROM library_files lf
             JOIN library_tracks lt ON lt.file_id = lf.id
             JOIN library l ON l.id = lf.library_id
             WHERE lf.path = ? AND l.profil_id = ? LIMIT 1",
        )
        .bind(path)
        .bind(profile_id)
        .fetch_optional(exec)
        .await
    }

    /// Tags supplémentaires (JSON) de chaque piste de la bibliothèque.
    pub async fn find_tags_json<'e, E>(exec: E, library_id: i64) -> Result<Vec<Option<String>>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar("SELECT tags FROM library_tracks WHERE library_id = ?").bind(library_id).fetch_all(exec).await
    }

    /// Vue tableau des pistes à ces chemins dans les bibliothèques du profil (ordre libre) :
    /// un autre profil peut avoir importé le même dossier.
    pub async fn find_views_by_paths<'e, E>(exec: E, profile_id: i64, paths: &[String]) -> Result<Vec<TrackListRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_as::<_, TrackListRow>(track_view_sql(
            "WHERE lf.path IN (SELECT value FROM json_each(?))
               AND lt.library_id IN (SELECT id FROM library WHERE profil_id = ?)",
        ))
        .bind(json_list(paths))
        .bind(profile_id)
        .fetch_all(exec)
        .await
    }

    /// Vue tableau de ces pistes (ordre libre).
    pub async fn find_views_by_ids<'e, E>(exec: E, ids: &[String]) -> Result<Vec<TrackListRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_as::<_, TrackListRow>(track_view_sql("WHERE lt.id IN (SELECT value FROM json_each(?))"))
            .bind(json_list(ids))
            .fetch_all(exec)
            .await
    }

    /// Durée trouvée à la lecture : elle remplace celle d'un scan qui s'était trompé (bureau #132).
    /// Un écart d'une seconde ou de 1 % n'est qu'une estimation. Vrai si la base a changé.
    pub async fn correct_duration(pool: &sqlx::SqlitePool, path: &str, seconds: f64) -> Result<bool, sqlx::Error> {
        let mut tx = pool.begin().await?;
        let cached = sqlx::query(
            "UPDATE library_cache SET duration = ?2
             WHERE path = ?1 AND ABS(COALESCE(duration, 0) - ?2) > MAX(1.0, ?2 * 0.01)",
        )
        .bind(path)
        .bind(seconds)
        .execute(&mut *tx)
        .await?;
        let albums: Vec<Option<String>> = sqlx::query_scalar(
            "UPDATE library_tracks SET duration = ?2
             WHERE file_id IN (SELECT id FROM library_files WHERE path = ?1)
               AND ABS(COALESCE(duration, 0) - ?2) > MAX(1.0, ?2 * 0.01)
             RETURNING library_album_id",
        )
        .bind(path)
        .bind(seconds)
        .fetch_all(&mut *tx)
        .await?;
        for album in albums.iter().flatten() {
            super::library_album_repository::LibraryAlbumRepository::recount(&mut *tx, album).await?;
        }
        tx.commit().await?;
        Ok(cached.rows_affected() > 0 || !albums.is_empty())
    }
}

#[cfg(test)]
mod reimport_tests {
    use super::*;
    use crate::entity::library::library_track::LibraryTrackCreate;
    use crate::repository::library::library_album_repository::LibraryAlbumRepository;
    use sqlx::sqlite::SqlitePoolOptions;

    fn track(album: &str, title: &str, composer: &str) -> LibraryTrackCreate {
        LibraryTrackCreate {
            library_id: 1, file_id: "f1".into(), cache_id: None, artist_id: None, library_album_id: Some(album.into()),
            title: title.into(), title_normalized: title.to_lowercase(), track_number: Some(1), disc_number: 1,
            tags: Some(serde_json::json!({ "composer": composer }).to_string()),
            duration: Some(100.0), bitrate: None, sample_rate: None, rating: None,
        }
    }

    /// Tags réécrits puis relus : la piste suit le fichier, la note et les écoutes restent, l'ancien album vide part.
    #[tokio::test]
    async fn a_reread_track_takes_the_new_tags_and_keeps_user_data() {
        let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
        sqlx::query("INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'Socle')").execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO library (id, profil_id, name) VALUES (1, 1, 'L')").execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO artists (id, name, name_normalized, sort_name) VALUES ('ar', 'A', 'a', 'A')").execute(&pool).await.unwrap();
        for al in ["old", "new"] {
            sqlx::query("INSERT INTO library_albums (id, library_id, artist_id, title, title_normalized) VALUES (?, 1, 'ar', ?, ?)")
                .bind(al).bind(al).bind(al).execute(&pool).await.unwrap();
        }
        sqlx::query("INSERT INTO library_files (id, library_id, path, filename) VALUES ('f1', 1, '/m/a.flac', 'a')").execute(&pool).await.unwrap();

        let first = LibraryTrackRepository::insert_library_track(&pool, track("old", "Prélude", "Serge Rachmaninoff")).await.unwrap();
        sqlx::query("UPDATE library_tracks SET rating = 4, play_count = 7 WHERE id = ?").bind(&first.id).execute(&pool).await.unwrap();

        assert_eq!(LibraryTrackRepository::album_of_file(&pool, 1, "f1").await.unwrap().as_deref(), Some("old"));
        let again = LibraryTrackRepository::insert_library_track(&pool, track("new", "Prélude en ut", "Sergei Rachmaninoff")).await.unwrap();
        LibraryAlbumRepository::delete_if_empty(&pool, "old").await.unwrap();

        assert_eq!(again.id, first.id, "même piste, pas un doublon");
        let (title, composer, album, rating, plays): (String, String, String, Option<f64>, i64) = sqlx::query_as(
            "SELECT title, json_extract(tags, '$.composer'), library_album_id, rating, play_count FROM library_tracks WHERE id = ?",
        )
        .bind(&first.id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!((title.as_str(), composer.as_str(), album.as_str()), ("Prélude en ut", "Sergei Rachmaninoff", "new"));
        assert_eq!((rating, plays), (Some(4.0), 7));
        let albums: Vec<String> = sqlx::query_scalar("SELECT id FROM library_albums ORDER BY id").fetch_all(&pool).await.unwrap();
        assert_eq!(albums, ["new"]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn joins(filter: Option<&str>, missing_cover: bool, extra: TrackFilters<'_>) -> String {
        let (filter_clause, cover_clause, _) = filter_clauses(filter, missing_cover, &extra);
        count_joins(&[filter_clause, &cover_clause])
    }

    #[test]
    fn a_count_joins_only_the_tables_its_filters_read() {
        let none = TrackFilters::default();
        assert_eq!(joins(None, false, none), "");
        let search = joins(Some("nirvana"), false, TrackFilters::default());
        assert!(search.contains("library_albums la") && search.contains("artists a") && !search.contains("library_cache"));
        let genre = joins(None, false, TrackFilters { genre: Some("Rock"), ..Default::default() });
        assert!(genre.contains("library_cache lc") && !genre.contains("artists a"));
        assert!(joins(None, true, TrackFilters::default()).contains("library_cache lc"));
        assert_eq!(joins(None, false, TrackFilters { favorites: true, ..Default::default() }), "");
        let tier = joins(None, false, TrackFilters { tier: Some("hires"), ..Default::default() });
        assert!(tier.contains("library_cache lc") && !tier.contains("library_albums"));
        let years = joins(None, false, TrackFilters { years: Some((1990, 1999)), ..Default::default() });
        assert!(years.contains("library_cache lc") && years.contains("library_albums la"));
        // Filtres du panneau : décennies et formats lisent le cache et l'album.
        let facets = crate::service::library::track_facets::TrackFacets::parse(Some("1990"), None, Some("FLAC")).condition();
        let panel = joins(None, false, TrackFilters { facets, ..Default::default() });
        assert!(panel.contains("library_cache lc") && panel.contains("library_albums la"));
        // Un niveau inconnu de la liste n'ajoute rien.
        assert_eq!(joins(None, false, TrackFilters { tier: Some("x' OR 1"), ..Default::default() }), "");
    }

    /// Compilation : l'ordre des pistes ne dépend pas de l'artiste de chacune (#43).
    #[tokio::test]
    async fn a_compilation_keeps_the_disc_order_whatever_its_artists() {
        use sqlx::sqlite::SqlitePoolOptions;
        let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.expect("base mémoire");
        sqlx::migrate!("./SQL/").run(&pool).await.expect("migrations");
        for sql in [
            "INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'Socle')",
            "INSERT OR IGNORE INTO library (id, profil_id, name) VALUES (1, 1, 'test')",
            "INSERT INTO artists (id, name, name_normalized, sort_name) VALUES ('va', 'Various Artists', 'various artists', 'Various Artists'), ('zz', 'Zappa', 'zappa', 'Zappa'), ('aa', 'Ambrosia', 'ambrosia', 'Ambrosia')",
            "INSERT INTO library_albums (id, library_id, artist_id, title, title_normalized) VALUES ('alb', 1, 'va', 'Arthur', 'arthur')",
        ] {
            sqlx::query(sql).execute(&pool).await.unwrap();
        }
        for (n, artist) in [(1, "zz"), (2, "aa"), (3, "zz")] {
            let file = format!("f{n}");
            sqlx::query("INSERT INTO library_files (id, library_id, path, filename, extension, size, status) VALUES (?, 1, ?, ?, 'flac', 1, 'indexed')")
                .bind(&file).bind(format!("/a/{n}.flac")).bind(format!("{n}.flac")).execute(&pool).await.unwrap();
            sqlx::query("INSERT INTO library_tracks (id, library_id, file_id, artist_id, library_album_id, title, title_normalized, track_number, disc_number) VALUES (?, 1, ?, ?, 'alb', ?, ?, ?, 1)")
                .bind(format!("t{n}")).bind(&file).bind(artist).bind(format!("Piste {n}")).bind(format!("piste {n}")).bind(n).execute(&pool).await.unwrap();
        }
        let tracks = LibraryTrackRepository::find_all_tracks_album_by_library_id(&pool, 1, "alb".into()).await.unwrap();
        let numbers: Vec<_> = tracks.iter().map(|t| t.track_number).collect();
        assert_eq!(numbers, vec![Some(1), Some(2), Some(3)]);

        // Par liste d'albums (fiche d'un niveau de qualité) : ceux demandés seulement, dans l'ordre.
        sqlx::query("INSERT INTO library_albums (id, library_id, artist_id, title, title_normalized) VALUES ('autre', 1, 'zz', 'Autre', 'autre')")
            .execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO library_files (id, library_id, path, filename, extension, size, status) VALUES ('f9', 1, '/b/9.flac', '9.flac', 'flac', 1, 'indexed')")
            .execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO library_tracks (id, library_id, file_id, artist_id, library_album_id, title, title_normalized, track_number, disc_number) VALUES ('t9', 1, 'f9', 'zz', 'autre', 'Seule', 'seule', 1, 1)")
            .execute(&pool).await.unwrap();
        let ids: Vec<String> = LibraryTrackRepository::find_tracks_by_albums(&pool, 1, r#"["alb"]"#, None).await.unwrap().into_iter().map(|t| t.id).collect();
        assert_eq!(ids, ["t1", "t2", "t3"]);
        assert_eq!(LibraryTrackRepository::find_tracks_by_albums(&pool, 1, r#"["alb", "autre"]"#, None).await.unwrap().len(), 4);
        assert!(LibraryTrackRepository::find_tracks_by_albums(&pool, 1, "[]", None).await.unwrap().is_empty());
    }
}
