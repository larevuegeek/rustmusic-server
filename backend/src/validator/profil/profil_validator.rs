//! Prédicats de validation des profils d'écoute.

/// Les icônes d'avatar proposées (l'interface a les mêmes) ; aucune = l'initiale du nom.
pub const PROFIL_ICONS: [&str; 11] = [
    "casque", "vinyle", "note", "micro", "piano", "cassette", "enceinte", "onde", "radio", "etoile", "lune",
];

/// Icône d'avatar connue.
pub fn validate_profil_icon(value: &str) -> bool {
    PROFIL_ICONS.contains(&value)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_icons_are_accepted() {
        assert!(validate_profil_icon("casque"));
        assert!(validate_profil_icon("lune"));
        assert!(!validate_profil_icon("Casque"));
        assert!(!validate_profil_icon(""));
        assert!(!validate_profil_icon("../avatar"));
    }
}
