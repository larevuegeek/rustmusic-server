//! La carte son du serveur, pilotée depuis l'interface (administrateurs : les
//! enceintes du serveur sont partagées). GET /api/local/events donne l'état en
//! direct (Server-Sent Events, deux fois par seconde). Elle lit aussi les radios
//! (POST /api/local/radio), dont le flux passe par le serveur.

use std::convert::Infallible;
use std::time::Duration;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use karbon::error::{AppError, AppResult};
use karbon::http::AppState;
use karbon::security::AuthGuard;
use karbon_audio::dsp::{EqPreset, EqualizerSettings, parse_equalizer_apo};
use karbon_audio::output::device_capabilities;
use karbon_audio::player::{AudioPlayer, QueueItemId};
use serde_json::{Value, json};
use tokio_stream::wrappers::ReceiverStream;

use crate::controller::auth::user_id;
use crate::repository::library::library_access_repository::LibraryAccessRepository;
use crate::request::output::output::{ApoImportRequest, CapabilitiesQuery, LocalEnqueueRequest, LocalPlayRequest, SeekRequest, VolumeRequest};
use crate::request::online::online::RadioPlayRequest;
use crate::security::guard::{ActiveProfil, ensure_radio};
use crate::service::output::local_radio::{self, LocalRadio};
use crate::service::output::{LocalOutputService, LocalOutputSettings, player_tracks};
use crate::service::radio::radio_service;
use crate::utils::http::public_url::is_public_url;
use crate::utils::http::http_response::HttpResponse;
use crate::utils::http::command_reply::Reply;

fn failed(e: impl std::fmt::Display) -> AppError {
    AppError::internal(e.to_string(), "Sortie audio indisponible")
}

/// L'état du lecteur et sa file, tels que l'interface les affiche.
fn snapshot(player: Option<&AudioPlayer>) -> Value {
    match player {
        Some(player) => {
            let (mut status, mut queue) = (player.status(), player.queue());
            let radio = local_radio::station_heard(&status);
            // Les chemins de la bibliothèque : l'interface y retrouve titres et pochettes.
            for item in &mut queue.items {
                item.path = player_tracks::library_path_of(item);
                if status.item == Some(item.id) {
                    status.path = Some(item.path.clone());
                }
            }
            json!({ "status": status, "queue": queue, "radio": radio })
        }
        None => json!({ "status": null, "queue": null, "radio": null }),
    }
}

fn reply(player: Option<&AudioPlayer>) -> Reply {
    Ok(Json(HttpResponse::ok(snapshot(player))))
}

/// Les fichiers des morceaux, accessibles à cet utilisateur.
/// Les pistes à lire (fichiers, ou pistes d'images SACD) des morceaux du compte.
async fn paths(state: &AppState, auth: &AuthGuard, track_ids: &[String]) -> AppResult<Vec<karbon_audio::library::TrackRef>> {
    let user = user_id(auth)?;
    let mut paths = Vec::with_capacity(track_ids.len());
    for id in track_ids {
        let path = LibraryAccessRepository::track_path_for_user(state.db.pool(), id, user)
            .await?
            .ok_or_else(|| AppError::NotFound("Morceau introuvable.".into()))?;
        paths.push(player_tracks::player_track(&path).await);
    }
    Ok(paths)
}

pub struct LocalPlayerController;

#[karbon::controller(prefix = "/local", role = "ROLE_ADMIN")]
impl LocalPlayerController {

    #[karbon::get("/devices")]
    async fn devices(_auth: AuthGuard) -> Reply {
        let devices = tokio::task::spawn_blocking(LocalOutputService::devices).await.map_err(failed)?.map_err(failed)?;
        Ok(Json(HttpResponse::ok(json!(devices))))
    }

    /// Ce que la sortie accepte sans conversion (fréquences, résolutions, DoP, mélangeur),
    /// sondé sans rien jouer. Une sortie déjà prise en exclusif peut ne rien annoncer.
    #[karbon::get("/capabilities")]
    async fn capabilities(_auth: AuthGuard, Query(query): Query<CapabilitiesQuery>) -> Reply {
        let capabilities = tokio::task::spawn_blocking(move || device_capabilities(query.device.as_deref()))
            .await
            .map_err(failed)?
            .map_err(failed)?;
        Ok(Json(HttpResponse::ok(json!(capabilities))))
    }

    #[karbon::get("/settings")]
    async fn settings(State(state): State<AppState>, _auth: AuthGuard) -> Reply {
        Ok(Json(HttpResponse::ok(json!(LocalOutputService::settings(state.db.pool()).await))))
    }

    #[karbon::put("/settings")]
    async fn save_settings(State(state): State<AppState>, _auth: AuthGuard, Json(settings): Json<LocalOutputSettings>) -> Reply {
        LocalOutputService::save(state.db.pool(), settings).await.map_err(failed)?;
        Ok(Json(HttpResponse::ok(json!(LocalOutputService::settings(state.db.pool()).await))))
    }

    /// Les préréglages graphiques de l'égaliseur.
    #[karbon::get("/equalizer/presets")]
    async fn presets(_auth: AuthGuard) -> Reply {
        let presets: Vec<Value> = EqPreset::ALL.iter().map(|p| json!({ "name": p.name(), "settings": EqualizerSettings::preset(*p) })).collect();
        Ok(Json(HttpResponse::ok(json!(presets))))
    }

    /// Lit un préréglage Equalizer APO / AutoEQ (sans l'enregistrer).
    #[karbon::post("/equalizer/apo")]
    async fn import_apo(_auth: AuthGuard, Json(payload): Json<ApoImportRequest>) -> Reply {
        let import = parse_equalizer_apo(&payload.text);
        let ignored: Vec<Value> = import.ignored.iter().map(|(line, text, reason)| json!({ "line": line, "text": text, "reason": reason })).collect();
        Ok(Json(HttpResponse::ok(json!({ "settings": import.settings, "ignored": ignored }))))
    }

    #[karbon::get("/")]
    async fn status(_auth: AuthGuard) -> Reply {
        reply(LocalOutputService::current().as_ref())
    }

    /// L'état en direct, deux fois par seconde, tant que la page écoute.
    #[karbon::get("/events")]
    async fn events(_auth: AuthGuard) -> AppResult<Response> {
        let (sender, receiver) = tokio::sync::mpsc::channel::<Result<Event, Infallible>>(4);
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(Duration::from_millis(500));
            loop {
                tick.tick().await;
                let event = Event::default().json_data(snapshot(LocalOutputService::current().as_ref())).unwrap_or_default();
                if sender.send(Ok(event)).await.is_err() {
                    break;
                }
            }
        });
        Ok(Sse::new(ReceiverStream::new(receiver)).keep_alive(KeepAlive::default()).into_response())
    }

    #[karbon::post("/play")]
    async fn play(State(state): State<AppState>, auth: AuthGuard, Json(payload): Json<LocalPlayRequest>) -> Reply {
        let files = paths(&state, &auth, &payload.track_ids).await?;
        let player = LocalOutputService::player(state.db.pool()).await.map_err(failed)?;
        player.play_all(files, payload.start).map_err(failed)?;
        reply(Some(&player))
    }

    /// Une station sur la carte son : notée dans l'historique du profil comme dans le
    /// navigateur, son flux demandé par le serveur (adresses publiques seulement).
    #[karbon::post("/radio")]
    async fn radio(State(state): State<AppState>, _auth: AuthGuard, profil: ActiveProfil, Json(payload): Json<RadioPlayRequest>) -> Reply {
        if let Some(id) = payload.radio_id {
            ensure_radio(&state, &profil, id).await?;
        }
        let station = payload.station;
        if !is_public_url(&station.stream_url).await {
            return Err(AppError::NotFound("Flux de la station injoignable.".into()).into());
        }
        let pool = state.db.pool();
        radio_service::radio_play(pool, profil.id, station.clone(), payload.radio_id).await.map_err(failed)?;
        local_radio::set_station(Some(LocalRadio {
            station: station.name,
            stream_url: station.stream_url.clone(),
            logo: station.favicon,
            title: None,
            profile_id: profil.id,
        }));
        let player = LocalOutputService::player(pool).await.map_err(failed)?;
        player.play(local_radio::radio_path(&station.stream_url)).map_err(failed)?;
        reply(Some(&player))
    }

    #[karbon::post("/enqueue")]
    async fn enqueue(State(state): State<AppState>, auth: AuthGuard, Json(payload): Json<LocalEnqueueRequest>) -> Reply {
        let files = paths(&state, &auth, &payload.track_ids).await?;
        let player = LocalOutputService::player(state.db.pool()).await.map_err(failed)?;
        if payload.next {
            for file in files.into_iter().rev() {
                player.enqueue_next(file).map_err(failed)?;
            }
        } else {
            player.enqueue_all(files).map_err(failed)?;
        }
        reply(Some(&player))
    }

    #[karbon::post("/toggle")]
    async fn toggle(State(state): State<AppState>, _auth: AuthGuard) -> Reply {
        let player = LocalOutputService::player(state.db.pool()).await.map_err(failed)?;
        player.toggle_pause().map_err(failed)?;
        reply(Some(&player))
    }

    #[karbon::post("/next")]
    async fn next(State(state): State<AppState>, _auth: AuthGuard) -> Reply {
        let player = LocalOutputService::player(state.db.pool()).await.map_err(failed)?;
        player.next().map_err(failed)?;
        reply(Some(&player))
    }

    #[karbon::post("/previous")]
    async fn previous(State(state): State<AppState>, _auth: AuthGuard) -> Reply {
        let player = LocalOutputService::player(state.db.pool()).await.map_err(failed)?;
        player.previous().map_err(failed)?;
        reply(Some(&player))
    }

    #[karbon::post("/stop")]
    async fn stop(_auth: AuthGuard) -> Reply {
        if let Some(player) = LocalOutputService::current() {
            player.stop().map_err(failed)?;
        }
        reply(LocalOutputService::current().as_ref())
    }

    #[karbon::put("/seek")]
    async fn seek(_auth: AuthGuard, Json(payload): Json<SeekRequest>) -> Reply {
        if let Some(player) = LocalOutputService::current() {
            player.seek(payload.seconds.max(0.0)).map_err(failed)?;
        }
        reply(LocalOutputService::current().as_ref())
    }

    /// Volume logiciel (retenu dans les réglages ; 1 = bit-perfect).
    #[karbon::put("/volume")]
    async fn volume(State(state): State<AppState>, _auth: AuthGuard, Json(payload): Json<VolumeRequest>) -> Reply {
        let mut settings = LocalOutputService::settings(state.db.pool()).await;
        settings.volume = payload.volume.clamp(0.0, 1.0);
        LocalOutputService::save(state.db.pool(), settings).await.map_err(failed)?;
        reply(LocalOutputService::current().as_ref())
    }

    #[karbon::post("/queue/{item}")]
    async fn jump(_auth: AuthGuard, Path(item): Path<u64>) -> Reply {
        if let Some(player) = LocalOutputService::current() {
            player.jump(QueueItemId(item)).map_err(failed)?;
        }
        reply(LocalOutputService::current().as_ref())
    }

    #[karbon::delete("/queue/{item}")]
    async fn remove(_auth: AuthGuard, Path(item): Path<u64>) -> Reply {
        if let Some(player) = LocalOutputService::current() {
            player.remove(QueueItemId(item)).map_err(failed)?;
        }
        reply(LocalOutputService::current().as_ref())
    }

    #[karbon::delete("/queue")]
    async fn clear(_auth: AuthGuard) -> Reply {
        if let Some(player) = LocalOutputService::current() {
            player.clear_queue().map_err(failed)?;
        }
        reply(LocalOutputService::current().as_ref())
    }
}
