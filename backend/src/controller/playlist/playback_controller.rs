//! La lecture du profil actif, gardée par le serveur : file d'attente (pour
//! reprendre sur un autre appareil), récemment joués, position de reprise.
//!
//!   GET/PUT/DELETE /api/playback/queue          → la file
//!   GET/PUT        /api/playback/media          → la radio ou l'épisode dans le lecteur
//!   GET            /api/playback/recent         → récemment joués
//!   POST           /api/playback/recent         → un morceau joué ; sa vraie durée si la
//!                                                 bibliothèque en gardait une fausse
//!   POST           /api/playback/recent/remove  → en retire un
//!   DELETE         /api/playback/recent         → vide l'historique
//!   PUT            /api/playback/position       → où l'on en est
//!   POST           /api/playback/tracks         → fiches de morceaux par chemins (reprise de la file)
//!   POST           /api/playback/more-like      → la suite d'une file qui se termine (lecture sans fin)

use axum::Json;
use axum::extract::State;
use karbon::http::AppState;

use crate::service::library::genre_mix;
use crate::service::playback::{queue_service, recent_files, resume_media, track_duration};
use crate::service::playlist::playlist_view;
use crate::request::playlist::playback::{MediaRequest, MoreLikeRequest, PathsRequest, PositionRequest, QueueRequest};
use crate::request::playlist::playlist::PathRequest;
use crate::security::guard::{ActiveProfil, ensure_episode, ensure_path};
use crate::utils::http::command_reply::{Reply, json, ok};

pub struct PlaybackController;

#[karbon::controller(prefix = "/playback")]
impl PlaybackController {

    #[karbon::get("/queue")]
    async fn queue(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        json(queue_service::get_queue(state.db.pool(), profil.id).await)
    }

    /// Remplace la file : morceaux, position, aléatoire, répétition.
    #[karbon::put("/queue")]
    async fn save_queue(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<QueueRequest>) -> Reply {
        let pool = state.db.pool();

        //Le profil et l'ordre viennent du serveur, pas du client
        let tracks: Vec<_> = payload
            .tracks
            .into_iter()
            .enumerate()
            .map(|(position, mut track)| {
                track.profile_id = profil.id;
                track.position = position as i32;
                if track.queue_id.is_empty() {
                    track.queue_id = uuid::Uuid::new_v4().to_string();
                }
                track
            })
            .collect();

        let repeat = match payload.repeat_mode.as_str() {
            "all" | "one" => payload.repeat_mode.as_str(),
            _ => "off",
        };

        json(queue_service::save_queue(pool, profil.id, &tracks, payload.current_index.max(0), payload.is_shuffled, repeat).await)
    }

    #[karbon::delete("/queue")]
    async fn clear_queue(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        json(queue_service::clear_queue(state.db.pool(), profil.id).await)
    }

    #[karbon::get("/media")]
    async fn media(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        json(resume_media::find(state.db.pool(), profil.id).await)
    }

    #[karbon::put("/media")]
    async fn save_media(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<MediaRequest>) -> Reply {
        if let Some(id) = payload.episode_id {
            ensure_episode(&state, &profil, id).await?;
        }
        json(resume_media::remember(state.db.pool(), profil.id, payload.radio_url.as_deref(), payload.episode_id).await)
    }

    #[karbon::get("/recent")]
    async fn recent(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        json(recent_files::get_recent_files(state.db.pool(), profil.id).await)
    }

    #[karbon::post("/recent")]
    async fn played(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<PathRequest>) -> Reply {
        ensure_path(&state, &profil, &payload.path).await?;
        let pool = state.db.pool();
        if let Err(e) = recent_files::insert_recent_file(pool, profil.id, payload.path.clone()).await {
            return json(Err::<(), _>(e));
        }
        let duration = track_duration::correct(pool, &payload.path).await;
        ok(duration.map(|duration| serde_json::json!({ "duration": duration })))
    }

    #[karbon::post("/recent/remove")]
    async fn forget(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<PathRequest>) -> Reply {
        json(recent_files::remove_recent_file(state.db.pool(), profil.id, payload.path).await)
    }

    #[karbon::delete("/recent")]
    async fn clear_recent(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        json(recent_files::clear_recent_files(state.db.pool(), profil.id).await)
    }

    #[karbon::put("/position")]
    async fn position(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<PositionRequest>) -> Reply {
        ensure_path(&state, &profil, &payload.path).await?;
        json(
            recent_files::save_playback_position(state.db.pool(), profil.id, payload.path, payload.position)
                .await,
        )
    }

    /// Les fiches des morceaux d'une liste de chemins, limitées aux
    /// bibliothèques du profil (la file enregistrée ne garde que les chemins).
    #[karbon::post("/tracks")]
    async fn tracks(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<PathsRequest>) -> Reply {
        let paths = payload.paths.into_iter().take(2000).collect();
        json(playlist_view::get_tracks_view_by_paths(state.db.pool(), profil.id, paths).await)
    }

    /// Des titres proches des derniers de la file, pris dans les bibliothèques du profil ; vide
    /// si la file n'en vient pas.
    #[karbon::post("/more-like")]
    async fn more_like(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<MoreLikeRequest>) -> Reply {
        json(genre_mix::get_more_like(state.db.pool(), profil.id, payload.library_id, &payload.paths, payload.limit.unwrap_or(20)).await)
    }
}
