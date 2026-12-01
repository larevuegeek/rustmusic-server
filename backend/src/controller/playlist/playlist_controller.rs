//! Les playlists du profil actif : classiques, intelligentes, mix, favoris.
//!
//!   GET/POST     /api/playlists                  → liste / nouvelle playlist
//!   GET/PUT/DEL  /api/playlists/{id}             → fiche / renommer / supprimer
//!   GET          /api/playlists/{id}/tracks      → ses morceaux (règles évaluées pour une intelligente)
//!   POST         /api/playlists/{id}/tracks      → ajoute un morceau
//!   DELETE       /api/playlists/items/{item_id}  → retire un morceau
//!   PUT          /api/playlists/order | {id}/pinned | {id}/auto-export
//!   GET/POST/DEL /api/playlists/liked            → titres aimés
//!   …/smart/*                                    → playlists intelligentes (règles, aperçu)
//!   GET          /api/playlists/{id}/m3u         → export M3U (téléchargement)
//!   POST         /api/playlists/m3u              → import M3U (fichier envoyé)

use axum::Json;
use axum::extract::{Multipart, Path, State};
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::response::{IntoResponse, Response};
use karbon::error::{AppError, AppResult};
use karbon::http::AppState;
use serde_json::Value;

use crate::service::playlist::playlist_service::{self, CreatePlaylistPayload, UpdatePlaylistPayload};
use crate::service::playlist::{auto_export, playlist_view, smart_playlist};
use crate::request::playlist::playlist::{
    EnabledRequest, PathRequest, PinnedRequest, PlaylistRequest, PlaylistTrackRequest, ReorderRequest,
    SmartPlaylistRequest, SmartRulesRequest,
};
use crate::security::guard::{ActiveProfil, ensure_path, ensure_playlist, ensure_playlist_item, ensure_track};
use crate::utils::http::http_response::{FieldErrors, HttpResponse};
use crate::utils::storage::data_path;
use crate::validator::{color, string};
use crate::utils::http::command_reply::{CommandError, Reply, json, ok, invalid};
use crate::utils::http::uploaded_file::{uploaded_file, Upload};

/// Taille maximale d'un fichier M3U envoyé.
const M3U_MAX_BYTES: usize = 5 * 1024 * 1024;

/// Nom et couleur d'une playlist ; `None` s'ils sont valides.
fn validate(name: &str, color_value: Option<&str>) -> Option<Json<HttpResponse<Value>>> {
    let mut errors = FieldErrors::new();

    if !string::validate_length(name, 1, 128) || !string::validate_no_control_chars(name) {
        errors.add("name", "name_length_1_128", "Le nom doit faire entre 1 et 128 caractères.");
    }

    if color_value.is_some_and(|c| !color::validate_hex_color(c)) {
        errors.add("color", "color_missing", "Choisissez une couleur.");
    }

    (!errors.is_empty()).then(|| Json(HttpResponse::invalid(errors)))
}

pub struct PlaylistController;

#[karbon::controller(prefix = "/playlists")]
impl PlaylistController {

    #[karbon::get("/")]
    async fn list(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        json(playlist_service::get_playlists(state.db.pool(), profil.id).await)
    }

    #[karbon::post("/")]
    async fn create(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<PlaylistRequest>) -> Reply {
        let name = payload.name.trim().to_owned();

        if let Some(invalid) = validate(&name, Some(&payload.color)) {
            return Ok(invalid);
        }

        json(
            playlist_service::create_playlist(
                state.db.pool(),
                CreatePlaylistPayload {
                    profile_id: profil.id,
                    name,
                    description: payload.description,
                    color: payload.color,
                    icon: payload.icon,
                },
            )
            .await,
        )
    }

    /// Nouvel ordre des playlists dans la barre latérale.
    #[karbon::put("/order")]
    async fn reorder(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<ReorderRequest>) -> Reply {
        for id in &payload.ids {
            ensure_playlist(&state, &profil, *id).await?;
        }
        json(playlist_service::reorder_playlists(state.db.pool(), profil.id, payload.ids).await)
    }

    // ─── Titres aimés ───

    #[karbon::get("/liked")]
    async fn liked(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        json(playlist_service::get_tracks_liked(state.db.pool(), profil.id).await)
    }

    /// Les morceaux aimés, sous forme de lignes de bibliothèque (lecture, tableau).
    #[karbon::get("/liked/tracks")]
    async fn liked_tracks(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        let liked = playlist_service::get_tracks_liked(state.db.pool(), profil.id).await;
        let paths = match liked {
            Ok(rows) => rows.into_iter().map(|row| row.path).collect(),
            Err(e) => return json(Err::<(), _>(e)),
        };
        json(playlist_view::get_tracks_view_by_paths(state.db.pool(), paths).await)
    }

    #[karbon::post("/liked")]
    async fn like(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<PathRequest>) -> Reply {
        ensure_path(&state, &profil, &payload.path).await?;
        json(playlist_service::add_track_liked(state.db.pool(), payload.path, profil.id).await)
    }

    #[karbon::post("/liked/remove")]
    async fn unlike(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<PathRequest>) -> Reply {
        json(playlist_service::remove_track_liked(state.db.pool(), payload.path, profil.id).await)
    }

    // ─── Playlists intelligentes ───

    /// Les champs, opérateurs et recettes disponibles pour composer des règles.
    #[karbon::get("/smart/vocabulary")]
    async fn vocabulary(_profil: ActiveProfil) -> Reply {
        ok(smart_playlist::get_rule_vocabulary())
    }

    /// Nombre de morceaux que donneraient les règles (pendant qu'on compose).
    #[karbon::post("/smart/count")]
    async fn smart_count(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<SmartRulesRequest>) -> Reply {
        json(smart_playlist::count_smart_playlist(state.db.pool(), payload.rules, profil.id).await)
    }

    #[karbon::post("/smart/preview")]
    async fn smart_preview(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<SmartRulesRequest>) -> Reply {
        json(smart_playlist::preview_smart_playlist(state.db.pool(), payload.rules, profil.id).await)
    }

    #[karbon::post("/smart")]
    async fn smart_create(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<SmartPlaylistRequest>) -> Reply {
        let name = payload.name.trim().to_owned();

        if let Some(invalid) = validate(&name, payload.color.as_deref()) {
            return Ok(invalid);
        }

        json(
            smart_playlist::create_smart_playlist(
                state.db.pool(), profil.id, name, payload.color, payload.icon, payload.rules, Some(payload.is_mix),
            )
            .await,
        )
    }

    #[karbon::put("/smart/{id}")]
    async fn smart_update(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>, Json(payload): Json<SmartPlaylistRequest>) -> Reply {
        ensure_playlist(&state, &profil, id).await?;
        let name = payload.name.trim().to_owned();

        if let Some(invalid) = validate(&name, payload.color.as_deref()) {
            return Ok(invalid);
        }

        json(
            smart_playlist::update_smart_playlist(
                state.db.pool(), id, Some(name), payload.color, payload.icon, payload.rules,
            )
            .await,
        )
    }

    #[karbon::get("/smart/{id}/rules")]
    async fn smart_rules(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>) -> Reply {
        ensure_playlist(&state, &profil, id).await?;
        json(smart_playlist::get_smart_playlist_rules(state.db.pool(), id).await)
    }

    // ─── Une playlist ───

    #[karbon::get("/{id}")]
    async fn show(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>) -> Reply {
        ensure_playlist(&state, &profil, id).await?;
        json(playlist_service::get_playlist(state.db.pool(), id).await)
    }

    #[karbon::put("/{id}")]
    async fn update(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>, Json(payload): Json<PlaylistRequest>) -> Reply {
        ensure_playlist(&state, &profil, id).await?;
        let name = payload.name.trim().to_owned();

        if let Some(invalid) = validate(&name, Some(&payload.color)) {
            return Ok(invalid);
        }

        json(
            playlist_service::update_playlist(
                state.db.pool(),
                UpdatePlaylistPayload { id, name, description: payload.description, color: payload.color, icon: payload.icon },
            )
            .await,
        )
    }

    #[karbon::delete("/{id}")]
    async fn delete(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>) -> Reply {
        ensure_playlist(&state, &profil, id).await?;
        json(playlist_service::delete_playlist(state.db.pool(), id).await)
    }

    /// Ses morceaux, en lignes de bibliothèque (règles évaluées pour une intelligente).
    #[karbon::get("/{id}/tracks")]
    async fn tracks(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>) -> Reply {
        ensure_playlist(&state, &profil, id).await?;
        json(playlist_view::get_playlist_tracks_view(state.db.pool(), id).await)
    }

    /// Ses éléments (avec leur identifiant, pour les retirer).
    #[karbon::get("/{id}/items")]
    async fn items(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>) -> Reply {
        ensure_playlist(&state, &profil, id).await?;
        json(playlist_service::get_playlist_tracks(state.db.pool(), id).await)
    }

    #[karbon::post("/{id}/tracks")]
    async fn add_track(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>, Json(payload): Json<PlaylistTrackRequest>) -> Reply {
        ensure_playlist(&state, &profil, id).await?;

        match (&payload.track_id, &payload.path) {
            (Some(track_id), _) => {
                ensure_track(&state, &profil, track_id).await?;
            }
            (None, Some(path)) => ensure_path(&state, &profil, path).await?,
            (None, None) => return Err(CommandError::invalid("track_reference_missing", "Aucun morceau désigné.").into()),
        }

        json(playlist_service::add_track_to_playlist(state.db.pool(), id, payload.track_id, payload.path).await)
    }

    #[karbon::delete("/items/{item_id}")]
    async fn remove_item(State(state): State<AppState>, profil: ActiveProfil, Path(item_id): Path<i64>) -> Reply {
        ensure_playlist_item(&state, &profil, item_id).await?;
        json(playlist_service::remove_track_from_playlist(state.db.pool(), item_id).await)
    }

    #[karbon::put("/{id}/pinned")]
    async fn pin(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>, Json(payload): Json<PinnedRequest>) -> Reply {
        ensure_playlist(&state, &profil, id).await?;
        json(playlist_service::set_playlist_pinned(state.db.pool(), id, payload.pinned).await)
    }

    /// Export automatique de la playlist en M3U dans le dossier réglé par l'admin.
    #[karbon::put("/{id}/auto-export")]
    async fn auto_export(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>, Json(payload): Json<EnabledRequest>) -> Reply {
        ensure_playlist(&state, &profil, id).await?;
        json(auto_export::playlist_set_auto_export(state.db.pool(), id, payload.enabled).await)
    }

    // ─── M3U ───

    /// Télécharge la playlist au format M3U (chemins du serveur).
    #[karbon::get("/{id}/m3u")]
    async fn export_m3u(State(state): State<AppState>, profil: ActiveProfil, Path(id): Path<i64>) -> AppResult<Response> {
        ensure_playlist(&state, &profil, id).await?;

        let file = data_path("exports").join(format!("playlist-{id}-{}.m3u", uuid::Uuid::new_v4()));
        playlist_service::playlist_export_m3u(state.db.pool(), id, file.display().to_string())
            .await
            .map_err(|e| AppError::internal(e, "Export impossible"))?;

        let bytes = tokio::fs::read(&file).await.map_err(|e| AppError::internal(e, "Export impossible"))?;
        let _ = tokio::fs::remove_file(&file).await;

        Ok((
            [
                (CONTENT_TYPE, "audio/x-mpegurl".to_string()),
                (CONTENT_DISPOSITION, format!("attachment; filename=\"playlist-{id}.m3u\"")),
            ],
            bytes,
        )
            .into_response())
    }

    /// Importe un fichier M3U envoyé : ses morceaux trouvés dans les
    /// bibliothèques du profil forment une nouvelle playlist.
    #[karbon::post("/m3u")]
    async fn import_m3u(State(state): State<AppState>, profil: ActiveProfil, multipart: Multipart) -> Reply {
        //Un M3U est du texte : pas de signature à vérifier, seulement la taille
        let content = match uploaded_file(multipart, M3U_MAX_BYTES).await? {
            Upload::File(bytes) => bytes,
            Upload::TooLarge => return invalid("file", "file_too_large_5mb", "Fichier trop volumineux (5 Mo au plus)."),
            Upload::Missing => return invalid("file", "file_missing", "Aucun fichier reçu."),
        };
        let path = data_path("uploads").join(format!("{}.m3u", uuid::Uuid::new_v4()));
        tokio::fs::write(&path, content).await.map_err(|e| AppError::internal(e, "Import impossible"))?;
        let file = path.display().to_string();

        let result = playlist_service::playlist_import_m3u(state.db.pool(), profil.id, vec![file.clone()]).await;
        let _ = std::fs::remove_file(&file);

        json(result)
    }
}
