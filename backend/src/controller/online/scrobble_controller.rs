//! Suivi d'écoute du profil actif : ListenBrainz (jeton) et Last.fm
//! (autorisation sur le site de Last.fm). Le lecteur web signale le morceau qui
//! commence et chaque écoute comptée (moitié du morceau ou 4 minutes).

use axum::Json;
use axum::extract::State;
use karbon::http::AppState;

use crate::service::scrobble::scrobble_accounts;
use crate::request::online::online::{LastfmBeginRequest, ListenRequest, ToggleRequest, TokenRequest};
use crate::request::tags::tags::PathQuery;
use crate::security::guard::{ActiveProfil, ensure_path};
use crate::utils::http::command_reply::{Reply, json, ok, CommandError};

pub struct ScrobbleController;

#[karbon::controller(prefix = "/scrobble")]
impl ScrobbleController {

    /// État des deux services pour le profil.
    #[karbon::get("/")]
    async fn status(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        let pool = state.db.pool();
        ok(serde_json::json!({
            "listenbrainz": scrobble_accounts::listenbrainz_status(pool, profil.id).await.ok().flatten(),
            "lastfm": scrobble_accounts::lastfm_status(pool, profil.id).await.ok().flatten(),
            "lastfm_builtin_key": scrobble_accounts::lastfm_has_builtin_key(),
        }))
    }

    #[karbon::put("/listenbrainz")]
    async fn listenbrainz_connect(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<TokenRequest>) -> Reply {
        json(scrobble_accounts::listenbrainz_connect(state.db.pool(), profil.id, payload.token.trim().to_string()).await.map_err(|e| match e.as_str() {
            "token_refused" => CommandError::invalid("listenbrainz_token_refused", "Jeton ListenBrainz refusé."),
            _ => CommandError::from(e),
        }))
    }

    #[karbon::delete("/listenbrainz")]
    async fn listenbrainz_disconnect(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        json(scrobble_accounts::listenbrainz_disconnect(state.db.pool(), profil.id).await)
    }

    #[karbon::put("/listenbrainz/now-playing")]
    async fn listenbrainz_now_playing(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<ToggleRequest>) -> Reply {
        json(scrobble_accounts::listenbrainz_set_now_playing(state.db.pool(), profil.id, payload.on).await)
    }

    /// Rend la page Last.fm où autoriser RustMusic.
    #[karbon::post("/lastfm/begin")]
    async fn lastfm_begin(profil: ActiveProfil, Json(payload): Json<LastfmBeginRequest>) -> Reply {
        json(scrobble_accounts::lastfm_begin(profil.id, payload.api_key, payload.api_secret).await.map_err(|e| match e.as_str() {
            "no_key" => CommandError::invalid("lastfm_key_missing", "Clé d'API Last.fm manquante."),
            _ => CommandError::from(e),
        }))
    }

    /// À rappeler tant qu'il rend `null` : l'utilisateur n'a pas encore autorisé.
    #[karbon::post("/lastfm/finish")]
    async fn lastfm_finish(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        json(scrobble_accounts::lastfm_finish(state.db.pool(), profil.id).await)
    }

    #[karbon::post("/lastfm/cancel")]
    async fn lastfm_cancel(profil: ActiveProfil) -> Reply {
        scrobble_accounts::lastfm_cancel(profil.id);
        ok(())
    }

    #[karbon::delete("/lastfm")]
    async fn lastfm_disconnect(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        json(scrobble_accounts::lastfm_disconnect(state.db.pool(), profil.id).await)
    }

    #[karbon::put("/lastfm/now-playing")]
    async fn lastfm_now_playing(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<ToggleRequest>) -> Reply {
        json(scrobble_accounts::lastfm_set_now_playing(state.db.pool(), profil.id, payload.on).await)
    }

    #[karbon::post("/now-playing")]
    async fn now_playing(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<PathQuery>) -> Reply {
        ensure_path(&state, &profil, &payload.path).await?;
        json(scrobble_accounts::scrobble_now_playing(state.db.pool(), profil.id, payload.path).await)
    }

    #[karbon::post("/listen")]
    async fn listen(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<ListenRequest>) -> Reply {
        ensure_path(&state, &profil, &payload.path).await?;
        json(scrobble_accounts::scrobble_listen(state.db.pool(), profil.id, payload.path, payload.listened_at).await)
    }
}
