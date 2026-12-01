use crate::response::account::SessionData;
use karbon::http::AppState;
use uuid::Uuid;

use crate::request::client::ClientInfo;

/// Une session ouverte, telle que le renouvellement la retrouve.
#[derive(Debug, sqlx::FromRow)]
pub struct ActiveSession {
    pub id: String,
    pub user_id: String,
}

pub struct SessionRepository;

impl SessionRepository {

    /// Ouvre une session sur un appareil et rend son identifiant. `token_hash` est
    /// l'empreinte du refresh token : le jeton lui-même n'existe que chez le client.
    pub async fn insert(
        conn: &mut sqlx::SqliteConnection,
        user_id: &str,
        token_hash: &str,
        client: &ClientInfo,
        expires_at: &str,
    ) -> Result<String, sqlx::Error> {

        let id = Uuid::new_v4().to_string();

        sqlx::query(
            r#"
            INSERT INTO user_device_sessions
                (id, user_id, token_hash, client_type, client_name, user_agent,
                 browser, os, device_type, ip_address, is_trusted, last_used_at, expires_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 1, CURRENT_TIMESTAMP, ?)
            "#,
        )
        .bind(&id)
        .bind(user_id)
        .bind(token_hash)
        .bind(client.client_type())
        .bind(client.session_name())
        .bind(&client.user_agent)
        .bind(&client.browser)
        .bind(&client.os)
        .bind(&client.device_type)
        .bind(&client.ip)
        .bind(expires_at)
        .execute(conn)
        .await?;

        Ok(id)
    }

    /// La session de ce refresh token, si elle n'est ni révoquée ni expirée.
    pub async fn find_active(
        state: &AppState,
        token_hash: &str,
    ) -> Result<Option<ActiveSession>, sqlx::Error> {

        sqlx::query_as(
            r#"
            SELECT id, user_id
            FROM user_device_sessions
            WHERE token_hash = ?
              AND revoked_at IS NULL
              AND expires_at > CURRENT_TIMESTAMP
            "#,
        )
        .bind(token_hash)
        .fetch_optional(state.db.pool())
        .await
    }

    /// Fait tourner le refresh token d'une session : l'ancien cesse de
    /// fonctionner. `false` si un autre renouvellement est passé avant
    /// (l'ancienne empreinte n'est plus là) : ce jeton-là ne vaut plus rien.
    pub async fn rotate(
        state: &AppState,
        id: &str,
        old_token_hash: &str,
        new_token_hash: &str,
        client: &ClientInfo,
        expires_at: &str,
    ) -> Result<bool, sqlx::Error> {

        let result = sqlx::query(
            r#"
            UPDATE user_device_sessions
            SET token_hash = ?,
                ip_address = COALESCE(?, ip_address),
                last_used_at = CURRENT_TIMESTAMP,
                expires_at = ?
            WHERE id = ?
              AND token_hash = ?
              AND revoked_at IS NULL
            "#,
        )
        .bind(new_token_hash)
        .bind(&client.ip)
        .bind(expires_at)
        .bind(id)
        .bind(old_token_hash)
        .execute(state.db.pool())
        .await?;

        Ok(result.rows_affected() == 1)
    }

    /// Révoque une session (déconnexion). Sans effet si elle l'est déjà.
    pub async fn revoke(
        state: &AppState,
        token_hash: &str,
    ) -> Result<(), sqlx::Error> {

        sqlx::query(
            r#"
            UPDATE user_device_sessions
            SET revoked_at = CURRENT_TIMESTAMP
            WHERE token_hash = ?
              AND revoked_at IS NULL
            "#,
        )
        .bind(token_hash)
        .execute(state.db.pool())
        .await?;

        Ok(())
    }

    /// Révoque toutes les sessions d'un compte (mot de passe réinitialisé).
    pub async fn revoke_all_for_user(
        conn: &mut sqlx::SqliteConnection,
        user_id: &str,
    ) -> Result<(), sqlx::Error> {

        sqlx::query(
            r#"
            UPDATE user_device_sessions
            SET revoked_at = CURRENT_TIMESTAMP
            WHERE user_id = ?
              AND revoked_at IS NULL
            "#,
        )
        .bind(user_id)
        .execute(conn)
        .await?;

        Ok(())
    }

    /// Les sessions ouvertes d'un compte, la plus récemment utilisée d'abord.
    pub async fn find_for_user(
        state: &AppState,
        user_id: &str,
    ) -> Result<Vec<SessionData>, sqlx::Error> {

        sqlx::query_as(
            r#"
            SELECT id, client_type, client_name, browser, os, device_type, ip_address,
                   created_at, last_used_at, token_hash
            FROM user_device_sessions
            WHERE user_id = ?
              AND revoked_at IS NULL
              AND expires_at > CURRENT_TIMESTAMP
            ORDER BY COALESCE(last_used_at, created_at) DESC
            "#,
        )
        .bind(user_id)
        .fetch_all(state.db.pool())
        .await
    }

    /// Révoque une session d'un compte. `false` si elle n'est pas à lui ou
    /// déjà révoquée.
    pub async fn revoke_for_user(
        state: &AppState,
        id: &str,
        user_id: &str,
    ) -> Result<bool, sqlx::Error> {

        let result = sqlx::query(
            r#"
            UPDATE user_device_sessions
            SET revoked_at = CURRENT_TIMESTAMP
            WHERE id = ? AND user_id = ? AND revoked_at IS NULL
            "#,
        )
        .bind(id)
        .bind(user_id)
        .execute(state.db.pool())
        .await?;

        Ok(result.rows_affected() == 1)
    }

    /// Révoque toutes les sessions d'un compte sauf celle-ci (changement de
    /// mot de passe : les autres appareils sont déconnectés).
    pub async fn revoke_others(
        conn: &mut sqlx::SqliteConnection,
        user_id: &str,
        keep_token_hash: &str,
    ) -> Result<(), sqlx::Error> {

        sqlx::query(
            r#"
            UPDATE user_device_sessions
            SET revoked_at = CURRENT_TIMESTAMP
            WHERE user_id = ? AND token_hash <> ? AND revoked_at IS NULL
            "#,
        )
        .bind(user_id)
        .bind(keep_token_hash)
        .execute(conn)
        .await?;

        Ok(())
    }
}
