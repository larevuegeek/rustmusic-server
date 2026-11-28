//! Prédicats de validation liés aux comptes utilisateurs.
//!
//! Les règles reflètent celles du frontend (wizard d'installation) : le
//! client valide pour l'UX, le serveur re-valide pour la sécurité.

/// Nom d'utilisateur : 3 à 64 caractères, `[a-zA-Z0-9_-]`.
pub fn validate_username(value: &str) -> bool {
    let len = value.chars().count();

    if len < 3 || len > 64 {
        return false;
    }

    value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Email : contrôle structurel minimal (`local@domaine.tld`).
///
/// Pas de regex exhaustive — la seule preuve de validité d'un email reste
/// l'envoi d'un message. On refuse juste ce qui est manifestement cassé.
pub fn validate_email(value: &str) -> bool {
    if value.len() > 255 || value.chars().any(char::is_whitespace) {
        return false;
    }

    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };

    if local.is_empty() || domain.is_empty() || domain.contains('@') {
        return false;
    }

    // Le domaine doit contenir un point qui sépare deux parties non vides.
    domain
        .split_once('.')
        .is_some_and(|(head, tail)| !head.is_empty() && !tail.is_empty())
}

/// Mot de passe : 8 à 128 caractères.
///
/// Jamais de trim : des espaces en bord de mot de passe sont un choix de
/// l'utilisateur. La borne haute est un garde-fou : hacher une entrée
/// arbitrairement longue avec Argon2 est un vecteur de déni de service.
pub fn validate_password(value: &str) -> bool {
    let len = value.chars().count();

    len >= 8 && len <= 128
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn username_enforces_charset_and_length() {
        assert!(validate_username("admin"));
        assert!(validate_username("user_2-a"));
        assert!(!validate_username("ab"));
        assert!(!validate_username("café"));
        assert!(!validate_username("with space"));
    }

    #[test]
    fn email_rejects_obviously_broken() {
        assert!(validate_email("vous@exemple.com"));
        assert!(!validate_email("sans-arobase"));
        assert!(!validate_email("@exemple.com"));
        assert!(!validate_email("vous@"));
        assert!(!validate_email("vous@exemple"));
        assert!(!validate_email("vous@.com"));
        assert!(!validate_email("a@b@exemple.com"));
    }

    #[test]
    fn password_bounds() {
        assert!(validate_password("12345678"));
        assert!(!validate_password("court"));
        assert!(!validate_password(&"x".repeat(129)));
    }
}
