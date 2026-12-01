//! Radios du profil actif : annuaire, favorites, historique, et le relais du
//! flux vers le navigateur.
//!
//! Le relais (GET /api/radios/stream?url=…) sert deux choses : un flux en
//! `http://` reste lisible sur une interface en HTTPS, et les titres annoncés
//! par la station (métadonnées ICY) rejoignent l'historique. Il ne relaie que
//! les stations du profil (favorites ou écoutées), et jamais une adresse du
//! réseau local.

use std::sync::OnceLock;

use axum::Json;
use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use axum::response::Response;
use karbon::error::{AppError, AppResult};
use karbon::http::AppState;
use karbon::security::AuthGuard;
use tokio_stream::wrappers::ReceiverStream;

use crate::service::radio::radio_service;
use crate::core::radio::directory::RadioResult;
use crate::core::radio::icy::IcyDemuxer;
use crate::repository::radio::radio_repository::RadioRepository;
use crate::request::online::online::{
    RadioOrderRequest, RadioPlayRequest, RadioRenameRequest, RadioSearchQuery, RadioStationRequest, RadioStreamRequest,
    RadioUrlQuery, RadioVariantsQuery, UrlRequest,
};
use crate::security::guard::{ActiveProfil, ensure_radio};
use crate::utils::http::public_url::{is_public_url, relay_client};
use crate::utils::http::command_reply::{Reply, json, invalid, ok};

/// Une station envoyée par l'interface : flux public exigé, logo ignoré s'il ne l'est pas.
async fn checked(mut station: RadioResult) -> Option<RadioResult> {
    if !is_public_url(&station.stream_url).await {
        return None;
    }
    if let Some(logo) = station.favicon.as_deref()
        && !is_public_url(logo).await
    {
        station.favicon = None;
    }
    Some(station)
}

/// Client du relais : sans délai global (un flux dure), mêmes gardes que le client partagé.
/// Hôtes cités par les listes HLS relayées, par profil.
fn playlist_hosts() -> &'static std::sync::Mutex<std::collections::HashSet<(i64, String)>> {
    static HOSTS: OnceLock<std::sync::Mutex<std::collections::HashSet<(i64, String)>>> = OnceLock::new();
    HOSTS.get_or_init(Default::default)
}

/// Une liste HLS dont chaque adresse (variante, segment, `URI="…"` des clés et
/// cartes) est réécrite vers le relais, résolue par rapport à `base`.
fn relay_playlist(text: &str, base: &reqwest::Url, profile_id: i64) -> String {
    let relay = |uri: &str| match base.join(uri.trim()) {
        Ok(absolute) => format!("/api/radios/stream?url={}&profil={profile_id}", urlencoding::encode(absolute.as_str())),
        Err(_) => uri.to_string(),
    };
    text.lines()
        .map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                line.to_string()
            } else if trimmed.starts_with('#') {
                // Attribut URI="…" (EXT-X-KEY, EXT-X-MAP, EXT-X-MEDIA)
                match trimmed.find("URI=\"") {
                    Some(start) => {
                        let from = start + 5;
                        match trimmed[from..].find('"') {
                            Some(len) => format!("{}{}{}", &trimmed[..from], relay(&trimmed[from..from + len]), &trimmed[from + len..]),
                            None => line.to_string(),
                        }
                    }
                    None => line.to_string(),
                }
            } else {
                relay(trimmed)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub struct RadioController;

#[karbon::controller(prefix = "/radios")]
impl RadioController {

    #[karbon::get("/search")]
    async fn search(_profil: ActiveProfil, Query(q): Query<RadioSearchQuery>) -> Reply {
        json(radio_service::radio_search(q.term, q.country, q.tag).await)
    }

    #[karbon::get("/top")]
    async fn top(_profil: ActiveProfil, Query(q): Query<RadioSearchQuery>) -> Reply {
        json(radio_service::radio_top(q.country.unwrap_or_else(|| "FR".into()), q.tag).await)
    }

    /// Décrit une adresse collée (flux direct, .m3u, .pls).
    #[karbon::post("/resolve")]
    async fn resolve(_profil: ActiveProfil, Json(payload): Json<UrlRequest>) -> Reply {
        if !is_public_url(payload.url.trim()).await {
            return invalid("url", "feed_url_invalid", "Adresse de flux invalide ou injoignable.");
        }
        json(radio_service::radio_resolve(payload.url.trim().to_string()).await)
    }

    #[karbon::get("/variants")]
    async fn variants(_profil: ActiveProfil, Query(q): Query<RadioVariantsQuery>) -> Reply {
        json(radio_service::radio_variants(q.name, q.country).await)
    }

    #[karbon::get("/")]
    async fn list(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        json(radio_service::get_radios(state.db.pool(), profil.id).await)
    }

    #[karbon::post("/")]
    async fn add(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<RadioStationRequest>) -> Reply {
        let Some(station) = checked(payload.station).await else {
            return invalid("stream_url", "station_unreachable", "Flux de la station injoignable.");
        };
        json(radio_service::radio_add(state.db.pool(), profil.id, station).await)
    }

    #[karbon::put("/order")]
    async fn order(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<RadioOrderRequest>) -> Reply {
        json(radio_service::reorder_radios(state.db.pool(), profil.id, payload.ids).await)
    }

    #[karbon::put("/{id}")]
    async fn rename(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>, Json(payload): Json<RadioRenameRequest>) -> Reply {
        ensure_radio(&state, &profil, id).await?;
        json(radio_service::radio_rename(state.db.pool(), id, payload.name).await)
    }

    #[karbon::delete("/{id}")]
    async fn remove(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>) -> Reply {
        ensure_radio(&state, &profil, id).await?;
        json(radio_service::radio_remove(state.db.pool(), id).await)
    }

    #[karbon::put("/{id}/stream")]
    async fn set_stream(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>, Json(payload): Json<RadioStreamRequest>) -> Reply {
        ensure_radio(&state, &profil, id).await?;
        if !is_public_url(&payload.variant.stream_url).await {
            return invalid("stream_url", "station_unreachable", "Flux de la station injoignable.");
        }
        json(radio_service::radio_set_stream(state.db.pool(), id, payload.variant).await)
    }

    /// Une station commence dans le navigateur : notée dans l'historique.
    #[karbon::post("/play")]
    async fn play(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<RadioPlayRequest>) -> Reply {
        if let Some(id) = payload.radio_id {
            ensure_radio(&state, &profil, id).await?;
        }
        let Some(station) = checked(payload.station).await else {
            return invalid("stream_url", "station_unreachable", "Flux de la station injoignable.");
        };
        json(radio_service::radio_play(state.db.pool(), profil.id, station, payload.radio_id).await)
    }

    /// La station écoutée et son dernier titre.
    #[karbon::get("/status")]
    async fn status(profil: ActiveProfil) -> Reply {
        ok(radio_service::radio_status(profil.id))
    }

    #[karbon::get("/recent")]
    async fn recent(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        json(radio_service::get_radio_recent(state.db.pool(), profil.id).await)
    }

    #[karbon::get("/titles")]
    async fn titles(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        json(radio_service::get_radio_titles(state.db.pool(), profil.id).await)
    }

    #[karbon::delete("/titles")]
    async fn clear_titles(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        json(radio_service::clear_radio_titles(state.db.pool(), profil.id).await)
    }

    #[karbon::delete("/history")]
    async fn clear_history(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        json(radio_service::clear_radio_history(state.db.pool(), profil.id).await)
    }

    /// Relaie le flux d'une station du profil, métadonnées ICY retirées.
    /// Logo d'une station de l'annuaire, téléchargé, réduit et gardé par le serveur : le
    /// navigateur ne le demande jamais à l'hébergeur de la station (adresse de
    /// l'auditeur gardée, logo `http://` lisible depuis un serveur en HTTPS).
    #[karbon::get("/logo")]
    async fn logo(_auth: AuthGuard, Query(q): Query<RadioUrlQuery>) -> AppResult<Response> {
        let path = radio_service::radio_logo(q.url)
            .await
            .map_err(|_| AppError::NotFound("Logo introuvable.".into()))?
            .ok_or_else(|| AppError::NotFound("Logo introuvable.".into()))?;
        let bytes = tokio::fs::read(&path).await.map_err(|_| AppError::NotFound("Logo introuvable.".into()))?;
        Response::builder()
            .header(CONTENT_TYPE, "image/png")
            .header(CACHE_CONTROL, "private, max-age=604800")
            .body(Body::from(bytes))
            .map_err(|e| AppError::internal(e, "Réponse impossible"))
    }

    #[karbon::get("/stream")]
    async fn stream(State(state): State<AppState>, profil: ActiveProfil, Query(q): Query<RadioUrlQuery>) -> AppResult<Response> {
        let pool = state.db.pool().clone();
        // Une station du profil, ou une adresse du même hôte (variantes et segments HLS)
        let mut stations: Vec<String> = RadioRepository::find_by_profile(&pool, profil.id).await?.into_iter().map(|r| r.stream_url).collect();
        stations.extend(RadioRepository::recent(&pool, profil.id).await?.into_iter().map(|r| r.stream_url));
        let origin = |url: &str| reqwest::Url::parse(url).ok().map(|u| (u.scheme().to_string(), u.host_str().map(str::to_string), u.port_or_known_default()));
        let target = origin(&q.url);
        let known = stations.iter().any(|s| *s == q.url || (origin(s).is_some() && origin(s) == target))
            || target.as_ref().is_some_and(|t| playlist_hosts().lock().unwrap_or_else(|e| e.into_inner()).contains(&(profil.id, format!("{t:?}"))));
        if !known || !is_public_url(&q.url).await {
            return Err(AppError::NotFound("Station introuvable.".into()));
        }

        let mut upstream = relay_client()
            .get(&q.url)
            .header("Icy-MetaData", "1")
            .send()
            .await
            .map_err(|e| AppError::internal(e, "Station injoignable"))?;
        if !upstream.status().is_success() {
            return Err(AppError::NotFound("Station injoignable.".into()));
        }

        let content_type = upstream.headers().get(CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("audio/mpeg").to_string();
        // Liste de lecture HLS : ses adresses (variantes, segments, clés) repassent par le relais
        if content_type.contains("mpegurl") || q.url.to_ascii_lowercase().split('?').next().is_some_and(|p| p.ends_with(".m3u8")) {
            let base = upstream.url().clone();
            let text = upstream.text().await.map_err(|e| AppError::internal(e, "Station injoignable"))?;
            let playlist = relay_playlist(&text, &base, profil.id);
            // Les hôtes cités par la liste (CDN des segments) sont relayés pour ce profil
            let mut hosts = playlist_hosts().lock().unwrap_or_else(|e| e.into_inner());
            for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
                if let Ok(url) = base.join(line) {
                    hosts.insert((profil.id, format!("{:?}", (url.scheme().to_string(), url.host_str().map(str::to_string), url.port_or_known_default()))));
                }
            }
            drop(hosts);
            return Response::builder()
                .header(CONTENT_TYPE, "application/vnd.apple.mpegurl")
                .header(CACHE_CONTROL, "no-store")
                .body(Body::from(playlist))
                .map_err(|e| AppError::internal(e, "Réponse impossible"));
        }
        let mut icy = upstream
            .headers()
            .get("icy-metaint")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|n| *n > 0)
            .map(IcyDemuxer::new);

        let (sender, receiver) = tokio::sync::mpsc::channel::<std::io::Result<Vec<u8>>>(16);
        let (profile_id, url) = (profil.id, q.url);

        tokio::spawn(async move {
            loop {
                let chunk = match upstream.chunk().await {
                    Ok(Some(chunk)) => chunk,
                    Ok(None) => break,
                    Err(error) => {
                        let _ = sender.send(Err(std::io::Error::other(error))).await;
                        break;
                    }
                };
                let audio = match icy.as_mut() {
                    Some(icy) => {
                        let (audio, title) = icy.feed(&chunk);
                        if let Some(title) = title {
                            radio_service::note_title(&pool, profile_id, &url, &title).await;
                        }
                        audio
                    }
                    None => chunk.to_vec(),
                };
                //Auditeur parti : on raccroche
                if !audio.is_empty() && sender.send(Ok(audio)).await.is_err() {
                    break;
                }
            }
        });

        Response::builder()
            .header(CONTENT_TYPE, content_type)
            .header(CACHE_CONTROL, "no-store")
            .body(Body::from_stream(ReceiverStream::new(receiver)))
            .map_err(|e| AppError::internal(e, "Réponse impossible"))
    }
}

#[cfg(test)]
mod tests {
    use super::relay_playlist;

    #[test]
    fn hls_addresses_go_back_through_the_relay() {
        let base = reqwest::Url::parse("https://radio.example/live/master.m3u8").unwrap();
        let text = "#EXTM3U
#EXT-X-KEY:METHOD=AES-128,URI=\"key.bin\"
#EXTINF:6,
seg1.aac
https://cdn.example/seg2.aac";
        let out = relay_playlist(text, &base, 2);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines[0], "#EXTM3U");
        assert!(lines[1].contains("URI=\"/api/radios/stream?url=https%3A%2F%2Fradio.example%2Flive%2Fkey.bin&profil=2\""));
        assert_eq!(lines[3], "/api/radios/stream?url=https%3A%2F%2Fradio.example%2Flive%2Fseg1.aac&profil=2");
        assert_eq!(lines[4], "/api/radios/stream?url=https%3A%2F%2Fcdn.example%2Fseg2.aac&profil=2");
    }
}
