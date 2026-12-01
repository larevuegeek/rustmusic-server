//! Codes à usage unique basés sur le temps (TOTP, RFC 6238) : ceux des
//! applications d'authentification (Aegis, Google Authenticator, 1Password…).
//!
//! Paramètres standard, ceux que toutes les applications comprennent :
//! HMAC-SHA1, pas de 30 secondes, 6 chiffres. Un code du pas précédent ou
//! suivant est accepté, pour une horloge de téléphone un peu décalée.

use hmac::{Hmac, KeyInit, Mac};
use rand::RngExt;
use sha1::Sha1;

const STEP_SECONDS: u64 = 30;
const DIGITS: u32 = 6;
const BASE32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// Un nouveau secret : 160 bits d'aléa, la taille recommandée pour SHA-1.
pub fn generate_secret() -> Vec<u8> {
    let mut secret = vec![0u8; 20];
    rand::rng().fill(&mut secret[..]);
    secret
}

/// Le code d'un pas de temps donné.
fn code_at(secret: &[u8], step: u64) -> u32 {
    let mut mac = Hmac::<Sha1>::new_from_slice(secret).expect("HMAC accepte toute longueur de clé");
    mac.update(&step.to_be_bytes());
    let hash = mac.finalize().into_bytes();

    //Troncature dynamique (RFC 4226, §5.3)
    let offset = (hash[hash.len() - 1] & 0x0f) as usize;
    let binary = u32::from_be_bytes([hash[offset] & 0x7f, hash[offset + 1], hash[offset + 2], hash[offset + 3]]);

    binary % 10u32.pow(DIGITS)
}

/// Le code courant, comme l'afficherait l'application (tests).
#[cfg(test)]
pub fn code_for(secret: &[u8], unix_seconds: u64) -> String {
    format!("{:06}", code_at(secret, unix_seconds / STEP_SECONDS))
}

/// Vérifie un code saisi à l'instant `unix_seconds`, à un pas près.
pub fn verify(secret: &[u8], code: &str, unix_seconds: u64) -> bool {
    let code = code.trim().replace(' ', "");

    if code.len() != DIGITS as usize || !code.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }

    let Ok(value) = code.parse::<u32>() else {
        return false;
    };

    let step = unix_seconds / STEP_SECONDS;

    [step.saturating_sub(1), step, step + 1]
        .iter()
        .any(|&candidate| code_at(secret, candidate) == value)
}

/// Encodage base32 sans remplissage : la forme du secret saisie à la main
/// ou portée par le QR code.
pub fn base32_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(5) * 8);
    let (mut buffer, mut bits) = (0u32, 0u32);

    for &byte in bytes {
        buffer = (buffer << 8) | byte as u32;
        bits += 8;

        while bits >= 5 {
            bits -= 5;
            out.push(BASE32[((buffer >> bits) & 0x1f) as usize] as char);
        }
    }

    if bits > 0 {
        out.push(BASE32[((buffer << (5 - bits)) & 0x1f) as usize] as char);
    }

    out
}

/// Décodage base32 (casse et espaces ignorés) ; `None` si invalide.
pub fn base32_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut buffer, mut bits) = (0u32, 0u32);

    for c in text.chars().filter(|c| !c.is_whitespace() && *c != '=') {
        let value = BASE32.iter().position(|&b| b as char == c.to_ascii_uppercase())? as u32;
        buffer = (buffer << 5) | value;
        bits += 5;

        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }

    Some(out)
}

/// L'URI `otpauth://` que lit l'application d'authentification.
pub fn otpauth_uri(issuer: &str, account: &str, secret_base32: &str) -> String {
    let encode = |value: &str| -> String {
        value
            .bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (b as char).to_string(),
                _ => format!("%{b:02X}"),
            })
            .collect()
    };

    format!(
        "otpauth://totp/{}:{}?secret={secret_base32}&issuer={}&algorithm=SHA1&digits={DIGITS}&period={STEP_SECONDS}",
        encode(issuer),
        encode(account),
        encode(issuer)
    )
}

/// Le QR code de l'URI, en SVG (affiché tel quel par l'interface).
pub fn qr_svg(uri: &str) -> Option<String> {
    let code = qrcode::QrCode::new(uri.as_bytes()).ok()?;

    Some(
        code.render::<qrcode::render::svg::Color>()
            .min_dimensions(200, 200)
            .quiet_zone(true)
            .build(),
    )
}


#[cfg(test)]
mod tests {
    use super::*;

    /// Vecteurs de la RFC 6238 (annexe B), SHA-1, ramenés à 6 chiffres.
    #[test]
    fn matches_rfc_6238_vectors() {
        let secret = b"12345678901234567890";

        assert_eq!(code_at(secret, 59 / 30), 287_082);
        assert_eq!(code_at(secret, 1_111_111_109 / 30), 81_804);
        assert_eq!(code_at(secret, 1_234_567_890 / 30), 5_924);
        assert!(verify(secret, "287082", 59));
        assert!(verify(secret, "081804", 1_111_111_109));
    }

    #[test]
    fn accepts_one_step_of_drift_only() {
        let secret = b"12345678901234567890";
        let code = format!("{:06}", code_at(secret, 1000));

        assert!(verify(secret, &code, 1000 * 30 + 31));
        assert!(!verify(secret, &code, 1000 * 30 + 90));
        assert!(!verify(secret, "12345", 0));
        assert!(!verify(secret, "abcdef", 0));
    }

    #[test]
    fn base32_round_trips() {
        let secret = generate_secret();
        assert_eq!(base32_decode(&base32_encode(&secret)).unwrap(), secret);
        assert_eq!(base32_encode(b"foobar"), "MZXW6YTBOI");
        assert!(base32_decode("not base32!").is_none());
    }
}
