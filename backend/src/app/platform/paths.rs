//! Les dossiers du serveur, sous les noms qu'utilisait la 0.5.
//!
//! Le dossier de données est celui de la base (`DB_NAME` le déplace avec
//! elle) : il est posé au démarrage par le `ServerBundle`.

use std::path::PathBuf;
use std::sync::OnceLock;

static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Pose le dossier de données (une fois, au démarrage : un second appel est ignoré).
pub fn set_data_dir(dir: PathBuf) {
    let _ = DATA_DIR.set(dir);
}

/// Le dossier de données du serveur.
pub fn app_data_dir() -> PathBuf {
    DATA_DIR.get().cloned().unwrap_or_else(|| PathBuf::from("."))
}

/// Les miniatures de pochettes et de portraits.
pub fn covers_dir() -> PathBuf {
    app_data_dir().join("covers")
}
