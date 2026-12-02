use crate::response::account::ProfilData;
use karbon::http::AppState;

pub struct ProfilRepository;

impl ProfilRepository {

    /// Les profils actifs d'un compte.
    pub async fn find_by_user(
        state: &AppState,
        user_id: &str,
    ) -> Result<Vec<ProfilData>, sqlx::Error> {

        let profils: Vec<ProfilData> = sqlx::query_as(
            r#"
            SELECT id, name, avatar, icon, color, role, is_active
            FROM profil
            WHERE user_id = ?
              AND is_active = 1
            ORDER BY id
            "#,
        )
        .bind(user_id)
        .fetch_all(state.db.pool())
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

    /// Un profil actif du compte, `None` s'il n'est pas à lui.
    pub async fn find_owned(
        state: &AppState,
        id: i64,
        user_id: &str,
    ) -> Result<Option<ProfilData>, sqlx::Error> {

        sqlx::query_as(
            r#"
            SELECT id, name, avatar, icon, color, role, is_active
            FROM profil
            WHERE id = ? AND user_id = ? AND is_active = 1
            "#,
        )
        .bind(id)
        .bind(user_id)
        .fetch_optional(state.db.pool())
        .await
    }

    /// Crée un profil pour un compte et retourne son id.
    pub async fn insert(
        conn: &mut sqlx::SqliteConnection,
        user_id: &str,
        name: &str,
        color: &str,
        icon: Option<&str>,
    ) -> Result<i64, sqlx::Error> {

        let result = sqlx::query("INSERT INTO profil (user_id, name, color, icon, role) VALUES (?, ?, ?, ?, 'user')")
            .bind(user_id)
            .bind(name)
            .bind(color)
            .bind(icon)
            .execute(&mut *conn)
            .await?;

        let id = result.last_insert_rowid();

        //Sa file d'attente (vide), comme le profil par défaut créé par la migration
        sqlx::query("INSERT OR IGNORE INTO queue_state (profil_id) VALUES (?)")
            .bind(id)
            .execute(conn)
            .await?;

        Ok(id)
    }

    /// Nom, couleur et icône d'un profil du compte.
    pub async fn update(
        state: &AppState,
        id: i64,
        user_id: &str,
        name: &str,
        color: &str,
        icon: Option<&str>,
    ) -> Result<(), sqlx::Error> {

        sqlx::query(
            r#"
            UPDATE profil
            SET name = ?, color = ?, icon = ?, updated_at = CURRENT_TIMESTAMP
            WHERE id = ? AND user_id = ?
            "#,
        )
        .bind(name)
        .bind(color)
        .bind(icon)
        .bind(id)
        .bind(user_id)
        .execute(state.db.pool())
        .await?;

        Ok(())
    }

    /// Fichier de l'avatar d'un profil (nom dans le dossier des avatars).
    pub async fn set_avatar(
        state: &AppState,
        id: i64,
        avatar: Option<&str>,
    ) -> Result<(), sqlx::Error> {

        sqlx::query("UPDATE profil SET avatar = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(avatar)
            .bind(id)
            .execute(state.db.pool())
            .await?;

        Ok(())
    }

    /// Supprime un profil du compte : ses bibliothèques et playlists partent
    /// en cascade. Le profil 1 est protégé par un trigger.
    pub async fn delete(
        state: &AppState,
        id: i64,
        user_id: &str,
    ) -> Result<(), sqlx::Error> {

        sqlx::query("DELETE FROM profil WHERE id = ? AND user_id = ?")
            .bind(id)
            .bind(user_id)
            .execute(state.db.pool())
            .await?;

        Ok(())
    }
}
