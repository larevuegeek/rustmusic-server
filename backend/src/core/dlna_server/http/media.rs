//! Media streaming handlers.
//!
//! `GET /media/{id}` streams an audio file with proper `Content-Type` and
//! HTTP `Range:` request support (essential for seek from the amp).
//! `GET /cover/{id}` streams cover images. The `id` is prefixed with the
//! cover kind : `track:<uuid>`, `album:<uuid>`, `artist:<uuid>`.
//!
//! Heavy lifting (range parsing, last-modified, mime detection) is delegated
//! to `tower-http::services::ServeFile` so we don't reinvent HTTP.

use axum::body::Body;
use axum::extract::{Path, Request, State};
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use tower::ServiceExt;
use tower_http::services::ServeFile;

use karbon_audio::streaming::{ClientFormats, StreamFormat, StreamOptions};

use crate::core::dlna_server::content_directory::didl::{DLNA_FEATURES, DLNA_TRANSCODED};
use crate::core::dlna_server::http::time_seek;
use crate::utils::files::track_path::{is_image_track, track_ref};
use crate::utils::http::audio_response::audio_response;
use crate::core::dlna_server::http::router::AppState;
use crate::core::dlna_server::library::provider::CoverKind;

/// `GET /media/{id}` — stream an audio file with full HTTP range support.
pub async fn stream_media(
    Path(id): Path<String>,
    State(state): State<AppState>,
    request: Request<Body>,
) -> Response {
    let path = match state.provider.track_path(&id).await {
        Ok(p) => p,
        Err(e) => {
            tracing::warn!("stream_media : track_path({}) failed : {}", id, e);
            return (
                StatusCode::NOT_FOUND,
                format!("Track {} not found", id),
            )
                .into_response();
        }
    };

    // Version convertie demandée (`?format=flac|wav`), ou piste d'image SACD : flux
    // transcodé au fil de l'eau, sans saut à l'octet mais avec saut par le temps
    // (`TimeSeekRange.dlna.org`). On ne sait rien des canaux du lecteur : un flux converti
    // reste en stéréo (multicanal réduit selon BS.775), le fichier tel quel garde les siens.
    let requested = request.uri().query().and_then(|q| q.split('&').find_map(|p| p.strip_prefix("format=")));
    let library_path = path.to_string_lossy().to_string();
    let converted = match requested {
        Some("flac") => Some(StreamFormat::Flac),
        Some("wav") => Some(StreamFormat::Wav),
        _ if is_image_track(&library_path) => Some(StreamFormat::Flac),
        _ => None,
    };
    if let Some(format) = converted {
        let seek = time_seek::requested(request.headers());
        let duration = match seek {
            Some(_) => state.provider.track_duration(&id).await,
            None => None,
        };
        if let Some(seek) = seek.filter(|seek| time_seek::beyond_end(seek, duration)) {
            tracing::debug!("stream_media : saut à {} s au-delà de la piste {}", seek.start, id);
            return StatusCode::RANGE_NOT_SATISFIABLE.into_response();
        }
        let start_seconds = seek.map_or(0.0, |seek| seek.start);
        let options = StreamOptions { format, start_seconds, ..StreamOptions::default() };
        let client = ClientFormats::any().with_max_channels(Some(2));
        return match audio_response(track_ref(&library_path), options, &client, request.headers()).await {
            Ok(mut resp) => {
                let h = resp.headers_mut();
                h.insert("transferMode.dlna.org", HeaderValue::from_static("Streaming"));
                h.insert("contentFeatures.dlna.org", HeaderValue::from_static(DLNA_TRANSCODED));
                if seek.is_some() {
                    time_seek::answer(h, start_seconds, duration);
                }
                resp
            }
            Err(e) => {
                tracing::warn!("stream_media : conversion de {} impossible : {}", id, e);
                StatusCode::INTERNAL_SERVER_ERROR.into_response()
            }
        };
    }

    tracing::debug!(
        "Streaming track id={} ({} bytes, range={})",
        id,
        path.metadata().map(|m| m.len()).unwrap_or(0),
        request
            .headers()
            .get("range")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("none")
    );

    match ServeFile::new(&path).oneshot(request).await {
        Ok(resp) => {
            // En-têtes DLNA : flux continu, saut et pause permis.
            let mut resp = resp.map(Body::new).into_response();
            let h = resp.headers_mut();
            h.insert("transferMode.dlna.org", HeaderValue::from_static("Streaming"));
            h.insert("contentFeatures.dlna.org", HeaderValue::from_static(DLNA_FEATURES));
            resp
        }
        Err(e) => {
            tracing::error!("ServeFile error for {:?} : {}", path, e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("stream error: {}", e),
            )
                .into_response()
        }
    }
}

/// `GET /cover/{id}` — stream a cover image.
///
/// `id` must be prefixed : `track:<uuid>`, `album:<uuid>`, or `artist:<uuid>`.
pub async fn stream_cover(
    Path(id): Path<String>,
    State(state): State<AppState>,
    request: Request<Body>,
) -> Response {
    let Some((kind, real_id)) = parse_cover_id(&id) else {
        return (StatusCode::BAD_REQUEST, "expected <kind>:<id>").into_response();
    };

    let path = match state.provider.cover_path(kind, real_id).await {
        Ok(p) => p,
        Err(_) => return (StatusCode::NOT_FOUND, "cover not found").into_response(),
    };

    match ServeFile::new(&path).oneshot(request).await {
        Ok(resp) => resp.map(Body::new).into_response(),
        Err(e) => {
            tracing::error!("cover ServeFile error for {:?} : {}", path, e);
            (StatusCode::INTERNAL_SERVER_ERROR, format!("stream error: {}", e)).into_response()
        }
    }
}

fn parse_cover_id(id: &str) -> Option<(CoverKind, &str)> {
    let (prefix, rest) = id.split_once(':')?;
    let kind = match prefix {
        "track" => CoverKind::Track,
        "album" => CoverKind::Album,
        "artist" => CoverKind::Artist,
        _ => return None,
    };
    Some((kind, rest))
}
