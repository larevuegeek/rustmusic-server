//! API compatible Subsonic (`/rest/{méthode}` ou `/rest/{méthode}.view`) pour les
//! applications mobiles existantes : DSub, Symfonium, play:Sub, Substreamer…
//!
//! Un accès d'application est lié à un profil (Réglages › Applications) : les
//! « dossiers musicaux » sont ses bibliothèques, et chaque identifiant reçu est
//! vérifié comme appartenant à l'une d'elles. Identifiants : `ar-{bibliothèque}-{artiste}`,
//! `al-{album}`, `tr-{morceau}`, `pl-{playlist}`.

use std::collections::{BTreeMap, HashMap, HashSet};

use axum::body::Bytes;
use axum::extract::{Path, RawQuery, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use karbon::error::AppResult;
use karbon::http::AppState;
use karbon_audio::streaming::{StreamFormat, StreamOptions};
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::controller::stream::download_name;
use crate::core::cue::virtual_path;
use crate::core::smart_playlist::related_mix::MixSeed;
use crate::service::library::{catalog, genre_mix, library_management, search_service};
use crate::service::scrobble::scrobble_accounts;
use crate::service::playlist::{playlist_service, playlist_view};
use crate::entity::library::library::Library;
use crate::entity::playlist::playlist::Playlist;
use crate::entity::search::search_result::SearchResult;
use crate::request::library::library::TracksQuery;
use crate::service::library::search_service::SearchLimits;
use crate::utils::date::sql_datetime::SQL_DATETIME;
use crate::query::album::album_list_row::AlbumListRow;
use crate::query::track::track_list_row::TrackListRow;
use crate::repository::library::library_access_repository::LibraryAccessRepository;
use crate::repository::library::library_dirs_repository::LibraryDirRepository;
use crate::repository::subsonic::{SubsonicCredential, SubsonicRepository};
use crate::service::subsonic::subsonic_service::{Params, SubsonicError, authenticate, respond};
use crate::utils::files::track_path;
use crate::utils::http::audio_response::{audio_response, download_response, lossy_bitrate};
use crate::utils::library::thumbnail_helper::resolve_thumbnail;

type Outcome = Result<Value, SubsonicError>;

/// Le profil appelant et ses bibliothèques.
struct Caller {
    profile_id: i64,
    login: String,
    libraries: Vec<Library>,
    /// Dossiers de ses bibliothèques : chemins relatifs des morceaux.
    roots: Vec<String>,
}

impl Caller {
    fn owns(&self, library_id: i64) -> bool {
        self.libraries.iter().any(|l| l.id == library_id)
    }

    /// Les bibliothèques visées (`musicFolderId`, sinon toutes).
    fn scope(&self, params: &Params) -> Vec<i64> {
        match params.get("musicFolderId").and_then(|v| v.parse::<i64>().ok()) {
            Some(id) if self.owns(id) => vec![id],
            _ => self.libraries.iter().map(|l| l.id).collect(),
        }
    }
}

fn db(e: impl std::fmt::Display) -> SubsonicError {
    SubsonicError::generic(e.to_string())
}

fn prefixed<'a>(id: &'a str, prefix: &str) -> Result<&'a str, SubsonicError> {
    id.strip_prefix(prefix).ok_or_else(|| SubsonicError::not_found("Élément"))
}

// ─── Conversions vers les entrées Subsonic ───

/// Débit en kbit/s : certains formats l'enregistrent en bit/s.
fn as_kbps(bitrate: i32) -> i32 {
    if bitrate > 10_000 { bitrate / 1000 } else { bitrate }
}

/// Le flux Subsonic suit la règle d'un navigateur : FLAC et WAVE jusqu'à 24 bits, MP3,
/// AAC, Vorbis et Opus partent tels quels, le reste (DSD, SACD, ALAC, APE, WMA…) en FLAC.
/// Dit d'après la fiche (format, profondeur), sans rouvrir le fichier. Une piste de feuille
/// CUE n'est qu'un passage : toujours convertie.
fn served_as_is(row: &TrackListRow) -> bool {
    if track_path::is_virtual(&row.path) {
        return false;
    }
    let up_to_24 = row.bits_per_sample.is_none_or(|bits| bits <= 24);
    match row.audio_format.as_deref() {
        Some("FLAC" | "WAV") => up_to_24,
        Some("MP3" | "AAC" | "OGG" | "OPUS") => true,
        Some(_) => false,
        None => matches!(row.extension.trim_start_matches('.').to_ascii_lowercase().as_str(), "mp3" | "ogg" | "opus"),
    }
}

/// Chemin relatif au dossier de la bibliothèque, jamais absolu ; le nom seul hors des dossiers.
/// Piste CUE : le dossier de son fichier, un nom propre à la piste.
fn song_path(row: &TrackListRow, roots: &[String]) -> String {
    let relative = track_path::relative_to_roots(track_path::fs_path(&row.path), roots);
    if !virtual_path::is_virtual(&row.path) {
        return relative.unwrap_or_else(|| row.filename.clone());
    }
    let name = download_name(&row.path, "audio/flac");
    match relative.as_deref().and_then(|r| r.rsplit_once('/')) {
        Some((dir, _)) => format!("{dir}/{name}"),
        None => name,
    }
}

pub(crate) fn song(row: &TrackListRow, roots: &[String]) -> Value {
    let suffix = row.extension.trim_start_matches('.').to_ascii_lowercase();
    let mut song = json!({
        "id": format!("tr-{}", row.id),
        "isDir": false,
        "title": row.title,
        "size": row.size,
        "suffix": suffix,
        "contentType": row.mime_type.clone().unwrap_or_else(|| "audio/flac".into()),
        "type": "music",
        "mediaType": "song",
        "discNumber": row.disc_number,
        "playCount": row.play_count,
        "created": row.created_at.to_rfc3339(),
        "path": song_path(row, roots),
    });
    let map = song.as_object_mut().expect("objet");
    let mut put = |key: &str, value: Value| {
        if !value.is_null() {
            map.insert(key.into(), value);
        }
    };
    // Converti au fil de l'eau : le client doit savoir ce qu'il recevra vraiment.
    let cue = virtual_path::is_virtual(&row.path);
    if !cue && !served_as_is(row) {
        put("transcodedSuffix", json!("flac"));
        put("transcodedContentType", json!("audio/flac"));
    }
    put("album", json!(row.album));
    put("artist", json!(row.artist));
    put("track", json!(row.track_number));
    put("year", json!(row.year.as_deref().and_then(|y| y.get(..4)).and_then(|y| y.parse::<i32>().ok())));
    put("genre", json!(row.genre));
    put("duration", json!(row.duration.map(|d| d.round() as i64)));
    put("bitRate", json!(row.bitrate.map(as_kbps)));
    put("bitDepth", json!(row.bits_per_sample));
    put("samplingRate", json!(row.sample_rate));
    put("channelCount", json!(row.channels));
    put("userRating", json!(row.rating.map(|r| r.round() as i64)));
    if let Some(album) = &row.album_id {
        put("parent", json!(format!("al-{album}")));
        put("albumId", json!(format!("al-{album}")));
        put("coverArt", json!(format!("al-{album}")));
    } else if row.thumbnail_path.is_some() {
        put("coverArt", json!(format!("tr-{}", row.id)));
    }
    if row.favorite {
        put("starred", json!(row.updated_at.to_rfc3339()));
    }
    if cue {
        // Aucun fichier d'origine : un FLAC, de taille inconnue, au nom propre à la piste.
        put("suffix", json!("flac"));
        put("contentType", json!("audio/flac"));
        map.remove("size");
    }
    song
}

fn album(row: &AlbumListRow) -> Value {
    let mut album = json!({
        "id": format!("al-{}", row.id),
        "name": row.title,
        "title": row.title,
        "album": row.title,
        "isDir": true,
        "artist": row.artist,
        "songCount": row.total_tracks,
        "duration": row.total_duration.round() as i64,
        "created": row.created_at.to_rfc3339(),
        "coverArt": format!("al-{}", row.id),
    });
    let map = album.as_object_mut().expect("objet");
    if let Some(artist) = &row.artist_id {
        map.insert("artistId".into(), json!(format!("ar-{}-{artist}", row.library_id)));
        map.insert("parent".into(), json!(format!("ar-{}-{artist}", row.library_id)));
    }
    if let Some(year) = row.year {
        map.insert("year".into(), json!(year));
    }
    if let Some(genre) = &row.genre {
        map.insert("genre".into(), json!(genre));
    }
    album
}

/// Les artistes des bibliothèques, rangés par initiale (`getArtists`, `getIndexes`).
async fn artist_index(pool: &SqlitePool, libraries: &[i64], key: &str) -> Outcome {
    let mut index: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for library in libraries {
        for artist in catalog::get_artists(pool, *library).await.map_err(db)? {
            let letter = artist.name.chars().next().filter(|c| c.is_alphabetic()).map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "#".into());
            index.entry(letter).or_default().push(json!({
                "id": format!("ar-{library}-{}", artist.id),
                "name": artist.name,
                "albumCount": artist.total_albums,
                "coverArt": format!("ar-{library}-{}", artist.id),
            }));
        }
    }
    let index: Vec<Value> = index.into_iter().map(|(name, artist)| json!({ "name": name, "artist": artist })).collect();
    Ok(json!({ key: { "ignoredArticles": "The El La Le Les Los", "index": index } }))
}

// ─── Vérifications d'appartenance ───

async fn owned_album(pool: &SqlitePool, caller: &Caller, id: &str) -> Result<String, SubsonicError> {
    let album = prefixed(id, "al-")?;
    let library = LibraryAccessRepository::library_of_album(pool, album).await.map_err(db)?;
    library.filter(|l| caller.owns(*l)).map(|_| album.to_string()).ok_or_else(|| SubsonicError::not_found("Album"))
}

async fn owned_artist(pool: &SqlitePool, caller: &Caller, id: &str) -> Result<(i64, String), SubsonicError> {
    let rest = prefixed(id, "ar-")?;
    let (library, artist) = rest.split_once('-').ok_or_else(|| SubsonicError::not_found("Artiste"))?;
    let library: i64 = library.parse().map_err(|_| SubsonicError::not_found("Artiste"))?;
    if !caller.owns(library) || !LibraryAccessRepository::artist_in_library(pool, artist, library).await.map_err(db)? {
        return Err(SubsonicError::not_found("Artiste"));
    }
    Ok((library, artist.to_string()))
}

async fn owned_track(pool: &SqlitePool, caller: &Caller, id: &str) -> Result<TrackListRow, SubsonicError> {
    let track = prefixed(id, "tr-")?;
    let library = LibraryAccessRepository::library_of_track(pool, track).await.map_err(db)?;
    if !library.is_some_and(|l| caller.owns(l)) {
        return Err(SubsonicError::not_found("Morceau"));
    }
    SubsonicRepository::tracks_by_ids(pool, &[track.to_string()]).await.map_err(db)?.into_iter().next().ok_or_else(|| SubsonicError::not_found("Morceau"))
}

/// Ce autour de quoi tirer un mix : un morceau, un album ou un artiste du profil.
async fn mix_seed(pool: &SqlitePool, caller: &Caller, id: &str) -> Result<(i64, MixSeed), SubsonicError> {
    if id.starts_with("ar-") {
        return owned_artist(pool, caller, id).await.map(|(library, artist)| (library, MixSeed::Artist(artist)));
    }
    let (library, seed) = if id.starts_with("al-") {
        let album = owned_album(pool, caller, id).await?;
        (LibraryAccessRepository::library_of_album(pool, &album).await.map_err(db)?, MixSeed::Album(vec![album]))
    } else {
        let track = owned_track(pool, caller, id).await?.id;
        (LibraryAccessRepository::library_of_track(pool, &track).await.map_err(db)?, MixSeed::Track(track))
    };
    library.map(|library| (library, seed)).ok_or_else(|| SubsonicError::not_found("Élément"))
}

/// Débit AAC (bits/s) d'un `stream` Subsonic, `None` pour le fichier (ou le flux sans
/// perte). `maxBitRate` (kbit/s, 0 = sans limite) n'impose l'AAC qu'à un fichier plus
/// lourd ; un format avec perte demandé (`aac`, `mp3`, `opus`…) sans débit prend 160.
fn lossy_target(params: &Params, track: &TrackListRow) -> Option<u32> {
    let max = params.get("maxBitRate").and_then(|value| value.parse::<u32>().ok()).filter(|&max| max > 0);
    let wants_lossy = params.get("format").is_some_and(|format| matches!(format, "aac" | "mp3" | "opus" | "ogg" | "m4a"));
    // Une piste CUE avec perte part en FLAC : le débit du fichier ne dit plus celui du flux.
    let decoded = virtual_path::is_virtual(&track.path) && matches!(track.audio_format.as_deref(), Some("MP3" | "AAC" | "OGG" | "OPUS"));
    let source_kbps = track.bitrate.map(as_kbps).filter(|&b| b > 0 && !decoded);
    match max {
        Some(max) if source_kbps.is_none_or(|source| source as u32 > max) => Some(lossy_bitrate(max)),
        Some(_) => None,
        None if wants_lossy => Some(lossy_bitrate(160)),
        None => None,
    }
}

async fn owned_playlist(pool: &SqlitePool, caller: &Caller, id: &str) -> Result<i64, SubsonicError> {
    let playlist: i64 = prefixed(id, "pl-")?.parse().map_err(|_| SubsonicError::not_found("Playlist"))?;
    match LibraryAccessRepository::profile_of_playlist(pool, playlist).await.map_err(db)? {
        Some(owner) if owner == caller.profile_id => Ok(playlist),
        _ => Err(SubsonicError::not_found("Playlist")),
    }
}

// ─── Méthodes ───

async fn albums_in(pool: &SqlitePool, libraries: &[i64]) -> Result<Vec<AlbumListRow>, SubsonicError> {
    let mut all = Vec::new();
    for library in libraries {
        all.extend(catalog::get_albums(pool, *library, None).await.map_err(db)?.into_iter().filter(|a| !a.participation));
    }
    Ok(all)
}

async fn album_list(pool: &SqlitePool, caller: &Caller, params: &Params, key: &str) -> Outcome {
    let kind = params.require("type")?;
    let size = params.number("size", 10).clamp(1, 500) as usize;
    let offset = params.number("offset", 0).max(0) as usize;
    let libraries = caller.scope(params);
    let mut albums = albums_in(pool, &libraries).await?;

    match kind {
        "random" => {
            use rand::seq::SliceRandom;
            albums.shuffle(&mut rand::rng());
        }
        "newest" => albums.sort_by(|a, b| b.created_at.cmp(&a.created_at)),
        "alphabeticalByName" => albums.sort_by_key(|a| a.title.to_lowercase()),
        "alphabeticalByArtist" => albums.sort_by_key(|a| (a.artist.to_lowercase(), a.year)),
        "byYear" => {
            let from = params.number("fromYear", 0) as i32;
            let to = params.number("toYear", 9999) as i32;
            let (low, high) = (from.min(to), from.max(to));
            albums.retain(|a| a.year.is_some_and(|y| y >= low && y <= high));
            albums.sort_by_key(|a| a.year);
            if from > to {
                albums.reverse();
            }
        }
        "byGenre" => {
            let genre = params.require("genre")?.to_lowercase();
            albums.retain(|a| a.genre.as_deref().is_some_and(|g| g.to_lowercase() == genre));
        }
        "frequent" | "recent" => {
            let mut plays: HashMap<String, (i64, Option<String>)> = HashMap::new();
            for library in &libraries {
                for (album, count, last) in SubsonicRepository::album_plays(pool, *library).await.map_err(db)? {
                    plays.insert(album, (count, last));
                }
            }
            albums.retain(|a| plays.get(&a.id).is_some_and(|(count, _)| *count > 0));
            if kind == "frequent" {
                albums.sort_by_key(|a| std::cmp::Reverse(plays.get(&a.id).map(|p| p.0)));
            } else {
                albums.sort_by(|a, b| plays.get(&b.id).and_then(|p| p.1.clone()).cmp(&plays.get(&a.id).and_then(|p| p.1.clone())));
            }
        }
        "starred" | "highest" => {
            let liked = liked_tracks(pool, caller).await?;
            let starred: HashSet<String> = liked.iter().filter_map(|t| t.album_id.clone()).collect();
            albums.retain(|a| starred.contains(&a.id));
        }
        other => return Err(SubsonicError::generic(format!("Type de liste inconnu : {other}"))),
    }

    let page: Vec<Value> = albums.iter().skip(offset).take(size).map(album).collect();
    Ok(json!({ key: { "album": page } }))
}

async fn liked_tracks(pool: &SqlitePool, caller: &Caller) -> Result<Vec<TrackListRow>, SubsonicError> {
    let liked = playlist_service::get_tracks_liked(pool, caller.profile_id).await.map_err(db)?;
    playlist_view::get_tracks_view_by_paths(pool, caller.profile_id, liked.into_iter().map(|l| l.path).collect()).await.map_err(db)
}

/// Une page demandée par `{sorte}Count` et `{sorte}Offset`.
struct Page {
    offset: usize,
    count: usize,
}

impl Page {
    fn of(params: &Params, kind: &str) -> Self {
        let read = |suffix: &str, default: i64| params.number(&format!("{kind}{suffix}"), default).max(0) as usize;
        Self { offset: read("Offset", 0), count: read("Count", 20) }
    }

    fn cut<T>(&self, items: impl Iterator<Item = T>) -> Vec<T> {
        items.skip(self.offset).take(self.count).collect()
    }
}

/// Requête vide de `search2`/`search3` (synchronisation de certaines applications) :
/// tous les artistes, albums et morceaux, page par page.
async fn browse_all(pool: &SqlitePool, caller: &Caller, params: &Params, key: &str) -> Outcome {
    let libraries = caller.scope(params);
    let (artist_page, album_page, song_page) = (Page::of(params, "artist"), Page::of(params, "album"), Page::of(params, "song"));

    let mut artists = Vec::new();
    if artist_page.count > 0 {
        for library in &libraries {
            for artist in catalog::get_artists(pool, *library).await.map_err(db)? {
                let id = format!("ar-{library}-{}", artist.id);
                artists.push(json!({ "id": id, "name": artist.name, "albumCount": artist.total_albums, "coverArt": id }));
            }
        }
    }

    let mut albums = if album_page.count > 0 { albums_in(pool, &libraries).await? } else { Vec::new() };
    albums.sort_by_key(|a| a.title.to_lowercase());

    // Les bibliothèques se suivent : le décalage s'use d'abord sur les premières.
    let mut songs: Vec<Value> = Vec::new();
    let mut skip = song_page.offset as i64;
    for library in &libraries {
        let left = song_page.count.saturating_sub(songs.len()) as i64;
        if left == 0 {
            break;
        }
        let page = catalog::get_tracks_paginated(pool, *library, skip, left, &TracksQuery::default()).await.map_err(db)?;
        songs.extend(page.tracks.iter().map(|row| song(row, &caller.roots)));
        skip = (skip - page.total).max(0);
    }

    Ok(json!({ key: { "artist": artist_page.cut(artists.into_iter()), "album": album_page.cut(albums.iter()).into_iter().map(album).collect::<Vec<_>>(), "song": songs } }))
}

async fn search(pool: &SqlitePool, caller: &Caller, params: &Params, key: &str) -> Outcome {
    let query = params.get("query").unwrap_or("").trim_matches('"');
    if query.is_empty() {
        return browse_all(pool, caller, params, key).await;
    }

    let libraries = caller.scope(params);
    let (artist_page, album_page, song_page) = (Page::of(params, "artist"), Page::of(params, "album"), Page::of(params, "song"));
    // Une seule bibliothèque visée : le tri se fait ici, sur tous les résultats.
    let filtered = libraries.len() < caller.libraries.len();
    let limit = |page: &Page| if filtered { -1 } else { page.offset.saturating_add(page.count).min(100_000) as i64 };
    let limits = SearchLimits { tracks: limit(&song_page), albums: limit(&album_page), artists: limit(&artist_page) };
    let found = search_service::search_by_kind(pool, query, limits, caller.profile_id).await.map_err(db)?;
    let in_scope = |r: &SearchResult| r.library_id.is_some_and(|l| libraries.contains(&l));

    let artists: Vec<Value> = artist_page
        .cut(found.artists.into_iter().filter(in_scope))
        .into_iter()
        .map(|r| {
            let id = format!("ar-{}-{}", r.library_id.unwrap_or_default(), r.id);
            json!({ "id": id, "name": r.title, "coverArt": id })
        })
        .collect();

    let album_ids: Vec<String> = album_page.cut(found.albums.into_iter().filter(in_scope).map(|r| r.id));
    let all_albums = if album_ids.is_empty() { Vec::new() } else { albums_in(pool, &libraries).await? };
    let albums: Vec<Value> = album_ids.iter().filter_map(|id| all_albums.iter().find(|a| &a.id == id)).map(album).collect();

    let track_ids: Vec<String> = song_page.cut(found.tracks.into_iter().filter(in_scope).map(|r| r.id));
    let songs: Vec<Value> = SubsonicRepository::tracks_by_ids(pool, &track_ids).await.map_err(db)?.iter().map(|row| song(row, &caller.roots)).collect();
    Ok(json!({ key: { "artist": artists, "album": albums, "song": songs } }))
}

/// Une date de la base (`CURRENT_TIMESTAMP`, UTC) au format ISO 8601 du protocole.
fn iso_date(sql: &str) -> String {
    chrono::NaiveDateTime::parse_from_str(sql, SQL_DATETIME).map_or_else(|_| sql.to_string(), |date| date.and_utc().to_rfc3339())
}

/// Une playlist telle que `getPlaylists` et `getPlaylist` la décrivent.
fn playlist_entry(playlist: &Playlist, owner: &str) -> Value {
    json!({
        "id": format!("pl-{}", playlist.id),
        "name": playlist.name,
        "comment": playlist.description,
        "owner": owner,
        "public": false,
        "songCount": playlist.track_count,
        "duration": playlist.duration,
        "created": iso_date(&playlist.created_at),
        "changed": iso_date(playlist.updated_at.as_deref().unwrap_or(&playlist.created_at)),
    })
}

async fn call(state: &AppState, caller: &Caller, method: &str, params: &Params) -> Outcome {
    let pool = state.db.pool();
    match method {
        "ping" => Ok(json!({})),
        "getLicense" => Ok(json!({ "license": { "valid": true, "email": "", "licenseExpires": "2099-12-31T00:00:00Z" } })),
        "getOpenSubsonicExtensions" => Ok(json!({ "openSubsonicExtensions": [] })),
        "getUser" => Ok(json!({ "user": {
            "username": caller.login, "scrobblingEnabled": true, "adminRole": false, "settingsRole": false,
            "downloadRole": true, "uploadRole": false, "playlistRole": true, "coverArtRole": false, "commentRole": false,
            "podcastRole": false, "streamRole": true, "jukeboxRole": false, "shareRole": false, "videoConversionRole": false,
            "folder": caller.libraries.iter().map(|l| l.id).collect::<Vec<_>>(),
        } })),
        "getMusicFolders" => Ok(json!({ "musicFolders": { "musicFolder": caller.libraries.iter().map(|l| json!({ "id": l.id, "name": l.name })).collect::<Vec<_>>() } })),
        "getArtists" => artist_index(pool, &caller.scope(params), "artists").await,
        "getIndexes" => artist_index(pool, &caller.scope(params), "indexes").await.map(|mut v| {
            v["indexes"]["lastModified"] = json!(0);
            v
        }),
        "getArtist" | "getMusicDirectory" if params.require("id")?.starts_with("ar-") => {
            let id = params.require("id")?;
            let (library, artist) = owned_artist(pool, caller, id).await?;
            let info = catalog::get_artist(pool, artist.clone(), &[library]).await.ok();
            let albums: Vec<Value> = catalog::get_albums_by_artist(pool, library, artist).await.map_err(db)?.iter().map(album).collect();
            let name = info.map(|a| a.name).unwrap_or_default();
            Ok(if method == "getArtist" {
                json!({ "artist": { "id": id, "name": name, "albumCount": albums.len(), "coverArt": id, "album": albums } })
            } else {
                json!({ "directory": { "id": id, "name": name, "child": albums } })
            })
        }
        "getAlbum" | "getMusicDirectory" => {
            let id = params.require("id")?;
            let album_id = owned_album(pool, caller, id).await?;
            let detail = catalog::get_album(pool, album_id.clone()).await.map_err(|_| SubsonicError::not_found("Album"))?;
            let songs: Vec<Value> = catalog::get_tracks_by_album(pool, detail.library_id, album_id).await.map_err(db)?.iter().map(|row| song(row, &caller.roots)).collect();
            Ok(if method == "getAlbum" {
                json!({ "album": {
                    "id": id, "name": detail.title, "artist": detail.artist, "artistId": format!("ar-{}-{}", detail.library_id, detail.artist_id),
                    "coverArt": id, "songCount": songs.len(), "duration": detail.total_duration.round() as i64,
                    "year": detail.year, "genre": detail.genre, "created": detail.created_at.to_rfc3339(), "song": songs,
                } })
            } else {
                json!({ "directory": { "id": id, "name": detail.title, "parent": format!("ar-{}-{}", detail.library_id, detail.artist_id), "child": songs } })
            })
        }
        "getSong" => Ok(json!({ "song": song(&owned_track(pool, caller, params.require("id")?).await?, &caller.roots) })),
        "getAlbumList" => album_list(pool, caller, params, "albumList").await,
        "getAlbumList2" => album_list(pool, caller, params, "albumList2").await,
        "getRandomSongs" => {
            let size = params.number("size", 10).clamp(1, 500);
            let mut songs = Vec::new();
            for library in caller.scope(params) {
                songs.extend(genre_mix::get_mix_tracks(pool, library, "hasard".into(), params.get("genre").map(str::to_string), None, None, size).await.map_err(db)?);
            }
            use rand::seq::SliceRandom;
            songs.shuffle(&mut rand::rng());
            Ok(json!({ "randomSongs": { "song": songs.iter().take(size as usize).map(|row| song(row, &caller.roots)).collect::<Vec<_>>() } }))
        }
        "getGenres" => {
            let mut genres: BTreeMap<String, (i64, i64)> = BTreeMap::new();
            for library in caller.scope(params) {
                for genre in genre_mix::get_genres(pool, library, &genre_mix::GenreFilter::default()).await.map_err(db)? {
                    let entry = genres.entry(genre.name).or_default();
                    entry.0 += genre.total_tracks;
                    entry.1 += genre.total_albums;
                }
            }
            let list: Vec<Value> = genres.into_iter().map(|(name, (songs, albums))| json!({ "value": name, "songCount": songs, "albumCount": albums })).collect();
            Ok(json!({ "genres": { "genre": list } }))
        }
        "getSongsByGenre" => {
            let genre = params.require("genre")?.to_string();
            let (count, offset) = (params.number("count", 10).clamp(1, 500) as usize, params.number("offset", 0).max(0) as usize);
            let mut songs = Vec::new();
            for library in caller.scope(params) {
                songs.extend(genre_mix::get_tracks_by_genre(pool, library, genre.clone()).await.map_err(db)?);
            }
            Ok(json!({ "songsByGenre": { "song": songs.iter().skip(offset).take(count).map(|row| song(row, &caller.roots)).collect::<Vec<_>>() } }))
        }
        "search2" => search(pool, caller, params, "searchResult2").await,
        "search3" => search(pool, caller, params, "searchResult3").await,
        "getStarred" | "getStarred2" => {
            let songs: Vec<Value> = liked_tracks(pool, caller).await?.iter().map(|row| song(row, &caller.roots)).collect();
            let key = if method == "getStarred" { "starred" } else { "starred2" };
            Ok(json!({ key: { "song": songs, "album": [], "artist": [] } }))
        }
        "star" | "unstar" => {
            for id in params.all("id") {
                let track = owned_track(pool, caller, &id).await?;
                let result = if method == "star" {
                    playlist_service::add_track_liked(pool, track.path, caller.profile_id).await.map(|_| ())
                } else {
                    playlist_service::remove_track_liked(pool, track.path, caller.profile_id).await
                };
                result.map_err(db)?;
            }
            Ok(json!({}))
        }
        "scrobble" => {
            let submission = params.get("submission") != Some("false");
            // Un `time` par `id`, dans le même ordre (écoutes hors ligne envoyées d'un coup).
            let times = params.all("time");
            for (i, id) in params.all("id").iter().enumerate() {
                let track = owned_track(pool, caller, id).await?;
                if submission {
                    if let Err(e) = catalog::mark_track_played(pool, caller.profile_id, track.path.clone()).await {
                        tracing::warn!("Subsonic : écoute de {} non comptée : {e}", track.path);
                    }
                    let at = times.get(i).and_then(|t| t.parse::<i64>().ok()).map(|ms| ms / 1000).unwrap_or_else(|| chrono::Utc::now().timestamp());
                    // Jamais en erreur : les envois ratés sont journalisés par le service.
                    let _ = scrobble_accounts::scrobble_listen(pool, caller.profile_id, track.path, at).await;
                } else {
                    let _ = scrobble_accounts::scrobble_now_playing(pool, caller.profile_id, track.path).await;
                }
            }
            Ok(json!({}))
        }
        "getPlaylists" => {
            let playlists = playlist_service::get_playlists(pool, caller.profile_id).await.map_err(db)?;
            let list: Vec<Value> = playlists.iter().map(|p| playlist_entry(p, &caller.login)).collect();
            Ok(json!({ "playlists": { "playlist": list } }))
        }
        "getPlaylist" => {
            let id = params.require("id")?;
            let playlist_id = owned_playlist(pool, caller, id).await?;
            let playlist = playlist_service::get_playlist(pool, playlist_id).await.map_err(db)?;
            let rows = playlist_service::get_playlist_tracks(pool, playlist_id).await.map_err(db)?;
            let ids: Vec<String> = rows.into_iter().map(|r| r.library_track_id).collect();
            let songs: Vec<Value> = SubsonicRepository::tracks_by_ids(pool, &ids).await.map_err(db)?.iter().map(|row| song(row, &caller.roots)).collect();
            let mut entry = playlist_entry(&playlist, &caller.login);
            entry["songCount"] = json!(songs.len());
            entry["entry"] = json!(songs);
            Ok(json!({ "playlist": entry }))
        }
        "getArtistInfo" | "getArtistInfo2" | "getAlbumInfo" | "getAlbumInfo2" => {
            let key = match method {
                "getArtistInfo" => "artistInfo",
                "getArtistInfo2" => "artistInfo2",
                "getAlbumInfo" => "albumInfo",
                _ => "albumInfo2",
            };
            Ok(json!({ key: {} }))
        }
        "getSimilarSongs" | "getSimilarSongs2" => {
            let (library, seed) = mix_seed(pool, caller, params.require("id")?).await?;
            let count = params.number("count", 50).clamp(1, 200);
            // Le morceau demandé, l'application le joue déjà.
            let mut songs = genre_mix::get_related_mix(pool, library, &seed, count + 1).await.map_err(db)?;
            songs.retain(|row| seed != MixSeed::Track(row.id.clone()));
            let songs: Vec<Value> = songs.iter().take(count as usize).map(|row| song(row, &caller.roots)).collect();
            let key = if method == "getSimilarSongs" { "similarSongs" } else { "similarSongs2" };
            Ok(json!({ key: { "song": songs } }))
        }
        "getTopSongs" => Ok(json!({ "topSongs": {} })),
        "getNowPlaying" => Ok(json!({ "nowPlaying": {} })),
        "getScanStatus" => Ok(json!({ "scanStatus": { "scanning": crate::service::library::library_service::IMPORT.is_running() } })),
        other => Err(SubsonicError { code: 0, message: format!("Méthode non prise en charge : {other}") }),
    }
}

/// Pochette d'un album, d'un morceau ou d'un artiste.
async fn cover(state: &AppState, caller: &Caller, params: &Params) -> Result<Response, SubsonicError> {
    let pool = state.db.pool();
    let id = params.require("id")?;
    let path = if id.starts_with("al-") {
        let album = owned_album(pool, caller, id).await?;
        let detail = catalog::get_album(pool, album).await.map_err(|_| SubsonicError::not_found("Pochette"))?;
        detail.cover_url.or(detail.thumbnail_path)
    } else if id.starts_with("tr-") {
        owned_track(pool, caller, id).await?.thumbnail_path
    } else {
        let (library, artist) = owned_artist(pool, caller, id).await?;
        catalog::get_artist(pool, artist, &[library]).await.ok().and_then(|a| a.thumbnail_path)
    };
    let path = path.ok_or_else(|| SubsonicError::not_found("Pochette"))?;

    // Une miniature suffit aux listes ; la taille d'origine au-delà de 300 px
    let small = params.number("size", 1000) <= 300;
    let served = tokio::task::spawn_blocking(move || if small { resolve_thumbnail(&path).unwrap_or(path) } else { path })
        .await
        .map_err(db)?;
    let bytes = tokio::fs::read(&served).await.map_err(|_| SubsonicError::not_found("Pochette"))?;
    let mime = if served.to_ascii_lowercase().ends_with(".png") { "image/png" } else if served.to_ascii_lowercase().ends_with(".webp") { "image/webp" } else { "image/jpeg" };
    Ok(([(CONTENT_TYPE, mime), (CACHE_CONTROL, "private, max-age=604800")], bytes).into_response())
}

async fn dispatch(state: AppState, method: String, query: Option<String>, headers: HeaderMap, body: Bytes) -> Response {
    let method = method.trim_end_matches(".view").to_string();
    let form = if headers.get(CONTENT_TYPE).and_then(|v| v.to_str().ok()).is_some_and(|v| v.starts_with("application/x-www-form-urlencoded")) {
        String::from_utf8_lossy(&body).into_owned()
    } else {
        String::new()
    };
    let params = Params::parse(&[query.as_deref().unwrap_or(""), &form]);
    let json_format = params.json();
    let pool = state.db.pool();

    let credential: SubsonicCredential = match authenticate(pool, &params).await {
        Ok(credential) => credential,
        Err(error) => return respond(json_format, Err(error)),
    };
    let libraries = match library_management::get_libraries(pool, credential.profil_id).await {
        Ok(libraries) => libraries,
        Err(e) => return respond(json_format, Err(db(e))),
    };
    let mut caller = Caller { profile_id: credential.profil_id, login: credential.login, libraries, roots: Vec::new() };

    match method.as_str() {
        "stream" | "download" => {
            let track = match owned_track(pool, &caller, params.get("id").unwrap_or("")).await {
                Ok(track) => track,
                Err(error) => return respond(json_format, Err(error)),
            };
            // Tel quel si demandé (ou téléchargement) ; en AAC sous un débit maximal
            // (`maxBitRate`, réseau mobile) ou un format avec perte demandé ; sinon
            // comme pour le navigateur
            let raw = method == "download" || params.get("format") == Some("raw");
            let lossy = (!raw).then(|| lossy_target(&params, &track)).flatten();
            let options = StreamOptions {
                format: match (raw, lossy) {
                    (true, _) => StreamFormat::Original,
                    (false, Some(_)) => StreamFormat::Aac,
                    (false, None) => StreamFormat::Auto,
                },
                bitrate: lossy,
                start_seconds: params.get("timeOffset").and_then(|t| t.parse::<f64>().ok()).unwrap_or(0.0).max(0.0),
                ..StreamOptions::default()
            };
            if method == "stream" {
                // À part : le son n'attend pas la réponse de ListenBrainz ou de Last.fm.
                let (pool, profile, path) = (pool.clone(), caller.profile_id, track.path.clone());
                tokio::spawn(async move {
                    // Jamais en erreur : les envois ratés sont journalisés par le service.
                    let _ = scrobble_accounts::scrobble_now_playing(&pool, profile, path).await;
                });
            }
            let (source, client) = (track_path::track_ref(&track.path), karbon_audio::streaming::ClientFormats::browser());
            // Sans fichier d'origine, le téléchargement part du cache : complet, avec sa taille.
            let served = match method == "download" && track_path::is_virtual(&track.path) {
                true => download_response(source, options, &client, &headers, Some(track.id.clone())).await,
                false => audio_response(source, options, &client, &headers).await,
            };
            served.unwrap_or_else(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Lecture impossible").into_response())
        }
        "getCoverArt" => cover(&state, &caller, &params).await.unwrap_or_else(|error| respond(json_format, Err(error))),
        _ => {
            // Lus une fois par requête ; sans eux, le nom du fichier seul.
            caller.roots = LibraryDirRepository::paths_of_profile(pool, caller.profile_id).await.unwrap_or_else(|e| {
                tracing::warn!("Subsonic : dossiers des bibliothèques illisibles : {e}");
                Vec::new()
            });
            respond(json_format, call(&state, &caller, &method, &params).await)
        }
    }
}

pub struct SubsonicController;

#[karbon::controller(prefix = "/rest")]
impl SubsonicController {

    #[karbon::get("/{method}")]
    async fn get(State(state): State<AppState>, Path(method): Path<String>, RawQuery(query): RawQuery, headers: HeaderMap) -> AppResult<Response> {
        Ok(dispatch(state, method, query, headers, Bytes::new()).await)
    }

    #[karbon::post("/{method}")]
    async fn post(State(state): State<AppState>, Path(method): Path<String>, RawQuery(query): RawQuery, headers: HeaderMap, body: Bytes) -> AppResult<Response> {
        Ok(dispatch(state, method, query, headers, body).await)
    }
}
