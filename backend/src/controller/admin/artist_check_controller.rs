//! Les artistes multiples (« A feat. B », « A & B ») : vérification en ligne,
//! bilan et décisions. Réservé aux administrateurs : les règles valent pour
//! toutes les bibliothèques du serveur.
//!
//!   GET  /api/libraries/artists/doubtful?name=      → le nom est-il douteux ?
//!   POST /api/libraries/artists/check               → vérifie un nom, rend le bilan
//!   POST /api/libraries/artists/check-all           → vérifie toute la base (tâche de fond)
//!   GET  /api/libraries/artists/check/report?run_id= → un bilan (le dernier par défaut)
//!   POST /api/libraries/artists/rules               → garde entier ou sépare un nom
//!   GET  /api/libraries/artists/auto                → vérification après chaque scan ?
//!   PUT  /api/libraries/artists/auto                → l'active ou la coupe

use axum::Json;
use axum::extract::{Query, State};
use karbon::error::{AppError, AppResult};
use karbon::http::AppState;
use karbon::security::AuthGuard;
use serde_json::Value;

use crate::service::library::artist_split;
use crate::repository::settings::settings_repository::SettingsRepository;
use crate::request::library::cover::{ArtistCheckAutoRequest, ArtistRuleRequest, NameRequest, RunQuery};
use crate::service::library::scan_finish::ARTIST_CHECK_AUTO_KEY;
use crate::request::library::library::NameQuery;
use crate::utils::http::http_response::{FieldErrors, HttpResponse};

type Reply<T> = AppResult<Json<HttpResponse<T>>>;

fn failed(e: String) -> AppError {
    AppError::internal(e, "Vérification des artistes impossible")
}

pub struct ArtistCheckController;

#[karbon::controller(prefix = "/libraries/artists", role = "ROLE_ADMIN")]
impl ArtistCheckController {

    /// Le menu « … » d'un artiste ne propose la vérification que pour un nom douteux.
    #[karbon::get("/doubtful")]
    async fn doubtful(_auth: AuthGuard, Query(q): Query<NameQuery>) -> Reply<bool> {
        Ok(Json(HttpResponse::ok(artist_split::artist_is_doubtful(q.name))))
    }

    /// Vérifie un seul nom, même déjà décidé ; rend l'identifiant du bilan.
    #[karbon::post("/check")]
    async fn check(_auth: AuthGuard, State(state): State<AppState>, Json(payload): Json<NameRequest>) -> Reply<i64> {
        match artist_split::artist_check_name(state.db.pool(), payload.name).await {
            Ok(run_id) => Ok(Json(HttpResponse::ok(run_id))),
            Err(e) if e == "not_doubtful" => Ok(Json(HttpResponse::invalid(FieldErrors::one("name", "artist_name_not_doubtful", "Ce nom ne ressemble pas à plusieurs artistes.")))),
            Err(e) => Err(failed(e)),
        }
    }

    /// Lance la vérification de toute la base et rend la main : la progression
    /// arrive par GET /api/libraries/tasks (`artist-check-progress`, `artist-check-done`).
    #[karbon::post("/check-all")]
    async fn check_all(_auth: AuthGuard, State(state): State<AppState>) -> Reply<bool> {
        match artist_split::artist_check_start(state.db.pool()).await {
            Ok(()) => Ok(Json(HttpResponse::ok(true))),
            Err(e) if e == "busy" => Ok(Json(HttpResponse::invalid(FieldErrors::one("check", "artist_check_running", "Une vérification est déjà en cours.")))),
            Err(e) => Err(failed(e)),
        }
    }

    /// Un bilan de vérification ; sans `run_id`, le dernier.
    #[karbon::get("/check/report")]
    async fn report(_auth: AuthGuard, State(state): State<AppState>, Query(q): Query<RunQuery>) -> Reply<Value> {
        let report = artist_split::artist_check_report(state.db.pool(), q.run_id).await.map_err(failed)?;
        let report = serde_json::to_value(report).map_err(|e| failed(e.to_string()))?;
        Ok(Json(HttpResponse::ok(report)))
    }

    /// Garde un nom entier (`whole`) ou le sépare en `parts` (`split`).
    #[karbon::post("/rules")]
    async fn rule(_auth: AuthGuard, State(state): State<AppState>, Json(payload): Json<ArtistRuleRequest>) -> Reply<bool> {
        match artist_split::artist_rule_set(state.db.pool(), payload.name, payload.decision, payload.parts).await {
            Ok(()) => Ok(Json(HttpResponse::ok(true))),
            Err(e) => Ok(Json(HttpResponse::invalid(FieldErrors::uncoded("decision", e)))),
        }
    }

    /// La vérification après chaque scan est-elle active ?
    #[karbon::get("/auto")]
    async fn auto(_auth: AuthGuard, State(state): State<AppState>) -> Reply<Value> {
        let on = SettingsRepository::get(state.db.pool(), ARTIST_CHECK_AUTO_KEY).await?.as_deref() == Some("true");
        Ok(Json(HttpResponse::ok(serde_json::json!({ "auto": on }))))
    }

    /// Active ou coupe la vérification après chaque scan.
    #[karbon::put("/auto")]
    async fn set_auto(_auth: AuthGuard, State(state): State<AppState>, Json(payload): Json<ArtistCheckAutoRequest>) -> Reply<Value> {
        SettingsRepository::set(state.db.pool(), ARTIST_CHECK_AUTO_KEY, if payload.auto { "true" } else { "false" })
            .await
            .map_err(|e| AppError::internal(e, "Enregistrement impossible"))?;
        Ok(Json(HttpResponse::ok(serde_json::json!({ "auto": payload.auto }))))
    }
}
