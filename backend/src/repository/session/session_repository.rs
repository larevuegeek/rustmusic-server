use uuid::Uuid;

use crate::state::AppState;

pub struct SessionRepository;

impl SessionRepository {

    pub async fn insert(
        conn: &mut sqlx::SqliteConnection,
        user_id: &str,
        token_hash: &str,
        client_name: &str,
        expires_at: &str,
    ) -> Result<(), sqlx::Error> {

        sqlx::query(
            r#"
            INSERT INTO user_device_sessions
                (id, user_id, token_hash, client_type, client_name, is_trusted, expires_at)
            VALUES (?, ?, ?, 'web', ?, 1, ?)
            "#,
        )
        .bind(Uuid::new_v4().to_string())
        .bind(user_id)
        .bind(token_hash)
        .bind(client_name)
        .bind(expires_at)
        .execute(conn)
        .await?;

        Ok(())
    }

    pub async fn find_active_user(
        state: &AppState,
        token_hash: &str,
    ) -> Result<Option<String>, sqlx::Error> {

        let user_id: Option<String> = sqlx::query_scalar(
            r#"
            SELECT user_id
            FROM user_device_sessions
            WHERE token_hash = ?
              AND revoked_at IS NULL
              AND expires_at > CURRENT_TIMESTAMP
            "#,
        )
        .bind(token_hash)
        .fetch_optional(&state.pool)
        .await?;

        Ok(user_id)
    }

    /// Marque la session comme utilisée à l'instant.
    pub async fn set_used(
        state: &AppState,
        token_hash: &str,
    ) -> Result<(), sqlx::Error> {

        sqlx::query(
            r#"
            UPDATE user_device_sessions
            SET last_used_at = CURRENT_TIMESTAMP
            WHERE token_hash = ?
            "#,
        )
        .bind(token_hash)
        .execute(&state.pool)
        .await?;

        Ok(())
    }
}
