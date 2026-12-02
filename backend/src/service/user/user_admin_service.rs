use karbon::error::AppResult;
use karbon::http::AppState;
use karbon::security::Crypto;
use uuid::Uuid;

use crate::repository::profil::ProfilRepository;
use crate::repository::role::RoleRepository;
use crate::repository::user::UserRepository;
use crate::service::auth::AuthService;

/// Compte validé par le contrôleur, prêt à créer.
pub struct NewUser {
    pub username: String,
    pub email: String,
    /// Vide : le compte reçoit une invitation pour choisir son mot de passe.
    pub password: String,
    /// Code du rôle (`admin` ou `user`).
    pub role: String,
}

pub struct UserAdminService;

impl UserAdminService {

    /// Crée un compte, son rôle et son premier profil. Avec un mot de passe,
    /// il est provisoire (à changer à la première connexion) ; sans, une
    /// invitation part par email.
    pub async fn create(state: &AppState, data: NewUser) -> AppResult<String> {
        let invite = data.password.is_empty();

        //Sans mot de passe choisi : un hash d'un secret jetable, que personne
        //ne connaît, en attendant que l'invitation soit utilisée
        let password = if invite { Crypto::random_token(48) } else { data.password.clone() };
        let hash = AuthService::hash_password(&password).await?;

        let id = Uuid::new_v4().to_string();
        let mut tx = state.db.pool().begin().await?;

        UserRepository::insert(&mut tx, &id, &data.username, &data.email, &hash).await?;
        UserRepository::set_flags(&mut tx, &id, true, !invite).await?;

        let role_id = RoleRepository::find_or_create(&mut tx, &data.role, role_label(&data.role)).await?;
        UserRepository::assign_role(&mut tx, &id, &role_id).await?;

        ProfilRepository::insert(&mut tx, &id, &data.username, "#22c55e", None).await?;

        tx.commit().await?;

        if invite {
            AuthService::invite(state, &id, &data.username, &data.email).await?;
        }

        Ok(id)
    }

    /// Change le rôle d'un compte.
    pub async fn set_role(state: &AppState, user_id: &str, role: &str) -> AppResult<()> {
        let mut tx = state.db.pool().begin().await?;

        let role_id = RoleRepository::find_or_create(&mut tx, role, role_label(role)).await?;
        UserRepository::clear_roles(&mut tx, user_id).await?;
        UserRepository::assign_role(&mut tx, user_id, &role_id).await?;

        tx.commit().await?;

        Ok(())
    }
}

/// Libellé d'un code de rôle.
fn role_label(code: &str) -> &'static str {
    if code == "admin" { "Administrateur" } else { "Utilisateur" }
}
