use std::path::PathBuf;

use crate::app::platform::paths::app_data_dir;

/// Un sous-dossier du dossier de données du serveur (celui de la base :
/// `DB_NAME` le déplace avec elle), créé au besoin.
pub fn data_path(sub: &str) -> PathBuf {
    let dir = app_data_dir().join(sub);
    if let Err(e) = std::fs::create_dir_all(&dir) {
        tracing::warn!("Dossier {} impossible à créer : {e}", dir.display());
    }
    dir
}
