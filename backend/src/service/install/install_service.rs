use chrono::{Duration, Utc};
use uuid::Uuid;

use crate::repository::library::LibraryRepository;
use crate::repository::profil::ProfilRepository;
use crate::repository::role::RoleRepository;
use crate::repository::session::SessionRepository;
use crate::repository::settings::SettingsRepository;
use crate::repository::user::UserRepository;
use crate::security::token::token_generator::generate_session_token;
use crate::security::token::token_hasher::sha256_hex;
use crate::state::AppState;

/// Id du profil créé par la migration, que l'installation rattache à l'admin.
const DEFAULT_PROFIL_ID: i64 = 1;

/// Durée de vie de la session ouverte par l'installation.
const SESSION_DAYS: i64 = 30;

/// Données validées et normalisées par le contrôleur, prêtes à écrire.
pub struct NewInstall {
    pub server_name: String,
    pub username: String,
    pub email: String,
    pub password_hash: String,
    /// Jamais vide : le contrôleur replie sur le username si le step 2 a été passé.
    pub profil_name: String,
    pub library: Option<NewLibrary>,
}

pub struct NewLibrary {
    pub name: String,
    pub paths: Vec<String>,
}

/// Ce que l'installation laisse derrière elle : le jeton de session en
/// clair, à poser en cookie — sa seule existence hors de la base.
pub struct InstallOutcome {
    pub session_token: String,
}

pub struct InstallService;

impl InstallService {

    pub async fn is_installed(state: &AppState) -> Result<bool, sqlx::Error> {
        UserRepository::exist_first_user(state).await
    }

    pub async fn run(state: &AppState, data: NewInstall) -> Result<InstallOutcome, sqlx::Error> {
        let mut tx = state.pool.begin().await?;

        //Le compte admin
        let user_id = Uuid::new_v4().to_string();

        UserRepository::insert(
            &mut *tx,
            &user_id,
            &data.username,
            &data.email,
            &data.password_hash,
        )
        .await?;

        let role_id = RoleRepository::find_or_create(&mut *tx, "admin", "Administrateur").await?;
        UserRepository::assign_role(&mut *tx, &user_id, &role_id).await?;

        //Le profil par défaut devient celui de l'admin
        ProfilRepository::assign_default_to_user(&mut *tx, &user_id, &data.profil_name).await?;

        //La bibliothèque, si le step n'a pas été passé
        if let Some(library) = &data.library {
            let library_id =
                LibraryRepository::insert(&mut *tx, DEFAULT_PROFIL_ID, &library.name).await?;

            for path in &library.paths {
                let name = dir_display_name(path);
                LibraryRepository::insert_dir(&mut *tx, library_id, path, &name).await?;
            }
        }

        //Les réglages serveur
        SettingsRepository::set(&mut *tx, SettingsRepository::SERVER_NAME, &data.server_name).await?;
        SettingsRepository::set(
            &mut *tx,
            SettingsRepository::INSTALLED_AT,
            &Utc::now().to_rfc3339(),
        )
        .await?;

        //L'auto-login : la session est créée dans la même transaction —
        //si quoi que ce soit échoue, ni compte ni session
        let session_token = generate_session_token();
        let token_hash = sha256_hex(&session_token);
        let expires_at = (Utc::now() + Duration::days(SESSION_DAYS))
            .format("%Y-%m-%d %H:%M:%S")
            .to_string();

        SessionRepository::insert(
            &mut *tx,
            &user_id,
            &token_hash,
            "Assistant d'installation",
            &expires_at,
        )
        .await?;

        tx.commit().await?;

        Ok(InstallOutcome { session_token })
    }
}

/// Nom d'affichage d'un dossier de bibliothèque : son dernier segment,
/// ou le chemin brut pour une racine de lecteur (`C:\`).
fn dir_display_name(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_owned())
}

#[cfg(test)]
mod tests {
    use crate::security::token::token_hasher::sha256_hex;
    use super::*;

    #[test]
    fn session_token_is_long_and_hashed() {
        let token = generate_session_token();

        assert_eq!(token.len(), 64);
        assert_eq!(sha256_hex(&token).len(), 64);
        assert_ne!(sha256_hex(&token), token);
    }

    #[test]
    #[cfg(windows)]
    fn dir_display_name_handles_roots() {
        assert_eq!(dir_display_name("D:\\Musique\\FLAC"), "FLAC");
        assert_eq!(dir_display_name("C:\\"), "C:\\");
    }

    #[test]
    #[cfg(unix)]
    fn dir_display_name_handles_unix_roots() {
        assert_eq!(dir_display_name("/srv/musique/FLAC"), "FLAC");
        assert_eq!(dir_display_name("/"), "/");
    }
}
