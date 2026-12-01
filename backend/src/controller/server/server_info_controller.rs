//! Ce que tout visiteur peut savoir du serveur : son nom (page de connexion,
//! titre de l'onglet), et ce qu'une application RustMusic vérifie avant de s'y
//! connecter. Rien d'autre — ni version du logiciel, ni chemins.
//!
//!   GET /api/server → { product, name, id, api, installed }
//!
//! - `product` : toujours `rustmusic-server`, pour reconnaître un serveur RustMusic ;
//! - `id` : identifiant stable, pour reconnaître un serveur déjà connu ;
//! - `api` : version de l'API des applications (cf. `API_VERSION`) ;
//! - `installed` : `false` tant que l'assistant d'installation n'a pas été fait.

use axum::Json;
use axum::extract::State;
use karbon::error::{AppError, AppResult};
use karbon::http::AppState;
use serde_json::{Value, json};

use crate::controller::admin::server_name;
use crate::service::install::InstallService;
use crate::service::server::{API_VERSION, server_id};
use crate::utils::http::http_response::HttpResponse;

/// Nom du produit, annoncé aussi en mDNS.
pub const PRODUCT: &str = "rustmusic-server";

pub struct ServerInfoController;

#[karbon::controller(prefix = "/server")]
impl ServerInfoController {

    #[karbon::get("/")]
    async fn show(State(state): State<AppState>) -> AppResult<Json<HttpResponse<Value>>> {
        let id = server_id(state.db.pool()).await.map_err(|e| AppError::internal(e, "Identifiant du serveur illisible"))?;
        let installed = InstallService::is_installed(&state).await?;

        Ok(Json(HttpResponse::ok(json!({
            "product": PRODUCT,
            "name": server_name(&state).await,
            "id": id,
            "api": API_VERSION,
            "installed": installed,
        }))))
    }
}
