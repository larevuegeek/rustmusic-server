use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use argon2::password_hash::phc::{PasswordHash};
use argon2::Argon2;
use uuid::Uuid;

pub fn hash_password(plain: &str) -> Result<String, argon2::password_hash::Error> {
    let raw: [u8; 16] = *Uuid::new_v4().as_bytes();

    Ok(Argon2::default()
        .hash_password(plain.as_bytes())?
        .to_string())
}

pub fn verify_password(plain: &str, phc: &str) -> bool {
    PasswordHash::new(phc)
        .map(|parsed| {
            Argon2::default()
                .verify_password(plain.as_bytes(), &parsed)
                .is_ok()
        })
        .unwrap_or(false)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_then_verify_roundtrip() {
        let hash = hash_password("Corr3ct-Horse!").unwrap();

        assert!(hash.starts_with("$argon2id$"));
        assert!(verify_password("Corr3ct-Horse!", &hash));
        assert!(!verify_password("mauvais", &hash));
    }
}
