//! Tags, pochettes intégrées, renommage et paroles des fichiers.
//!
//! Lire les tags ou les paroles d'un fichier est permis au profil dont une
//! bibliothèque le contient. Les écrire, renommer ou annuler un lot modifie
//! les fichiers du serveur, partagés entre tous : c'est réservé aux
//! administrateurs. Les lots tournent en fond ; GET /api/tags/batch/{job_id}
//! en donne la progression.


use axum::Json;
use axum::extract::{Multipart, Path, Query, State};
use karbon::error::{AppError, AppResult};
use karbon::http::AppState;
use karbon::security::AuthGuard;
use serde_json::Value;

use crate::entity::audio_lyrics::lyrics::SaveFormat;
use crate::service::tags::{lyrics_service, metadata_lookup, rename_service, tag_batch, tag_editor, tag_image};
use crate::repository::library::library_dirs_repository::LibraryDirRepository;
use crate::request::tags::tags::{
    CleanRequest, ImageUrlRequest, JournalQuery, LyricsSaveRequest, MatchAlbumRequest, MetadataSearchQuery, PathQuery, PathsRequest,
    PatternRequest, RenameApplyRequest, RenamePreviewRequest, SourceQuery, WriteBatchRequest, WriteEachRequest,
    WriteTagsRequest,
};
use crate::security::guard::{ActiveProfil, ensure_library, ensure_path};
use crate::validator::{path, url};
use crate::utils::http::command_reply::{Reply, json, invalid, ok, refused};
use crate::utils::http::uploaded_file::{uploaded_file, Upload};

/// Poids maximal d'une image envoyée.
const IMAGE_MAX_BYTES: usize = 20 * 1024 * 1024;

/// Tous les fichiers doivent être dans les bibliothèques du profil.
async fn ensure_paths(state: &AppState, profil: &ActiveProfil, paths: &[String]) -> AppResult<()> {
    for file in paths {
        ensure_path(state, profil, file).await?;
    }
    Ok(())
}

/// Lecture bloquante (fichier, image) hors de la boucle asynchrone.
async fn blocking<T: Send + 'static>(task: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tokio::task::spawn_blocking(task).await.map_err(|e| e.to_string())?
}

pub struct TagsController;

#[karbon::controller(prefix = "/tags")]
impl TagsController {

    /// Tags éditables d'un fichier, relus sur le disque.
    #[karbon::get("/")]
    async fn read(State(state): State<AppState>, profil: ActiveProfil, Query(q): Query<PathQuery>) -> Reply {
        ensure_path(&state, &profil, &q.path).await?;
        json(blocking(move || tag_editor::read_track_tags(q.path)).await)
    }

    /// Images intégrées au fichier, dans leur ordre.
    #[karbon::get("/images")]
    async fn images(State(state): State<AppState>, profil: ActiveProfil, Query(q): Query<PathQuery>) -> Reply {
        ensure_path(&state, &profil, &q.path).await?;
        json(blocking(move || tag_editor::read_track_images(q.path)).await)
    }

    /// Le fichier sait-il recevoir des tags ?
    #[karbon::get("/writable")]
    async fn writable(State(state): State<AppState>, profil: ActiveProfil, Query(q): Query<PathQuery>) -> Reply {
        ensure_path(&state, &profil, &q.path).await?;
        ok(tag_editor::can_write_tags(q.path))
    }

    /// L'atelier : tags et vignette de chaque fichier, en une passe.
    #[karbon::post("/workshop")]
    async fn workshop(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<PathsRequest>) -> Reply {
        ensure_paths(&state, &profil, &payload.paths).await?;
        json(tag_editor::read_workshop_tracks(payload.paths).await)
    }

    /// Écrit les tags d'un fichier et rend sa ligne à jour.
    #[karbon::put("/")]
    async fn write(State(state): State<AppState>, profil: ActiveProfil, auth: AuthGuard, Json(payload): Json<WriteTagsRequest>) -> Reply {
        auth.require_role("ROLE_ADMIN")?;
        ensure_path(&state, &profil, &payload.path).await?;
        json(tag_editor::write_track_tags(state.db.pool(), payload.path, payload.edit).await)
    }

    /// Les mêmes tags sur plusieurs fichiers ; rend l'identifiant du lot.
    #[karbon::put("/batch")]
    async fn write_batch(State(state): State<AppState>, profil: ActiveProfil, auth: AuthGuard, Json(payload): Json<WriteBatchRequest>) -> Reply {
        auth.require_role("ROLE_ADMIN")?;
        ensure_paths(&state, &profil, &payload.paths).await?;
        json(tag_batch::write_tags_batch(state.db.pool(), payload.paths, payload.edit).await)
    }

    /// Des tags propres à chaque fichier (numérotation…) ; rend l'identifiant du lot.
    #[karbon::put("/each")]
    async fn write_each(State(state): State<AppState>, profil: ActiveProfil, auth: AuthGuard, Json(payload): Json<WriteEachRequest>) -> Reply {
        auth.require_role("ROLE_ADMIN")?;
        let paths: Vec<String> = payload.items.iter().map(|item| item.path.clone()).collect();
        ensure_paths(&state, &profil, &paths).await?;
        json(tag_batch::write_tags_each(state.db.pool(), payload.items).await)
    }

    /// Progression d'un lot : dernier avancement, puis bilan une fois fini.
    #[karbon::get("/batch/{job_id}")]
    async fn batch(_profil: ActiveProfil, Path(job_id): Path<String>) -> Reply {
        let of_job = |event: &str| crate::app::events::latest(event).filter(|e| e.get("job_id").and_then(Value::as_str) == Some(job_id.as_str()));
        ok(serde_json::json!({ "progress": of_job("batch-progress"), "done": of_job("batch-done") }))
    }

    #[karbon::delete("/batch/{job_id}")]
    async fn cancel_batch(auth: AuthGuard, Path(job_id): Path<String>) -> Reply {
        auth.require_role("ROLE_ADMIN")?;
        ok(tag_batch::cancel_batch(job_id))
    }

    /// Une image envoyée, préparée pour être intégrée (aperçu + jeton `path`).
    #[karbon::post("/image")]
    async fn image_upload(_profil: ActiveProfil, auth: AuthGuard, multipart: Multipart) -> Reply {
        auth.require_role("ROLE_ADMIN")?;
        match uploaded_file(multipart, IMAGE_MAX_BYTES).await? {
            Upload::File(bytes) => json(tag_image::prepare_image_upload(bytes.to_vec()).await),
            Upload::TooLarge => invalid("file", "image_too_large_20mb", "Image trop lourde (20 Mo au plus)."),
            Upload::Missing => invalid("file", "image_missing", "Aucune image reçue."),
        }
    }

    /// Une pochette proposée par une source en ligne, téléchargée et préparée.
    #[karbon::post("/image/url")]
    async fn image_url(_profil: ActiveProfil, auth: AuthGuard, Json(payload): Json<ImageUrlRequest>) -> Reply {
        auth.require_role("ROLE_ADMIN")?;
        let image = payload.url.trim();

        if !url::validate_image_source_url(image) {
            return invalid("url", "cover_source_refused", "L'image doit venir d'une source de pochettes (Deezer, Cover Art Archive).");
        }

        json(tag_image::prepare_image_from_url(image.to_string()).await)
    }

    /// Les champs d'un motif de renommage, ou l'erreur qui l'invalide.
    #[karbon::post("/pattern")]
    async fn pattern(_profil: ActiveProfil, Json(payload): Json<PatternRequest>) -> Reply {
        match rename_service::check_pattern(payload.pattern) {
            Ok(fields) => ok(fields),
            Err(message) => refused("pattern", &message),
        }
    }

    /// Ce que deviendrait chaque fichier avec ce motif.
    #[karbon::post("/rename/preview")]
    async fn rename_preview(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<RenamePreviewRequest>) -> Reply {
        ensure_library(&state, &profil, payload.library_id).await?;
        let paths: Vec<String> = payload.files.iter().map(|f| f.path.clone()).collect();
        ensure_paths(&state, &profil, &paths).await?;

        // La racine vient de la base : le premier dossier actif de la bibliothèque
        let roots = LibraryDirRepository::active_paths(state.db.pool(), payload.library_id)
            .await
            .map_err(|e| AppError::internal(e, "Lecture des dossiers impossible"))?;

        json(rename_service::preview_rename(state.db.pool(), payload.files, payload.pattern, payload.restructure, roots.into_iter().next()).await)
    }

    /// Applique les déplacements validés dans l'aperçu (journalisés, annulables).
    #[karbon::post("/rename")]
    async fn rename(State(state): State<AppState>, profil: ActiveProfil, auth: AuthGuard, Json(payload): Json<RenameApplyRequest>) -> Reply {
        auth.require_role("ROLE_ADMIN")?;
        ensure_library(&state, &profil, payload.library_id).await?;
        let sources: Vec<String> = payload.moves.iter().map(|(from, _)| from.clone()).collect();
        ensure_paths(&state, &profil, &sources).await?;

        let roots = LibraryDirRepository::active_paths(state.db.pool(), payload.library_id)
            .await
            .map_err(|e| AppError::internal(e, "Lecture des dossiers impossible"))?;

        if let Some((_, outside)) = payload.moves.iter().find(|(_, to)| !path::validate_is_within(to, &roots)) {
            return invalid("moves", "destination_outside_library", &format!("Destination hors des dossiers de la bibliothèque : {outside}"));
        }

        //Les racines du nettoyage sont relues en base par la commande
        let options = payload.options.map(|o| crate::service::library::move_service::MoveOptions { roots: Vec::new(), ..o });

        json(rename_service::apply_rename(state.db.pool(), Some(payload.library_id), payload.pattern, payload.restructure, payload.moves, options).await)
    }

    /// Nettoyage des valeurs de tags selon les règles cochées.
    #[karbon::post("/clean")]
    async fn clean(_profil: ActiveProfil, Json(payload): Json<CleanRequest>) -> Reply {
        json(rename_service::clean_tags(payload.values, payload.rules))
    }

    /// Le journal des lots (renommages, réécritures de tags).
    #[karbon::get("/journal")]
    async fn journal(State(state): State<AppState>, auth: AuthGuard, Query(q): Query<JournalQuery>) -> Reply {
        auth.require_role("ROLE_ADMIN")?;
        json(rename_service::list_batch_journal(state.db.pool(), q.limit).await)
    }

    /// Annule un lot du journal.
    #[karbon::post("/journal/{batch_id}/undo")]
    async fn undo(State(state): State<AppState>, auth: AuthGuard, Path(batch_id): Path<String>) -> Reply {
        auth.require_role("ROLE_ADMIN")?;
        json(rename_service::undo_batch(state.db.pool(), batch_id).await)
    }

    /// Paroles d'un fichier : cache, fichier .lrc, tags, puis LRCLIB.
    #[karbon::get("/lyrics")]
    async fn lyrics(State(state): State<AppState>, profil: ActiveProfil, Query(q): Query<PathQuery>) -> Reply {
        ensure_path(&state, &profil, &q.path).await?;
        json(lyrics_service::get_lyrics(state.db.pool(), q.path).await)
    }

    /// Traductions des paroles posées à côté du fichier (`Titre.en.lrc`…).
    #[karbon::get("/lyrics/translations")]
    async fn lyrics_translations(State(state): State<AppState>, profil: ActiveProfil, Query(q): Query<PathQuery>) -> Reply {
        ensure_path(&state, &profil, &q.path).await?;
        let found = crate::core::audio_lyrics::sidecar::read_translations(&q.path);
        ok(found.into_iter().map(|(lang, content)| serde_json::json!({ "lang": lang, "content": content })).collect::<Vec<_>>())
    }

    /// Oublie les paroles en cache et les recherche à nouveau.
    #[karbon::post("/lyrics/refresh")]
    async fn lyrics_refresh(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<PathQuery>) -> Reply {
        ensure_path(&state, &profil, &payload.path).await?;
        json(lyrics_service::refresh_lyrics(state.db.pool(), payload.path).await)
    }

    /// Mot à mot de LRCLIB pour des paroles du fichier qui n'en ont pas, cherché une fois.
    #[karbon::post("/lyrics/words")]
    async fn lyrics_words(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<PathQuery>) -> Reply {
        ensure_path(&state, &profil, &payload.path).await?;
        json(lyrics_service::lookup_words(state.db.pool(), payload.path).await)
    }

    /// Enregistre à côté du fichier les paroles trouvées sur LRCLIB, sans rien remplacer.
    #[karbon::post("/lyrics/save")]
    async fn lyrics_save(State(state): State<AppState>, profil: ActiveProfil, Json(payload): Json<LyricsSaveRequest>) -> Reply {
        let Some(format) = SaveFormat::from_key(&payload.format) else {
            return invalid("format", "lyrics_format_unknown", "Format de paroles inconnu.");
        };
        ensure_path(&state, &profil, &payload.path).await?;
        json(lyrics_service::save_lyrics(state.db.pool(), payload.path, format).await)
    }

    /// Albums d'une source de métadonnées (Deezer, MusicBrainz).
    #[karbon::get("/metadata/albums")]
    async fn metadata_albums(_profil: ActiveProfil, Query(q): Query<MetadataSearchQuery>) -> Reply {
        json(metadata_lookup::metadata_search_albums(q.source, q.q, q.limit).await)
    }

    /// Morceaux d'une source de métadonnées.
    #[karbon::get("/metadata/tracks")]
    async fn metadata_tracks(_profil: ActiveProfil, Query(q): Query<MetadataSearchQuery>) -> Reply {
        json(metadata_lookup::metadata_search_tracks(q.source, q.q, q.limit).await)
    }

    /// Les valeurs de tags d'un morceau de la source.
    #[karbon::get("/metadata/tracks/{track_id}")]
    async fn metadata_track(_profil: ActiveProfil, Path(track_id): Path<String>, Query(q): Query<SourceQuery>) -> Reply {
        json(metadata_lookup::metadata_track_values(q.source, track_id).await)
    }

    /// Associe les fichiers de l'atelier aux pistes d'un album de la source.
    #[karbon::post("/metadata/albums/{album_id}/match")]
    async fn metadata_match(_profil: ActiveProfil, Path(album_id): Path<String>, Json(payload): Json<MatchAlbumRequest>) -> Reply {
        json(metadata_lookup::metadata_match_album(payload.source, album_id, payload.tracks).await)
    }
}
