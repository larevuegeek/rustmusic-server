//! Ménage du cache d'images (pochettes et portraits) : fichiers que rien ne cite, images trop lourdes.

use sqlx::SqlitePool;
use serde::Serialize;

use crate::repository::library::image_repository::ImageRepository;
use crate::service::library::album_cover::covers_root;
use crate::utils::library::image_fetch::shrink_image;

#[derive(Serialize)]
pub struct CleanupSummary {
    #[serde(rename = "supprimes")]
    pub deleted: u32,
    pub alleges: u32,
    #[serde(rename = "liberes")]
    pub freed: u64,
}

/// Supprime les images que rien ne cite et allège les trop lourdes ; épargne celles de moins d'une heure (scan en cours).
pub async fn clean_image_cache(pool: &SqlitePool) -> Result<CleanupSummary, String> {
    let mut cites: std::collections::HashSet<String> = std::collections::HashSet::new();
    let references = ImageRepository::referenced_paths(pool)
        .await
        .map_err(|e| format!("DB error: {}", e))?;
    for path_part in references {
        // Par nom de fichier : hachage md5 ou id d'artiste, uniques — et insensible
        // à un dossier de données déplacé.
        if let Some(name) = std::path::Path::new(&path_part.replace('\\', "/")).file_name() {
            cites.insert(name.to_string_lossy().to_lowercase());
        }
    }
    if cites.is_empty() {
        return Err("Aucune image référencée : nettoyage annulé par prudence".into());
    }

    let root = covers_root();
    tokio::task::spawn_blocking(move || sweep_images(&root, &cites))
        .await
        .map_err(|e| e.to_string())
}

fn sweep_images(root: &std::path::Path, cites: &std::collections::HashSet<String>) -> CleanupSummary {
    let mut summary = CleanupSummary { deleted: 0, alleges: 0, freed: 0 };
    let recent = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    for base in [root.join("albums"), root.join("albums").join("albums"), root.join("artists")] {
        for size in ["full", "1x", "2x"] {
            let Ok(entries) = std::fs::read_dir(base.join(size)) else { continue };
            for entry in entries.flatten() {
                let path_part = entry.path();
                let Ok(meta) = entry.metadata() else { continue };
                if !meta.is_file() || meta.modified().map(|m| m > recent).unwrap_or(true) {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().to_lowercase();
                if !cites.contains(&name) {
                    if std::fs::remove_file(&path_part).is_ok() {
                        summary.deleted += 1;
                        summary.freed += meta.len();
                    }
                } else if size == "full" {
                    let Ok(bytes) = std::fs::read(&path_part) else { continue };
                    if let Some(light) = shrink_image(&bytes) {
                        if std::fs::write(&path_part, &light).is_ok() {
                            summary.alleges += 1;
                            summary.freed += (bytes.len() - light.len()) as u64;
                        }
                    }
                }
            }
        }
    }
    summary
}
