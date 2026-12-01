//! Le serveur lui-même (administrateurs) : nom, journal, mises à jour,
//! réinitialisation. Le nom est aussi lisible sans session (page de connexion).


use axum::Json;
use axum::extract::{Query, State};
use karbon::error::AppError;
use karbon::http::AppState;
use karbon::security::{AuthGuard, Password};
use serde_json::json;

use crate::bootstrap::log_file_path;
use crate::controller::auth::user_id;
use crate::repository::settings::settings_repository::SettingsRepository;
use crate::repository::user::UserRepository;
use crate::request::admin::server::{LogsQuery, ResetRequest, ServerSettingsRequest};
use crate::service::backup::BackupService;
use crate::service::server::UpdateService;
use crate::utils::http::http_response::HttpResponse;
use crate::validator::string;
use crate::utils::http::command_reply::{Reply, invalid};

/// Clé du nom affiché du serveur : celle de l'assistant d'installation, lue
/// aussi par les mails et la double authentification.
pub const NAME_KEY: &str = SettingsRepository::SERVER_NAME;

/// Ancienne clé de la page d'administration, relue si la bonne manque.
const LEGACY_NAME_KEY: &str = "server_name";

pub async fn server_name(state: &AppState) -> String {
    for key in [NAME_KEY, LEGACY_NAME_KEY] {
        if let Some(name) = SettingsRepository::get(state.db.pool(), key).await.ok().flatten().filter(|n| !n.is_empty()) {
            return name;
        }
    }
    "RustMusic".to_string()
}

pub struct ServerController;

#[karbon::controller(prefix = "/admin/server", role = "ROLE_ADMIN")]
impl ServerController {

    #[karbon::get("/")]
    async fn show(State(state): State<AppState>, _auth: AuthGuard) -> Reply {
        let db = &state.config.db_name;
        let size = |path: String| std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        Ok(Json(HttpResponse::ok(json!({
            "name": server_name(&state).await,
            "version": env!("CARGO_PKG_VERSION"),
            "data_dir": std::path::Path::new(db).parent().map(|p| p.display().to_string()),
            "database_size": size(db.clone()) + size(format!("{db}-wal")),
            "log_file": log_file_path().display().to_string(),
            "pending_restore": BackupService::has_pending(db),
            "pending_reset": BackupService::has_pending_reset(db),
        }))))
    }

    #[karbon::put("/")]
    async fn update(State(state): State<AppState>, _auth: AuthGuard, Json(payload): Json<ServerSettingsRequest>) -> Reply {
        let name = payload.name.trim();
        if !string::validate_length(name, 2, 64) || !string::validate_no_control_chars(name) {
            return invalid("name", "server_name_length", "Le nom du serveur doit faire entre 2 et 64 caractères.");
        }
        SettingsRepository::set(state.db.pool(), NAME_KEY, name).await.map_err(|e| AppError::internal(e, "Enregistrement impossible"))?;
        crate::core::server_discovery::rename(name);
        Ok(Json(HttpResponse::ok(json!({ "name": name }))))
    }

    /// Les dernières lignes du journal sur disque (avertissements et erreurs).
    #[karbon::get("/logs")]
    async fn logs(_auth: AuthGuard, Query(q): Query<LogsQuery>) -> Reply {
        let lines = q.lines.unwrap_or(500).clamp(10, 5000);
        let path = log_file_path();
        let text = tokio::task::spawn_blocking(move || tail(&path, lines))
            .await
            .map_err(|e| AppError::internal(e, "Lecture du journal impossible"))?;
        Ok(Json(HttpResponse::ok(json!({ "lines": text }))))
    }

    /// Dernière version publiée et ses notes.
    #[karbon::get("/update")]
    async fn update_check(_auth: AuthGuard) -> Reply {
        let info = UpdateService::check().await.map_err(|e| AppError::internal(e, "Vérification impossible"))?;
        Ok(Json(HttpResponse::ok(serde_json::to_value(info).unwrap_or_default())))
    }

    /// Repartir de zéro au prochain démarrage (une sauvegarde est prise avant).
    #[karbon::post("/reset")]
    async fn reset(State(state): State<AppState>, auth: AuthGuard, Json(payload): Json<ResetRequest>) -> Reply {
        let stored = UserRepository::find_password_hash(&state, user_id(&auth)?).await?.unwrap_or_default();
        let plain = payload.password;
        let valid = tokio::task::spawn_blocking(move || Password::verify(&plain, &stored).unwrap_or(false))
            .await
            .unwrap_or(false);
        if !valid {
            return invalid("password", "password_incorrect", "Mot de passe incorrect.");
        }

        let backup = BackupService::stage_reset(state.db.pool(), &state.config.db_name)
            .await
            .map_err(|e| AppError::internal(e, "Réinitialisation impossible"))?;
        Ok(Json(HttpResponse::ok(json!({ "backup": backup.name }))))
    }

    #[karbon::delete("/reset")]
    async fn cancel_reset(State(state): State<AppState>, _auth: AuthGuard) -> Reply {
        BackupService::cancel_reset(&state.config.db_name);
        Ok(Json(HttpResponse::ok(json!({ "pending_reset": false }))))
    }
}

/// Les `count` dernières lignes d'un fichier (lu par la fin, sans tout charger).
fn tail(path: &std::path::Path, count: usize) -> Vec<String> {
    use std::io::{Read, Seek, SeekFrom};

    let Ok(mut file) = std::fs::File::open(path) else { return Vec::new() };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    // Assez pour `count` lignes ordinaires, sans dépasser 4 Mo
    let take = (count as u64 * 400).min(4 * 1024 * 1024).min(len);
    if file.seek(SeekFrom::Start(len - take)).is_err() {
        return Vec::new();
    }
    let mut buffer = Vec::with_capacity(take as usize);
    // Lecture interrompue : on montre ce qui a été lu.
    let _ = file.take(take).read_to_end(&mut buffer);

    let text = String::from_utf8_lossy(&buffer);
    let lines: Vec<&str> = text.lines().collect();
    // La première ligne lue peut être coupée : on la laisse si on a lu tout le fichier
    let skip = usize::from(take < len);
    lines[skip.min(lines.len())..].iter().rev().take(count).rev().map(|l| strip_ansi(l)).collect()
}

/// Les couleurs de la console n'ont rien à faire dans une page.
fn strip_ansi(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            for next in chars.by_ref() {
                if next.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tail_keeps_the_last_lines_without_colors() {
        let path = std::env::temp_dir().join(format!("rm_tail_{}.log", std::process::id()));
        let body: String = (1..=50).map(|i| format!("\u{1b}[33mWARN\u{1b}[0m ligne {i}\n")).collect();
        std::fs::write(&path, body).unwrap();
        let lines = tail(&path, 3);
        assert_eq!(lines, vec!["WARN ligne 48", "WARN ligne 49", "WARN ligne 50"]);
        let _ = std::fs::remove_file(path);
    }
}
