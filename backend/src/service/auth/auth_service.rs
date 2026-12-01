//! Connexion, sessions et réinitialisation du mot de passe.
//!
//! Une session, ce sont deux jetons (modèle Karbon) :
//! - un **access token** (JWT, `JWT_EXPIRATION` secondes — 15 min par défaut)
//!   que l'`AuthGuard` de Karbon vérifie à chaque requête, sans toucher la base ;
//! - un **refresh token** (aléatoire, `REFRESH_TOKEN_EXPIRATION` — 30 jours)
//!   dont l'empreinte vit dans `user_device_sessions` : une ligne par appareil,
//!   ce qui garde la liste des appareils connectés et leur révocation une à une.
//!   Il tourne à chaque renouvellement : une copie volée cesse de fonctionner
//!   dès que le vrai client renouvelle.

use chrono::{Duration, Utc};
use karbon::error::{AppError, AppResult};
use karbon::http::AppState;
use karbon::security::{Crypto, JwtManager, Password, anti_timing_delay};
use tracing::{error, warn};

use crate::repository::login_history::{LoginHistoryRepository, status};
use crate::repository::role::RoleRepository;
use crate::repository::session::SessionRepository;
use crate::repository::settings::SettingsRepository;
use crate::repository::user::UserRepository;
use crate::repository::user_token::{INVITATION, PASSWORD_RESET, UserTokenRepository};
use crate::request::client::ClientInfo;
use crate::service::auth::TwoFactorService;
use crate::service::mail::MailService;
use crate::utils::date::sql_datetime::sql_datetime;

/// Échecs consécutifs tolérés avant verrouillage du compte.
const MAX_FAILED_LOGINS: i64 = 5;

/// Durée du verrouillage après trop d'échecs.
pub const LOCK_MINUTES: i64 = 15;

/// Durée de validité d'un lien de réinitialisation.
pub const RESET_LINK_MINUTES: i64 = 60;

/// Durée de validité d'une invitation (choix du premier mot de passe).
pub const INVITATION_HOURS: i64 = 72;

/// Ce que détient un client connecté.
pub struct Session {
    /// Ligne de `user_device_sessions` : l'appareil dans « Appareils connectés ».
    pub id: String,
    pub access_token: String,
    /// Secondes avant l'expiration de l'access token.
    pub expires_in: i64,
    pub refresh_token: String,
    /// Secondes avant l'expiration du refresh token.
    pub refresh_expires_in: i64,
}

/// Issue d'une tentative de connexion. Les messages sont choisis par le
/// contrôleur : le service dit seulement ce qui s'est passé.
pub enum LoginOutcome {
    Success(Session),
    /// Identifiant inconnu ou mot de passe faux — volontairement indistincts.
    InvalidCredentials,
    /// Trop d'échecs récents : le compte est verrouillé temporairement.
    Locked,
    /// Compte désactivé par un administrateur.
    Disabled,
    /// Mot de passe validé, double authentification active : le code TOTP
    /// est attendu avec ce défi.
    TwoFactorRequired { challenge: String },
}

pub struct AuthService;

impl AuthService {

    // ─── Connexion ───

    pub async fn login(
        state: &AppState,
        login: &str,
        password: &str,
        client: &ClientInfo,
    ) -> AppResult<LoginOutcome> {

        let Some(user) = UserRepository::find_credentials_by_login(state, login).await? else {
            //Identifiant inconnu : on hache quand même, sinon la réponse
            //arriverait plus vite qu'un mauvais mot de passe et dirait quels
            //comptes existent
            let plain = password.to_owned();
            let _ = tokio::task::spawn_blocking(move || Password::hash(&plain)).await;

            Self::trace(state, None, login, status::FAILED, Some("unknown_user"), client).await;
            anti_timing_delay().await;

            return Ok(LoginOutcome::InvalidCredentials);
        };

        //Verrouillé : le mot de passe n'est même pas testé, sinon le verrou
        //laisserait encore deviner pendant sa durée
        if user.is_locked {
            Self::trace(state, Some(&user.id), login, status::BLOCKED, Some("locked"), client).await;
            anti_timing_delay().await;

            return Ok(LoginOutcome::Locked);
        }

        //Argon2 est volontairement coûteux : hors du runtime async
        let plain = password.to_owned();
        let hash = user.password_hash.clone();
        let valid = tokio::task::spawn_blocking(move || Password::verify(&plain, &hash).unwrap_or(false))
            .await
            .unwrap_or(false);

        if !valid {
            UserRepository::register_failed_login(state, &user.id, MAX_FAILED_LOGINS, LOCK_MINUTES).await?;
            Self::trace(state, Some(&user.id), login, status::FAILED, Some("bad_password"), client).await;
            anti_timing_delay().await;

            return Ok(LoginOutcome::InvalidCredentials);
        }

        //Vérifié après le mot de passe : seul le vrai propriétaire apprend
        //que son compte est désactivé
        if !user.is_active {
            Self::trace(state, Some(&user.id), login, status::FAILED, Some("disabled"), client).await;

            return Ok(LoginOutcome::Disabled);
        }

        //Double authentification : le mot de passe ne suffit pas
        if TwoFactorService::is_enabled(state, &user.id).await? {
            let challenge = TwoFactorService::open_challenge(state, &user.id).await?;
            Self::trace(state, Some(&user.id), login, status::TWO_FACTOR, None, client).await;

            return Ok(LoginOutcome::TwoFactorRequired { challenge });
        }

        Ok(LoginOutcome::Success(Self::signed_in(state, &user.id, &user.username, login, client).await?))
    }

    /// Termine une connexion à double authentification : le code du défi.
    /// `None` si le défi ou le code ne vaut rien.
    pub async fn complete_two_factor(
        state: &AppState,
        challenge: &str,
        code: &str,
        client: &ClientInfo,
    ) -> AppResult<Option<Session>> {

        let Some(user_id) = TwoFactorService::complete_challenge(state, challenge, code).await? else {
            return Ok(None);
        };

        let Some(user) = UserRepository::find_identity_by_id(state, &user_id).await?.filter(|u| u.is_active) else {
            return Ok(None);
        };

        Ok(Some(Self::signed_in(state, &user.id, &user.username, &user.username, client).await?))
    }

    /// Connexion réussie : échecs remis à zéro, session ouverte, trace.
    async fn signed_in(
        state: &AppState,
        user_id: &str,
        username: &str,
        login: &str,
        client: &ClientInfo,
    ) -> AppResult<Session> {

        let mut conn = state.db.pool().acquire().await?;
        UserRepository::register_successful_login(&mut conn, user_id).await?;
        drop(conn);

        let session = Self::open_session(state, user_id, username, client).await?;
        Self::trace(state, Some(user_id), login, status::SUCCESS, None, client).await;

        Ok(session)
    }

    // ─── Sessions ───

    /// Ouvre une session sur l'appareil du client : un access token et un
    /// nouveau refresh token, rangé dans sa ligne de `user_device_sessions`.
    pub async fn open_session(
        state: &AppState,
        user_id: &str,
        username: &str,
        client: &ClientInfo,
    ) -> AppResult<Session> {

        let access_token = Self::access_token(state, user_id, username).await?;

        let refresh_token = Crypto::random_token(48);
        let refresh_expires_in = state.config.refresh_token_expiration;

        let mut conn = state.db.pool().acquire().await?;
        let id = SessionRepository::insert(
            &mut conn,
            user_id,
            &Self::hash_token(state, &refresh_token),
            client,
            &sql_datetime_in(refresh_expires_in),
        )
        .await?;

        Ok(Session {
            id,
            access_token,
            expires_in: state.config.jwt_expiration,
            refresh_token,
            refresh_expires_in,
        })
    }

    /// Échange un refresh token contre une session neuve, sur la même ligne
    /// d'appareil. Le jeton présenté est consommé.
    pub async fn renew_session(
        state: &AppState,
        refresh_token: &str,
        client: &ClientInfo,
    ) -> AppResult<Session> {

        let expired = || AppError::Unauthorized("Session expirée : reconnectez-vous.".into());

        let old_hash = Self::hash_token(state, refresh_token);
        let session = SessionRepository::find_active(state, &old_hash).await?.ok_or_else(expired)?;

        //Les rôles et l'état du compte sont relus : une désactivation ou un
        //changement de rôle s'applique au renouvellement suivant
        let user = UserRepository::find_identity_by_id(state, &session.user_id).await?.ok_or_else(expired)?;

        if !user.is_active {
            SessionRepository::revoke(state, &old_hash).await?;
            return Err(expired());
        }

        let refresh_token = Crypto::random_token(48);
        let refresh_expires_in = state.config.refresh_token_expiration;

        let rotated = SessionRepository::rotate(
            state,
            &session.id,
            &old_hash,
            &Self::hash_token(state, &refresh_token),
            client,
            &sql_datetime_in(refresh_expires_in),
        )
        .await?;

        //Un renouvellement concurrent est passé avant : ce jeton ne vaut plus rien
        if !rotated {
            return Err(expired());
        }

        Ok(Session {
            id: session.id,
            access_token: Self::access_token(state, &user.id, &user.username).await?,
            expires_in: state.config.jwt_expiration,
            refresh_token,
            refresh_expires_in,
        })
    }

    /// Session d'une application appairée (code d'appairage consommé) : le compte doit
    /// toujours être actif. L'appairage a été ouvert depuis une session complète
    /// (double authentification comprise), d'où une session de confiance.
    pub async fn open_paired_session(state: &AppState, user_id: &str, client: &ClientInfo) -> AppResult<Option<Session>> {
        let Some(user) = UserRepository::find_identity_by_id(state, user_id).await?.filter(|u| u.is_active) else {
            return Ok(None);
        };
        let session = Self::open_session(state, &user.id, &user.username, client).await?;
        Self::trace(state, Some(&user.id), &user.username, status::SUCCESS, Some("pairing"), client).await;
        Ok(Some(session))
    }

    /// Déconnexion : la session de ce refresh token est révoquée.
    pub async fn logout(state: &AppState, refresh_token: &str) -> AppResult<()> {
        SessionRepository::revoke(state, &Self::hash_token(state, refresh_token)).await?;
        Ok(())
    }

    // ─── Mot de passe oublié ───

    /// Envoie un lien de réinitialisation au compte de cet email, s'il y en a
    /// un. L'appelant répond la même chose dans tous les cas : la réponse ne
    /// doit pas dire quels emails ont un compte.
    pub async fn request_password_reset(state: &AppState, email: &str) -> AppResult<()> {

        let user = UserRepository::find_identity_by_email(state, email).await?;

        if let Some(user) = user.filter(|u| u.is_active)
            && let Some(address) = user.email.clone()
        {
            let token = Crypto::random_token(48);

            let mut tx = state.db.pool().begin().await?;
            //Un nouveau lien remplace les précédents
            UserTokenRepository::invalidate_for_user(&mut tx, &user.id, PASSWORD_RESET).await?;
            UserTokenRepository::insert(
                &mut tx,
                &user.id,
                PASSWORD_RESET,
                &Self::hash_token(state, &token),
                &sql_datetime_in(RESET_LINK_MINUTES * 60),
            )
            .await?;
            tx.commit().await?;

            let link = format!("{}/auth/reset?token={token}", Self::public_url(state).await?);
            let body = format!(
                "Bonjour {},\n\n\
                 Une réinitialisation du mot de passe de votre compte sur {{server}} a été demandée.\n\
                 Ouvrez ce lien pour choisir un nouveau mot de passe :\n\n{link}\n\n\
                 Il fonctionne une seule fois, pendant {RESET_LINK_MINUTES} minutes. Si vous n'êtes pas \
                 à l'origine de cette demande, ignorez cet email : votre mot de passe reste inchangé.\n",
                user.username
            );

            Self::send_mail(state, address, "Réinitialisation du mot de passe", body, &link).await?;
        }

        anti_timing_delay().await;

        Ok(())
    }

    /// Pose un nouveau mot de passe à partir d'un lien de réinitialisation, et
    /// ferme toutes les sessions du compte : qui en détenait une avant est
    /// déconnecté. `false` si le lien est invalide, expiré ou déjà utilisé.
    pub async fn reset_password(state: &AppState, token: &str, password: &str) -> AppResult<bool> {

        let hash = Self::hash_token(state, token);
        let user_id = match UserTokenRepository::consume(state, &hash, PASSWORD_RESET).await? {
            Some(user_id) => Some(user_id),
            //Une invitation se termine par le même geste : choisir son mot de passe
            None => UserTokenRepository::consume(state, &hash, INVITATION).await?,
        };

        let Some(user_id) = user_id else {
            anti_timing_delay().await;
            return Ok(false);
        };

        let hash = Self::hash_password(password).await?;

        let mut tx = state.db.pool().begin().await?;
        UserRepository::update_password(&mut tx, &user_id, &hash).await?;
        SessionRepository::revoke_all_for_user(&mut tx, &user_id).await?;
        tx.commit().await?;

        Ok(true)
    }

    // ─── Compte ───

    /// Change le mot de passe d'un compte connecté. Les autres appareils sont
    /// déconnectés, celui qui fait la demande (`keep_refresh_token`) reste
    /// connecté. `false` si le mot de passe actuel est faux.
    pub async fn change_password(
        state: &AppState,
        user_id: &str,
        current: &str,
        password: &str,
        keep_refresh_token: Option<&str>,
    ) -> AppResult<bool> {

        let Some(stored) = UserRepository::find_password_hash(state, user_id).await? else {
            return Ok(false);
        };

        let plain = current.to_owned();
        let valid = tokio::task::spawn_blocking(move || Password::verify(&plain, &stored).unwrap_or(false))
            .await
            .unwrap_or(false);

        if !valid {
            anti_timing_delay().await;
            return Ok(false);
        }

        let hash = Self::hash_password(password).await?;
        let keep = keep_refresh_token.map(|token| Self::hash_token(state, token)).unwrap_or_default();

        let mut tx = state.db.pool().begin().await?;
        UserRepository::update_password(&mut tx, user_id, &hash).await?;
        SessionRepository::revoke_others(&mut tx, user_id, &keep).await?;
        tx.commit().await?;

        Ok(true)
    }

    /// Envoie une invitation : un lien pour choisir son premier mot de passe.
    pub async fn invite(state: &AppState, user_id: &str, username: &str, email: &str) -> AppResult<()> {
        let token = Crypto::random_token(48);

        let mut tx = state.db.pool().begin().await?;
        UserTokenRepository::invalidate_for_user(&mut tx, user_id, INVITATION).await?;
        UserTokenRepository::insert(
            &mut tx,
            user_id,
            INVITATION,
            &Self::hash_token(state, &token),
            &sql_datetime_in(INVITATION_HOURS * 3600),
        )
        .await?;
        tx.commit().await?;

        let link = format!("{}/auth/reset?token={token}&invite=1", Self::public_url(state).await?);
        let body = format!(
            "Bonjour {username},\n\n\
             Un compte vous a été créé sur {{server}}. Ouvrez ce lien pour choisir votre mot de passe :\n\n\
             {link}\n\nIl fonctionne une seule fois, pendant {INVITATION_HOURS} heures.\n"
        );

        Self::send_mail(state, email.to_owned(), "Invitation", body, &link).await
    }

    /// Hache un mot de passe (Argon2, hors du runtime async).
    pub async fn hash_password(password: &str) -> AppResult<String> {
        let plain = password.to_owned();

        tokio::task::spawn_blocking(move || Password::hash(&plain))
            .await
            .map_err(|e| AppError::internal(e, "Enregistrement du mot de passe impossible"))?
            .map_err(|e| AppError::internal(e, "Enregistrement du mot de passe impossible"))
    }

    // ─── Interne ───

    /// Le JWT d'un compte : son UUID (`user_uuid`), son nom et ses rôles.
    async fn access_token(state: &AppState, user_id: &str, username: &str) -> AppResult<String> {
        let roles = Self::roles(state, user_id).await?;

        JwtManager::new(&state.config.jwt_secret, state.config.jwt_expiration)
            .generate_full(user_id, username, roles, None, Some(user_id.to_owned()), None)
            .map_err(|e| AppError::internal(e, "Ouverture de session impossible"))
    }

    /// Les rôles Karbon d'un compte : le code `admin` de la table `roles`
    /// devient `ROLE_ADMIN`. Tout compte est au moins `ROLE_USER`.
    async fn roles(state: &AppState, user_id: &str) -> AppResult<Vec<String>> {
        let mut roles: Vec<String> = RoleRepository::codes_for_user(state, user_id)
            .await?
            .iter()
            .map(|code| role_name(code))
            .collect();

        if roles.is_empty() {
            roles.push("ROLE_USER".to_string());
        }

        Ok(roles)
    }

    /// Empreinte d'un jeton, à clé (le secret JWT) : les empreintes de la base
    /// ne se recalculent pas sans lui.
    pub fn hash_token(state: &AppState, token: &str) -> String {
        Crypto::hash_token_keyed(token, state.config.jwt_secret.as_bytes())
    }

    /// L'historique ne doit jamais faire échouer une connexion.
    async fn trace(
        state: &AppState,
        user_id: Option<&str>,
        login: &str,
        status: &str,
        reason: Option<&str>,
        client: &ClientInfo,
    ) {
        if let Err(e) = LoginHistoryRepository::insert(state, user_id, login, status, reason, client).await {
            warn!("Historique de connexion non enregistré : {}", e);
        }
    }

    /// L'adresse publique de l'interface, pour les liens des emails.
    async fn public_url(state: &AppState) -> AppResult<String> {
        let settings = MailService::settings(state).await?;
        Ok(MailService::public_url(state, &settings))
    }

    /// Envoie un email contenant un lien, en arrière-plan : la réponse ne doit
    /// pas prendre plus de temps pour un email qui a un compte que pour un
    /// autre. `{server}` dans le corps devient le nom du serveur. Sans SMTP en
    /// développement, le lien part dans le log pour qu'on puisse tester.
    async fn send_mail(state: &AppState, email: String, subject: &str, body: String, link: &str) -> AppResult<()> {
        let settings = MailService::settings(state).await?;

        if !settings.is_configured() {
            if state.config.is_development() {
                warn!("Email non configuré — lien « {subject} » pour {email} : {link}");
            } else {
                error!("Email « {subject} » demandé mais l'envoi d'emails n'est pas configuré : rien n'est parti");
            }
            return Ok(());
        }

        let mailer = MailService::mailer(state, &settings)?;
        let server_name = SettingsRepository::get(state.db.pool(), SettingsRepository::SERVER_NAME)
            .await?
            .unwrap_or_else(|| "RustMusic".to_string());
        let subject = format!("{server_name} — {subject}");
        let body = body.replace("{server}", &server_name);

        tokio::spawn(async move {
            if let Err(e) = mailer.send_text(&email, &subject, &body).await {
                error!("Email « {subject} » non envoyé : {}", e);
            }
        });

        Ok(())
    }
}

/// Nom de rôle Karbon d'un code de rôle : `admin` → `ROLE_ADMIN`.
pub fn role_name(code: &str) -> String {
    format!("ROLE_{}", code.to_uppercase())
}

/// Date SQL (UTC, format de `CURRENT_TIMESTAMP`) dans `seconds` secondes.
pub(super) fn sql_datetime_in(seconds: i64) -> String {
    sql_datetime(Utc::now() + Duration::seconds(seconds))
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::auth::TwoFactorService;
    use crate::test_support::TestServer;

    fn client() -> ClientInfo {
        ClientInfo { ip: Some("192.0.2.10".into()), ..Default::default() }
    }

    async fn history(state: &AppState) -> Vec<(Option<String>, String)> {
        sqlx::query_as("SELECT user_id, status FROM user_login_history ORDER BY created_at, rowid")
            .fetch_all(state.db.pool())
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn login_issues_a_jwt_with_roles_and_a_device_session() {
        let server = TestServer::with_admin().await;
        let state = &server.state;

        for login in ["david", "david@exemple.com"] {
            let LoginOutcome::Success(session) =
                AuthService::login(&state, login, "Corr3ct-Horse!", &client()).await.unwrap()
            else {
                panic!("connexion refusée pour {login}");
            };

            let claims = JwtManager::new(&state.config.jwt_secret, 60).verify(&session.access_token).unwrap();
            assert_eq!(claims.user_uuid.as_deref(), Some("user-1"));
            assert_eq!(claims.username, "david");
            assert_eq!(claims.roles, vec!["ROLE_ADMIN".to_string()]);

            let hash = AuthService::hash_token(&state, &session.refresh_token);
            assert!(SessionRepository::find_active(&state, &hash).await.unwrap().is_some());
        }

        let ip: Option<String> = sqlx::query_scalar("SELECT ip_address FROM user_device_sessions LIMIT 1")
            .fetch_one(state.db.pool())
            .await
            .unwrap();
        assert_eq!(ip.as_deref(), Some("192.0.2.10"));

        server.cleanup().await;
    }

    #[tokio::test]
    async fn refresh_token_rotates_and_logout_revokes() {
        let server = TestServer::with_admin().await;
        let state = &server.state;

        let LoginOutcome::Success(first) = AuthService::login(&state, "david", "Corr3ct-Horse!", &client()).await.unwrap()
        else {
            panic!("connexion refusée");
        };

        let second = AuthService::renew_session(&state, &first.refresh_token, &client()).await.unwrap();
        assert_ne!(second.refresh_token, first.refresh_token);

        //L'ancien jeton a tourné : il ne vaut plus rien
        assert!(AuthService::renew_session(&state, &first.refresh_token, &client()).await.is_err());

        //Toujours une seule session (même appareil)
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM user_device_sessions")
            .fetch_one(state.db.pool())
            .await
            .unwrap();
        assert_eq!(count, 1);

        AuthService::logout(&state, &second.refresh_token).await.unwrap();
        assert!(AuthService::renew_session(&state, &second.refresh_token, &client()).await.is_err());

        server.cleanup().await;
    }

    #[tokio::test]
    async fn failures_are_traced_and_lock_the_account() {
        let server = TestServer::with_admin().await;
        let state = &server.state;

        let unknown = AuthService::login(&state, "personne", "Corr3ct-Horse!", &client()).await.unwrap();
        assert!(matches!(unknown, LoginOutcome::InvalidCredentials));

        for _ in 0..MAX_FAILED_LOGINS {
            let outcome = AuthService::login(&state, "david", "mauvais-mdp", &client()).await.unwrap();
            assert!(matches!(outcome, LoginOutcome::InvalidCredentials));
        }

        //Même le bon mot de passe est refusé pendant le verrouillage
        let outcome = AuthService::login(&state, "david", "Corr3ct-Horse!", &client()).await.unwrap();
        assert!(matches!(outcome, LoginOutcome::Locked));

        let history = history(&state).await;
        assert_eq!(history.len(), 7);
        assert_eq!(history[0], (None, status::FAILED.to_string()));
        assert_eq!(history[6], (Some("user-1".to_string()), status::BLOCKED.to_string()));

        server.cleanup().await;
    }

    #[tokio::test]
    async fn two_factor_login_needs_the_code_then_a_recovery_code_works_once() {
        let server = TestServer::with_admin().await;
        let state = &server.state;

        let setup = TwoFactorService::setup(&state, "user-1", "david").await.unwrap();
        assert!(setup.qr_svg.starts_with("<?xml") || setup.qr_svg.contains("<svg"));

        let secret = crate::security::totp::base32_decode(&setup.secret).unwrap();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        let codes = TwoFactorService::enable(&state, "user-1", &crate::security::totp::code_for(&secret, now))
            .await
            .unwrap()
            .expect("activation refusée");
        assert_eq!(codes.len(), 10);

        let LoginOutcome::TwoFactorRequired { challenge } =
            AuthService::login(&state, "david", "Corr3ct-Horse!", &client()).await.unwrap()
        else {
            panic!("le code aurait dû être demandé");
        };

        assert!(AuthService::complete_two_factor(&state, &challenge, "000000", &client()).await.unwrap().is_none());
        let session = AuthService::complete_two_factor(&state, &challenge, &codes[0].to_lowercase(), &client())
            .await
            .unwrap();
        assert!(session.is_some());

        //Défi clos, code de secours consommé
        assert!(AuthService::complete_two_factor(&state, &challenge, &codes[1], &client()).await.unwrap().is_none());
        assert_eq!(TwoFactorService::status(&state, "user-1").await.unwrap().recovery_codes_left, 9);

        server.cleanup().await;
    }

    #[tokio::test]
    async fn password_reset_link_works_once_and_closes_sessions() {
        let server = TestServer::with_admin().await;
        let state = &server.state;

        let LoginOutcome::Success(session) = AuthService::login(&state, "david", "Corr3ct-Horse!", &client()).await.unwrap()
        else {
            panic!("connexion refusée");
        };

        //Pas de SMTP configuré : le lien part dans le log, le jeton est en base
        AuthService::request_password_reset(&state, "DAVID@exemple.com").await.unwrap();

        //Le jeton en clair n'existe que dans l'email : on en pose un connu
        let mut tx = state.db.pool().begin().await.unwrap();
        UserTokenRepository::invalidate_for_user(&mut tx, "user-1", PASSWORD_RESET).await.unwrap();
        let hash = AuthService::hash_token(&state, "jeton-de-test");
        UserTokenRepository::insert(&mut tx, "user-1", PASSWORD_RESET, &hash, &sql_datetime_in(600)).await.unwrap();
        tx.commit().await.unwrap();

        assert!(AuthService::reset_password(&state, "jeton-de-test", "N0uveau-Mdp!").await.unwrap());
        assert!(!AuthService::reset_password(&state, "jeton-de-test", "Encore-Un!").await.unwrap());
        assert!(!AuthService::reset_password(&state, "inconnu", "Encore-Un!").await.unwrap());

        //Les sessions d'avant sont fermées, le nouveau mot de passe fonctionne
        assert!(AuthService::renew_session(&state, &session.refresh_token, &client()).await.is_err());
        let outcome = AuthService::login(&state, "david", "N0uveau-Mdp!", &client()).await.unwrap();
        assert!(matches!(outcome, LoginOutcome::Success(_)));

        server.cleanup().await;
    }
}
