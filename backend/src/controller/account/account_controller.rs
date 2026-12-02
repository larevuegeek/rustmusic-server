//! Le compte connecté et ses profils d'écoute.
//!
//!   GET    /api/account/me                    → compte + profils
//!   PUT    /api/account/me                    → nom affiché, email
//!   POST   /api/account/profils               → nouveau profil
//!   PUT    /api/account/profils/{id}          → nom, couleur
//!   DELETE /api/account/profils/{id}          → supprime (bibliothèques comprises)
//!   POST   /api/account/profils/{id}/avatar   → envoie un avatar (image)
//!   GET    /api/account/profils/{id}/avatar   → l'image de l'avatar
//!   DELETE /api/account/profils/{id}/avatar   → retire l'avatar

use axum::Json;
use axum::body::Body;
use axum::extract::{Multipart, Path, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use axum::response::{IntoResponse, Response};
use karbon::error::{AppError, AppResult};
use karbon::http::AppState;
use karbon::security::AuthGuard;
use karbon::storage::{AllowedMimes, UploadConfig, handle_upload};

use crate::controller::auth::user_id;
use crate::repository::profil::ProfilRepository;
use crate::repository::user::UserRepository;
use crate::request::account::account::UpdateAccountRequest;
use crate::request::account::profil::ProfilRequest;
use crate::response::account::{MeResponse, ProfilData};
use crate::utils::http::http_response::{FieldErrors, HttpResponse};
use crate::utils::storage::data_path;
use crate::validator::{color, profil, string, user};

/// Dossier des avatars, dans le dossier de données.
const AVATARS: &str = "avatars";

/// Taille maximale d'un avatar.
const AVATAR_MAX_BYTES: u64 = 5 * 1024 * 1024;

pub struct AccountController;

#[karbon::controller(prefix = "/account")]
impl AccountController {

    /// Le compte connecté et ses profils — la première chose que le frontend
    /// demande en arrivant sur /account : 401 = renouveler la session, ou le login.
    #[karbon::get("/me")]
    async fn me(
        State(state): State<AppState>,
        auth: AuthGuard,
    ) -> AppResult<Json<HttpResponse<MeResponse>>> {

        let user_id = user_id(&auth)?;
        let unknown = || AppError::Unauthorized("Ce compte n'existe plus.".into());

        //Session valide mais compte disparu : la session est orpheline
        let user = UserRepository::find_by_id(&state, user_id).await?.ok_or_else(unknown)?;
        let profils = ProfilRepository::find_by_user(&state, user_id).await?;

        Ok(Json(HttpResponse::ok(MeResponse { user, profils })))
    }

    #[karbon::put("/me")]
    async fn update_me(
        State(state): State<AppState>,
        auth: AuthGuard,
        Json(payload): Json<UpdateAccountRequest>,
    ) -> AppResult<Json<HttpResponse<bool>>> {

        let user_id = user_id(&auth)?;
        let display_name = payload.display_name.trim();
        let email = payload.email.trim();

        let mut errors = FieldErrors::new();

        // Nom affiché (facultatif)
        if !display_name.is_empty()
            && (!string::validate_length(display_name, 2, 128) || !string::validate_no_control_chars(display_name))
        {
            errors.add("display_name", "display_name_length", "Le nom affiché doit faire entre 2 et 128 caractères.");
        }

        // Email
        if !user::validate_email(email) {
            errors.add("email", "email_invalid", "Cette adresse email n'est pas valide.");
        } else if UserRepository::email_taken(&state, email, Some(user_id)).await? {
            errors.add("email", "email_taken", "Cette adresse email est déjà utilisée.");
        }

        if !errors.is_empty() {
            return Ok(Json(HttpResponse::invalid(errors)));
        }

        let display_name = (!display_name.is_empty()).then_some(display_name);
        UserRepository::update_identity(&state, user_id, display_name, email).await?;

        Ok(Json(HttpResponse::ok(true)))
    }

    #[karbon::post("/profils")]
    async fn create_profil(
        State(state): State<AppState>,
        auth: AuthGuard,
        Json(payload): Json<ProfilRequest>,
    ) -> AppResult<Json<HttpResponse<i64>>> {

        let user_id = user_id(&auth)?;
        let name = payload.name.trim();

        let icon = profil_icon(&payload);

        if let Some(errors) = validate_profil(name, &payload.color, icon) {
            return Ok(Json(HttpResponse::invalid(errors)));
        }

        let mut conn = state.db.pool().acquire().await?;
        let id = ProfilRepository::insert(&mut conn, user_id, name, &payload.color, icon).await?;

        Ok(Json(HttpResponse::ok(id)))
    }

    #[karbon::put("/profils/{id}")]
    async fn update_profil(
        State(state): State<AppState>,
        auth: AuthGuard,
        Path(id): Path<i64>,
        Json(payload): Json<ProfilRequest>,
    ) -> AppResult<Json<HttpResponse<bool>>> {

        let user_id = user_id(&auth)?;
        owned_profil(&state, id, user_id).await?;

        let name = payload.name.trim();

        let icon = profil_icon(&payload);

        if let Some(errors) = validate_profil(name, &payload.color, icon) {
            return Ok(Json(HttpResponse::invalid(errors)));
        }

        ProfilRepository::update(&state, id, user_id, name, &payload.color, icon).await?;

        Ok(Json(HttpResponse::ok(true)))
    }

    /// Supprime un profil : ses bibliothèques, playlists et favoris partent
    /// avec lui. Le dernier profil d'un compte et le profil 1 sont gardés.
    #[karbon::delete("/profils/{id}")]
    async fn delete_profil(
        State(state): State<AppState>,
        auth: AuthGuard,
        Path(id): Path<i64>,
    ) -> AppResult<Json<HttpResponse<bool>>> {

        let user_id = user_id(&auth)?;
        let profil = owned_profil(&state, id, user_id).await?;

        let mut errors = FieldErrors::new();

        if id == 1 || ProfilRepository::find_by_user(&state, user_id).await?.len() <= 1 {
            errors.add("profil", "profile_not_deletable", "Ce profil ne peut pas être supprimé.");
            return Ok(Json(HttpResponse::invalid(errors)));
        }

        ProfilRepository::delete(&state, id, user_id).await?;
        remove_avatar_file(profil.avatar.as_deref());

        Ok(Json(HttpResponse::ok(true)))
    }

    /// Envoie un avatar (JPEG, PNG, WebP, GIF ; 5 Mo au plus). Le type est
    /// vérifié sur le contenu du fichier, pas sur son nom (Karbon).
    #[karbon::post("/profils/{id}/avatar")]
    async fn upload_avatar(
        State(state): State<AppState>,
        auth: AuthGuard,
        Path(id): Path<i64>,
        multipart: Multipart,
    ) -> AppResult<Json<HttpResponse<String>>> {

        let profil = owned_profil(&state, id, user_id(&auth)?).await?;

        let config = UploadConfig::new(data_path(AVATARS))
            .max_file_size(AVATAR_MAX_BYTES)
            .max_files(1)
            .allowed_mimes(AllowedMimes::images());

        let uploaded = handle_upload(multipart, &config).await?;
        let file = uploaded
            .into_iter()
            .next()
            .ok_or_else(|| AppError::BadRequest("Aucune image reçue.".into()))?;

        ProfilRepository::set_avatar(&state, id, Some(&file.filename)).await?;
        remove_avatar_file(profil.avatar.as_deref());

        Ok(Json(HttpResponse::ok(file.filename)))
    }

    /// Retire l'avatar d'un profil (l'initiale reprend sa place).
    #[karbon::delete("/profils/{id}/avatar")]
    async fn delete_avatar(
        State(state): State<AppState>,
        auth: AuthGuard,
        Path(id): Path<i64>,
    ) -> AppResult<Json<HttpResponse<bool>>> {

        let profil = owned_profil(&state, id, user_id(&auth)?).await?;

        ProfilRepository::set_avatar(&state, id, None).await?;
        remove_avatar_file(profil.avatar.as_deref());

        Ok(Json(HttpResponse::ok(true)))
    }

    #[karbon::get("/profils/{id}/avatar")]
    async fn avatar(
        State(state): State<AppState>,
        auth: AuthGuard,
        Path(id): Path<i64>,
    ) -> AppResult<Response> {

        let profil = owned_profil(&state, id, user_id(&auth)?).await?;
        let missing = || AppError::NotFound("Pas d'avatar.".into());

        //Le nom vient de la base (posé par l'upload), jamais de la requête
        let name = profil.avatar.ok_or_else(missing)?;
        let bytes = tokio::fs::read(data_path(AVATARS).join(&name)).await.map_err(|_| missing())?;

        Ok((
            [(CONTENT_TYPE, image_mime(&name)), (CACHE_CONTROL, "private, max-age=86400")],
            Body::from(bytes),
        )
            .into_response())
    }
}

/// Le profil `id` du compte, ou 404.
async fn owned_profil(state: &AppState, id: i64, user_id: &str) -> AppResult<ProfilData> {
    ProfilRepository::find_owned(state, id, user_id)
        .await?
        .ok_or_else(|| AppError::NotFound("Ce profil n'existe pas.".into()))
}

/// Erreurs de validation d'un profil, `None` s'il est valide.
/// L'icône demandée ; vide : aucune (l'initiale du nom).
fn profil_icon(payload: &ProfilRequest) -> Option<&str> {
    payload.icon.as_deref().map(str::trim).filter(|i| !i.is_empty())
}

fn validate_profil(name: &str, color_value: &str, icon: Option<&str>) -> Option<FieldErrors> {
    let mut errors = FieldErrors::new();

    if !string::validate_length(name, 2, 64) || !string::validate_no_control_chars(name) {
        errors.add("name", "profile_name_length", "Le nom du profil doit faire entre 2 et 64 caractères.");
    }

    if !color::validate_hex_color(color_value) {
        errors.add("color", "color_missing", "Choisissez une couleur.");
    }

    if icon.is_some_and(|i| !profil::validate_profil_icon(i)) {
        errors.add("icon", "profile_icon_unknown", "Cette icône n'existe pas.");
    }

    (!errors.is_empty()).then_some(errors)
}

/// Supprime l'ancien fichier d'avatar (sans erreur s'il a déjà disparu).
fn remove_avatar_file(avatar: Option<&str>) {
    if let Some(name) = avatar {
        let _ = std::fs::remove_file(data_path(AVATARS).join(name));
    }
}

/// Type MIME d'une image d'après l'extension que l'upload lui a donnée.
fn image_mime(name: &str) -> &'static str {
    match name.rsplit('.').next().map(str::to_ascii_lowercase).as_deref() {
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        _ => "image/jpeg",
    }
}
