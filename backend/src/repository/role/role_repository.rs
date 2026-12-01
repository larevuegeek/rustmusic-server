use uuid::Uuid;

pub struct RoleRepository;

impl RoleRepository {

    /// Les codes des rôles d'un compte (`admin`, …).
    pub async fn codes_for_user(
        state: &karbon::http::AppState,
        user_id: &str,
    ) -> Result<Vec<String>, sqlx::Error> {

        sqlx::query_scalar(
            r#"
            SELECT r.code
            FROM user_roles ur
            JOIN roles r ON r.id = ur.role_id
            WHERE ur.user_id = ?
            "#,
        )
        .bind(user_id)
        .fetch_all(state.db.pool())
        .await
    }

    /// Retourne l'id du rôle `code`, en le créant s'il n'existe pas encore.
    pub async fn find_or_create(
        conn: &mut sqlx::SqliteConnection,
        code: &str,
        label: &str,
    ) -> Result<String, sqlx::Error> {

        let existing: Option<String> = sqlx::query_scalar(
            r#"
            SELECT id
            FROM roles
            WHERE code = ?
            "#,
        )
        .bind(code)
        .fetch_optional(&mut *conn)
        .await?;

        if let Some(id) = existing {
            return Ok(id);
        }

        let id = Uuid::new_v4().to_string();

        sqlx::query(
            r#"
            INSERT INTO roles (id, code, label)
            VALUES (?, ?, ?)
            "#,
        )
        .bind(&id)
        .bind(code)
        .bind(label)
        .execute(conn)
        .await?;

        Ok(id)
    }

}
