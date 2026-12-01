//! L'interface web, embarquée dans le binaire.
//!
//! `npm run build` (frontend) produit une application monopage statique ;
//! elle est intégrée à la compilation en release, et relue sur le disque en
//! debug (un nouveau build se voit sans recompiler le serveur). Toute route
//! inconnue hors de `/api` reçoit `index.html` : le routeur de SvelteKit s'en
//! charge dans le navigateur.

use axum::body::Body;
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use axum::http::{StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use rust_embed::Embed;

#[derive(Embed)]
#[folder = "../frontend/build/"]
#[allow_missing = true]
struct Assets;

/// L'interface a-t-elle été construite (sinon : Vite en développement) ?
pub fn is_embedded() -> bool {
    Assets::get("index.html").is_some()
}

/// Repli du routeur : un fichier de l'interface, ou `index.html`.
pub async fn serve(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');

    // Une route d'API inconnue reste une erreur, pas une page
    if path == "api" || path.starts_with("api/") {
        return (StatusCode::NOT_FOUND, axum::Json(serde_json::json!({ "valid": false, "data": null, "errors": { "route": "Route inconnue." } }))).into_response();
    }

    let file = if path.is_empty() { "index.html" } else { path };
    match Assets::get(file) {
        Some(content) => asset(file, content),
        // Un fichier absent (extension) est une 404 ; une route, l'application
        None if file.rsplit('/').next().is_some_and(|name| name.contains('.')) => StatusCode::NOT_FOUND.into_response(),
        None => match Assets::get("index.html") {
            Some(index) => asset("index.html", index),
            None => (StatusCode::SERVICE_UNAVAILABLE, "Interface non construite : lancez `npm run build` dans frontend/.").into_response(),
        },
    }
}

fn asset(path: &str, content: rust_embed::EmbeddedFile) -> Response {
    // Les fichiers de `_app/immutable` portent leur empreinte dans leur nom
    let cache = if path.starts_with("_app/immutable/") { "public, max-age=31536000, immutable" } else { "no-cache" };

    Response::builder()
        .header(CONTENT_TYPE, content.metadata.mimetype())
        .header(CACHE_CONTROL, cache)
        .body(Body::from(content.data.into_owned()))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}
