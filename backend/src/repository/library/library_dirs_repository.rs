use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::entity::library::library_dirs::{LibraryDir, LibraryDirCreate};

pub struct LibraryDirRepository;

impl LibraryDirRepository {
    /// Les chemins des dossiers actifs d'une bibliothèque.
    ///
    /// Ce sont les **racines** au-delà desquelles aucun nettoyage ne remonte.
    /// Elles se lisent en base et ne transitent jamais par l'interface : un
    /// garde-fou qu'on peut passer en paramètre n'en est pas un.
    pub async fn active_paths<'e, E>(exec: E, library_id: i64) -> Result<Vec<String>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar::<_, String>(
            "SELECT path FROM library_dirs WHERE library_id = ? AND is_active = 1",
        )
        .bind(library_id)
        .fetch_all(exec)
        .await
    }


    /// Tous les dossiers actifs du serveur : (identifiant, bibliothèque, chemin).
    /// Ce que surveille le rescan automatique.
    pub async fn all_active<'e, E>(exec: E) -> Result<Vec<(String, i64, String)>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_as("SELECT id, library_id, path FROM library_dirs WHERE is_active = 1")
            .fetch_all(exec)
            .await
    }

    // =========================================
    // INSERT
    // =========================================
    pub async fn insert_library_dir<'e, E>(
        exec: E,
        data: LibraryDirCreate,
    ) -> Result<LibraryDir, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        let id = Uuid::new_v4().to_string();

        let row: LibraryDir = sqlx::query_as::<_, LibraryDir>(
            r#"
            INSERT INTO library_dirs (
                id,
                library_id,
                path,
                name,
                is_recursive,
                is_active,
                watch_enabled,
                include_patterns,
                exclude_patterns,
                created_at,
                updated_at
            )
            VALUES (
                ?, ?, ?, ?, ?, ?, ?, ?, ?,
                CURRENT_TIMESTAMP, CURRENT_TIMESTAMP
            )
            ON CONFLICT(library_id, path) DO UPDATE SET
                id = library_dirs.id
            RETURNING *
            "#
        )
        .bind(&id)
        .bind(data.library_id)
        .bind(&data.path)
        .bind(&data.name)
        .bind(data.is_recursive)
        .bind(data.is_active)
        .bind(data.watch_enabled)
        .bind(data.include_patterns)
        .bind(data.exclude_patterns)
        .fetch_one(exec)
        .await?;

        Ok(row)
    }

    // =========================================
    // FIND BY PATH (clé métier)
    // =========================================
    pub async fn find_by_path<'e, E>(
        exec: E,
        library_id: i64,
        path: &str,
    ) -> Result<Option<LibraryDir>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        sqlx::query_as::<_, LibraryDir>(
            r#"
            SELECT *
            FROM library_dirs
            WHERE library_id = ?
              AND path = ?
            LIMIT 1
            "#
        )
        .bind(library_id)
        .bind(path)
        .fetch_optional(exec)
        .await
    }

    // =========================================
    // FIND ACTIVE DIRS (pour scan)
    // =========================================
    pub async fn find_active<'e, E>(
        exec: E,
        library_id: i64,
    ) -> Result<Vec<LibraryDir>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        sqlx::query_as::<_, LibraryDir>(
            r#"
            SELECT *
            FROM library_dirs
            WHERE library_id = ?
              AND is_active = 1
            ORDER BY path
            "#
        )
        .bind(library_id)
        .fetch_all(exec)
        .await
    }

    // =========================================
    // UPDATE SCAN STATS
    // =========================================
    /// Dossier introuvable au scan (partage réseau non monté…) : signalé en erreur,
    /// sans toucher à ses totaux ni à la date du dernier scan réussi.
    pub async fn mark_unavailable<'e, E>(exec: E, id: &str, error: &str) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query(
            "UPDATE library_dirs SET scan_status = 'error', scan_error = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?",
        )
        .bind(error)
        .bind(id)
        .execute(exec)
        .await?;
        Ok(())
    }

    pub async fn update_scan_result<'e, E>(
        exec: E,
        id: &str,
        total_files: i64,
        total_size: i64,
        status: &str,
        error: Option<&str>,
    ) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        sqlx::query(
            r#"
            UPDATE library_dirs
            SET
                total_files = ?,
                total_size = ?,
                scan_status = ?,
                scan_error = ?,
                last_scan_at = CURRENT_TIMESTAMP,
                updated_at = CURRENT_TIMESTAMP
            WHERE id = ?
            "#
        )
        .bind(total_files)
        .bind(total_size)
        .bind(status)
        .bind(error)
        .bind(id)
        .execute(exec)
        .await?;

        Ok(())
    }

    // =========================================
    // DERNIER SCAN DE LA BIBLIOTHÈQUE
    // =========================================
    pub async fn find_last_scan_at<'e, E>(
        exec: E,
        library_id: i64,
    ) -> Result<Option<DateTime<Utc>>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        sqlx::query_scalar::<_, Option<DateTime<Utc>>>(
            "SELECT MAX(last_scan_at) FROM library_dirs WHERE library_id = ?"
        )
        .bind(library_id)
        .fetch_one(exec)
        .await
    }

    /// Les dossiers des bibliothèques d'un profil, actifs ou non.
    pub async fn paths_of_profile<'e, E>(exec: E, profile_id: i64) -> Result<Vec<String>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar::<_, String>(
            "SELECT DISTINCT d.path FROM library_dirs d INNER JOIN library l ON l.id = d.library_id WHERE l.profil_id = ?",
        )
        .bind(profile_id)
        .fetch_all(exec)
        .await
    }

    /// Les chemins de tous les dossiers importés, toutes bibliothèques confondues.
    pub async fn all_paths<'e, E>(exec: E) -> Result<Vec<String>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar::<_, String>("SELECT DISTINCT path FROM library_dirs")
            .fetch_all(exec)
            .await
    }

    // =========================================
    // FIND ALL BY LIBRARY
    // =========================================
    pub async fn find_all_by_library_id<'e, E>(
        exec: E,
        library_id: i64,
    ) -> Result<Vec<LibraryDir>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        sqlx::query_as::<_, LibraryDir>(
            r#"
            SELECT
                d.*,
                -- Les fichiers écartés (`.iso` qui n'est pas un SACD) ne comptent pas
                COALESCE((SELECT COUNT(*) FROM library_files f WHERE f.library_dir_id = d.id AND COALESCE(f.status, '') <> 'ignored'), 0) AS total_files,
                COALESCE((SELECT SUM(size) FROM (
                    -- Une image SACD compte une fois, pas une fois par piste
                    SELECT DISTINCT
                        CASE WHEN instr(f.path, '#sacd:') > 0 AND lower(substr(f.path, 1, instr(f.path, '#sacd:') - 1)) LIKE '%.iso'
                             THEN substr(f.path, 1, instr(f.path, '#sacd:') - 1) ELSE f.path END AS disk_path,
                        f.size AS size
                    FROM library_files f WHERE f.library_dir_id = d.id AND COALESCE(f.status, '') <> 'ignored'
                )), 0) AS total_size
            FROM library_dirs d
            WHERE d.library_id = ?
            ORDER BY d.created_at DESC
            "#
        )
        .bind(library_id)
        .fetch_all(exec)
        .await
    }

    // =========================================
    // DELETE
    // =========================================
    pub async fn delete_library_dir<'e, E>(
        exec: E,
        id: &str,
    ) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        sqlx::query("DELETE FROM library_dirs WHERE id = ?")
            .bind(id)
            .execute(exec)
            .await?;
        Ok(())
    }

    // =========================================
    // MAPPING CENTRALISÉ
    // =========================================
}
