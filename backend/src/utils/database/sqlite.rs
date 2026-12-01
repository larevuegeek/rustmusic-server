use std::path::PathBuf;

use tracing::error;

/// Chemin du fichier SQLite dans le dossier de données de l'utilisateur
/// (`%APPDATA%\<directory>\<db_name>` sous Windows), créé au besoin.
pub fn get_database_path(directory: &str, db_name: &str) -> PathBuf {

    let mut dir: PathBuf = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    dir.push(directory);

    if let Err(e) = std::fs::create_dir_all(&dir) {
        error!("Impossible de créer le dossier AppData: {}", e);
    }

    dir.join(db_name)
}
