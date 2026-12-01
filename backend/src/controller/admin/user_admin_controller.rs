//! Comptes du serveur, réservés aux administrateurs.
//!
//!   GET    /api/admin/users        → tous les comptes
//!   POST   /api/admin/users        → crée un compte (mot de passe provisoire ou invitation)
//!   PUT    /api/admin/users/{id}   → nom affiché, email, rôle, actif
//!   DELETE /api/admin/users/{id}   → supprime le compte
//!   POST   /api/admin/users/{id}/invite → renvoie une invitation

use axum::Json;
use axum::extract::{Path, State};
use karbon::error::{AppError, AppResult};
use karbon::http::AppState;
use karbon::security::AuthGuard;

use crate::controller::auth::user_id;
use crate::repository::user::UserRepository;
use crate::request::admin::user_admin::{CreateUserRequest, UpdateUserRequest};
use crate::response::admin::UserAdminData;
use crate::service::auth::AuthService;
use crate::service::user::{NewUser, UserAdminService};
use crate::utils::http::http_response::{FieldErrors, HttpResponse};
use crate::validator::{string, user};

/// Rôles qu'un administrateur peut attribuer.
const ROLES: [&str; 2] = ["admin", "user"];

pub struct UserAdminController;

#[karbon::controller(prefix = "/admin/users", role = "ROLE_ADMIN")]
impl UserAdminController {

    #[karbon::get("/")]
    async fn list(
        State(state): State<AppState>,
        _auth: AuthGuard,
    ) -> AppResult<Json<HttpResponse<Vec<UserAdminData>>>> {

        Ok(Json(HttpResponse::ok(UserRepository::find_all_admin(&state).await?)))
    }

    #[karbon::post("/")]
    async fn create(
        State(state): State<AppState>,
        _auth: AuthGuard,
        Json(payload): Json<CreateUserRequest>,
    ) -> AppResult<Json<HttpResponse<String>>> {

        let username = payload.username.trim();
        let email = payload.email.trim();

        let mut errors = FieldErrors::new();

        // Username
        if !user::validate_username(username) {
            errors.add("username", "username_format", "3 à 64 caractères : lettres, chiffres, tirets et underscores.");
        } else if UserRepository::username_taken(&state, username).await? {
            errors.add("username", "username_taken", "Ce nom d'utilisateur est déjà pris.");
        }

        // Email
        if !user::validate_email(email) {
            errors.add("email", "email_invalid", "Cette adresse email n'est pas valide.");
        } else if UserRepository::email_taken(&state, email, None).await? {
            errors.add("email", "email_taken", "Cette adresse email est déjà utilisée.");
        }

        // Mot de passe provisoire (facultatif : vide = invitation)
        if !payload.password.is_empty() && !user::validate_password(&payload.password) {
            errors.add("password", "password_length", "Le mot de passe doit contenir entre 8 et 128 caractères.");
        }

        // Rôle
        if !ROLES.contains(&payload.role.as_str()) {
            errors.add("role", "role_missing", "Choisissez un rôle.");
        }

        if !errors.is_empty() {
            return Ok(Json(HttpResponse::invalid(errors)));
        }

        let id = UserAdminService::create(
            &state,
            NewUser {
                username: username.to_owned(),
                email: email.to_owned(),
                password: payload.password,
                role: payload.role,
            },
        )
        .await?;

        Ok(Json(HttpResponse::ok(id)))
    }

    #[karbon::put("/{id}")]
    async fn update(
        State(state): State<AppState>,
        auth: AuthGuard,
        Path(id): Path<String>,
        Json(payload): Json<UpdateUserRequest>,
    ) -> AppResult<Json<HttpResponse<bool>>> {

        let current = find(&state, &id).await?;
        let self_edit = user_id(&auth)? == id;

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
        } else if UserRepository::email_taken(&state, email, Some(&id)).await? {
            errors.add("email", "email_taken", "Cette adresse email est déjà utilisée.");
        }

        // Rôle
        if !ROLES.contains(&payload.role.as_str()) {
            errors.add("role", "role_missing", "Choisissez un rôle.");
        }

        //Un admin ne se retire pas lui-même ses droits ni son accès
        if self_edit && (payload.role != "admin" || !payload.is_active) {
            errors.add("role", "own_admin_rights", "Vous ne pouvez pas retirer vos propres droits d'administrateur.");
        }

        //Il reste toujours au moins un administrateur actif
        let was_admin = current.role.as_deref() == Some("admin") && current.is_active;
        let stays_admin = payload.role == "admin" && payload.is_active;

        if was_admin && !stays_admin && UserRepository::count_active_admins(&state).await? <= 1 {
            errors.add("role", "last_admin", "Le serveur doit garder au moins un administrateur.");
        }

        if !errors.is_empty() {
            return Ok(Json(HttpResponse::invalid(errors)));
        }

        let display_name = (!display_name.is_empty()).then_some(display_name);
        UserRepository::update_identity(&state, &id, display_name, email).await?;
        UserAdminService::set_role(&state, &id, &payload.role).await?;

        let mut conn = state.db.pool().acquire().await?;
        UserRepository::set_active(&mut conn, &id, payload.is_active).await?;

        Ok(Json(HttpResponse::ok(true)))
    }

    #[karbon::delete("/{id}")]
    async fn delete(
        State(state): State<AppState>,
        auth: AuthGuard,
        Path(id): Path<String>,
    ) -> AppResult<Json<HttpResponse<bool>>> {

        let current = find(&state, &id).await?;
        let mut errors = FieldErrors::new();

        if user_id(&auth)? == id {
            errors.add("user", "own_account_delete", "Vous ne pouvez pas supprimer votre propre compte.");
        } else if current.role.as_deref() == Some("admin")
            && current.is_active
            && UserRepository::count_active_admins(&state).await? <= 1
        {
            errors.add("user", "last_admin", "Le serveur doit garder au moins un administrateur.");
        }

        if !errors.is_empty() {
            return Ok(Json(HttpResponse::invalid(errors)));
        }

        UserRepository::delete(&state, &id).await?;

        Ok(Json(HttpResponse::ok(true)))
    }

    /// Renvoie une invitation (lien pour choisir son mot de passe).
    #[karbon::post("/{id}/invite")]
    async fn invite(
        State(state): State<AppState>,
        _auth: AuthGuard,
        Path(id): Path<String>,
    ) -> AppResult<Json<HttpResponse<bool>>> {

        let current = find(&state, &id).await?;

        let Some(email) = current.email.filter(|email| !email.is_empty()) else {
            let mut errors = FieldErrors::new();
            errors.add("email", "user_email_missing", "Ce compte n'a pas d'adresse email.");
            return Ok(Json(HttpResponse::invalid(errors)));
        };

        AuthService::invite(&state, &id, &current.username, &email).await?;

        Ok(Json(HttpResponse::ok(true)))
    }
}

/// Le compte `id`, ou 404.
async fn find(state: &AppState, id: &str) -> AppResult<UserAdminData> {
    UserRepository::find_all_admin(state)
        .await?
        .into_iter()
        .find(|user| user.id == id)
        .ok_or_else(|| AppError::NotFound("Ce compte n'existe pas.".into()))
}
