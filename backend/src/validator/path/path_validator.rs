//! Prédicats de validation sur les chemins du système de fichiers.

use std::path::Path;

/// Le chemin existe et est un dossier.
pub fn validate_is_dir(value: &str) -> bool {
    Path::new(value).is_dir()
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_dir_accepts_real_directories_only() {
        let temp = std::env::temp_dir();

        assert!(validate_is_dir(temp.to_str().unwrap()));
        assert!(!validate_is_dir("Z:/dossier/qui/n-existe/pas"));
        assert!(!validate_is_dir(""));
    }
}
