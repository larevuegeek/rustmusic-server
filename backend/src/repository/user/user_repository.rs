use crate::response::admin::UserAdminData;
use crate::response::account::UserData;
use karbon::http::AppState;

/// Ce que le login a besoin de savoir d'un compte — usage interne au
/// serveur, ne doit jamais être sérialisé vers le client.
#[derive(Debug, sqlx::FromRow)]
pub struct UserCredentials {
    pub id: String,
    pub username: String,
    pub password_hash: String,
    pub is_active: bool,
    /// Verrouillé tant que `locked_until` est dans le futur (calculé en SQL,
    /// sur la même horloge UTC que les sessions).
    pub is_locked: bool,
}

/// Ce qu'il faut d'un compte pour lui ouvrir une session ou lui écrire.
#[derive(Debug, sqlx::FromRow)]
pub struct UserIdentity {
    pub id: String,
    pub username: String,
    pub email: Option<String>,
    pub is_active: bool,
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
        .fetch_one(state.db.pool())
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
            SELECT u.id, u.username, u.email, u.display_name, r.code AS role, u.must_change_password
            FROM users u
            LEFT JOIN user_roles ur ON ur.user_id = u.id
            LEFT JOIN roles r ON r.id = ur.role_id
            WHERE u.id = ?
            "#,
        )
        .bind(id)
        .fetch_optional(state.db.pool())
        .await?;

        Ok(user)
    }

    /// Le compte dont le username OU l'email correspond à l'identifiant saisi.
    /// Les deux colonnes sont uniques ; l'email est comparé sans casse.
    pub async fn find_credentials_by_login(
        state: &AppState,
        login: &str,
    ) -> Result<Option<UserCredentials>, sqlx::Error> {

        let user: Option<UserCredentials> = sqlx::query_as(
            r#"
            SELECT id, username, password_hash, is_active,
                   (locked_until IS NOT NULL AND locked_until > CURRENT_TIMESTAMP) AS is_locked
            FROM users
            WHERE username = ? OR LOWER(email) = LOWER(?)
            LIMIT 1
            "#,
        )
        .bind(login)
        .bind(login)
        .fetch_optional(state.db.pool())
        .await?;

        Ok(user)
    }

    pub async fn find_identity_by_id(
        state: &AppState,
        id: &str,
    ) -> Result<Option<UserIdentity>, sqlx::Error> {

        sqlx::query_as("SELECT id, username, email, is_active FROM users WHERE id = ?")
            .bind(id)
            .fetch_optional(state.db.pool())
            .await
    }

    /// Le compte de cet email, comparé sans casse.
    pub async fn find_identity_by_email(
        state: &AppState,
        email: &str,
    ) -> Result<Option<UserIdentity>, sqlx::Error> {

        sqlx::query_as("SELECT id, username, email, is_active FROM users WHERE LOWER(email) = LOWER(?) LIMIT 1")
            .bind(email)
            .fetch_optional(state.db.pool())
            .await
    }

    /// Les comptes, pour la commande `reset-password` (pas d'`AppState` hors du
    /// serveur) : id, username, email, actif, administrateur.
    pub async fn list_for_cli(pool: &sqlx::SqlitePool) -> Result<Vec<(String, String, Option<String>, bool, bool)>, sqlx::Error> {
        sqlx::query_as(
            r#"
            SELECT u.id, u.username, u.email, u.is_active,
                   EXISTS(SELECT 1 FROM user_roles ur JOIN roles r ON r.id = ur.role_id
                          WHERE ur.user_id = u.id AND r.code = 'admin')
            FROM users u
            ORDER BY u.username COLLATE NOCASE
            "#,
        )
        .fetch_all(pool)
        .await
    }

    /// Mot de passe temporaire posé en ligne de commande : verrouillage levé,
    /// et à changer dès la prochaine connexion.
    pub async fn set_temporary_password(
        conn: &mut sqlx::SqliteConnection,
        id: &str,
        password_hash: &str,
    ) -> Result<(), sqlx::Error> {

        sqlx::query(
            r#"
            UPDATE users
            SET password_hash = ?,
                failed_login_count = 0,
                locked_until = NULL,
                must_change_password = 1,
                updated_at = CURRENT_TIMESTAMP
            WHERE id = ?
            "#,
        )
        .bind(password_hash)
        .bind(id)
        .execute(conn)
        .await?;

        Ok(())
    }

    /// Nouveau mot de passe : il lève aussi un éventuel verrouillage, le
    /// propriétaire vient de prouver qu'il contrôle son adresse email.
    pub async fn update_password(
        conn: &mut sqlx::SqliteConnection,
        id: &str,
        password_hash: &str,
    ) -> Result<(), sqlx::Error> {

        sqlx::query(
            r#"
            UPDATE users
            SET password_hash = ?,
                failed_login_count = 0,
                locked_until = NULL,
                must_change_password = 0,
                updated_at = CURRENT_TIMESTAMP
            WHERE id = ?
            "#,
        )
        .bind(password_hash)
        .bind(id)
        .execute(conn)
        .await?;

        Ok(())
    }

    /// Compte un échec de connexion. Au `max_attempts`-ième échec, le compte
    /// est verrouillé `lock_minutes` minutes et le compteur repart à zéro.
    pub async fn register_failed_login(
        state: &AppState,
        id: &str,
        max_attempts: i64,
        lock_minutes: i64,
    ) -> Result<(), sqlx::Error> {

        sqlx::query(
            r#"
            UPDATE users
            SET locked_until = CASE
                    WHEN failed_login_count + 1 >= ?1 THEN datetime('now', '+' || ?2 || ' minutes')
                    ELSE locked_until
                END,
                failed_login_count = CASE
                    WHEN failed_login_count + 1 >= ?1 THEN 0
                    ELSE failed_login_count + 1
                END
            WHERE id = ?3
            "#,
        )
        .bind(max_attempts)
        .bind(lock_minutes)
        .bind(id)
        .execute(state.db.pool())
        .await?;

        Ok(())
    }

    /// Connexion réussie : remise à zéro des échecs, date de connexion.
    pub async fn register_successful_login(
        conn: &mut sqlx::SqliteConnection,
        id: &str,
    ) -> Result<(), sqlx::Error> {

        sqlx::query(
            r#"
            UPDATE users
            SET failed_login_count = 0,
                locked_until = NULL,
                last_login_at = CURRENT_TIMESTAMP
            WHERE id = ?
            "#,
        )
        .bind(id)
        .execute(conn)
        .await?;

        Ok(())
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

    /// Le hash du mot de passe d'un compte (changement de mot de passe).
    pub async fn find_password_hash(
        state: &AppState,
        id: &str,
    ) -> Result<Option<String>, sqlx::Error> {

        sqlx::query_scalar("SELECT password_hash FROM users WHERE id = ?")
            .bind(id)
            .fetch_optional(state.db.pool())
            .await
    }

    /// Un autre compte utilise-t-il déjà cet email (comparé sans casse) ?
    pub async fn email_taken(
        state: &AppState,
        email: &str,
        except_id: Option<&str>,
    ) -> Result<bool, sqlx::Error> {

        sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM users WHERE LOWER(email) = LOWER(?) AND id <> COALESCE(?, ''))",
        )
        .bind(email)
        .bind(except_id)
        .fetch_one(state.db.pool())
        .await
    }

    /// Ce nom d'utilisateur est-il déjà pris ?
    pub async fn username_taken(
        state: &AppState,
        username: &str,
    ) -> Result<bool, sqlx::Error> {

        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE username = ?)")
            .bind(username)
            .fetch_one(state.db.pool())
            .await
    }

    /// Nom affiché et email d'un compte.
    pub async fn update_identity(
        state: &AppState,
        id: &str,
        display_name: Option<&str>,
        email: &str,
    ) -> Result<(), sqlx::Error> {

        sqlx::query(
            r#"
            UPDATE users
            SET display_name = ?, email = ?, updated_at = CURRENT_TIMESTAMP
            WHERE id = ?
            "#,
        )
        .bind(display_name)
        .bind(email)
        .bind(id)
        .execute(state.db.pool())
        .await?;

        Ok(())
    }

    /// Tous les comptes, pour l'administration.
    pub async fn find_all_admin(state: &AppState) -> Result<Vec<UserAdminData>, sqlx::Error> {

        sqlx::query_as(
            r#"
            SELECT u.id, u.username, u.email, u.display_name, r.code AS role,
                   u.is_active, u.must_change_password, u.last_login_at, u.created_at
            FROM users u
            LEFT JOIN user_roles ur ON ur.user_id = u.id
            LEFT JOIN roles r ON r.id = ur.role_id
            ORDER BY u.created_at
            "#,
        )
        .fetch_all(state.db.pool())
        .await
    }

    /// Activation et mot de passe provisoire d'un compte.
    pub async fn set_flags(
        conn: &mut sqlx::SqliteConnection,
        id: &str,
        is_active: bool,
        must_change_password: bool,
    ) -> Result<(), sqlx::Error> {

        sqlx::query(
            r#"
            UPDATE users
            SET is_active = ?, must_change_password = ?, updated_at = CURRENT_TIMESTAMP
            WHERE id = ?
            "#,
        )
        .bind(is_active)
        .bind(must_change_password)
        .bind(id)
        .execute(conn)
        .await?;

        Ok(())
    }

    /// Active ou désactive un compte.
    pub async fn set_active(
        conn: &mut sqlx::SqliteConnection,
        id: &str,
        is_active: bool,
    ) -> Result<(), sqlx::Error> {

        sqlx::query("UPDATE users SET is_active = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(is_active)
            .bind(id)
            .execute(conn)
            .await?;

        Ok(())
    }

    /// Retire tous les rôles d'un compte (avant d'en attribuer un nouveau).
    pub async fn clear_roles(
        conn: &mut sqlx::SqliteConnection,
        id: &str,
    ) -> Result<(), sqlx::Error> {

        sqlx::query("DELETE FROM user_roles WHERE user_id = ?")
            .bind(id)
            .execute(conn)
            .await?;

        Ok(())
    }

    /// Nombre d'administrateurs actifs (il en faut toujours au moins un).
    pub async fn count_active_admins(state: &AppState) -> Result<i64, sqlx::Error> {

        sqlx::query_scalar(
            r#"
            SELECT COUNT(*)
            FROM users u
            JOIN user_roles ur ON ur.user_id = u.id
            JOIN roles r ON r.id = ur.role_id
            WHERE r.code = 'admin' AND u.is_active = 1
            "#,
        )
        .fetch_one(state.db.pool())
        .await
    }

    /// Supprime un compte : sessions, rôles et jetons partent en cascade,
    /// ses profils redeviennent orphelins (réattribuables).
    pub async fn delete(state: &AppState, id: &str) -> Result<(), sqlx::Error> {

        sqlx::query("DELETE FROM users WHERE id = ?")
            .bind(id)
            .execute(state.db.pool())
            .await?;

        Ok(())
    }
}
