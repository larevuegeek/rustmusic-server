use karbon::http::AppState;
use uuid::Uuid;

/// Canal des défis de connexion dans `user_two_factor_codes` : l'étape entre
/// le mot de passe validé et le code TOTP.
const LOGIN_CHALLENGE: &str = "login";

/// Tentatives de code tolérées sur un même défi.
pub const MAX_CHALLENGE_ATTEMPTS: i64 = 5;

/// La double authentification d'un compte.
#[derive(Debug, sqlx::FromRow)]
pub struct TwoFactor {
    /// Secret en base32.
    pub secret: String,
    pub is_enabled: bool,
}

pub struct TwoFactorRepository;

impl TwoFactorRepository {

    pub async fn find(state: &AppState, user_id: &str) -> Result<Option<TwoFactor>, sqlx::Error> {
        sqlx::query_as("SELECT secret, is_enabled FROM user_two_factor WHERE user_id = ?")
            .bind(user_id)
            .fetch_optional(state.db.pool())
            .await
    }

    /// Pose un secret en attente de confirmation (remplace un précédent non activé).
    pub async fn save_pending(state: &AppState, user_id: &str, secret: &str) -> Result<(), sqlx::Error> {
        sqlx::query(
            r#"
            INSERT INTO user_two_factor (user_id, secret, is_enabled)
            VALUES (?, ?, 0)
            ON CONFLICT(user_id) DO UPDATE SET secret = excluded.secret, is_enabled = 0, verified_at = NULL
            "#,
        )
        .bind(user_id)
        .bind(secret)
        .execute(state.db.pool())
        .await?;

        Ok(())
    }

    /// Active la double authentification (code de confirmation validé).
    pub async fn enable(conn: &mut sqlx::SqliteConnection, user_id: &str) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE user_two_factor SET is_enabled = 1, verified_at = CURRENT_TIMESTAMP WHERE user_id = ?")
            .bind(user_id)
            .execute(conn)
            .await?;

        Ok(())
    }

    /// Désactive : secret, codes de secours et défis supprimés.
    pub async fn delete(conn: &mut sqlx::SqliteConnection, user_id: &str) -> Result<(), sqlx::Error> {
        for table in ["user_two_factor", "user_totp_recovery", "user_two_factor_codes"] {
            sqlx::query(sqlx::AssertSqlSafe(format!("DELETE FROM {table} WHERE user_id = ?")))
                .bind(user_id)
                .execute(&mut *conn)
                .await?;
        }

        Ok(())
    }

    // ─── Codes de secours ───

    /// Remplace les codes de secours (leurs empreintes seulement).
    pub async fn replace_recovery_codes(
        conn: &mut sqlx::SqliteConnection,
        user_id: &str,
        code_hashes: &[String],
    ) -> Result<(), sqlx::Error> {

        sqlx::query("DELETE FROM user_totp_recovery WHERE user_id = ?")
            .bind(user_id)
            .execute(&mut *conn)
            .await?;

        for hash in code_hashes {
            sqlx::query("INSERT INTO user_totp_recovery (id, user_id, code_hash) VALUES (?, ?, ?)")
                .bind(Uuid::new_v4().to_string())
                .bind(user_id)
                .bind(hash)
                .execute(&mut *conn)
                .await?;
        }

        Ok(())
    }

    /// Consomme un code de secours ; `false` s'il est inconnu ou déjà utilisé.
    pub async fn consume_recovery_code(state: &AppState, user_id: &str, code_hash: &str) -> Result<bool, sqlx::Error> {
        let result = sqlx::query(
            r#"
            UPDATE user_totp_recovery
            SET used_at = CURRENT_TIMESTAMP
            WHERE user_id = ? AND code_hash = ? AND used_at IS NULL
            "#,
        )
        .bind(user_id)
        .bind(code_hash)
        .execute(state.db.pool())
        .await?;

        Ok(result.rows_affected() == 1)
    }

    /// Codes de secours encore disponibles.
    pub async fn count_recovery_codes(state: &AppState, user_id: &str) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar("SELECT COUNT(*) FROM user_totp_recovery WHERE user_id = ? AND used_at IS NULL")
            .bind(user_id)
            .fetch_one(state.db.pool())
            .await
    }

    // ─── Défis de connexion ───

    /// Ouvre un défi : le mot de passe est validé, le code TOTP est attendu.
    pub async fn insert_challenge(
        state: &AppState,
        user_id: &str,
        challenge_hash: &str,
        expires_at: &str,
    ) -> Result<(), sqlx::Error> {

        sqlx::query(
            r#"
            INSERT INTO user_two_factor_codes (id, user_id, channel, code_hash, expires_at)
            VALUES (?, ?, ?, ?, ?)
            "#,
        )
        .bind(Uuid::new_v4().to_string())
        .bind(user_id)
        .bind(LOGIN_CHALLENGE)
        .bind(challenge_hash)
        .bind(expires_at)
        .execute(state.db.pool())
        .await?;

        Ok(())
    }

    /// Le compte d'un défi encore valable, en comptant une tentative de plus.
    /// `None` s'il est inconnu, expiré, utilisé ou épuisé.
    pub async fn attempt_challenge(state: &AppState, challenge_hash: &str) -> Result<Option<String>, sqlx::Error> {
        sqlx::query_scalar(
            r#"
            UPDATE user_two_factor_codes
            SET attempts = attempts + 1
            WHERE code_hash = ?
              AND channel = ?
              AND used_at IS NULL
              AND attempts < ?
              AND expires_at > CURRENT_TIMESTAMP
            RETURNING user_id
            "#,
        )
        .bind(challenge_hash)
        .bind(LOGIN_CHALLENGE)
        .bind(MAX_CHALLENGE_ATTEMPTS)
        .fetch_optional(state.db.pool())
        .await
    }

    /// Clôt un défi réussi.
    pub async fn close_challenge(state: &AppState, challenge_hash: &str) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE user_two_factor_codes SET used_at = CURRENT_TIMESTAMP WHERE code_hash = ?")
            .bind(challenge_hash)
            .execute(state.db.pool())
            .await?;

        Ok(())
    }
}
