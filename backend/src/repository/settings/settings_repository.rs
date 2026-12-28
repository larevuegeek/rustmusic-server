use std::collections::HashMap;

use karbon::http::AppState;

pub struct SettingsRepository;

impl SettingsRepository {

    //Clés connues — des constantes pour qu'une faute de frappe soit une
    //erreur de compilation, pas un réglage fantôme
    pub const SERVER_NAME: &'static str = "server.name";
    pub const INSTALLED_AT: &'static str = "server.installed_at";
    /// Adresse publique de l'interface (liens envoyés par email).
    pub const PUBLIC_URL: &'static str = "server.public_url";

    pub const MAIL_SMTP_HOST: &'static str = "mail.smtp_host";
    pub const MAIL_SMTP_PORT: &'static str = "mail.smtp_port";
    pub const MAIL_SMTP_USER: &'static str = "mail.smtp_user";
    pub const MAIL_SMTP_PASSWORD: &'static str = "mail.smtp_password";
    pub const MAIL_FROM: &'static str = "mail.from";

    /// Pose ou remplace un réglage.
    pub async fn set<'e, E>(
        conn: E,
        key: &str,
        value: &str,
    ) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {

        sqlx::query(
            r#"
            INSERT OR REPLACE INTO settings (key, value)
            VALUES (?, ?)
            "#,
        )
        .bind(key)
        .bind(value)
        .execute(conn)
        .await?;

        Ok(())
    }

    /// Les réglages dont la clé commence par `prefix` (`"mail."`).
    pub async fn find_by_prefix(
        state: &AppState,
        prefix: &str,
    ) -> Result<HashMap<String, String>, sqlx::Error> {

        let rows: Vec<(String, Option<String>)> = sqlx::query_as(
            r#"
            SELECT key, value
            FROM settings
            WHERE substr(key, 1, length(?)) = ?
            "#,
        )
        .bind(prefix)
        .bind(prefix)
        .fetch_all(state.db.pool())
        .await?;

        Ok(rows.into_iter().map(|(key, value)| (key, value.unwrap_or_default())).collect())
    }

    /// Un réglage, `None` s'il n'est pas posé.
    pub async fn get<'e, E>(exec: E, key: &str) -> Result<Option<String>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        let value: Option<Option<String>> = sqlx::query_scalar("SELECT value FROM settings WHERE key = ?")
            .bind(key)
            .fetch_optional(exec)
            .await?;

        Ok(value.flatten())
    }

    /// Retire un réglage.
    pub async fn delete<'e, E>(exec: E, key: &str) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query("DELETE FROM settings WHERE key = ?").bind(key).execute(exec).await?;
        Ok(())
    }

    /// Retire les réglages dont la clé commence par `prefix`.
    pub async fn delete_by_prefix<'e, E>(exec: E, prefix: &str) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query("DELETE FROM settings WHERE substr(key, 1, length(?)) = ?").bind(prefix).bind(prefix).execute(exec).await?;
        Ok(())
    }

    /// Nombre de réglages dont la clé commence par `prefix`.
    pub async fn count_by_prefix<'e, E>(exec: E, prefix: &str) -> Result<i64, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar("SELECT COUNT(*) FROM settings WHERE substr(key, 1, length(?)) = ?").bind(prefix).bind(prefix).fetch_one(exec).await
    }

    /// Tous les réglages (export).
    pub async fn get_all<'e, E>(exec: E) -> Result<Vec<(String, String)>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        let rows: Vec<(String, Option<String>)> = sqlx::query_as("SELECT key, value FROM settings ORDER BY key")
            .fetch_all(exec)
            .await?;

        Ok(rows.into_iter().map(|(key, value)| (key, value.unwrap_or_default())).collect())
    }
}
