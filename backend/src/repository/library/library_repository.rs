pub struct LibraryRepository;

impl LibraryRepository {

    /// Crée une bibliothèque pour un profil et retourne son id
    /// (INTEGER AUTOINCREMENT).
    pub async fn insert(
        conn: &mut sqlx::SqliteConnection,
        profil_id: i64,
        name: &str,
    ) -> Result<i64, sqlx::Error> {

        let result = sqlx::query(
            r#"
            INSERT INTO library (profil_id, name)
            VALUES (?, ?)
            "#,
        )
        .bind(profil_id)
        .bind(name)
        .execute(conn)
        .await?;

        Ok(result.last_insert_rowid())
    }

    /// Ajoute un dossier à une bibliothèque — `scan_status` reste sur son
    /// défaut `'pending'` : la file d'attente naturelle du futur scanner.
    pub async fn insert_dir(
        conn: &mut sqlx::SqliteConnection,
        library_id: i64,
        path: &str,
        name: &str,
    ) -> Result<(), sqlx::Error> {

        sqlx::query(
            r#"
            INSERT INTO library_dirs (library_id, path, name)
            VALUES (?, ?, ?)
            "#,
        )
        .bind(library_id)
        .bind(path)
        .bind(name)
        .execute(conn)
        .await?;

        Ok(())
    }

}
