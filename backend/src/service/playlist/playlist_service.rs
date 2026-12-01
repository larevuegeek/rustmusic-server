use sqlx::SqlitePool;
use serde::Deserialize;
use crate::utils::http::command_reply::CommandError;


use crate::{
    entity::playlist::{playlist::Playlist, track_liked::TrackLiked},
    query::playlist::{track_liked_row::TrackLikedRow, playlist_track_row::PlaylistTrackRow},
    repository::{
        library::{
            library_cache_repository::LibraryCacheRepository,
            library_files_repository::LibraryFilesRepository,
            library_track_repository::LibraryTrackRepository,
        },
        playlist::{
            playlist_item_repository::PlaylistItemRepository,
            playlist_repository::PlaylistRepository,
            track_liked_repository::TrackLikedRepository,
        },
    }
};

#[derive(Deserialize)]
pub struct CreatePlaylistPayload {
    #[serde(rename = "profil_id")]
    pub profile_id: i64,
    pub name: String,
    pub description: Option<String>,
    pub color: String,
    pub icon: String,
}

#[derive(Deserialize)]
pub struct UpdatePlaylistPayload {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub color: String,
    pub icon: String,
}

pub async fn add_track_liked(
    pool: &SqlitePool, 
    path: String,
    profile_id: i64,
) -> Result<TrackLiked, String> {

    let library_cache_id: Option<i64> = LibraryCacheRepository::get_library_cache_id_by_path(pool, &path)
            .await
            .map_err(|e| e.to_string())?;

    let track_liked: TrackLiked = match TrackLikedRepository::insert_track_liked(pool, &path, profile_id, library_cache_id).await {
        Ok(library) => library,
        Err(e) => return Err(format!("Enregistrement des coups de cœur impossible : {}", e))
    };

    Ok(track_liked)
}

pub async fn get_tracks_liked(
    pool: &SqlitePool, 
    profile_id: i64,
) -> Result<Vec<TrackLikedRow>, String> {

    let tracks: Vec<TrackLikedRow> = match TrackLikedRepository::find_all_by_profile(pool, profile_id).await {
        Ok(tracks) => tracks,
        Err(e) => return Err(format!("Lecture des coups de cœur impossible : {}", e))
    };

    Ok(tracks)
}

pub async fn remove_track_liked(
    pool: &SqlitePool, 
    path: String,
    profile_id: i64,
) -> Result<(), String> {

    if let Err(e) = TrackLikedRepository::remove_track_liked(pool, &path, profile_id).await {
        tracing::warn!("remove_track_liked failed: {}", e);
    }

    Ok(())
}

pub async fn get_playlists(
    pool: &SqlitePool,
    profile_id: i64,
) -> Result<Vec<Playlist>, String> {

    let mut playlists: Vec<Playlist> = match PlaylistRepository::find_all_by_profile_id(pool, profile_id).await {
        Ok(playlists) => playlists,
        Err(e) => return Err(format!("Lecture des playlists impossible : {}", e))
    };

    // ─── Le compte d'une playlist intelligente se recalcule ───
    //
    // Sa colonne `track_count` n'était mise à jour qu'à l'enregistrement de ses
    // règles. Or son contenu bouge tout seul : une playlist « les plus
    // écoutés » créée alors qu'aucun morceau n'avait d'écoute restait figée à
    // zéro dans la barre latérale, même après en avoir écouté dix. Le même
    // piège que le compteur de « Grunge », sous une autre forme — un chiffre
    // qui a l'air d'une donnée alors qu'il n'est qu'un souvenir.
    //
    // On paie une requête par playlist intelligente, à l'ouverture et au
    // rafraîchissement seulement. Mesuré sur quatorze mille pistes, chacune
    // tient dans la fraction de seconde ; afficher un chiffre faux coûte plus
    // cher.
    //
    // Un échec laisse la valeur enregistrée plutôt que d'effacer la liste : un
    // compteur approximatif vaut mieux qu'une barre latérale vide.
    for p in playlists.iter_mut().filter(|p| p.is_smart) {
        let Some(json) = PlaylistRepository::find_rules(pool, p.id).await.ok().flatten()
        else {
            continue;
        };
        let Ok(rules) = serde_json::from_str(&json) else {
            continue;
        };
        if let Ok(n) = crate::core::smart_playlist::engine::count(pool, &rules, crate::core::smart_playlist::engine::Scope::Playlist(p.id)).await {
            p.track_count = n;
        }
    }

    Ok(playlists)
}

pub async fn get_playlist(
    pool: &SqlitePool,
    playlist_id: i64,
) -> Result<Playlist, CommandError> {

    let playlist: Playlist = match PlaylistRepository::find_by_id(pool, playlist_id).await {
        Ok(Some(playlist)) => playlist,
        Ok(None) => return Err(CommandError::not_found("playlist_not_found", "Playlist introuvable.")),
        Err(e) => return Err(format!("Lecture de la playlist impossible : {}", e).into())
    };

    Ok(playlist)
}

pub async fn create_playlist(
    pool: &SqlitePool,
    payload: CreatePlaylistPayload,
) -> Result<Playlist, String> {

    let playlist: Playlist = match PlaylistRepository::insert_playlist(
        pool,
        payload.profile_id,
        None,
        payload.name,
        payload.description,
        payload.color,
        payload.icon,
        None,
        0,
    ).await {
        Ok(playlist) => playlist,
        Err(e) => return Err(format!("Création de la playlist impossible : {}", e))
    };


    Ok(playlist)
}

pub async fn update_playlist(
    pool: &SqlitePool,
    payload: UpdatePlaylistPayload,
) -> Result<Playlist, CommandError> {

    let existing: Playlist = match PlaylistRepository::find_by_id(pool, payload.id).await {
        Ok(Some(playlist)) => playlist,
        Ok(None) => return Err(CommandError::not_found("playlist_not_found", "Playlist introuvable.")),
        Err(e) => return Err(format!("Lecture de la playlist impossible : {}", e).into())
    };

    let playlist: Playlist = match PlaylistRepository::update_playlist(
        pool,
        payload.id,
        payload.name,
        payload.description,
        payload.color,
        payload.icon,
        existing.cover,
        existing.library_id,
        existing.position,
    ).await {
        Ok(Some(playlist)) => playlist,
        Ok(None) => return Err(CommandError::not_found("playlist_not_found", "Playlist introuvable.")),
        Err(e) => return Err(format!("Mise à jour de la playlist impossible : {}", e).into())
    };

    Ok(playlist)
}

/// Nouvel ordre des playlists du profil (barre latérale), `ids` dans l'ordre voulu.
pub async fn reorder_playlists(pool: &SqlitePool, profile_id: i64, ids: Vec<i64>) -> Result<(), String> {
    let mut tx = pool.begin().await.map_err(|e| e.to_string())?;
    for (position, id) in ids.iter().enumerate() {
        PlaylistRepository::set_position(&mut *tx, *id, profile_id, position as i64)
            .await
            .map_err(|e| format!("reorder_playlists: {e}"))?;
    }
    tx.commit().await.map_err(|e| e.to_string())
}

/// Épingle la playlist dans la barre latérale, ou l'en retire.
pub async fn set_playlist_pinned(
    pool: &SqlitePool,
    playlist_id: i64,
    pinned: bool,
) -> Result<(), CommandError> {
    let touched = PlaylistRepository::set_pinned(pool, playlist_id, pinned)
        .await
        .map_err(|e| format!("set_playlist_pinned: {e}"))?;
    if touched == 0 {
        return Err(CommandError::not_found("playlist_not_found", "Playlist introuvable."));
    }
    Ok(())
}

pub async fn delete_playlist(
    pool: &SqlitePool,
    playlist_id: i64,
) -> Result<(), String> {

    // Son fichier exporté part avec elle.
    crate::service::playlist::auto_export::forget(pool, playlist_id).await;
    if let Err(e) = PlaylistRepository::delete_playlist(pool, playlist_id).await {
        tracing::warn!("delete_playlist failed: {}", e);
    }

    Ok(())
}

pub async fn get_playlist_tracks(
    pool: &SqlitePool,
    playlist_id: i64,
) -> Result<Vec<PlaylistTrackRow>, String> {
    tracks_of(pool, playlist_id).await
}

/// Importe des listes .m3u / .m3u8 : une playlist par fichier.
pub async fn playlist_import_m3u(
    pool: &SqlitePool,
    profile_id: i64,
    paths: Vec<String>,
) -> Result<Vec<crate::service::playlist::m3u_service::M3uImport>, String> {
    let mut out = Vec::new();
    for p in paths {
        out.push(crate::service::playlist::m3u_service::import(pool, profile_id, std::path::Path::new(&p)).await?);
    }
    Ok(out)
}

/// Exporte la playlist en .m3u ; rend (écrits, laissés de côté faute de chemin).
pub async fn playlist_export_m3u(pool: &SqlitePool, playlist_id: i64, dest: String) -> Result<(usize, usize), String> {
    let tracks = tracks_of(pool, playlist_id).await?;
    crate::service::playlist::m3u_service::export(&tracks, std::path::Path::new(&dest))
}

/// Les morceaux d'une playlist, rangés ou calculés (intelligente).
pub(crate) async fn tracks_of(pool: &sqlx::SqlitePool, playlist_id: i64) -> Result<Vec<PlaylistTrackRow>, String> {

    // ─── Une playlist intelligente se calcule au lieu de se lire ───
    //
    // La bifurcation est ici, et nulle part ailleurs : la page, la lecture, la
    // mise en file et l'export interrogent tous cette commande. Elle rend la
    // même forme dans les deux cas, si bien que rien en aval n'a à connaître la
    // différence.
    let rules = PlaylistRepository::find_rules(pool, playlist_id)
        .await
        .map_err(|e| format!("Lecture de la playlist impossible : {e}"))?;

    if let Some(json) = rules {
        let rules: crate::core::smart_playlist::rules::SmartRules =
            serde_json::from_str(&json).map_err(|e| format!("Règles illisibles : {e}"))?;
        return crate::core::smart_playlist::engine::evaluate(pool, playlist_id, &rules, crate::core::smart_playlist::engine::Scope::Playlist(playlist_id))
            .await;
    }

    let tracks: Vec<PlaylistTrackRow> = match PlaylistItemRepository::find_all_tracks_by_playlist_id(pool, playlist_id).await {
        Ok(tracks) => tracks,
        Err(e) => return Err(format!("Lecture des morceaux de la playlist impossible : {}", e))
    };

    Ok(tracks)
}

pub async fn add_track_to_playlist(
    pool: &SqlitePool,
    playlist_id: i64,
    library_track_id: Option<String>,
    path: Option<String>,
) -> Result<(), CommandError> {

    // Résoudre le library_track_id : soit passé directement, soit trouvé via le path
    let track_id = if let Some(id) = library_track_id {
        id
    } else if let Some(file_path) = path {
        // Chercher le track par le chemin du fichier
        let file = LibraryFilesRepository::find_by_path_any(pool, &file_path)
            .await
            .map_err(|e| format!("Recherche du fichier impossible : {}", e))?
            .ok_or_else(|| "Fichier non trouvé en bibliothèque".to_string())?;

        let track = LibraryTrackRepository::find_by_file_id(pool, &file.id)
            .await
            .map_err(|e| format!("Recherche du morceau impossible : {}", e))?
            .ok_or_else(|| "Track non trouvé en bibliothèque".to_string())?;

        track.id
    } else {
        return Err(CommandError::invalid("track_reference_missing", "Il faut fournir library_track_id ou path."));
    };

    // Un identifiant inconnu est refusé ici plutôt qu'à l'insertion.
    if !LibraryTrackRepository::exists(pool, &track_id).await.map_err(|e| e.to_string())? {
        return Err(CommandError::invalid("track_not_in_library", "Ce morceau n'est pas en bibliothèque."));
    }

    let sort_index = PlaylistItemRepository::get_next_sort_index(pool, playlist_id)
        .await
        .map_err(|e| format!("Lecture de la position suivante impossible : {}", e))?;

    PlaylistItemRepository::insert_playlist_item(pool, playlist_id, track_id, sort_index)
        .await
        .map_err(|e| format!("Ajout du morceau à la playlist impossible : {}", e))?;

    // Recalculer track_count et duration de la playlist
    PlaylistRepository::recalculate_stats(pool, playlist_id)
        .await
        .map_err(|e| format!("Mise à jour des statistiques de la playlist impossible : {}", e))?;

    Ok(())
}

pub async fn remove_track_from_playlist(
    pool: &SqlitePool,
    playlist_item_id: i64,
) -> Result<(), String> {

    // Récupérer le playlist_id avant suppression pour recalculer les stats
    let item = PlaylistItemRepository::find_by_id(pool, playlist_item_id)
        .await
        .map_err(|e| format!("Recherche de l'élément de playlist impossible : {}", e))?;

    PlaylistItemRepository::delete_playlist_item(pool, playlist_item_id)
        .await
        .map_err(|e| format!("Retrait du morceau impossible : {}", e))?;

    // Recalculer les stats
    if let Some(item) = item {
        if let Err(e) = PlaylistRepository::recalculate_stats(pool, item.playlist_id).await {
            tracing::warn!("recalculate_stats failed: {}", e);
        }
    }

    Ok(())
}