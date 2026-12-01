//! Double authentification TOTP : mise en place, activation, codes de
//! secours, et l'étape de connexion entre le mot de passe et le code.

use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{Duration, Utc};
use karbon::error::AppResult;
use karbon::http::AppState;
use karbon::security::{Crypto, Password, anti_timing_delay};

use crate::repository::settings::SettingsRepository;
use crate::repository::two_factor::TwoFactorRepository;
use crate::repository::user::UserRepository;
use crate::response::account::{TwoFactorSetupData, TwoFactorStatusData};
use crate::security::totp;
use crate::utils::date::sql_datetime::sql_datetime;

/// Codes de secours générés à l'activation.
const RECOVERY_CODES: usize = 10;

/// Durée laissée pour saisir le code après le mot de passe.
const CHALLENGE_MINUTES: i64 = 5;

pub struct TwoFactorService;

impl TwoFactorService {

    pub async fn status(state: &AppState, user_id: &str) -> AppResult<TwoFactorStatusData> {
        let enabled = Self::is_enabled(state, user_id).await?;
        let recovery_codes_left = if enabled {
            TwoFactorRepository::count_recovery_codes(state, user_id).await?
        } else {
            0
        };

        Ok(TwoFactorStatusData { enabled, recovery_codes_left })
    }

    pub async fn is_enabled(state: &AppState, user_id: &str) -> AppResult<bool> {
        Ok(TwoFactorRepository::find(state, user_id).await?.is_some_and(|tf| tf.is_enabled))
    }

    /// Génère un secret en attente : il ne protège rien tant qu'un premier
    /// code n'a pas prouvé que l'application l'a bien enregistré.
    pub async fn setup(state: &AppState, user_id: &str, username: &str) -> AppResult<TwoFactorSetupData> {
        let secret = totp::base32_encode(&totp::generate_secret());
        TwoFactorRepository::save_pending(state, user_id, &secret).await?;

        let issuer = SettingsRepository::get(state.db.pool(), SettingsRepository::SERVER_NAME)
            .await?
            .unwrap_or_else(|| "RustMusic".to_string());
        let uri = totp::otpauth_uri(&issuer, username, &secret);
        let qr_svg = totp::qr_svg(&uri).unwrap_or_default();

        Ok(TwoFactorSetupData { secret, uri, qr_svg })
    }

    /// Active avec un premier code. Rend les codes de secours, à montrer une
    /// seule fois ; `None` si le code est faux.
    pub async fn enable(state: &AppState, user_id: &str, code: &str) -> AppResult<Option<Vec<String>>> {
        let Some(pending) = TwoFactorRepository::find(state, user_id).await? else {
            return Ok(None);
        };

        if !Self::check_code(&pending.secret, code) {
            anti_timing_delay().await;
            return Ok(None);
        }

        let codes: Vec<String> = (0..RECOVERY_CODES).map(|_| recovery_code()).collect();
        let hashes: Vec<String> = codes.iter().map(|code| Self::hash(state, code)).collect();

        let mut tx = state.db.pool().begin().await?;
        TwoFactorRepository::enable(&mut tx, user_id).await?;
        TwoFactorRepository::replace_recovery_codes(&mut tx, user_id, &hashes).await?;
        tx.commit().await?;

        Ok(Some(codes))
    }

    /// Désactive, sur preuve du mot de passe. `false` s'il est faux.
    pub async fn disable(state: &AppState, user_id: &str, password: &str) -> AppResult<bool> {
        let Some(stored) = UserRepository::find_password_hash(state, user_id).await? else {
            return Ok(false);
        };

        let plain = password.to_owned();
        let valid = tokio::task::spawn_blocking(move || Password::verify(&plain, &stored).unwrap_or(false))
            .await
            .unwrap_or(false);

        if !valid {
            anti_timing_delay().await;
            return Ok(false);
        }

        let mut tx = state.db.pool().begin().await?;
        TwoFactorRepository::delete(&mut tx, user_id).await?;
        tx.commit().await?;

        Ok(true)
    }

    /// Ouvre l'étape « code » de la connexion. Rend le jeton du défi, que le
    /// client renvoie avec le code.
    pub async fn open_challenge(state: &AppState, user_id: &str) -> AppResult<String> {
        let challenge = Crypto::random_token(48);
        let expires_at = sql_datetime(Utc::now() + Duration::minutes(CHALLENGE_MINUTES));

        TwoFactorRepository::insert_challenge(state, user_id, &Self::hash(state, &challenge), &expires_at).await?;

        Ok(challenge)
    }

    /// Le compte d'un défi réussi : code TOTP ou code de secours. `None` si
    /// le défi est inconnu, expiré, épuisé, ou le code faux.
    pub async fn complete_challenge(state: &AppState, challenge: &str, code: &str) -> AppResult<Option<String>> {
        let challenge_hash = Self::hash(state, challenge);

        let Some(user_id) = TwoFactorRepository::attempt_challenge(state, &challenge_hash).await? else {
            anti_timing_delay().await;
            return Ok(None);
        };

        let Some(tf) = TwoFactorRepository::find(state, &user_id).await?.filter(|tf| tf.is_enabled) else {
            return Ok(None);
        };

        let valid = Self::check_code(&tf.secret, code)
            || TwoFactorRepository::consume_recovery_code(state, &user_id, &Self::hash(state, &normalize(code))).await?;

        if !valid {
            anti_timing_delay().await;
            return Ok(None);
        }

        TwoFactorRepository::close_challenge(state, &challenge_hash).await?;

        Ok(Some(user_id))
    }

    fn check_code(secret_base32: &str, code: &str) -> bool {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);

        totp::base32_decode(secret_base32).is_some_and(|secret| totp::verify(&secret, code, now))
    }

    /// Empreinte à clé (le secret JWT), comme pour les autres jetons.
    fn hash(state: &AppState, value: &str) -> String {
        Crypto::hash_token_keyed(value, state.config.jwt_secret.as_bytes())
    }
}

/// Un code de secours lisible : `ABCDE-12345`.
fn recovery_code() -> String {
    let raw = Crypto::random_code(10);
    format!("{}-{}", &raw[..5], &raw[5..])
}

/// Un code de secours tel que saisi : tirets, espaces et casse ignorés.
fn normalize(code: &str) -> String {
    let raw: String = code.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_uppercase();

    if raw.len() == 10 {
        format!("{}-{}", &raw[..5], &raw[5..])
    } else {
        raw
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_codes_are_typed_loosely() {
        let code = recovery_code();
        assert_eq!(code.len(), 11);
        assert_eq!(normalize(&code.to_lowercase().replace('-', " ")), code);
    }
}
