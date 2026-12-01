//! Écriture en base d'un morceau analysé : fichier, cache, artistes, album, piste et liens.

use chrono::Utc;
use sqlx::SqliteConnection;

use crate::entity::artist::artist::{Artist, ArtistCreate};
use crate::entity::library::library_album::{LibraryAlbum, LibraryAlbumCreate};
use crate::entity::library::library_album_artist::LibraryAlbumArtistCreate;
use crate::entity::library::library_artist::{LibraryArtist, LibraryArtistCreate};
use crate::entity::library::library_cache::LibraryCacheCreate;
use crate::entity::library::library_files::{LibraryFile, LibraryFileCreate};
use crate::entity::library::library_track::LibraryTrackCreate;
use crate::entity::library::library_track_artist::LibraryTrackArtistCreate;
use crate::mapper::tracks::track_row::to_track_list_row;
use crate::query::track::track_list_row::TrackListRow;
use crate::repository::artist::artist_repository::ArtistRepository;
use crate::repository::library::artist_split_repository::ArtistSplitRepository;
use crate::repository::library::library_album_artist_repository::LibraryAlbumArtistRepository;
use crate::repository::library::library_album_repository::LibraryAlbumRepository;
use crate::repository::library::library_artist_repository::LibraryArtistRepository;
use crate::repository::library::library_cache_repository::LibraryCacheRepository;
use crate::repository::library::library_files_repository::LibraryFilesRepository;
use crate::repository::library::library_track_artist_repository::LibraryTrackArtistRepository;
use crate::repository::library::library_track_repository::LibraryTrackRepository;
use crate::service::library::album_compilation::switch_to_compilation;
use crate::service::library::album_folder::album_root;
use crate::service::library::artist_split;
use crate::service::library::scan_analysis::FileAnalysisResult;
use crate::utils::string::string::{normalize_name, normalize_sort_name, split_artists};

// ============================================================================
// ÉCRITURE DB D'UN FICHIER ANALYSÉ (phase DB, async, séquentielle)
// ============================================================================
// Prend le résultat d'analyse (CPU) et écrit tout en DB dans la transaction.
// Gère aussi le skip si le fichier est déjà indexé et inchangé.

pub(crate) async fn save_analysed_to_db(
    conn: &mut SqliteConnection,
    library_id: i64,
    library_dir_id: Option<String>,
    analysis: FileAnalysisResult,
) -> Result<(TrackListRow, bool), String> {
    let now = Utc::now();

    // ─── Upsert le fichier en DB ───
    let library_file: LibraryFile = LibraryFilesRepository::insert_library_file(&mut *conn, LibraryFileCreate {
        library_id, library_dir_id, cache_id: None,
        path: analysis.path.clone(), filename: analysis.filename.clone(),
        extension: analysis.extension.clone(), size: analysis.size,
        file_hash: None, modified_at: analysis.file_modified.clone(),
        status: "pending".to_string(), is_available: true, error_message: None,
        created_at: now, updated_at: now, last_verified_at: None,
    }).await.map_err(|e| format!("Enregistrement du fichier impossible : {}", e))?;

    // L'upsert garde le statut d'un fichier connu.
    let new_one = library_file.status != "indexed";

    // ─── Skip si fichier inchangé ───
    if library_file.status == "indexed"
        && library_file.modified_at == analysis.file_modified
        && let Ok(Some(existing_view)) = LibraryTrackRepository::find_track_view_by_file_id(
            &mut *conn, &library_file.id
        ).await
    {
        return Ok((existing_view, false));
    }

    // ─── Cache ───
    let audio_format_string = format!("{:?}", analysis.audio_file.audio_format);
    let data = LibraryCacheCreate {
        path: analysis.audio_file.path.clone(),
        title: analysis.audio_file.tags.title.clone(), artist: analysis.audio_file.tags.artist.clone(),
        album: analysis.audio_file.tags.album.clone(), album_artist: analysis.audio_file.tags.album_artist.clone(),
        year: analysis.audio_file.tags.year.clone(), genre: analysis.audio_file.tags.genre.clone(),
        track_number: analysis.audio_file.tags.track_number.map(|n| n as i32),
        disc_number: analysis.audio_file.tags.disc_number.map(|n| n as i32),
        duration: Some(analysis.audio_file.duration as f64), bitrate: Some(analysis.audio_file.bitrate as i32),
        bits_per_sample: Some(analysis.audio_file.bits_per_sample as i32),
        sample_rate: Some(analysis.audio_file.sample_rate as i32), channels: Some(analysis.audio_file.channels as i32),
        audio_format: Some(audio_format_string), mime_type: None,
        file_size: Some(analysis.audio_file.file_size as i64), extra_tags: None,
        thumbnail_path: analysis.thumbnail_url.clone(),
    };

    let library_cache = LibraryCacheRepository::upsert_library_cache(&mut *conn, data)
        .await.map_err(|e| format!("Enregistrement du cache impossible : {}", e))?;

    let audio_tags = &analysis.audio_file.tags;

    // ─── Artistes (split multi-artistes) ───
    let raw_artist = audio_tags.artist.as_deref().unwrap_or("Unknown Artist");
    // Tag ARTISTS, sinon découpe d'origine corrigée par les règles des artistes multiples.
    let artist_names = artist_split::resolve(raw_artist, &artist_split::artists_tag(&audio_tags.custom_tags), &artist_split::rules());

    // Le premier artiste est le "principal" (affiché sur la track)
    let mut all_artist_ids: Vec<String> = Vec::new();
    let mut first_artist: Option<Artist> = None;
    let mut first_library_artist: Option<LibraryArtist> = None;

    for (i, artist_name) in artist_names.iter().enumerate() {
        let artist = ArtistRepository::insert_artist(&mut *conn, ArtistCreate {
            name: artist_name.clone(),
            name_normalized: normalize_name(artist_name),
            sort_name: normalize_sort_name(artist_name),
        }).await.map_err(|e| format!("Enregistrement de l'artiste impossible : {}", e))?;

        let lib_artist = LibraryArtistRepository::insert_library_artist(&mut *conn, LibraryArtistCreate {
            library_id, artist_id: artist.id.clone(),
        }).await.map_err(|e| format!("Enregistrement du lien artiste-bibliothèque impossible : {}", e))?;

        all_artist_ids.push(artist.id.clone());
        if i == 0 {
            first_artist = Some(artist);
            first_library_artist = Some(lib_artist);
        }
    }

    let artist = first_artist.ok_or("Aucun artiste créé")?;
    let artist_id: Option<String> = Some(artist.id.clone());
    let main_artist_id: Option<String> = artist_id.clone();
    let library_artist: Option<LibraryArtist> = first_library_artist;

    // Album artist (si différent du premier track artist)
    let mut artist_album_id: Option<String> = None;
    if let Some(album_artist_raw) = analysis.audio_file.tags.album_artist.as_deref() {
        let album_artist_names = split_artists(album_artist_raw);
        for album_artist_name in &album_artist_names {
            let album_artist_normalized = normalize_name(album_artist_name);
            if album_artist_normalized != normalize_name(&artist_names[0]) {
                let album_artist = ArtistRepository::insert_artist(&mut *conn, ArtistCreate {
                    name: album_artist_name.clone(),
                    name_normalized: album_artist_normalized,
                    sort_name: normalize_sort_name(album_artist_name),
                }).await.map_err(|e| format!("Enregistrement de l'artiste de l'album impossible : {}", e))?;
                if let Err(e) = LibraryArtistRepository::insert_library_artist(&mut *conn, LibraryArtistCreate {
                    library_id, artist_id: album_artist.id.clone(),
                }).await {
                    tracing::warn!("⚠️ Lien artiste de l'album ↔ bibliothèque refusé ({} / {}) : {}", album_artist.id, library_id, e);
                }
                // Le premier album_artist différent porte l'album — et lui
                // seul. L'écrire aussi dans `main_artist_id` donnait
                // « Various Artists » comme artiste de chaque piste d'une
                // compilation, alors que leur tag nomme un vrai artiste.
                if artist_album_id.is_none() {
                    artist_album_id = Some(album_artist.id.clone());
                }
            }
        }
    }

    // ─── Album ───
    let year: Option<i32> = audio_tags.year.as_deref().and_then(|s| s.parse::<i32>().ok());
    let genre: Option<String> = audio_tags.genre.clone();
    let album_title = audio_tags.album.as_deref().unwrap_or("Unknown").to_string();
    let album_title_normalized = normalize_name(&album_title);
    let mut library_album_id: Option<String> = None;
    let mut library_album: Option<LibraryAlbum> = None;

    // L'album appartient à son artiste d'album quand le tag en donne un.
    let album_owner = artist_album_id.clone().or_else(|| main_artist_id.clone());
    let album_dir = album_root(&library_file.path);

    if let Some(owner) = album_owner {
        let album = LibraryAlbumRepository::insert_library_album(&mut *conn, LibraryAlbumCreate {
            library_id, artist_id: owner.clone(), album_dir,
            title: album_title.clone(), title_normalized: album_title_normalized,
            year, genre, cover_url: analysis.thumbnail_url.clone(), album_type: Some("album".to_string()),
        }).await.map_err(|e| format!("Enregistrement de l'album impossible : {}", e))?;
        let album = switch_to_compilation(
            &mut *conn, album, &owner, artist_album_id.is_some(), library_id,
        ).await?;
        library_album_id = Some(album.id.clone());
        library_album = Some(album);
    }

    // ─── Track ───
    let title = audio_tags.title.as_deref().unwrap_or(&library_file.filename).to_string();
    let disc_number = audio_tags.disc_number.unwrap_or(1) as i32;
    let track_number = audio_tags.track_number.map(|n| n as i32);
    let title_normalized = title.to_lowercase();

    let previous_album = LibraryTrackRepository::album_of_file(&mut *conn, library_file.library_id, &library_file.id)
        .await.map_err(|e| format!("Lecture du morceau impossible : {}", e))?;
    let library_track = LibraryTrackRepository::insert_library_track(&mut *conn, LibraryTrackCreate {
        library_id: library_file.library_id, file_id: library_file.id.clone(),
        cache_id: Some(library_cache.id), artist_id: main_artist_id.clone(),
        library_album_id: library_album_id.clone(), title, title_normalized,
        track_number, disc_number,
        tags: {
            // Stocker les tags SANS les images (trop lourd en base64)
            let mut tags_light = audio_tags.clone();
            tags_light.attached_images.clear();
            serde_json::to_string(&tags_light).ok()
        },
        duration: Some(analysis.audio_file.duration as f64), bitrate: Some(analysis.audio_file.bitrate as i32),
        sample_rate: Some(analysis.audio_file.sample_rate as i32),
        rating: audio_tags.rating,
    }).await.map_err(|e| format!("Enregistrement du morceau impossible : {}", e))?;
    forget_previous_links(&mut *conn, &library_track.id, previous_album.as_deref(), library_album_id.as_deref()).await?;

    // ─── Liaison artistes ↔ track (tous les artistes splittés) ───
    for aid in &all_artist_ids {
        if let Err(e) = LibraryTrackArtistRepository::insert_library_track_artist(&mut *conn, LibraryTrackArtistCreate {
            library_id, artist_id: aid.clone(), library_track_id: library_track.id.clone(),
        }).await {
            // Cette liaison porte les artistes secondaires — les « feat. », les
            // duos. Sans elle ils ne sont crédités nulle part. L'échec était
            // avalé : la table pouvait rester vide de bout en bout sans qu'une
            // seule ligne de journal ne le signale.
            tracing::warn!("⚠️ Liaison artiste ↔ piste refusée ({} / {}) : {}", aid, library_track.id, e);
        }
    }

    // Album artist(s) → liaison track + album
    if let Some(ref album_art_id) = artist_album_id {
        // Lier l'album artist au track si pas déjà fait
        if !all_artist_ids.contains(album_art_id)
            && let Err(e) = LibraryTrackArtistRepository::insert_library_track_artist(&mut *conn, LibraryTrackArtistCreate {
                library_id, artist_id: album_art_id.clone(), library_track_id: library_track.id.clone(),
            }).await
        {
            tracing::warn!("⚠️ Liaison artiste de l'album ↔ piste refusée ({} / {}) : {}", album_art_id, library_track.id, e);
        }
        // Lier l'album artist à l'album
        if let Some(ref lib_album_id) = library_album_id
            && let Err(e) = LibraryAlbumArtistRepository::insert_library_album_artist(&mut *conn, LibraryAlbumArtistCreate {
                library_id, artist_id: album_art_id.clone(), library_album_id: lib_album_id.clone(),
            }).await
        {
            tracing::warn!("⚠️ Liaison artiste ↔ album refusée ({} / {}) : {}", album_art_id, lib_album_id, e);
        }
    }

    // ─── Marquer comme indexé ───
    // Un échec ici n'empêche pas l'import, mais le fichier serait réanalysé à chaque scan.
    if let Err(e) = LibraryFilesRepository::mark_as_indexed(
        &mut *conn, &library_file.id, analysis.file_modified.as_deref(),
    ).await {
        tracing::warn!("Fichier {} non marqué comme indexé : {}", library_file.path, e);
    }

    Ok((to_track_list_row(&library_track, &library_file, &library_cache, &artist, library_artist.as_ref(), library_album.as_ref()), new_one))
}

/// Piste relue : ses liens d'artistes sont refaits d'après le fichier, et l'album qu'elle quitte
/// disparaît s'il ne lui reste rien. Sans effet sur une piste neuve.
async fn forget_previous_links(
    conn: &mut sqlx::SqliteConnection,
    track_id: &str,
    previous_album: Option<&str>,
    new_album: Option<&str>,
) -> Result<(), String> {
    ArtistSplitRepository::delete_track_links(&mut *conn, track_id)
        .await
        .map_err(|e| format!("Remise à zéro des liens d'artistes impossible : {}", e))?;
    if let Some(old) = previous_album.filter(|old| Some(*old) != new_album) {
        LibraryAlbumRepository::delete_if_empty(&mut *conn, old)
            .await
            .map_err(|e| format!("Suppression de l'album vide impossible : {}", e))?;
    }
    Ok(())
}
