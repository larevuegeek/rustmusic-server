use sha2::{Digest, Sha256};

/// Empreinte SHA-256 hexadécimale — ce qui part en base à la place du jeton.
pub fn sha256_hex(value: &str) -> String {
    let digest = Sha256::digest(value.as_bytes());

    digest.iter().map(|b| format!("{b:02x}")).collect()
}