//! `rustmusic-server reset-password [compte]` : un mot de passe temporaire pour un compte
//! dont on a perdu le mot de passe, quand l'email de réinitialisation ne peut pas arriver
//! (envoi d'emails non réglé, adresse perdue). Il s'affiche une fois et doit être changé
//! à la prochaine connexion ; le verrouillage est levé et les sessions du compte fermées.
//! Sans compte, la commande les liste. Elle écrit dans la base du serveur (même
//! `DB_NAME`, même dossier de données) : à lancer sur la machine ou dans le conteneur.

use karbon::security::{Crypto, Password};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

use crate::repository::session::SessionRepository;
use crate::repository::user::UserRepository;

pub const COMMAND: &str = "reset-password";

pub async fn run(login: Option<&str>) -> anyhow::Result<()> {
    let config = super::build_config()?;
    let path = std::path::Path::new(&config.db_name);
    if !path.is_file() {
        anyhow::bail!(
            "Base introuvable : {}. Lancez la commande là où tourne le serveur, avec le même DB_NAME.",
            path.display()
        );
    }

    //Jamais de base créée ici ; le serveur peut tourner en même temps (WAL), on attend son tour
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(false)
        .busy_timeout(std::time::Duration::from_secs(10));
    let pool = SqlitePoolOptions::new().max_connections(1).connect_with(options).await?;
    let result = reset(&pool, login).await;
    pool.close().await;

    match result? {
        Outcome::Listed(accounts) => {
            println!("Comptes de {} :", path.display());
            for a in &accounts {
                println!("  {a}");
            }
            println!("\nPour réinitialiser : rustmusic-server {COMMAND} <identifiant ou email>");
        }
        Outcome::Reset { username, password, active } => {
            println!("Mot de passe temporaire de « {username} » : {password}");
            println!("Il sera demandé d'en choisir un nouveau à la connexion. Les appareils connectés ont été déconnectés.");
            if !active {
                println!("Attention : ce compte est désactivé. Un administrateur doit le réactiver (Réglages › Utilisateurs).");
            }
        }
    }
    Ok(())
}

enum Outcome {
    Listed(Vec<String>),
    Reset { username: String, password: String, active: bool },
}

async fn reset(pool: &sqlx::SqlitePool, login: Option<&str>) -> anyhow::Result<Outcome> {
    let accounts = UserRepository::list_for_cli(pool).await?;

    let Some(login) = login.map(str::trim).filter(|l| !l.is_empty()) else {
        return Ok(Outcome::Listed(
            accounts
                .iter()
                .map(|(_, username, email, active, admin)| {
                    let mut line = username.clone();
                    if let Some(e) = email.as_deref().filter(|e| !e.is_empty()) {
                        line.push_str(&format!(" <{e}>"));
                    }
                    if *admin {
                        line.push_str(" · administrateur");
                    }
                    if !*active {
                        line.push_str(" · désactivé");
                    }
                    line
                })
                .collect(),
        ));
    };

    //Comme à la connexion : l'identifiant exact, ou l'email sans casse
    let Some((id, username, _, active, _)) = accounts
        .iter()
        .find(|(_, u, e, ..)| u == login || e.as_deref().is_some_and(|e| e.eq_ignore_ascii_case(login)))
    else {
        anyhow::bail!("Aucun compte « {login} ». Sans argument, la commande liste les comptes.");
    };

    let password = temporary_password();
    let hash = Password::hash(&password).map_err(|e| anyhow::anyhow!("Enregistrement du mot de passe impossible : {e}"))?;

    let mut tx = pool.begin().await?;
    UserRepository::set_temporary_password(&mut tx, id, &hash).await?;
    SessionRepository::revoke_all_for_user(&mut tx, id).await?;
    tx.commit().await?;

    Ok(Outcome::Reset { username: username.clone(), password, active: *active })
}

/// Douze caractères en trois groupes, faciles à recopier : ABCD-EFGH-JKLM.
fn temporary_password() -> String {
    let code = Crypto::random_code(12);
    format!("{}-{}-{}", &code[0..4], &code[4..8], &code[8..12])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn resets_by_username_or_email_and_forces_a_change() {
        let server = crate::test_support::TestServer::with_admin().await;
        let pool = server.state.db.pool().clone();
        sqlx::query("UPDATE users SET failed_login_count = 7, locked_until = '2999-01-01 00:00:00' WHERE id = 'user-1'")
            .execute(&pool).await.unwrap();

        let Outcome::Listed(list) = reset(&pool, None).await.unwrap() else { panic!("liste attendue") };
        assert_eq!(list, ["david <David@Exemple.com> · administrateur"]);
        assert!(reset(&pool, Some("personne")).await.is_err());

        let Outcome::Reset { username, password, active } = reset(&pool, Some("david@exemple.com")).await.unwrap() else { panic!("réinitialisation attendue") };
        assert_eq!((username.as_str(), active, password.len()), ("david", true, 14));

        let (hash, failed, locked, must): (String, i64, Option<String>, bool) =
            sqlx::query_as("SELECT password_hash, failed_login_count, locked_until, must_change_password FROM users WHERE id = 'user-1'")
                .fetch_one(&pool).await.unwrap();
        assert!(Password::verify(&password, &hash).unwrap());
        assert_eq!((failed, locked, must), (0, None, true));
        server.cleanup().await;
    }
}
