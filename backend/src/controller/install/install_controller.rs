use std::collections::HashMap;
use std::path::Path;

use axum::{Json, extract::{Query, State}, http::{HeaderMap, StatusCode, header::SET_COOKIE}};
use axum::response::{AppendHeaders, IntoResponse, Response};
use simplelog::error;

use crate::utils::http::http_response::HttpResponse;
use crate::request::install::admin::ValidateAdminRequest;
use crate::request::install::browse::BrowseQuery;
use crate::request::install::library::ValidateLibraryRequest;
use crate::request::install::run::InstallRequest;
use crate::security::guard::{SESSION_COOKIE, check_installed, ensure_install_access, ensure_not_installed, ensure_valid_token};
use crate::security::password::hash_password;
use crate::service::explorer::{BrowseData, ExplorerService};
use crate::service::install::{InstallService, NewInstall, NewLibrary};
use crate::state::AppState;
use crate::validator::{path, string, user};

pub async fn is_installed(
    State(state): State<AppState>,
) -> Result<Json<bool>, StatusCode> {

    let installed = check_installed(&state).await?;

    Ok(Json(installed))
}

pub async fn verify_install_token(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<bool>, StatusCode> {

    ensure_not_installed(&state).await?;

    Ok(Json(ensure_valid_token(&state, &headers).is_ok()))
}

pub async fn validate_admin(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<ValidateAdminRequest>
) -> Result<Json<HttpResponse<ValidateAdminRequest>>, StatusCode> {

    ensure_install_access(&state, &headers).await?;

    //Les valeurs du formulaire, normalisées
    let server_name = payload.server_name.trim();
    let username = payload.username.trim();
    let email = payload.email.trim();

    let mut errors: HashMap<String, String> = HashMap::new();

    // Nom serveur
    if !string::validate_length(server_name, 2, 64) || !string::validate_no_control_chars(server_name) {
        errors.insert(
            "server_name".to_string(),
            "Le nom du serveur doit faire entre 2 et 64 caractères.".to_string(),
        );
    }

    // Username
    if !user::validate_username(username) {
        errors.insert(
            "username".to_string(),
            "3 à 64 caractères : lettres, chiffres, tirets et underscores.".to_string(),
        );
    }

    // Email
    if !string::validate_not_blank(email) {
        errors.insert(
            "email".to_string(),
            "L'adresse email est obligatoire.".to_string(),
        );
    } else if !user::validate_email(email) {
        errors.insert(
            "email".to_string(),
            "Cette adresse email n'est pas valide.".to_string(),
        );
    }

    // Password
    if !user::validate_password(&payload.password) {
        errors.insert(
            "password".to_string(),
            "Le mot de passe doit contenir entre 8 et 128 caractères.".to_string(),
        );
    }

    if !errors.is_empty() {
        return Ok(Json(HttpResponse::invalid(errors)));
    }

    // On renvoie les valeurs normalisées (trim) — jamais le mot de passe.
    Ok(Json(HttpResponse::ok(ValidateAdminRequest {
        server_name: server_name.to_owned(),
        username: username.to_owned(),
        email: email.to_owned(),
        password: String::new(),
    })))
}


pub async fn validate_library(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<ValidateLibraryRequest>
) -> Result<Json<HttpResponse<ValidateLibraryRequest>>, StatusCode> {

    ensure_install_access(&state, &headers).await?;

    //Les valeurs du formulaire, normalisées
    let profil_name = payload.profil_name.trim();
    let library_name = payload.library_name.trim();

    let paths: Vec<String> = payload.paths
        .iter()
        .map(|p| p.trim().to_owned())
        .filter(|p| !p.is_empty())
        .collect();

    let mut errors: HashMap<String, String> = HashMap::new();

    // Nom du profil
    if !string::validate_length(profil_name, 2, 64) || !string::validate_no_control_chars(profil_name) {
        errors.insert(
            "profil_name".to_string(),
            "Le nom du profil doit faire entre 2 et 64 caractères.".to_string(),
        );
    }

    // Nom de la bibliothèque
    if !string::validate_length(library_name, 2, 64) || !string::validate_no_control_chars(library_name) {
        errors.insert(
            "library_name".to_string(),
            "Le nom de la bibliothèque doit faire entre 2 et 64 caractères.".to_string(),
        );
    }

    // Dossiers : au moins un, et chacun doit exister sur le serveur
    if paths.is_empty() {
        errors.insert(
            "paths".to_string(),
            "Ajoutez au moins un dossier musical.".to_string(),
        );
    } else if let Some(invalid) = paths.iter().find(|p| !path::validate_is_dir(p)) {
        errors.insert(
            "paths".to_string(),
            format!("Ce dossier n'existe pas sur le serveur : {invalid}"),
        );
    }

    if !errors.is_empty() {
        return Ok(Json(HttpResponse::invalid(errors)));
    }

    //On renvoie les valeurs normalisées (trim, chemins nettoyés)
    Ok(Json(HttpResponse::ok(ValidateLibraryRequest {
        profil_name: profil_name.to_owned(),
        library_name: library_name.to_owned(),
        paths,
    })))
}

pub async fn browse(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<BrowseQuery>,
) -> Result<Json<HttpResponse<BrowseData>>, StatusCode> {

    ensure_install_access(&state, &headers).await?;

    //path absent ou vide = racine
    let requested = query.path.filter(|p| !p.trim().is_empty());

    let data = match requested {
        None => ExplorerService::list_roots(),
        Some(p) => {
            let dir = Path::new(&p);

            if !dir.is_dir() {
                let mut errors: HashMap<String, String> = HashMap::new();
                errors.insert("path".to_string(), "Ce dossier n'existe pas.".to_string());

                return Ok(Json(HttpResponse::invalid(errors)));
            }

            ExplorerService::list_dir(dir)
        }
    };

    Ok(Json(HttpResponse::ok(data)))
}

pub async fn install(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<InstallRequest>,
) -> Result<Response, StatusCode> {

    ensure_install_access(&state, &headers).await?;

    //Les valeurs du formulaire, normalisées — re-validation intégrale :
    //les validations par étape sont du confort, celle-ci fait foi
    let server_name = payload.server_name.trim();
    let username = payload.username.trim();
    let email = payload.email.trim();
    let profil_name = payload.profil_name.trim();
    let library_name = payload.library_name.trim();

    let paths: Vec<String> = payload.paths
        .iter()
        .map(|p| p.trim().to_owned())
        .filter(|p| !p.is_empty())
        .collect();

    //Bibliothèque fournie si l'un ou l'autre est renseigné (step non passé)
    let with_library = !library_name.is_empty() || !paths.is_empty();

    let mut errors: HashMap<String, String> = HashMap::new();

    // Nom serveur
    if !string::validate_length(server_name, 2, 64) || !string::validate_no_control_chars(server_name) {
        errors.insert(
            "server_name".to_string(),
            "Le nom du serveur doit faire entre 2 et 64 caractères.".to_string(),
        );
    }

    // Username
    if !user::validate_username(username) {
        errors.insert(
            "username".to_string(),
            "3 à 64 caractères : lettres, chiffres, tirets et underscores.".to_string(),
        );
    }

    // Email
    if !user::validate_email(email) {
        errors.insert(
            "email".to_string(),
            "Cette adresse email n'est pas valide.".to_string(),
        );
    }

    // Password
    if !user::validate_password(&payload.password) {
        errors.insert(
            "password".to_string(),
            "Le mot de passe doit contenir entre 8 et 128 caractères.".to_string(),
        );
    }

    // Profil facultatif (repli sur le username plus bas)
    if !profil_name.is_empty()
        && (!string::validate_length(profil_name, 2, 64) || !string::validate_no_control_chars(profil_name))
    {
        errors.insert(
            "profil_name".to_string(),
            "Le nom du profil doit faire entre 2 et 64 caractères.".to_string(),
        );
    }

    // Bibliothèque, seulement si fournie
    if with_library {
        if !string::validate_length(library_name, 2, 64) || !string::validate_no_control_chars(library_name) {
            errors.insert(
                "library_name".to_string(),
                "Le nom de la bibliothèque doit faire entre 2 et 64 caractères.".to_string(),
            );
        }

        if paths.is_empty() {
            errors.insert(
                "paths".to_string(),
                "Ajoutez au moins un dossier musical.".to_string(),
            );
        } else if let Some(invalid) = paths.iter().find(|p| !path::validate_is_dir(p)) {
            errors.insert(
                "paths".to_string(),
                format!("Ce dossier n'existe pas sur le serveur : {invalid}"),
            );
        }
    }

    if !errors.is_empty() {
        return Ok(Json(HttpResponse::<bool>::invalid(errors)).into_response());
    }

    //Argon2 est volontairement coûteux : hors du runtime async
    let password = payload.password.clone();

    let password_hash = tokio::task::spawn_blocking(move || hash_password(&password))
        .await
        .map_err(|e| {
            error!("Tâche de hachage interrompue : {}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        })?
        .map_err(|e| {
            error!("Erreur de hachage Argon2 : {}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        })?;

    let data = NewInstall {
        server_name: server_name.to_owned(),
        username: username.to_owned(),
        email: email.to_owned(),
        password_hash,
        //Step 2 passé : le profil par défaut prend le nom du compte
        profil_name: if profil_name.is_empty() {
            username.to_owned()
        } else {
            profil_name.to_owned()
        },
        library: with_library.then(|| NewLibrary {
            name: library_name.to_owned(),
            paths,
        }),
    };

    let outcome = InstallService::run(&state, data).await.map_err(|e| {
        error!("Erreur SQLX lors de l'installation : {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    //L'auto-login : le jeton part en cookie HttpOnly, jamais dans le corps
    let cookie = format!(
        "{SESSION_COOKIE}={}; Path=/; HttpOnly; SameSite=Lax; Max-Age=2592000",
        outcome.session_token
    );

    Ok((
        AppendHeaders([(SET_COOKIE, cookie)]),
        Json(HttpResponse::ok(true)),
    )
        .into_response())
}