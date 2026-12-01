//! La lecture du profil actif, gardée par le serveur : file d'attente (pour
//! reprendre sur un autre appareil), récemment joués, position de reprise.
//!
//!   GET/PUT/DELETE /api/playback/queue          → la file
//!   GET            /api/playback/recent         → récemment joués
//!   POST           /api/playback/recent         → un morceau joué
//!   POST           /api/playback/recent/remove  → en retire un
//!   DELETE         /api/playback/recent         → vide l'historique
//!   PUT            /api/playback/position       → où l'on en est
//!   POST           /api/playback/tracks         → fiches de morceaux par chemins (reprise de la file)

use axum::Json;
use axum::extract::State;
use karbon::http::AppState;

use crate::service::playback::{queue_service, recent_files};
use crate::service::playlist::playlist_view;
use crate::request::playlist::playback::{PathsRequest, PositionRequest, QueueRequest};
use crate::request::playlist::playlist::PathRequest;
use crate::security::guard::{ActiveProfil, ensure_path};
use crate::utils::http::command_reply::{Reply, json};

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
        let tracks = payload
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

        let result = async {
            queue_service::replace_queue_tracks(pool, profil.id, tracks).await?;
            queue_service::update_queue_state_index(pool, profil.id, payload.current_index.max(0)).await?;
            queue_service::update_queue_state_shuffled(pool, profil.id, payload.is_shuffled).await?;
            queue_service::update_queue_state_repeat_mode(pool, profil.id, repeat).await
        }
        .await;

        json(result)
    }

    #[karbon::delete("/queue")]
    async fn clear_queue(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        json(queue_service::clear_queue(state.db.pool(), profil.id).await)
    }

    #[karbon::get("/recent")]
    async fn recent(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        json(recent_files::get_recent_files(state.db.pool(), profil.id).await)
    }

    #[karbon::post("/recent")]
    async fn played(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<PathRequest>) -> Reply {
        ensure_path(&state, &profil, &payload.path).await?;
        json(recent_files::insert_recent_file(state.db.pool(), profil.id, payload.path).await)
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
            recent_files::save_playback_position(state.db.pool(), profil.id, payload.path, payload.position, payload.duration)
                .await,
        )
    }

    /// Les fiches des morceaux d'une liste de chemins, limitées aux
    /// bibliothèques du profil (la file enregistrée ne garde que les chemins).
    #[karbon::post("/tracks")]
    async fn tracks(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<PathsRequest>) -> Reply {
        let mut paths = Vec::with_capacity(payload.paths.len());

        for path in payload.paths.into_iter().take(2000) {
            if ensure_path(&state, &profil, &path).await.is_ok() {
                paths.push(path);
            }
        }

        json(playlist_view::get_tracks_view_by_paths(state.db.pool(), paths).await)
    }
}
