pub struct SettingsRepository;

impl SettingsRepository {

    //Clés connues — des constantes pour qu'une faute de frappe soit une
    //erreur de compilation, pas un réglage fantôme
    pub const SERVER_NAME: &'static str = "server.name";
    pub const INSTALLED_AT: &'static str = "server.installed_at";

    /// Pose ou remplace un réglage.
    pub async fn set(
        conn: &mut sqlx::SqliteConnection,
        key: &str,
        value: &str,
    ) -> Result<(), sqlx::Error> {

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

}
