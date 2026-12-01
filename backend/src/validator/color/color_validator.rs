//! Prédicats de validation des couleurs.

/// Couleur hexadécimale `#rrggbb`.
pub fn validate_hex_color(value: &str) -> bool {
    value.len() == 7
        && value.starts_with('#')
        && value[1..].chars().all(|c| c.is_ascii_hexdigit())
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_color_is_hash_and_six_digits() {
        assert!(validate_hex_color("#22c55e"));
        assert!(validate_hex_color("#AABBCC"));
        assert!(!validate_hex_color("22c55e"));
        assert!(!validate_hex_color("#22c55"));
        assert!(!validate_hex_color("#22c55g"));
    }
}
