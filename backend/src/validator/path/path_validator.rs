//! Prédicats de validation sur les chemins du système de fichiers.

use std::path::Path;

/// Le chemin existe et est un dossier.
pub fn validate_is_dir(value: &str) -> bool {
    Path::new(value).is_dir()
}

/// Le chemin est sous l'un des dossiers `roots`, sans `..` pour en sortir.
/// Comparaison sur les composants : « D:/Musique2 » n'est pas sous « D:/Musique ».
pub fn validate_is_within(value: &str, roots: &[String]) -> bool {
    let path = Path::new(value);
    if path.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return false;
    }
    let normalize = |p: &str| p.replace('\\', "/").to_lowercase();
    let path = normalize(value);
    let path = Path::new(&path);

    roots.iter().any(|root| {
        let root = normalize(root);
        let root = root.trim_end_matches('/');
        !root.is_empty() && path.starts_with(root) && path != Path::new(root)
    })
}

/// Un simple nom de fichier (lettres, chiffres, `.`, `-`, `_`) portant cette
/// extension : ni dossier, ni `..`.
pub fn validate_file_name(value: &str, extension: &str) -> bool {
    !value.starts_with('.')
        && value.len() <= 128
        && value.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        && !value.contains("..")
        && value.strip_suffix(extension).is_some_and(|stem| stem.ends_with('.') && stem.len() > 1)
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

    #[test]
    fn is_within_stays_under_a_root() {
        let roots = vec!["D:/Musique".to_string()];

        assert!(validate_is_within("D:/Musique/Artiste/01.flac", &roots));
        assert!(validate_is_within("d:\\musique\\Artiste\\01.flac", &roots));
        assert!(!validate_is_within("D:/Musique2/01.flac", &roots));
        assert!(!validate_is_within("D:/Musique/../Windows/x.flac", &roots));
        assert!(!validate_is_within("D:/Musique", &roots));
        assert!(!validate_is_within("C:/autre.flac", &roots));
    }

    #[test]
    fn file_name_is_a_plain_name() {
        assert!(validate_file_name("rustmusic-20261130-101500.db", "db"));
        assert!(!validate_file_name("../server.db", "db"));
        assert!(!validate_file_name("a/b.db", "db"));
        assert!(!validate_file_name("a\\b.db", "db"));
        assert!(!validate_file_name("server.db.restore", "db"));
        assert!(!validate_file_name(".db", "db"));
    }
}
