//! La configuration Karbon du serveur.
//!
//! Karbon lit sa configuration dans l'environnement (`.env`). Un démon installé
//! sur un NAS n'en a pas : ce qui est propre à la machine est donc fixé ici —
//! la base dans le dossier de données, et un secret JWT généré au premier
//! lancement puis conservé à côté d'elle. Une variable d'environnement définie
//! garde toujours la main (`DB_NAME`, `JWT_SECRET`, `PORT`, `APP_ENV`…).

use std::path::Path;

use anyhow::Context;
use karbon::config::{Config, load_env};
use karbon::http::App;
use karbon::security::{Crypto, is_weak_secret};

use crate::utils::database::sqlite::get_database_path;

/// Dossier de données du serveur (base, secret, pochettes, sauvegardes, journaux…),
/// sous le dossier de données de l'utilisateur. Distinct de celui de RustMusic Desktop
/// (`com.larevuegeek.rustmusic`) : les deux ne partagent ni pochettes, ni sauvegardes,
/// ni épisodes, et le nettoyage du cache d'images du serveur ne touche jamais celles du
/// desktop installé sur la même machine.
pub const DATA_DIRECTORY: &str = "com.larevuegeek.rustmusic-server";

/// Dossier des versions de développement du serveur, partagé avec le desktop : sa base
/// n'est ni lue ni déplacée, seulement signalée au démarrage.
const LEGACY_DATA_DIRECTORY: &str = "com.larevuegeek.rustmusic";

const DATABASE_FILE: &str = "rustmusic-server.db";
const SECRET_FILE: &str = "server.secret";

pub fn build_config() -> anyhow::Result<Config> {
    load_env();
    let mut config = Config::from_env();

    //Pas d'APP_ENV : un binaire de développement est en développement, un
    //binaire release (celui qu'on installe) en production
    if std::env::var("APP_ENV").is_err() {
        config.environment = if cfg!(debug_assertions) { "development" } else { "production" }.to_string();
    }

    let database = get_database_path(DATA_DIRECTORY, DATABASE_FILE);
    warn_legacy_database(&database);

    if std::env::var("DB_NAME").is_err() {
        config.db_name = database.display().to_string();
    }

    //Le secret suit la base utilisée (DB_NAME compris) : dans Docker, /data, sinon il
    //vivait dans le conteneur et disparaissait à chaque mise à jour de l'image
    if std::env::var("JWT_SECRET").is_err() {
        let secret_path = Path::new(&config.db_name).with_file_name(SECRET_FILE);
        adopt_previous_secret(&database.with_file_name(SECRET_FILE), &secret_path);
        config.jwt_secret = load_or_create_secret(&secret_path)
            .with_context(|| format!("secret du serveur ({})", secret_path.display()))?;
    }

    //Restauration demandée depuis l'administration : appliquée base fermée
    match crate::service::backup::BackupService::apply_pending(&config.db_name) {
        Ok(true) => eprintln!("♻️  Sauvegarde restaurée ; l'ancienne base est gardée en .before-restore"),
        Ok(false) if !std::path::Path::new(&config.db_name).exists() => eprintln!("♻️  Base neuve : l'assistant d'installation attend"),
        Ok(false) => {}
        Err(e) => eprintln!("⛔ Restauration impossible : {e}"),
    }

    Ok(config)
}

/// Une base d'une version de développement dans le dossier du desktop, et aucune dans le
/// nouveau : on le signale (rien n'est déplacé ; la reprendre se fait à la main, serveur arrêté).
fn warn_legacy_database(database: &Path) {
    if std::env::var("DB_NAME").is_ok() || database.exists() {
        return;
    }
    let Some(legacy) = dirs::data_dir().map(|dir| dir.join(LEGACY_DATA_DIRECTORY).join(DATABASE_FILE)) else {
        return;
    };
    if legacy.exists() {
        let folder = database.parent().map(|p| p.display().to_string()).unwrap_or_default();
        eprintln!("ℹ️  Une base d'une version précédente existe dans {} (dossier partagé avec RustMusic Desktop).", legacy.display());
        eprintln!("   Le serveur utilise désormais {folder}. Pour la reprendre, serveur arrêté : déplacez-y rustmusic-server.db (avec -wal et -shm) et server.secret.");
    }
}

/// Les logs : la console, plus un fichier dans le dossier de données (comme
/// avant Karbon) pour les avertissements et les erreurs —
/// `%APPDATA%\com.larevuegeek.rustmusic-server\logs\rustmusic_server.log`.
/// `LOG_FILE` et `LOG_FILE_LEVEL` gardent la main s'ils sont définis.
pub fn configure_logs(mut app: App) -> App {
    if std::env::var("LOG_FILE").is_err() {
        app = app.log_file(log_file_path());
    }

    if std::env::var("LOG_FILE_LEVEL").is_err() {
        app = app.log_file_level("warn");
    }

    app
}

/// Lit le secret JWT de la machine, ou le crée (256 bits et plus d'aléa).
///
/// Il signe les sessions : le perdre déconnecte tout le monde, le divulguer
/// permet de forger une session. Il ne quitte jamais ce fichier.
fn load_or_create_secret(path: &Path) -> anyhow::Result<String> {
    if let Ok(existing) = std::fs::read_to_string(path) {
        let secret = existing.trim().to_string();

        if !is_weak_secret(&secret) {
            return Ok(secret);
        }
    }

    let secret = Crypto::random_token(64);
    write_private(path, &secret)?;

    tracing::info!("Secret du serveur créé : {}", path.display());

    Ok(secret)
}

/// Jusqu'à la 0.5.5, le secret restait dans le dossier de données par défaut même
/// quand `DB_NAME` plaçait la base ailleurs (services systemd et Windows) : il est
/// repris à côté de la base, pour que les sessions et appairages en cours restent valables.
fn adopt_previous_secret(previous: &Path, path: &Path) {
    if previous == path || path.exists() {
        return;
    }
    let Ok(existing) = std::fs::read_to_string(previous) else { return };
    let secret = existing.trim();
    if is_weak_secret(secret) {
        return;
    }
    match write_private(path, secret) {
        Ok(()) => tracing::info!("Secret du serveur repris de {} : {}", previous.display(), path.display()),
        Err(e) => tracing::warn!("Secret du serveur non repris de {} : {e}", previous.display()),
    }
}

/// Écrit un fichier lisible par le seul compte du serveur (Unix).
fn write_private(path: &Path, content: &str) -> std::io::Result<()> {
    std::fs::write(path, content)?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_is_created_once_then_reused() {
        let path = std::env::temp_dir().join(format!("rustmusic-secret-{}", uuid::Uuid::new_v4()));

        let first = load_or_create_secret(&path).unwrap();
        assert!(!is_weak_secret(&first));
        assert_eq!(load_or_create_secret(&path).unwrap(), first);

        //Un secret trop court (fichier abîmé) est remplacé
        std::fs::write(&path, "court").unwrap();
        assert_ne!(load_or_create_secret(&path).unwrap(), "court");

        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn previous_secret_is_adopted_next_to_the_database_once() {
        let dir = std::env::temp_dir().join(format!("rustmusic-secret-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let (previous, path) = (dir.join("old.secret"), dir.join("server.secret"));

        //Rien à reprendre : un secret neuf est créé
        adopt_previous_secret(&previous, &path);
        assert!(!path.exists());

        //L'ancien secret est repris tel quel…
        let old = Crypto::random_token(64);
        std::fs::write(&previous, &old).unwrap();
        adopt_previous_secret(&previous, &path);
        assert_eq!(load_or_create_secret(&path).unwrap(), old);

        //…mais n'écrase jamais celui qui est déjà à côté de la base
        std::fs::write(&previous, Crypto::random_token(64)).unwrap();
        adopt_previous_secret(&previous, &path);
        assert_eq!(load_or_create_secret(&path).unwrap(), old);

        let _ = std::fs::remove_dir_all(dir);
    }
}

/// Le journal sur disque : `LOG_FILE`, sinon `logs/rustmusic_server.log` à côté
/// de la base (dossier de données, volume Docker compris).
pub fn log_file_path() -> std::path::PathBuf {
    if let Ok(file) = std::env::var("LOG_FILE") {
        return std::path::PathBuf::from(file);
    }
    let database = std::env::var("DB_NAME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| get_database_path(DATA_DIRECTORY, DATABASE_FILE));
    database.parent().map(|dir| dir.join("logs")).unwrap_or_else(|| "logs".into()).join("rustmusic_server.log")
}
