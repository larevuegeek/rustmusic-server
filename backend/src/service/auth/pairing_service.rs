//! Appairage d'une application RustMusic (Desktop, mobile) sans rien taper.
//!
//! Depuis l'interface web, une session ouverte demande un code d'appairage : un code
//! court (10 caractères, lisibles et sans ambiguïté : ni 0/O, ni 1/I) valable quelques
//! minutes, une seule fois. L'interface l'affiche en clair (à saisir dans le Desktop) et
//! dans un QR code avec l'adresse du serveur (à scanner avec le téléphone) :
//!
//!   rustmusic://pair?url=<adresse du serveur>&id=<identifiant du serveur>&code=<code>
//!
//! L'application l'échange contre une session d'appareil, comme une connexion.
//! Seule l'empreinte du code est en base (`user_tokens`, type `pairing`).

use karbon::error::AppResult;
use karbon::http::AppState;

use crate::repository::user_token::{PAIRING, TokenState, UserTokenRepository};
use crate::request::client::ClientInfo;
use crate::service::auth::{AuthService, Session};
use super::auth_service::sql_datetime_in;

/// Durée de validité d'un code d'appairage.
pub const PAIRING_MINUTES: i64 = 5;

/// Lettres et chiffres sans ambiguïté à l'écran : 32 symboles, 5 bits chacun.
const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const CODE_LENGTH: usize = 10;

/// Un code d'appairage ouvert.
pub struct Pairing {
    /// Identifiant du code, pour suivre l'appairage depuis l'interface.
    pub id: String,
    /// Le code, en clair : n'existe qu'ici et chez l'utilisateur.
    pub code: String,
    /// Secondes avant expiration.
    pub expires_in: i64,
}

pub struct PairingService;

impl PairingService {
    /// Ouvre un code d'appairage pour le compte connecté.
    pub async fn open(state: &AppState, user_id: &str) -> AppResult<Pairing> {
        let code = new_code();
        let mut conn = state.db.pool().acquire().await?;
        let id = UserTokenRepository::insert(
            &mut conn,
            user_id,
            PAIRING,
            &AuthService::hash_token(state, &code),
            &sql_datetime_in(PAIRING_MINUTES * 60),
        )
        .await?;
        Ok(Pairing { id, code, expires_in: PAIRING_MINUTES * 60 })
    }

    /// Échange un code contre une session d'appareil ; `None` si le code est inconnu,
    /// expiré, déjà utilisé, ou que le compte a été désactivé entre-temps.
    pub async fn claim(state: &AppState, code: &str, client: &ClientInfo) -> AppResult<Option<Session>> {
        let code = normalize(code);
        if code.len() != CODE_LENGTH {
            return Ok(None);
        }
        let hash = AuthService::hash_token(state, &code);
        let Some(user_id) = UserTokenRepository::consume(state, &hash, PAIRING).await? else {
            return Ok(None);
        };
        AuthService::open_paired_session(state, &user_id, client).await
    }

    /// Où en est un code du compte ; `None` s'il n'est pas à lui.
    pub async fn status(state: &AppState, id: &str, user_id: &str) -> AppResult<Option<TokenState>> {
        Ok(UserTokenRepository::state_for_user(state, id, user_id, PAIRING).await?)
    }
}

/// Un code tiré au hasard (générateur cryptographique) : 50 bits.
fn new_code() -> String {
    let bytes: [u8; CODE_LENGTH] = rand::random();
    // 256 est un multiple de 32 : chaque symbole est équiprobable.
    bytes.iter().map(|b| ALPHABET[usize::from(b % 32)] as char).collect()
}

/// Le code saisi : majuscules, sans espaces ni tirets (« abcde-fghjk » vaut « ABCDEFGHJK »).
pub fn normalize(input: &str) -> String {
    input.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_uppercase()).collect()
}

/// Le code mis en forme pour l'affichage : « ABCDE-FGHJK ».
pub fn display(code: &str) -> String {
    let (left, right) = code.split_at(code.len() / 2);
    format!("{left}-{right}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_use_the_unambiguous_alphabet() {
        for _ in 0..200 {
            let code = new_code();
            assert_eq!(code.len(), CODE_LENGTH);
            assert!(code.bytes().all(|b| ALPHABET.contains(&b)), "{code}");
            assert!(!code.contains(['0', '1', 'I', 'O']));
        }
    }

    #[test]
    fn a_typed_code_is_normalized() {
        assert_eq!(normalize(" abcde-fghjk "), "ABCDEFGHJK");
        assert_eq!(display("ABCDEFGHJK"), "ABCDE-FGHJK");
    }

    use crate::repository::session::SessionRepository;
    use crate::test_support::TestServer;

    fn app() -> ClientInfo {
        ClientInfo { ip: Some("192.0.2.20".into()), ..Default::default() }
    }

    async fn expire(server: &TestServer, id: &str) {
        sqlx::query("UPDATE user_tokens SET expires_at = '2000-01-01 00:00:00' WHERE id = ?")
            .bind(id)
            .execute(server.state.db.pool())
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn a_code_is_exchanged_once_for_a_device_session() {
        let server = TestServer::with_admin().await;
        let state = &server.state;

        let pairing = PairingService::open(state, "user-1").await.unwrap();
        assert_eq!(pairing.expires_in, PAIRING_MINUTES * 60);
        assert!(matches!(PairingService::status(state, &pairing.id, "user-1").await.unwrap(), Some(TokenState::Pending)));

        // Saisi comme l'interface l'affiche, en minuscules : il passe.
        let typed = display(&pairing.code).to_lowercase();
        let session = PairingService::claim(state, &typed, &app()).await.unwrap().expect("session d'appareil");
        let hash = AuthService::hash_token(state, &session.refresh_token);
        assert!(SessionRepository::find_active(state, &hash).await.unwrap().is_some());
        assert!(matches!(PairingService::status(state, &pairing.id, "user-1").await.unwrap(), Some(TokenState::Used)));

        // Une seule fois.
        assert!(PairingService::claim(state, &pairing.code, &app()).await.unwrap().is_none());

        server.cleanup().await;
    }

    #[tokio::test]
    async fn expired_foreign_or_malformed_codes_open_nothing() {
        let server = TestServer::with_admin().await;
        server.add_user("user-2", "alice", "alice@exemple.com", None).await;
        let state = &server.state;

        let pairing = PairingService::open(state, "user-1").await.unwrap();
        // Un autre compte ne suit pas l'appairage d'autrui.
        assert!(PairingService::status(state, &pairing.id, "user-2").await.unwrap().is_none());

        expire(&server, &pairing.id).await;
        assert!(matches!(PairingService::status(state, &pairing.id, "user-1").await.unwrap(), Some(TokenState::Expired)));
        assert!(PairingService::claim(state, &pairing.code, &app()).await.unwrap().is_none());

        assert!(PairingService::claim(state, "ABC", &app()).await.unwrap().is_none());
        assert!(PairingService::claim(state, "ABCDEFGHJK", &app()).await.unwrap().is_none());

        server.cleanup().await;
    }

    #[tokio::test]
    async fn a_disabled_account_cannot_pair() {
        let server = TestServer::with_admin().await;
        let state = &server.state;

        let pairing = PairingService::open(state, "user-1").await.unwrap();
        sqlx::query("UPDATE users SET is_active = 0 WHERE id = 'user-1'").execute(state.db.pool()).await.unwrap();
        assert!(PairingService::claim(state, &pairing.code, &app()).await.unwrap().is_none());

        server.cleanup().await;
    }
}
