use crate::response::account::UserData;
use crate::state::AppState;



/// Identity provider used in the OAuth login flow. Hard-coded mapping to the matching
/// `users` column = no SQL injection even though the column name is interpolated.
#[derive(Debug, Clone, Copy)]
pub enum OAuthProvider {
    Facebook,
    Google,
    Apple,
}

impl OAuthProvider {
    /// Column on the `users` table holding the provider's user id.
    pub fn id_column(self) -> &'static str {
        match self {
            OAuthProvider::Facebook => "facebookId",
            OAuthProvider::Google => "googleId",
            OAuthProvider::Apple => "appleId",
        }
    }
}

// ─── Méthodes spécifiques ───

pub struct UserRepository;

impl UserRepository {

    pub async fn exist_first_user(
        state: &AppState
    ) -> Result<bool, sqlx::Error> {

        let installed: bool = sqlx::query_scalar(
            r#"
            SELECT EXISTS(
                SELECT 1
                FROM users u
            )
            "#,
        )
        .fetch_one(&state.pool)
        .await?;

        Ok(installed)
    }

    /// Le compte par id, avec son rôle principal — colonnes publiques
    /// uniquement, le `password_hash` ne sort jamais d'ici.
    pub async fn find_by_id(
        state: &AppState,
        id: &str,
    ) -> Result<Option<UserData>, sqlx::Error> {

        let user: Option<UserData> = sqlx::query_as(
            r#"
            SELECT u.id, u.username, u.email, u.display_name, r.code AS role
            FROM users u
            LEFT JOIN user_roles ur ON ur.user_id = u.id
            LEFT JOIN roles r ON r.id = ur.role_id
            WHERE u.id = ?
            "#,
        )
        .bind(id)
        .fetch_optional(&state.pool)
        .await?;

        Ok(user)
    }

    /// Insère un compte. Prend une connexion (et non l'AppState) pour
    /// s'exécuter dans la transaction de l'appelant.
    pub async fn insert(
        conn: &mut sqlx::SqliteConnection,
        id: &str,
        username: &str,
        email: &str,
        password_hash: &str,
    ) -> Result<(), sqlx::Error> {

        sqlx::query(
            r#"
            INSERT INTO users (id, username, email, password_hash)
            VALUES (?, ?, ?, ?)
            "#,
        )
        .bind(id)
        .bind(username)
        .bind(email)
        .bind(password_hash)
        .execute(conn)
        .await?;

        Ok(())
    }

    /// Attribue un rôle à un compte.
    pub async fn assign_role(
        conn: &mut sqlx::SqliteConnection,
        user_id: &str,
        role_id: &str,
    ) -> Result<(), sqlx::Error> {

        sqlx::query(
            r#"
            INSERT INTO user_roles (user_id, role_id)
            VALUES (?, ?)
            "#,
        )
        .bind(user_id)
        .bind(role_id)
        .execute(conn)
        .await?;

        Ok(())
    }

}
