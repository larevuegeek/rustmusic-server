//! Socle des tests qui ont besoin d'un vrai serveur : base SQLite jetable (fichier
//! temporaire, vraies migrations), `AppState` complet et comptes de test.

use karbon::config::Config;
use karbon::db::Database;
use karbon::http::AppState;
use karbon::security::Password;

use crate::bootstrap::prepare_database;
use crate::repository::role::RoleRepository;
use crate::repository::user::UserRepository;

/// Mot de passe de tous les comptes de test.
pub const PASSWORD: &str = "Corr3ct-Horse!";

/// Une base de test, supprimée par [`TestServer::cleanup`].
pub struct TestServer {
    pub state: AppState,
    path: std::path::PathBuf,
}

impl TestServer {
    /// Base migrée, sans compte.
    pub async fn empty() -> Self {
        let path = std::env::temp_dir().join(format!("rustmusic-test-{}.db", uuid::Uuid::new_v4()));
        let config = Config::test_config("un-secret-de-test-assez-long-pour-hmac-1234");
        let db = Database::connect_url(&format!("sqlite:{}?mode=rwc", path.display())).await.unwrap();
        prepare_database(db.pool()).await.unwrap();

        let state = AppState {
            db,
            config,
            mailer: None,
            role_hierarchy: karbon::security::default_hierarchy(),
        };
        Self { state, path }
    }

    /// Base migrée avec le compte administrateur `user-1` (« david »).
    pub async fn with_admin() -> Self {
        let server = Self::empty().await;
        server.add_user("user-1", "david", "David@Exemple.com", Some("admin")).await;
        server
    }

    /// Ajoute un compte actif ; `role` : code d'un rôle (« admin »…) ou aucun.
    pub async fn add_user(&self, id: &str, username: &str, email: &str, role: Option<&str>) {
        let mut tx = self.state.db.pool().begin().await.unwrap();
        let hash = Password::hash(PASSWORD).unwrap();
        UserRepository::insert(&mut tx, id, username, email, &hash).await.unwrap();
        if let Some(code) = role {
            let role = RoleRepository::find_or_create(&mut tx, code, code).await.unwrap();
            UserRepository::assign_role(&mut tx, id, &role).await.unwrap();
        }
        tx.commit().await.unwrap();
    }

    /// Crée un profil au compte et rend son identifiant.
    pub async fn add_profil(&self, user_id: &str, name: &str) -> i64 {
        sqlx::query_scalar("INSERT INTO profil (user_id, name) VALUES (?, ?) RETURNING id")
            .bind(user_id)
            .bind(name)
            .fetch_one(self.state.db.pool())
            .await
            .unwrap()
    }

    pub async fn cleanup(self) {
        self.state.db.pool().close().await;
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", self.path.display()));
        }
    }
}
