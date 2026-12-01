//! Relais d'un fichier audio distant (épisode de podcast non téléchargé) : le serveur le
//! récupère et le renvoie au client, au lieu de le rediriger vers l'éditeur.
//!
//! - un épisode publié en `http://` reste lisible depuis un serveur servi en HTTPS (le
//!   navigateur bloquerait le contenu mixte) ;
//! - l'adresse de l'auditeur ne part pas chez l'éditeur ;
//! - la reprise (`Range`) est transmise : le lecteur se place où il veut dans l'épisode.
//!
//! Les adresses du réseau local sont refusées (résolution et redirections, cf. `public_url`).

use axum::body::Body;
use axum::http::header::{ACCEPT_RANGES, CACHE_CONTROL, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, RANGE};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use karbon::error::{AppError, AppResult};

use super::public_url::{is_public_url, relay_client};

/// Récupère `url` et la renvoie telle quelle, partie demandée comprise.
pub async fn relay_audio(url: &str, headers: &HeaderMap) -> AppResult<Response> {
    if !is_public_url(url).await {
        return Err(AppError::NotFound("Fichier audio introuvable.".into()));
    }

    let mut request = relay_client().get(url);
    if let Some(range) = headers.get(RANGE) {
        request = request.header(RANGE, range.clone());
    }
    let upstream = request.send().await.map_err(|e| AppError::internal(e, "Source audio injoignable"))?;

    let status = upstream.status();
    if !(status == StatusCode::OK || status == StatusCode::PARTIAL_CONTENT) {
        return Err(AppError::NotFound("Source audio injoignable.".into()));
    }

    let mut response = Response::builder().status(status).header(CACHE_CONTROL, "private, no-transform");
    let content_type = upstream.headers().get(CONTENT_TYPE).cloned();
    response = response.header(CONTENT_TYPE, content_type.unwrap_or_else(|| "audio/mpeg".parse().expect("type MIME")));
    for name in [CONTENT_LENGTH, CONTENT_RANGE, ACCEPT_RANGES] {
        if let Some(value) = upstream.headers().get(&name) {
            response = response.header(name, value.clone());
        }
    }

    response
        .body(Body::from_stream(upstream.bytes_stream()))
        .map_err(|e| AppError::internal(e, "Réponse impossible"))
}
