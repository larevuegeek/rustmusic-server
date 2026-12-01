use crate::response::account::LoginHistoryData;
use karbon::http::AppState;
use uuid::Uuid;

use crate::request::client::ClientInfo;

/// Issue d'une tentative, colonne `status` de `user_login_history`.
pub mod status {
    pub const SUCCESS: &str = "success";
    pub const FAILED: &str = "failed";
    pub const BLOCKED: &str = "blocked";
    pub const TWO_FACTOR: &str = "two_factor_required";
}

pub struct LoginHistoryRepository;

impl LoginHistoryRepository {

    /// Trace une tentative de connexion, réussie ou non. `user_id` est absent
    /// quand l'identifiant saisi ne correspond à aucun compte.
    pub async fn insert(
        state: &AppState,
        user_id: Option<&str>,
        attempted_name: &str,
        status: &str,
        failure_reason: Option<&str>,
        client: &ClientInfo,
    ) -> Result<(), sqlx::Error> {

        sqlx::query(
            r#"
            INSERT INTO user_login_history
                (id, user_id, attempted_name, status, failure_reason, ip_address, user_agent, browser, os)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(Uuid::new_v4().to_string())
        .bind(user_id)
        //Bornée à la taille de la colonne : l'identifiant vient du formulaire
        .bind(attempted_name.chars().take(64).collect::<String>())
        .bind(status)
        .bind(failure_reason)
        .bind(&client.ip)
        .bind(&client.user_agent)
        .bind(&client.browser)
        .bind(&client.os)
        .execute(state.db.pool())
        .await?;

        Ok(())
    }

    /// Les dernières tentatives de connexion d'un compte.
    pub async fn find_for_user(
        state: &AppState,
        user_id: &str,
        limit: i64,
    ) -> Result<Vec<LoginHistoryData>, sqlx::Error> {

        sqlx::query_as(
            r#"
            SELECT attempted_name, status, failure_reason, ip_address, browser, os, created_at
            FROM user_login_history
            WHERE user_id = ?
            ORDER BY created_at DESC, rowid DESC
            LIMIT ?
            "#,
        )
        .bind(user_id)
        .bind(limit)
        .fetch_all(state.db.pool())
        .await
    }
}
