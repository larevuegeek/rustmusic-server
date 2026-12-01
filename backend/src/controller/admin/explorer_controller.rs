//! Parcourir les dossiers du serveur (choix des dossiers d'une bibliothèque),
//! réservé aux administrateurs. Même service que l'assistant d'installation.
//!
//!   GET /api/admin/browse?path=…   → racines (sans chemin) ou sous-dossiers

use std::path::Path;

use axum::Json;
use axum::extract::Query;
use karbon::error::AppResult;
use karbon::security::AuthGuard;

use crate::request::install::browse::BrowseQuery;
use crate::service::explorer::{BrowseData, ExplorerService};
use crate::utils::http::http_response::{FieldErrors, HttpResponse};

pub struct ExplorerController;

#[karbon::controller(prefix = "/admin/browse", role = "ROLE_ADMIN")]
impl ExplorerController {

    #[karbon::get("/")]
    async fn browse(
        _auth: AuthGuard,
        Query(query): Query<BrowseQuery>,
    ) -> AppResult<Json<HttpResponse<BrowseData>>> {

        //path absent ou vide = racine
        let data = match query.path.filter(|p| !p.trim().is_empty()) {
            None => ExplorerService::list_roots(),
            Some(p) => {
                let dir = Path::new(&p);

                if !dir.is_dir() {
                    let mut errors = FieldErrors::new();
                    errors.add("path", "folder_missing", "Ce dossier n'existe pas.");
                    return Ok(Json(HttpResponse::invalid(errors)));
                }

                ExplorerService::list_dir(dir)
            }
        };

        Ok(Json(HttpResponse::ok(data)))
    }
}
