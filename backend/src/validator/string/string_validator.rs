//! Prédicats de validation sur les chaînes.
//!
//! Chaque fonction répond vrai/faux — le message d'erreur appartient au
//! contrôleur :
//!
//! ```ignore
//! if !string::validate_length(server_name, 2, 64) {
//!     errors.insert("server_name".into(), "Doit faire entre 2 et 64 caractères.".into());
//! }
//! ```
//!
//! Les longueurs comptent des caractères (`chars().count()`), pas des
//! octets : "héllo" fait 5 caractères, pas 6.

/// Non vide (les espaces seuls comptent comme vide).
pub fn validate_not_blank(value: &str) -> bool {
    !value.trim().is_empty()
}

/// Longueur comprise entre `min` et `max` inclus.
pub fn validate_length(value: &str, min: usize, max: usize) -> bool {
    let len = value.chars().count();

    len >= min && len <= max
}

/// Longueur maximale — garde-fou d'usage général avant insertion en base.
pub fn validate_max_length(value: &str, max: usize) -> bool {
    value.chars().count() <= max
}

/// Identifiant technique : minuscules ASCII, chiffres et `_`, de 1 à `max`
/// caractères (clés de préférences…).
pub fn validate_key(value: &str, max: usize) -> bool {
    (1..=max).contains(&value.len()) && value.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Aucun caractère de contrôle (retours à la ligne, tabulations, NUL…).
///
/// À appliquer aux textes libres destinés à l'affichage : nom du serveur,
/// nom de bibliothèque, etc.
pub fn validate_no_control_chars(value: &str) -> bool {
    !value.chars().any(char::is_control)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn not_blank_rejects_whitespace_only() {
        assert!(!validate_not_blank(""));
        assert!(!validate_not_blank("   "));
        assert!(validate_not_blank("ok"));
    }

    #[test]
    fn length_counts_chars_not_bytes() {
        assert!(validate_length("héllo", 5, 5));
        assert!(!validate_length("ab", 3, 10));
        assert!(!validate_length("abcdefghijk", 3, 10));
    }

    #[test]
    fn no_control_chars_rejects_newlines() {
        assert!(validate_no_control_chars("Mon Serveur"));
        assert!(!validate_no_control_chars("Mon\nServeur"));
        assert!(!validate_no_control_chars("Mon\0Serveur"));
    }
}
