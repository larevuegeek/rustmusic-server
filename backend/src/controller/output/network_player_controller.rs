//! Appareils du réseau (administrateurs : ils sont dans la maison, partagés) :
//! lecteurs UPnP/DLNA et AirPlay pour écouter la musique du serveur, et
//! télécommande de l'ampli (Denon/Marantz, Onkyo/Pioneer, Yamaha).
//! Chaque famille s'active dans les réglages ; coupée, rien ne part sur le réseau.

use axum::Json;
use axum::extract::{Path, State};
use karbon::error::{AppError, AppResult};
use karbon::http::AppState;
use karbon::security::AuthGuard;
use serde_json::json;

use crate::service::output::{amp_remote, network_player};
use crate::controller::auth::user_id;
use crate::core::amp_remote::model::Command;
use crate::repository::library::library_access_repository::LibraryAccessRepository;
use crate::repository::settings::settings_repository::SettingsRepository;
use crate::request::output::output::{LocalEnqueueRequest, LocalPlayRequest, NetworkRadioRequest, SeekRequest, NetworkSettingsRequest, DeviceRequest, AmpRequest, NetworkVolumeRequest};
use crate::security::guard::ActiveProfil;
use crate::service::radio::radio_service;
use crate::utils::http::public_url::is_public_url;
use crate::service::output::NetworkOutputService;
use crate::utils::http::http_response::HttpResponse;
use crate::utils::http::command_reply::{CommandError, Reply};

const KEYS: [&str; 3] = ["network_players", "airplay", "amp_remote"];

fn failed(e: impl std::fmt::Display) -> AppError {
    AppError::internal(e.to_string(), "Appareil réseau indisponible")
}

async fn paths(state: &AppState, auth: &AuthGuard, track_ids: &[String]) -> AppResult<Vec<std::path::PathBuf>> {
    let user = user_id(auth)?;
    let mut paths = Vec::with_capacity(track_ids.len());
    for id in track_ids {
        let path = LibraryAccessRepository::track_path_for_user(state.db.pool(), id, user)
            .await?
            .ok_or_else(|| AppError::NotFound("Morceau introuvable.".into()))?;
        paths.push(std::path::PathBuf::from(path));
    }
    Ok(paths)
}

async fn status() -> Reply {
    Ok(Json(HttpResponse::ok(json!({ "player": NetworkOutputService::status().await, "amp": amp_remote::amp_remote_status() }))))
}

pub struct NetworkPlayerController;

#[karbon::controller(prefix = "/network", role = "ROLE_ADMIN")]
impl NetworkPlayerController {

    #[karbon::get("/settings")]
    async fn settings(State(state): State<AppState>, _auth: AuthGuard) -> Reply {
        let mut values = Vec::new();
        for key in KEYS {
            values.push(SettingsRepository::get(state.db.pool(), key).await?.as_deref() == Some("true"));
        }
        Ok(Json(HttpResponse::ok(json!({ "upnp": values[0], "airplay": values[1], "amp": values[2] }))))
    }

    #[karbon::put("/settings")]
    async fn save_settings(State(state): State<AppState>, _auth: AuthGuard, Json(payload): Json<NetworkSettingsRequest>) -> Reply {
        let pool = state.db.pool();
        for (key, on) in KEYS.iter().zip([payload.upnp, payload.airplay, payload.amp]) {
            SettingsRepository::set(pool, key, if on { "true" } else { "false" }).await?;
        }
        network_player::set_network_players_enabled(payload.upnp).await.map_err(failed)?;
        network_player::set_airplay_enabled(payload.airplay).await.map_err(failed)?;
        amp_remote::set_amp_remote_enabled(pool, payload.amp).await.map_err(failed)?;
        Ok(Json(HttpResponse::ok(json!({ "upnp": payload.upnp, "airplay": payload.airplay, "amp": payload.amp }))))
    }

    /// Recherche des lecteurs (UPnP et AirPlay, ~3 s).
    #[karbon::get("/devices")]
    async fn devices(_auth: AuthGuard) -> Reply {
        Ok(Json(HttpResponse::ok(json!(network_player::network_players_discover().await))))
    }

    /// Choisit le lecteur (`null` : aucun).
    #[karbon::put("/device")]
    async fn select(State(state): State<AppState>, _auth: AuthGuard, Json(payload): Json<DeviceRequest>) -> Reply {
        network_player::network_player_select(state.db.pool(), payload.id).await.map_err(failed)?;
        status().await
    }

    #[karbon::get("/")]
    async fn show(_auth: AuthGuard) -> Reply {
        status().await
    }

    #[karbon::post("/play")]
    async fn play(State(state): State<AppState>, auth: AuthGuard, Json(payload): Json<LocalPlayRequest>) -> Reply {
        let files = paths(&state, &auth, &payload.track_ids).await?;
        NetworkOutputService::play(files, payload.start).await.map_err(failed)?;
        status().await
    }

    /// Une radio sur l'appareil réseau : lue par le lecteur UPnP (Sonos) lui-même, ou par
    /// le serveur qui l'envoie à l'appareil AirPlay.
    #[karbon::post("/radio")]
    async fn radio(_auth: AuthGuard, profil: ActiveProfil, Json(payload): Json<NetworkRadioRequest>) -> Reply {
        radio_service::ensure_enabled().map_err(|_| CommandError::not_found("radios_disabled", "Les radios sont désactivées."))?;
        if !is_public_url(&payload.stream_url).await {
            return Err(CommandError::invalid("stream_url_invalid", "Flux de la station invalide.").into());
        }
        let logo = payload.favicon.as_deref().filter(|url| url.starts_with("https://") || url.starts_with("http://"));
        NetworkOutputService::play_radio(&payload.stream_url, payload.name.trim(), payload.codec.as_deref(), logo, profil.id)
            .await
            .map_err(failed)?;
        status().await
    }

    #[karbon::post("/enqueue")]
    async fn enqueue(State(state): State<AppState>, auth: AuthGuard, Json(payload): Json<LocalEnqueueRequest>) -> Reply {
        let files = paths(&state, &auth, &payload.track_ids).await?;
        NetworkOutputService::enqueue(files).await;
        status().await
    }

    #[karbon::post("/toggle")]
    async fn toggle(_auth: AuthGuard) -> Reply {
        NetworkOutputService::toggle().await.map_err(failed)?;
        status().await
    }

    #[karbon::post("/next")]
    async fn next(_auth: AuthGuard) -> Reply {
        NetworkOutputService::next().await.map_err(failed)?;
        status().await
    }

    #[karbon::post("/previous")]
    async fn previous(_auth: AuthGuard) -> Reply {
        NetworkOutputService::previous().await.map_err(failed)?;
        status().await
    }

    #[karbon::post("/stop")]
    async fn stop(_auth: AuthGuard) -> Reply {
        NetworkOutputService::stop().await;
        status().await
    }

    #[karbon::put("/seek")]
    async fn seek(_auth: AuthGuard, Json(payload): Json<SeekRequest>) -> Reply {
        NetworkOutputService::seek(payload.seconds).await.map_err(failed)?;
        status().await
    }

    #[karbon::put("/volume")]
    async fn volume(_auth: AuthGuard, Json(payload): Json<NetworkVolumeRequest>) -> Reply {
        NetworkOutputService::set_volume(payload.volume).await.map_err(failed)?;
        status().await
    }

    #[karbon::post("/queue/{index}")]
    async fn jump(_auth: AuthGuard, Path(index): Path<usize>) -> Reply {
        NetworkOutputService::jump(index).await.map_err(failed)?;
        status().await
    }

    #[karbon::delete("/queue")]
    async fn clear(_auth: AuthGuard) -> Reply {
        NetworkOutputService::stop().await;
        NetworkOutputService::clear();
        status().await
    }

    /// Recherche des amplis pilotables (~2 s).
    #[karbon::get("/amps")]
    async fn amps(_auth: AuthGuard) -> Reply {
        Ok(Json(HttpResponse::ok(json!(amp_remote::amp_remote_discover().await))))
    }

    #[karbon::put("/amp")]
    async fn select_amp(State(state): State<AppState>, _auth: AuthGuard, Json(payload): Json<AmpRequest>) -> Reply {
        amp_remote::amp_remote_select(state.db.pool(), payload.amp).await.map_err(failed)?;
        status().await
    }

    /// Une commande pour l'ampli (volume, source, zone, navigation…).
    #[karbon::post("/amp/command")]
    async fn amp_command(_auth: AuthGuard, Json(command): Json<Command>) -> Reply {
        amp_remote::amp_remote_send(command).map_err(failed)?;
        status().await
    }

    /// Pochette affichée par l'ampli (écran réseau).
    #[karbon::get("/amp/cover")]
    async fn amp_cover(_auth: AuthGuard) -> Reply {
        Ok(Json(HttpResponse::ok(json!(amp_remote::amp_remote_cover()))))
    }
}
