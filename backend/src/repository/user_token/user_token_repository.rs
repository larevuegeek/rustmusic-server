use karbon::http::AppState;
use uuid::Uuid;

/// Types de jetons à usage unique de la table `user_tokens`.
pub const PASSWORD_RESET: &str = "password_reset";
pub const INVITATION: &str = "invitation";
/// Appairage d'une application RustMusic (QR code ou code court).
pub const PAIRING: &str = "pairing";

/// Où en est un jeton.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenState {
    Pending,
    Used,
    Expired,
}

pub struct UserTokenRepository;

impl UserTokenRepository {

    /// Enregistre un jeton (son empreinte seulement) et rend son identifiant.
    pub async fn insert(
        conn: &mut sqlx::SqliteConnection,
        user_id: &str,
        token_type: &str,
        token_hash: &str,
        expires_at: &str,
    ) -> Result<String, sqlx::Error> {

        let id = Uuid::new_v4().to_string();

        sqlx::query(
            r#"
            INSERT INTO user_tokens (id, user_id, token_type, token_hash, expires_at)
            VALUES (?, ?, ?, ?, ?)
            "#,
        )
        .bind(&id)
        .bind(user_id)
        .bind(token_type)
        .bind(token_hash)
        .bind(expires_at)
        .execute(conn)
        .await?;

        Ok(id)
    }

    /// Où en est le jeton `id` d'un compte ; `None` s'il n'est pas à lui.
    pub async fn state_for_user(
        state: &AppState,
        id: &str,
        user_id: &str,
        token_type: &str,
    ) -> Result<Option<TokenState>, sqlx::Error> {

        let row: Option<(bool, bool)> = sqlx::query_as(
            r#"
            SELECT used_at IS NOT NULL, expires_at <= CURRENT_TIMESTAMP
            FROM user_tokens
            WHERE id = ? AND user_id = ? AND token_type = ?
            "#,
        )
        .bind(id)
        .bind(user_id)
        .bind(token_type)
        .fetch_optional(state.db.pool())
        .await?;

        Ok(row.map(|(used, expired)| match (used, expired) {
            (true, _) => TokenState::Used,
            (false, true) => TokenState::Expired,
            (false, false) => TokenState::Pending,
        }))
    }

    /// Invalide les jetons encore valables d'un compte (un nouveau lien
    /// remplace les précédents), et efface ceux qui ne servent plus à rien.
    pub async fn invalidate_for_user(
        conn: &mut sqlx::SqliteConnection,
        user_id: &str,
        token_type: &str,
    ) -> Result<(), sqlx::Error> {

        sqlx::query(
            r#"
            UPDATE user_tokens
            SET used_at = CURRENT_TIMESTAMP
            WHERE user_id = ? AND token_type = ? AND used_at IS NULL
            "#,
        )
        .bind(user_id)
        .bind(token_type)
        .execute(&mut *conn)
        .await?;

        sqlx::query("DELETE FROM user_tokens WHERE expires_at < datetime('now', '-30 days')")
            .execute(conn)
            .await?;

        Ok(())
    }

    /// Consomme un jeton : le marque utilisé et rend son compte, en une seule
    /// requête — deux requêtes simultanées ne peuvent pas l'utiliser toutes
    /// les deux. `None` s'il est inconnu, d'un autre type, expiré ou déjà utilisé.
    pub async fn consume(
        state: &AppState,
        token_hash: &str,
        token_type: &str,
    ) -> Result<Option<String>, sqlx::Error> {

        sqlx::query_scalar(
            r#"
            UPDATE user_tokens
            SET used_at = CURRENT_TIMESTAMP
            WHERE token_hash = ?
              AND token_type = ?
              AND used_at IS NULL
              AND expires_at > CURRENT_TIMESTAMP
            RETURNING user_id
            "#,
        )
        .bind(token_hash)
        .bind(token_type)
        .fetch_optional(state.db.pool())
        .await
    }
}
