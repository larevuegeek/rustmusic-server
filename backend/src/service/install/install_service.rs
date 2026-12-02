use chrono::Utc;
use karbon::http::AppState;
use uuid::Uuid;

use crate::repository::library::library_repository::LibraryRepository;
use crate::repository::profil::ProfilRepository;
use crate::repository::role::RoleRepository;
use crate::repository::settings::SettingsRepository;
use crate::repository::user::UserRepository;

/// Id du profil créé par la migration, que l'installation rattache à l'admin.
const DEFAULT_PROFIL_ID: i64 = 1;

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

/// Le compte administrateur créé, auquel le contrôleur ouvre une session
/// (l'auto-login de fin d'installation).
pub struct InstallOutcome {
    pub user_id: String,
    pub username: String,
    /// La bibliothèque créée avec des dossiers : son premier scan part juste après.
    pub library_id: Option<i64>,
}

pub struct InstallService;

impl InstallService {

    pub async fn is_installed(state: &AppState) -> Result<bool, sqlx::Error> {
        UserRepository::exist_first_user(state).await
    }

    pub async fn run(state: &AppState, data: NewInstall) -> Result<InstallOutcome, sqlx::Error> {
        let mut tx = state.db.pool().begin().await?;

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
        let mut created_library = None;
        if let Some(library) = &data.library {
            let library_id =
                LibraryRepository::insert(&mut *tx, DEFAULT_PROFIL_ID, &library.name).await?;

            for path in &library.paths {
                let name = dir_display_name(path);
                LibraryRepository::insert_dir(&mut *tx, library_id, path, &name).await?;
            }
            if !library.paths.is_empty() {
                created_library = Some(library_id);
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

        tx.commit().await?;

        Ok(InstallOutcome { user_id, username: data.username, library_id: created_library })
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
    use super::*;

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
