//! Podcasts du profil actif : annuaire, abonnements, épisodes, téléchargements.
//!
//! Les podcasts s'activent dans les réglages du serveur (fonction en ligne).
//! Un épisode s'écoute par GET /api/podcasts/episodes/{id}/audio : le fichier
//! téléchargé s'il existe, sinon l'adresse du flux de l'émission.

use std::collections::HashMap;

use axum::Json;
use axum::extract::{Multipart, Path, Query, State};
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use karbon::error::{AppError, AppResult};
use karbon::http::AppState;
use karbon_audio::streaming::StreamOptions;
use serde_json::Value;

use crate::request::online::online::{
    DeleteDownloadsQuery, LimitQuery, PodcastSearchQuery, PodcastTopQuery, PositionRequest, SpeedRequest, ToggleRequest, UrlRequest,
};
use crate::security::guard::{ActiveProfil, ensure_episode, ensure_podcast};
use crate::service::podcast::podcast_service;
use crate::utils::http::audio_relay::relay_audio;
use crate::utils::http::api_error::ApiResult;
use crate::utils::http::audio_response::{audio_response, client_formats};
use crate::utils::http::public_url::is_public_url;
use crate::utils::http::command_reply::{Reply, json, invalid, ok};
use crate::utils::http::uploaded_file::{uploaded_file, Upload};

/// Poids maximal d'un fichier OPML envoyé.
const OPML_MAX_BYTES: usize = 2 * 1024 * 1024;

/// Le chemin de cache d'un épisode du profil.
async fn episode_path(state: &AppState, profil: &ActiveProfil, episode_id: i64) -> AppResult<String> {
    ensure_episode(state, profil, episode_id).await?;
    podcast_service::get_podcast_episode(state.db.pool(), episode_id)
        .await
        .map_err(|e| AppError::internal(e, "Épisode illisible"))?
        .map(|episode| episode.path)
        .ok_or_else(|| AppError::NotFound("Épisode introuvable.".into()))
}

pub struct PodcastController;

#[karbon::controller(prefix = "/podcasts")]
impl PodcastController {

    #[karbon::get("/search")]
    async fn search(_profil: ActiveProfil, Query(q): Query<PodcastSearchQuery>) -> Reply {
        json(podcast_service::podcast_search(q.term, q.country).await)
    }

    #[karbon::get("/top")]
    async fn top(_profil: ActiveProfil, Query(q): Query<PodcastTopQuery>) -> Reply {
        json(podcast_service::podcast_top(q.country, q.genre).await)
    }

    /// « À écouter » : le dernier épisode de chaque émission.
    #[karbon::get("/latest")]
    async fn latest(State(state): State<AppState>, profil: ActiveProfil, Query(q): Query<LimitQuery>) -> Reply {
        json(podcast_service::get_podcast_latest(state.db.pool(), profil.id, q.limit).await)
    }

    /// Aperçu d'un flux avant de s'abonner.
    #[karbon::post("/preview")]
    async fn preview(_profil: ActiveProfil, Json(payload): Json<UrlRequest>) -> Reply {
        if !is_public_url(payload.url.trim()).await {
            return invalid("url", "feed_url_invalid", "Adresse de flux invalide ou injoignable.");
        }
        json(podcast_service::podcast_preview(payload.url.trim().to_string()).await)
    }

    #[karbon::get("/")]
    async fn list(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        json(podcast_service::get_podcasts(state.db.pool(), profil.id).await)
    }

    #[karbon::post("/")]
    async fn subscribe(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<UrlRequest>) -> Reply {
        if !is_public_url(payload.url.trim()).await {
            return invalid("url", "feed_url_invalid", "Adresse de flux invalide ou injoignable.");
        }
        json(podcast_service::podcast_subscribe(state.db.pool(), profil.id, payload.url.trim().to_string()).await)
    }

    /// Importe des abonnements (fichier OPML envoyé).
    #[karbon::post("/opml")]
    async fn import_opml(State(state): State<AppState>, profil: ActiveProfil, multipart: Multipart) -> Reply {
        match uploaded_file(multipart, OPML_MAX_BYTES).await? {
            Upload::File(bytes) => {
                let xml = String::from_utf8_lossy(&bytes).into_owned();
                json(podcast_service::import_opml(state.db.pool(), profil.id, &xml).await)
            }
            Upload::TooLarge => invalid("file", "file_too_large_2mb", "Fichier trop volumineux (2 Mo au plus)."),
            Upload::Missing => invalid("file", "file_missing", "Aucun fichier reçu."),
        }
    }

    /// Les abonnements du profil, en OPML à télécharger.
    #[karbon::get("/opml")]
    async fn export_opml(State(state): State<AppState>, profil: ActiveProfil) -> AppResult<Response> {
        let (xml, _) = podcast_service::export_opml(state.db.pool(), profil.id)
            .await
            .map_err(|e| AppError::internal(e, "Export impossible"))?;
        Ok(([(CONTENT_TYPE, "text/x-opml; charset=utf-8"), (CONTENT_DISPOSITION, "attachment; filename=\"podcasts.opml\"")], xml).into_response())
    }

    #[karbon::get("/downloads")]
    async fn downloads(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        json(podcast_service::get_podcast_downloads(state.db.pool(), profil.id).await)
    }

    #[karbon::delete("/downloads")]
    async fn delete_downloads(State(state): State<AppState>, profil: ActiveProfil, Query(q): Query<DeleteDownloadsQuery>) -> Reply {
        if let Some(id) = q.podcast_id {
            ensure_podcast(&state, &profil, id).await?;
        }
        json(podcast_service::podcast_delete_downloads(state.db.pool(), profil.id, q.podcast_id, q.played_only).await)
    }

    /// Vide « À écouter » (les émissions reviennent avec leur prochain épisode).
    #[karbon::delete("/listen")]
    async fn empty_listen(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        json(podcast_service::podcast_empty_listen(state.db.pool(), profil.id).await)
    }

    #[karbon::delete("/history")]
    async fn clear_history(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        json(podcast_service::podcast_clear_history(state.db.pool(), profil.id).await)
    }

    /// Relit tous les flux du profil ; rend le nombre d'épisodes parus.
    #[karbon::post("/refresh")]
    async fn refresh_all(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        let podcasts = podcast_service::get_podcasts(state.db.pool(), profil.id).await.map_err(|e| AppError::internal(e, "Lecture impossible"))?;
        let mut added = 0;
        for podcast in podcasts {
            added += podcast_service::podcast_refresh(state.db.pool(), Some(podcast.id)).await.unwrap_or(0);
        }
        ok(added)
    }

    #[karbon::get("/{id}")]
    async fn show(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>) -> Reply {
        ensure_podcast(&state, &profil, id).await?;
        json(podcast_service::get_podcast(state.db.pool(), id).await)
    }

    #[karbon::delete("/{id}")]
    async fn unsubscribe(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>) -> Reply {
        ensure_podcast(&state, &profil, id).await?;
        json(podcast_service::podcast_unsubscribe(state.db.pool(), id).await)
    }

    #[karbon::get("/{id}/episodes")]
    async fn episodes(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>) -> Reply {
        ensure_podcast(&state, &profil, id).await?;
        json(podcast_service::get_podcast_episodes(state.db.pool(), id).await)
    }

    #[karbon::post("/{id}/refresh")]
    async fn refresh(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>) -> Reply {
        ensure_podcast(&state, &profil, id).await?;
        json(podcast_service::podcast_refresh(state.db.pool(), Some(id)).await)
    }

    #[karbon::put("/{id}/auto-download")]
    async fn auto_download(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>, Json(payload): Json<ToggleRequest>) -> Reply {
        ensure_podcast(&state, &profil, id).await?;
        json(podcast_service::set_podcast_auto_download(state.db.pool(), id, payload.on).await)
    }

    #[karbon::put("/{id}/pinned")]
    async fn pinned(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>, Json(payload): Json<ToggleRequest>) -> Reply {
        ensure_podcast(&state, &profil, id).await?;
        json(podcast_service::set_podcast_pinned(state.db.pool(), id, payload.on).await)
    }

    /// Retire l'émission de « À écouter » jusqu'à son prochain épisode.
    #[karbon::post("/{id}/hide")]
    async fn hide(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>) -> Reply {
        ensure_podcast(&state, &profil, id).await?;
        json(podcast_service::podcast_hide_from_listen(state.db.pool(), id).await)
    }

    #[karbon::post("/{id}/played")]
    async fn all_played(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>) -> Reply {
        ensure_podcast(&state, &profil, id).await?;
        json(podcast_service::podcast_set_all_played(state.db.pool(), id).await)
    }

    #[karbon::get("/episodes/{id}")]
    async fn episode(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>) -> Reply {
        ensure_episode(&state, &profil, id).await?;
        json(podcast_service::get_podcast_episode(state.db.pool(), id).await)
    }

    /// Le son d'un épisode : le fichier téléchargé, sinon le flux d'origine.
    #[karbon::get("/episodes/{id}/audio")]
    async fn audio(State(state): State<AppState>, profil: ActiveProfil, headers: HeaderMap, Path(id): Path<i64>) -> ApiResult<Response> {
        ensure_episode(&state, &profil, id).await?;
        let episode = podcast_service::get_podcast_episode(state.db.pool(), id)
            .await
            .map_err(|e| AppError::internal(e, "Épisode illisible"))?
            .ok_or_else(|| AppError::NotFound("Épisode introuvable.".into()))?;

        let downloaded = episode.file_path.as_deref().map(std::path::PathBuf::from).filter(|p| p.is_file());
        match downloaded {
            Some(file) if crate::core::podcast::download::get(&file).is_none() => audio_response(file, StreamOptions::default(), &client_formats(&headers, None), &headers).await,
            // Pas (encore) téléchargé : le serveur relaie l'épisode (HTTPS, adresse de
            // l'auditeur gardée, reprise par Range), sans renvoyer le client chez l'éditeur
            _ => Ok(relay_audio(&episode.audio_url, &headers).await?),
        }
    }

    #[karbon::put("/episodes/{id}/position")]
    async fn position(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>, Json(payload): Json<PositionRequest>) -> Reply {
        ensure_episode(&state, &profil, id).await?;
        json(podcast_service::podcast_set_position(state.db.pool(), id, payload.position.max(0.0)).await)
    }

    #[karbon::put("/episodes/{id}/played")]
    async fn played(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>, Json(payload): Json<ToggleRequest>) -> Reply {
        ensure_episode(&state, &profil, id).await?;
        json(podcast_service::podcast_set_played(state.db.pool(), id, payload.on).await)
    }

    #[karbon::get("/episodes/{id}/chapters")]
    async fn chapters(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>) -> Reply {
        let path = episode_path(&state, &profil, id).await?;
        json(podcast_service::podcast_chapters(state.db.pool(), path).await)
    }

    #[karbon::get("/episodes/{id}/speed")]
    async fn speed(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>) -> Reply {
        let path = episode_path(&state, &profil, id).await?;
        ok(podcast_service::podcast_speed(state.db.pool(), path).await)
    }

    #[karbon::put("/episodes/{id}/speed")]
    async fn set_speed(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>, Json(payload): Json<SpeedRequest>) -> Reply {
        let path = episode_path(&state, &profil, id).await?;
        json(podcast_service::podcast_set_speed(state.db.pool(), path, payload.speed).await)
    }

    #[karbon::post("/episodes/{id}/download")]
    async fn download(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>) -> Reply {
        ensure_episode(&state, &profil, id).await?;
        json(podcast_service::podcast_download(state.db.pool(), id).await)
    }

    #[karbon::delete("/episodes/{id}/download")]
    async fn delete_download(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>) -> Reply {
        ensure_episode(&state, &profil, id).await?;
        json(podcast_service::podcast_delete_download(state.db.pool(), id).await)
    }

    /// Progression des téléchargements (dernier événement émis).
    #[karbon::get("/events")]
    async fn events(_profil: ActiveProfil) -> Reply {
        let names = ["podcast-downloaded", "podcasts-updated"];
        let events: HashMap<&str, Value> = names.iter().filter_map(|n| crate::app::events::latest(n).map(|v| (*n, v))).collect();
        ok(events)
    }
}
