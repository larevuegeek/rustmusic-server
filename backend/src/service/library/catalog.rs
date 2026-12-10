//! Lecture du catalogue d'une bibliothèque : morceaux (paginés, triés, filtrés), albums, artistes,
//! note et compteur d'écoutes d'un morceau.

use sqlx::SqlitePool;
use serde::Serialize;

use crate::entity::library::library_track::TrackLocation;
use crate::query::album::album_detail_row::AlbumDetailRow;
use crate::query::album::album_list_row::AlbumListRow;
use crate::query::artist::artist_detail_row::ArtistDetailRow;
use crate::query::artist::artist_list_row::ArtistListRow;
use crate::query::artist::track_artist_row::TrackArtistRow;
use crate::query::track::track_detail_row::TrackDetailRow;
use crate::query::track::track_list_row::TrackListRow;
use crate::repository::library::library_album_repository::LibraryAlbumRepository;
use crate::repository::library::library_artist_repository::LibraryArtistRepository;
use crate::repository::library::library_track_artist_repository::LibraryTrackArtistRepository;
use crate::repository::library::library_track_repository::{LibraryTrackRepository, TrackFilters};
use crate::request::library::library::TracksQuery;

/// Les artistes crédités sur une piste. Vide tant que les liaisons ne sont pas
/// posées — la fiche retombe alors sur le tag brut.
pub async fn get_track_artists(
    pool: &SqlitePool,
    track_id: String,
) -> Result<Vec<TrackArtistRow>, String> {
    LibraryTrackArtistRepository::find_artists_of_track(pool, &track_id)
        .await
        .map_err(|e| format!("Lecture des artistes du morceau impossible : {}", e))
}

pub async fn get_track_locations(
    pool: &SqlitePool,
    paths: Vec<String>,
) -> Result<Vec<TrackLocation>, String> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }

    LibraryTrackRepository::find_locations(pool, &paths)
        .await
        .map_err(|e| format!("Localisation des morceaux impossible : {e}"))
}

pub async fn get_track(
    pool: &SqlitePool,
    library_track_id: String
) -> Result<TrackDetailRow, String> {

    let new_track: TrackDetailRow = match LibraryTrackRepository::find_track_by_id(pool, library_track_id).await {
        Ok(track) => track,
        Err(e) => return Err(format!("Lecture du morceau impossible : {}", e))
    };

    Ok(new_track)
}

pub async fn set_track_rating(
    pool: &SqlitePool,
    track_id: String,
    rating: Option<f64>,
) -> Result<(), String> {
    // Une note va de 0,5 à 5,0 par pas d'un demi. Hors de ces bornes — zéro
    // compris — elle vaut « pas de note », donc NULL : c'est ce qui distingue
    // « jamais noté » de « noté zéro » dans les tris.
    //
    // On aligne sur le demi-cran le plus proche plutôt que de refuser une
    // valeur intermédiaire. Un arrondi de l'interface ne doit pas se solder par
    // une note perdue en silence.
    let normalized = rating.and_then(|r| {
        let steps = (r * 2.0).round();
        if (1.0..=10.0).contains(&steps) {
            Some(steps / 2.0)
        } else {
            None
        }
    });
    LibraryTrackRepository::update_rating(pool, &track_id, normalized)
        .await
        .map_err(|e| format!("Mise à jour de la note impossible : {}", e))?;
    Ok(())
}


/// Enregistre qu'un morceau a été écouté.
///
/// # Pourquoi par le chemin
/// La file d'attente ne transporte pas l'identifiant d'une piste de la
/// bibliothèque : elle sert aussi bien un fichier ouvert au vol qu'un morceau
/// de la bibliothèque, et le chemin est la seule chose que les deux ont en
/// commun. Un fichier hors bibliothèque ne correspond à aucune ligne, la
/// commande ne fait alors rien — ce qui est le comportement voulu.
///
/// # Rendue muette en cas d'échec
/// Un compteur d'écoutes n'est pas une donnée dont dépend la lecture. Le seul
/// appelant est la boucle de position, et lui faire remonter une erreur
/// reviendrait à salir la console pendant tout un morceau.
pub async fn mark_track_played(
    pool: &SqlitePool,
    path: String,
) -> Result<Option<crate::repository::library::library_track_repository::PlayStats>, String> {
    let touched = LibraryTrackRepository::mark_played(pool, &path)
        .await
        .map_err(|e| format!("Compteur d'écoutes : {e}"))?;

    // Tracé en information, et non en débogage.
    //
    // Le compteur ne se voit qu'au bout d'une minute d'écoute, et seulement
    // dans une playlist qui s'en sert : quand il ne marche pas, rien ne le dit.
    // Cette ligne est le seul moyen de distinguer « jamais déclenché » de
    // « déclenché sans rien trouver » — deux pannes qui n'ont pas le même
    // remède.
    if touched == 0 {
        tracing::info!("♪ Écoute non comptée, chemin absent de la bibliothèque : {path}");
    } else {
        tracing::info!("♪ Écoute comptée : {path}");
    }
    // Les nouvelles valeurs, pour que les listes ouvertes se mettent à jour sans rechargement.
    Ok(LibraryTrackRepository::find_play_stats(pool, &path).await.ok().flatten())
}

#[derive(Serialize)]
pub struct PaginatedTracks {
    pub tracks: Vec<TrackListRow>,
    pub total: i64,
}

/// Traduit une clé de tri en expression SQL, et en valeur à lier s'il en faut.
///
/// # Le nom du tag ne rejoint jamais le texte de la requête
/// Les clés `tag:…` viennent de l'interface, donc en dernier ressort d'un
/// fichier de l'utilisateur : un morceau peut porter un tag nommé
/// `x'; DROP TABLE library_tracks; --`. Les recopier dans le SQL ouvrirait une
/// injection par simple ajout d'un fichier dans la bibliothèque.
///
/// L'expression rendue ne contient donc jamais le nom : elle contient un `?`,
/// et le nom part comme valeur liée. Le moteur ne peut alors plus le
/// réinterpréter comme du code, quelle que soit sa forme.
///
/// # Le coût, mesuré
/// Trier sur un tag libre demande une sous-requête corrélée — `custom_tags`
/// est une liste de paires, pas un objet. Sur neuf mille pistes avec toutes
/// les jointures, la page revient en cinquante-six millisecondes. C'est ce
/// chiffre qui a décidé de trier en base plutôt qu'en mémoire : trier en
/// mémoire n'aurait rangé que les cent lignes déjà chargées, en donnant au
/// résultat l'apparence d'un tri complet.
fn resolve_sort(sort_by: Option<&str>) -> (String, Option<String>) {
    // Tag libre : la valeur se cherche dans la liste de paires.
    if let Some(name) = sort_by.and_then(|s| s.strip_prefix("tag:custom:")) {
        return (
            "(SELECT json_extract(je.value, '$[1]') \
              FROM json_each(json_extract(lt.tags, '$.custom_tags')) je \
              WHERE json_extract(je.value, '$[0]') = ? LIMIT 1) COLLATE NOCASE"
                .to_string(),
            Some(name.to_string()),
        );
    }

    // Champ nommé de la structure de tags.
    if let Some(field) = sort_by.and_then(|s| s.strip_prefix("tag:")) {
        return (
            "json_extract(lt.tags, ?) COLLATE NOCASE".to_string(),
            Some(format!("$.{field}")),
        );
    }

    // Colonnes de la bibliothèque. La liste est close : tout ce qui n'y figure
    // pas retombe sur l'ordre naturel plutôt que d'atteindre le SQL.
    let expr = match sort_by {
        Some("title") => "lt.title_normalized",
        Some("artist") => "a.name COLLATE NOCASE",
        Some("album") => "la.title COLLATE NOCASE",
        Some("album_artist") => "lc.album_artist COLLATE NOCASE",
        Some("year") => "lc.year",
        Some("genre") => "lc.genre COLLATE NOCASE",
        Some("duration") => "lt.duration",
        // `date` est le nom historique employé par la barre de filtres ;
        // `created_at` celui de la colonne. Les deux mènent au même endroit.
        Some("date") | Some("created_at") => "lt.created_at",
        Some("last_played_at") => "lt.last_played_at",
        Some("play_count") => "lt.play_count",
        // « index » est la clé de la colonne affichée, `track_number` celle du
        // champ. Les deux mènent au numéro de piste.
        Some("track_number") | Some("index") => "lt.track_number",
        Some("disc_number") => "lt.disc_number",
        Some("bitrate") => "lt.bitrate",
        Some("sample_rate") => "lt.sample_rate",
        Some("bits_per_sample") => "lc.bits_per_sample",
        Some("channels") => "lc.channels",
        Some("audio_format") => "lc.audio_format COLLATE NOCASE",
        Some("extension") => "lf.extension COLLATE NOCASE",
        Some("file_size") => "COALESCE(lc.file_size, lf.size)",
        Some("filename") => "lf.filename COLLATE NOCASE",
        Some("path") => "lf.path COLLATE NOCASE",
        // `IS NULL` d'abord : les pistes jamais notées se rangent en bas quel
        // que soit le sens, comme partout ailleurs dans l'application.
        Some("rating") => "lt.rating IS NULL, lt.rating",
        // Colonne « Qualité » : la profondeur d'abord, la fréquence départage.
        Some("quality") => "(COALESCE(lc.bits_per_sample, 0) * 1000000 + COALESCE(lt.sample_rate, lc.sample_rate, 0))",
        _ => "a.name COLLATE NOCASE, la.title COLLATE NOCASE, lt.disc_number, lt.track_number",
    };

    (expr.to_string(), None)
}

/// Les filtres de l'onglet Morceaux tels que la requête les décrit. Une année seule
/// (`year_from` sans `year_to`) vaut pour elle-même.
fn track_filters(q: &TracksQuery) -> TrackFilters<'_> {
    let years = q.year_from.map(|from| (from, q.year_to.unwrap_or(from)));
    let facets = crate::service::library::track_facets::TrackFacets::parse(q.decades.as_deref(), q.tiers.as_deref(), q.formats.as_deref())
        .with_genres(q.genres.as_deref(), q.untagged.unwrap_or(false));
    TrackFilters {
        facets: facets.condition(),
        quality: q.quality.as_deref(),
        favorites: q.favorites.unwrap_or(false),
        genre: q.genre.as_deref(),
        tier: q.tier.as_deref(),
        years,
    }
}

pub async fn get_tracks_paginated(
    pool: &SqlitePool,
    library_id: i64,
    offset: i64,
    limit: i64,
    q: &TracksQuery,
) -> Result<PaginatedTracks, String> {

    let (sort_col, sort_bind) = resolve_sort(q.sort_by.as_deref());
    let extra = track_filters(q);

    let dir = match q.sort_dir.as_deref() {
        Some("desc") => "DESC",
        _ => "ASC",
    };

    let (tracks, total) = LibraryTrackRepository::find_tracks_paginated(
        pool, library_id, offset, limit, &sort_col, sort_bind.as_deref(), dir,
        q.filter.as_deref(), q.missing_cover.unwrap_or(false), &extra,
    ).await.map_err(|e| format!("Lecture des morceaux impossible : {}", e))?;

    Ok(PaginatedTracks { tracks, total })
}

/// Position de la première piste de chaque lettre, pour la navigation A–Z de l'onglet Morceaux.
#[derive(Serialize)]
pub struct LetterOffset {
    pub letter: String,
    pub offset: i64,
}

pub async fn get_track_letter_offsets(
    pool: &SqlitePool,
    library_id: i64,
    q: &TracksQuery,
) -> Result<Vec<LetterOffset>, String> {
    let extra = track_filters(q);
    let letters = LibraryTrackRepository::find_title_letter_offsets(
        pool, library_id, q.sort_dir.as_deref() == Some("desc"), q.filter.as_deref(), q.missing_cover.unwrap_or(false), &extra,
    ).await.map_err(|e| format!("Lecture de l'index alphabétique impossible : {}", e))?;
    Ok(letters.into_iter().map(|(letter, offset)| LetterOffset { letter, offset }).collect())
}

/// Une combinaison de titres du panneau Filtres de l'onglet Morceaux : le client en tire
/// les nombres de chaque choix et le nombre retenu, en direct.
#[derive(Serialize)]
pub struct TrackCombo {
    pub genre: Option<String>,
    /// 1990…, 0 = avant 1960.
    pub decade: Option<i64>,
    /// Niveau de l'onglet Qualité (`dsd` … `standard`).
    pub tier: Option<&'static str>,
    pub format: Option<String>,
    pub favorite: bool,
    pub no_cover: bool,
    pub tracks: i64,
}

pub async fn get_track_combos(pool: &SqlitePool, library_id: i64, q: &TracksQuery) -> Result<Vec<TrackCombo>, String> {
    let rows = LibraryTrackRepository::find_track_combos(pool, library_id, q.filter.as_deref())
        .await
        .map_err(|e| format!("Lecture des filtres impossible : {}", e))?;
    Ok(rows
        .into_iter()
        .map(|r| TrackCombo {
            genre: r.genre,
            decade: r.decade,
            tier: r.rank.and_then(crate::service::library::track_facets::tier_of_rank),
            format: r.format,
            favorite: r.favorite.unwrap_or(false),
            no_cover: r.no_cover.unwrap_or(false),
            tracks: r.tracks,
        })
        .collect())
}

pub async fn get_tracks_by_album(
    pool: &SqlitePool,
    library_id: i64,
    library_album_id: String
) -> Result<Vec<TrackListRow>, String> {
    LibraryTrackRepository::find_all_tracks_album_by_library_id(pool, library_id, library_album_id)
        .await
        .map_err(|e| format!("Lecture des morceaux de l'album impossible : {}", e))
}

pub async fn get_album(
    pool: &SqlitePool,
    library_album_id: String
) -> Result<AlbumDetailRow, String> {
    LibraryAlbumRepository::find_album_by_id(pool, library_album_id)
        .await
        .map_err(|e| format!("Lecture de l'album impossible : {}", e))
}

pub async fn get_albums(
    pool: &SqlitePool,
    library_id: i64,
    missing_cover: Option<bool>
) -> Result<Vec<AlbumListRow>, String> {
    LibraryAlbumRepository::find_all_albums_by_library_id(pool, library_id, missing_cover)
        .await
        .map_err(|e| format!("Lecture des albums impossible : {}", e))
}

pub async fn get_artist(
    pool: &SqlitePool,
    library_artist_id: String
) -> Result<ArtistDetailRow, String> {
    LibraryArtistRepository::find_artist_by_id(pool, library_artist_id)
        .await
        .map_err(|e| format!("Lecture de l'artiste impossible : {}", e))
}

pub async fn get_tracks_by_artist_paginated(
    pool: &SqlitePool,
    library_id: i64,
    artist_id: String,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<PaginatedTracks, String> {
    let limit = limit.unwrap_or(20);
    let offset = offset.unwrap_or(0);

    let (tracks, total) = tokio::try_join!(
        LibraryTrackRepository::find_tracks_view_by_artist_id_paginated(pool, library_id, &artist_id, limit, offset),
        LibraryTrackRepository::count_tracks_by_artist_id(pool, library_id, &artist_id),
    ).map_err(|e| format!("Lecture des morceaux de l'artiste impossible : {}", e))?;

    Ok(PaginatedTracks { tracks, total })
}

pub async fn get_albums_by_artist(
    pool: &SqlitePool,
    library_id: i64,
    artist_id: String,
) -> Result<Vec<AlbumListRow>, String> {
    LibraryAlbumRepository::find_albums_by_artist_id(pool, library_id, &artist_id, true)
        .await
        .map_err(|e| format!("Lecture des albums de l'artiste impossible : {}", e))
}

pub async fn get_artists(
    pool: &SqlitePool,
    library_id: i64
) -> Result<Vec<ArtistListRow>, String> {
    LibraryArtistRepository::find_all_artists_by_library_id(pool, library_id)
        .await
        .map_err(|e| format!("Lecture des artistes impossible : {}", e))
}

/// Le panneau Filtres de la vue Artistes : les genres (l'orthographe la plus fréquente),
/// puis, pour chaque artiste, ses titres par (genre — index dans `genres` —, décennie,
/// niveau, format, titres). Le client en tire les nombres et la liste filtrée.
#[derive(Serialize)]
pub struct ArtistFacets {
    pub genres: Vec<String>,
    pub artists: std::collections::HashMap<String, Vec<(Option<usize>, Option<i64>, Option<&'static str>, Option<String>, i64)>>,
}

pub async fn get_artist_facets(pool: &SqlitePool, library_id: i64) -> Result<ArtistFacets, String> {
    let rows = LibraryArtistRepository::find_artist_combos(pool, library_id)
        .await
        .map_err(|e| format!("Lecture des filtres des artistes impossible : {}", e))?;
    Ok(artist_facets(rows))
}

fn artist_facets(rows: Vec<(String, Option<String>, Option<i64>, Option<i64>, Option<String>, i64)>) -> ArtistFacets {
    use std::collections::HashMap;
    // Un genre par nom sans la casse ; son nom, l'orthographe qui porte le plus de titres.
    let mut spellings: HashMap<String, HashMap<String, i64>> = HashMap::new();
    for (_, genre, _, _, _, n) in &rows {
        if let Some(g) = genre {
            *spellings.entry(g.to_lowercase()).or_default().entry(g.clone()).or_default() += n;
        }
    }
    let mut keys: Vec<(String, String)> = spellings
        .into_iter()
        .map(|(k, s)| {
            let name = s.into_iter().max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0))).map(|x| x.0).unwrap_or_default();
            (k, name)
        })
        .collect();
    keys.sort();
    let index: HashMap<String, usize> = keys.iter().enumerate().map(|(i, (k, _))| (k.clone(), i)).collect();

    // Deux orthographes d'un même genre chez un artiste : une seule combinaison.
    let mut merged: HashMap<String, HashMap<(Option<usize>, Option<i64>, Option<&'static str>, Option<String>), i64>> = HashMap::new();
    for (artist, genre, decade, rank, format, n) in rows {
        let key = (genre.map(|g| index[&g.to_lowercase()]), decade, rank.and_then(crate::service::library::track_facets::tier_of_rank), format);
        *merged.entry(artist).or_default().entry(key).or_default() += n;
    }
    ArtistFacets {
        genres: keys.into_iter().map(|(_, name)| name).collect(),
        artists: merged
            .into_iter()
            .map(|(a, combos)| {
                let mut list: Vec<_> = combos.into_iter().map(|((g, d, t, f), n)| (g, d, t, f, n)).collect();
                list.sort();
                (a, list)
            })
            .collect(),
    }
}

pub async fn get_similar_artists(
    pool: &SqlitePool,
    library_id: i64,
    artist_id: String,
    limit: Option<i64>,
) -> Result<Vec<ArtistListRow>, String> {
    let limit = limit.unwrap_or(10);
    LibraryArtistRepository::find_similar_artists(pool, library_id, &artist_id, limit)
        .await
        .map_err(|e| format!("Lecture des artistes proches impossible : {}", e))
}

#[cfg(test)]
mod tests_artist_facets {
    use super::artist_facets;

    /// « Rock » et « rock » : un seul genre, nommé par l'orthographe la plus fournie, et une
    /// seule combinaison chez l'artiste qui a les deux.
    #[test]
    fn spellings_of_a_genre_merge() {
        let row = |a: &str, g: Option<&str>, n| (a.to_string(), g.map(str::to_string), Some(1990), Some(4), Some("FLAC".to_string()), n);
        let f = artist_facets(vec![row("a1", Some("rock"), 1), row("a1", Some("Rock"), 2), row("a2", Some("Jazz"), 3), row("a2", None, 1)]);
        assert_eq!(f.genres, ["Jazz", "Rock"]);
        assert_eq!(f.artists["a1"], [(Some(1), Some(1990), Some("cd"), Some("FLAC".to_string()), 3)]);
        assert_eq!(f.artists["a2"], [(None, Some(1990), Some("cd"), Some("FLAC".to_string()), 1), (Some(0), Some(1990), Some("cd"), Some("FLAC".to_string()), 3)]);
    }
}

#[cfg(test)]
mod tests_sort {
    use super::resolve_sort;

    #[test]
    fn a_known_column_gives_its_expression_without_binding() {
        let (expr, bind) = resolve_sort(Some("duration"));
        assert_eq!(expr, "lt.duration");
        assert!(bind.is_none());
    }

    #[test]
    fn an_unknown_key_falls_back_to_natural_order() {
        // Le point important n'est pas la valeur rendue mais qu'aucune clé
        // étrangère ne puisse atteindre le SQL : tout ce qui n'est pas prévu
        // donne la même expression close.
        let (expected, _) = resolve_sort(None);
        for key in ["", "lt.title; DROP TABLE library_tracks", "../../etc", "RANDOM()"] {
            let (expr, bind) = resolve_sort(Some(key));
            assert_eq!(expr, expected, "clé : {key}");
            assert!(bind.is_none(), "clé : {key}");
        }
    }

    #[test]
    fn a_named_field_goes_out_as_a_bound_path() {
        let (expr, bind) = resolve_sort(Some("tag:composer"));
        assert_eq!(expr, "json_extract(lt.tags, ?) COLLATE NOCASE");
        assert_eq!(bind.as_deref(), Some("$.composer"));
    }

    #[test]
    fn a_free_tag_goes_out_as_a_bound_value() {
        let (expr, bind) = resolve_sort(Some("tag:custom:Label"));
        assert!(expr.contains("json_each"), "expression : {expr}");
        assert_eq!(bind.as_deref(), Some("Label"));
    }

    #[test]
    fn a_tag_name_never_joins_the_query_text() {
        // Un fichier de la bibliothèque peut porter n'importe quel nom de tag,
        // y compris hostile. L'expression rendue ne doit jamais le contenir :
        // il ne circule que comme valeur liée, que le moteur ne réinterprète
        // pas comme du code.
        let bad = [
            "x'; DROP TABLE library_tracks; --",
            "a\" OR 1=1 --",
            "'||(SELECT value FROM settings)||'",
        ];

        for name in bad {
            for key in [format!("tag:custom:{name}"), format!("tag:{name}")] {
                let (expr, bind) = resolve_sort(Some(&key));
                assert!(
                    !expr.contains(name),
                    "le nom a fuité dans l'expression : {expr}"
                );
                assert!(bind.is_some(), "le nom doit partir en liaison : {key}");
                assert!(
                    bind.as_deref().unwrap().contains(name),
                    "le nom doit être porté par la liaison"
                );
            }
        }
    }
}
