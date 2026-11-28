use crate::response::account::ProfilData;
use crate::state::AppState;

pub struct ProfilRepository;

impl ProfilRepository {

    /// Les profils actifs d'un compte.
    pub async fn find_by_user(
        state: &AppState,
        user_id: &str,
    ) -> Result<Vec<ProfilData>, sqlx::Error> {

        let profils: Vec<ProfilData> = sqlx::query_as(
            r#"
            SELECT id, name, avatar, color, role, is_active
            FROM profil
            WHERE user_id = ?
              AND is_active = 1
            ORDER BY id
            "#,
        )
        .bind(user_id)
        .fetch_all(&state.pool)
        .await?;

        Ok(profils)
    }

    /// Rattache le profil par défaut (id 1, créé par la migration) au
    /// compte donné, en le renommant — le geste de l'assistant
    /// d'installation.
    pub async fn assign_default_to_user(
        conn: &mut sqlx::SqliteConnection,
        user_id: &str,
        name: &str,
    ) -> Result<(), sqlx::Error> {

        sqlx::query(
            r#"
            UPDATE profil
            SET name = ?,
                user_id = ?,
                role = 'admin',
                updated_at = CURRENT_TIMESTAMP
            WHERE id = 1
            "#,
        )
        .bind(name)
        .bind(user_id)
        .execute(conn)
        .await?;

        Ok(())
    }

}
