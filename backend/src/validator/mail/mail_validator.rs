//! Prédicats de validation des réglages d'envoi d'emails.

use crate::validator::user::validate_email;

/// Expéditeur : une adresse seule (`musique@exemple.com`) ou avec un nom
/// affiché (`RustMusic <musique@exemple.com>`).
pub fn validate_mailbox(value: &str) -> bool {
    let address = match (value.rfind('<'), value.strip_suffix('>')) {
        (Some(start), Some(inner)) => &inner[start + 1..],
        (None, None) => value,
        _ => return false,
    };

    validate_email(address.trim()) && !value.chars().any(char::is_control)
}

/// Serveur SMTP : un nom d'hôte ou une IP, sans schéma ni port ni espace.
pub fn validate_host(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 253
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'))
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mailbox_accepts_address_with_or_without_name() {
        assert!(validate_mailbox("musique@exemple.com"));
        assert!(validate_mailbox("RustMusic <musique@exemple.com>"));
        assert!(!validate_mailbox("RustMusic <pas-une-adresse>"));
        assert!(!validate_mailbox("RustMusic musique@exemple.com>"));
        assert!(!validate_mailbox("a@b.com\r\nBcc: x@y.com"));
    }

    #[test]
    fn host_rejects_urls_and_spaces() {
        assert!(validate_host("smtp.exemple.com"));
        assert!(validate_host("192.168.1.10"));
        assert!(!validate_host("smtp://smtp.exemple.com"));
        assert!(!validate_host("smtp exemple"));
        assert!(!validate_host(""));
    }
}
