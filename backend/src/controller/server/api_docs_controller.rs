//! Documentation de l'API, pour écrire les applications (Desktop, mobile) :
//!
//!   GET /api/docs              → Swagger UI (session requise)
//!   GET /api/docs/openapi.json → le document OpenAPI 3.0
//!
//! Réservée aux comptes du serveur : la liste des routes n'a pas à être publique.

use axum::Json;
use axum::response::Html;
use karbon::security::AuthGuard;
use serde_json::Value;

pub struct ApiDocsController;

#[karbon::controller(prefix = "/docs")]
impl ApiDocsController {

    #[karbon::get("/")]
    async fn ui(_auth: AuthGuard) -> Html<String> {
        Html(karbon::openapi::swagger_ui_html("/api/docs/openapi.json"))
    }

    #[karbon::get("/openapi.json")]
    async fn spec(_auth: AuthGuard) -> Json<Value> {
        Json(crate::openapi::document())
    }
}
