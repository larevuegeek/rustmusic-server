use std::collections::HashMap;

use karbon::http::AppState;

/// Les préférences d'un profil d'écoute (table `profil_settings`).
pub struct ProfilSettingsRepository;

impl ProfilSettingsRepository {

    /// Toutes les préférences d'un profil ; une clé absente garde sa valeur par défaut.
    pub async fn find_all(state: &AppState, profile_id: i64) -> Result<HashMap<String, String>, sqlx::Error> {
        let rows: Vec<(String, String)> = sqlx::query_as(
            r#"
            SELECT key, value
            FROM profil_settings
            WHERE profil_id = ?
            "#,
        )
        .bind(profile_id)
        .fetch_all(state.db.pool())
        .await?;

        Ok(rows.into_iter().collect())
    }

    /// Pose, remplace ou retire (`None` : retour à la valeur par défaut) plusieurs
    /// préférences d'un coup : tout passe, ou rien.
    pub async fn save(
        state: &AppState,
        profile_id: i64,
        values: &HashMap<String, Option<String>>,
    ) -> Result<(), sqlx::Error> {
        let mut tx = state.db.pool().begin().await?;

        for (key, value) in values {
            match value {
                Some(value) => {
                    sqlx::query(
                        r#"
                        INSERT OR REPLACE INTO profil_settings (profil_id, key, value)
                        VALUES (?, ?, ?)
                        "#,
                    )
                    .bind(profile_id)
                    .bind(key)
                    .bind(value)
                    .execute(&mut *tx)
                    .await?;
                }
                None => {
                    sqlx::query("DELETE FROM profil_settings WHERE profil_id = ? AND key = ?")
                        .bind(profile_id)
                        .bind(key)
                        .execute(&mut *tx)
                        .await?;
                }
            }
        }

        tx.commit().await
    }
}
