//! Sauvegarde et restauration de la base.
//!
//! Une sauvegarde est une copie cohérente prise à chaud (`VACUUM INTO`), rangée
//! dans `backups/` à côté de la base. Restaurer ne remplace pas la base ouverte :
//! le fichier choisi est déposé à côté (`.restore`) et pris au démarrage suivant,
//! avant l'ouverture de la base ; l'ancienne est gardée (`.before-restore`).

use std::path::{Path, PathBuf};

use serde::Serialize;
use sqlx::SqlitePool;
use sqlx::sqlite::SqliteConnectOptions;

/// Sauvegardes gardées : les plus anciennes partent au-delà.
const KEEP: usize = 10;

#[derive(Debug, Serialize)]
pub struct BackupFile {
    pub name: String,
    pub size: u64,
    pub created_at: String,
}

pub struct BackupService;

impl BackupService {

    pub fn dir(db_path: &str) -> PathBuf {
        let dir = Path::new(db_path).parent().map(Path::to_path_buf).unwrap_or_default().join("backups");
        // Un échec ressort à la lecture ou à l'écriture d'une sauvegarde.
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    /// Les sauvegardes, la plus récente d'abord.
    pub fn list(db_path: &str) -> Vec<BackupFile> {
        let mut files: Vec<BackupFile> = std::fs::read_dir(Self::dir(db_path))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.path().extension().is_some_and(|e| e == "db"))
            .filter_map(|entry| {
                let meta = entry.metadata().ok()?;
                let created: chrono::DateTime<chrono::Utc> = meta.modified().ok()?.into();
                Some(BackupFile { name: entry.file_name().to_string_lossy().into_owned(), size: meta.len(), created_at: created.to_rfc3339() })
            })
            .collect();
        files.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        files
    }

    /// Copie cohérente de la base, à chaud ; rend son nom.
    pub async fn create(pool: &SqlitePool, db_path: &str) -> Result<BackupFile, String> {
        let name = format!("rustmusic-{}.db", chrono::Local::now().format("%Y%m%d-%H%M%S"));
        let target = Self::dir(db_path).join(&name);

        sqlx::query("VACUUM INTO ?")
            .bind(target.display().to_string())
            .execute(pool)
            .await
            .map_err(|e| format!("Sauvegarde impossible : {e}"))?;

        for old in Self::list(db_path).into_iter().skip(KEEP) {
            if let Err(e) = std::fs::remove_file(Self::dir(db_path).join(&old.name)) {
                tracing::warn!("💾 Ancienne sauvegarde {} non supprimée : {e}", old.name);
            }
        }

        Self::list(db_path).into_iter().find(|f| f.name == name).ok_or_else(|| "Sauvegarde introuvable après écriture.".to_string())
    }

    /// Le chemin d'une sauvegarde existante (le nom est validé par l'appelant).
    pub fn path(db_path: &str, name: &str) -> Option<PathBuf> {
        let path = Self::dir(db_path).join(name);
        path.is_file().then_some(path)
    }

    /// Vérifie la sauvegarde (base SQLite intacte, migrée par RustMusic) puis
    /// la dépose pour le prochain démarrage.
    pub async fn stage_restore(db_path: &str, name: &str) -> Result<(), String> {
        let source = Self::path(db_path, name).ok_or_else(|| "Sauvegarde introuvable.".to_string())?;

        let options = SqliteConnectOptions::new().filename(&source).read_only(true);
        let pool = SqlitePool::connect_with(options).await.map_err(|e| format!("Fichier illisible : {e}"))?;
        let check: String = sqlx::query_scalar("PRAGMA quick_check").fetch_one(&pool).await.map_err(|e| format!("Fichier illisible : {e}"))?;
        let migrated: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_master WHERE name IN ('_sqlx_migrations', 'users')")
            .fetch_one(&pool)
            .await
            .unwrap_or(0);
        pool.close().await;

        if check != "ok" {
            return Err(format!("Sauvegarde endommagée : {check}"));
        }
        if migrated < 2 {
            return Err("Ce fichier n'est pas une base RustMusic.".to_string());
        }

        tokio::fs::copy(&source, pending(db_path)).await.map_err(|e| format!("Dépôt impossible : {e}"))?;
        Ok(())
    }

    /// Une restauration attend-elle le redémarrage ?
    pub fn has_pending(db_path: &str) -> bool {
        pending(db_path).is_file()
    }

    pub fn cancel_restore(db_path: &str) {
        remove_if_present(&pending(db_path), "restauration en attente");
    }

    /// Réinitialisation demandée : une sauvegarde est prise, puis la base
    /// repartira de zéro au prochain démarrage (assistant d'installation).
    pub async fn stage_reset(pool: &SqlitePool, db_path: &str) -> Result<BackupFile, String> {
        let backup = Self::create(pool, db_path).await?;
        std::fs::write(reset_marker(db_path), &backup.name).map_err(|e| format!("Réinitialisation impossible : {e}"))?;
        Ok(backup)
    }

    pub fn has_pending_reset(db_path: &str) -> bool {
        reset_marker(db_path).is_file()
    }

    pub fn cancel_reset(db_path: &str) {
        remove_if_present(&reset_marker(db_path), "réinitialisation en attente");
    }

    /// Au démarrage, base encore fermée : réinitialisation puis restauration déposées.
    pub fn apply_pending(db_path: &str) -> std::io::Result<bool> {
        let db = Path::new(db_path);
        if reset_marker(db_path).is_file() {
            if db.is_file() {
                std::fs::rename(db, db.with_extension("db.before-reset"))?;
            }
            for suffix in ["-wal", "-shm"] {
                remove_if_present(Path::new(&format!("{db_path}{suffix}")), "journal de l'ancienne base");
            }
            std::fs::remove_file(reset_marker(db_path))?;
        }

        let restore = pending(db_path);
        if !restore.is_file() {
            return Ok(false);
        }
        if db.is_file() {
            std::fs::rename(db, db.with_extension("db.before-restore"))?;
        }
        for suffix in ["-wal", "-shm"] {
            remove_if_present(Path::new(&format!("{db_path}{suffix}")), "journal de l'ancienne base");
        }
        std::fs::rename(&restore, db)?;
        Ok(true)
    }
}

fn reset_marker(db_path: &str) -> PathBuf {
    PathBuf::from(format!("{db_path}.reset"))
}

/// Retire un fichier s'il existe ; absent, il n'y a rien à faire, mais un refus se voit :
/// le fichier resté agirait au prochain démarrage.
fn remove_if_present(path: &Path, what: &str) {
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => tracing::warn!("💾 {what} : fichier {} non supprimé : {e}", path.display()),
    }
}

fn pending(db_path: &str) -> PathBuf {
    PathBuf::from(format!("{db_path}.restore"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn backup_then_restore_on_next_start() {
        let dir = std::env::temp_dir().join(format!("rm_backup_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("server.db").display().to_string();

        let pool = SqlitePool::connect_with(SqliteConnectOptions::new().filename(&db).create_if_missing(true)).await.unwrap();
        for sql in ["CREATE TABLE _sqlx_migrations (version INTEGER)", "CREATE TABLE users (name TEXT)", "INSERT INTO users VALUES ('avant')"] {
            sqlx::query(sql).execute(&pool).await.unwrap();
        }

        let backup = BackupService::create(&pool, &db).await.unwrap();
        assert_eq!(BackupService::list(&db).len(), 1);

        sqlx::query("UPDATE users SET name = 'après'").execute(&pool).await.unwrap();
        BackupService::stage_restore(&db, &backup.name).await.unwrap();
        assert!(BackupService::has_pending(&db));
        pool.close().await;

        assert!(BackupService::apply_pending(&db).unwrap());
        let pool = SqlitePool::connect_with(SqliteConnectOptions::new().filename(&db)).await.unwrap();
        let name: String = sqlx::query_scalar("SELECT name FROM users").fetch_one(&pool).await.unwrap();
        assert_eq!(name, "avant");
        assert!(Path::new(&format!("{db}.before-restore")).is_file() || dir.join("server.db.before-restore").is_file());
        pool.close().await;
        let _ = std::fs::remove_dir_all(&dir);
    }
}
