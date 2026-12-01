//! Prédicats de validation des réglages du cache des conversions (les messages sont
//! dans le contrôleur).

use std::path::Path;

/// Taille maximale admise pour le cache : 64 Tio.
pub const MAX_CACHE_BYTES: u64 = 64 * 1024 * 1024 * 1024 * 1024;

/// Conversions simultanées admises.
pub const MAX_PARALLEL: usize = 64;

/// Un chemin absolu (vide : le dossier par défaut).
pub fn validate_cache_dir(value: &str) -> bool {
    let value = value.trim();
    value.is_empty() || Path::new(value).is_absolute()
}

/// Le dossier existe (créé au besoin) et le serveur peut y écrire.
pub fn validate_writable_dir(value: &str) -> bool {
    let dir = Path::new(value.trim());
    if std::fs::create_dir_all(dir).is_err() || !dir.is_dir() {
        return false;
    }
    let probe = dir.join(format!(".rustmusic-write-test-{}", uuid::Uuid::new_v4().simple()));
    let written = std::fs::write(&probe, b"ok").is_ok();
    let _ = std::fs::remove_file(&probe);
    written
}

/// Taille maximale du cache, en octets (0 : cache coupé).
pub fn validate_cache_size(value: u64) -> bool {
    value <= MAX_CACHE_BYTES
}

/// Nombre de conversions simultanées.
pub fn validate_max_parallel(value: usize) -> bool {
    (1..=MAX_PARALLEL).contains(&value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_must_be_absolute_or_empty() {
        assert!(validate_cache_dir(""));
        assert!(validate_cache_dir("   "));
        assert!(validate_cache_dir(&std::env::temp_dir().display().to_string()));
        assert!(!validate_cache_dir("cache/conversions"));
        assert!(!validate_cache_dir("../cache"));
    }

    #[test]
    fn the_folder_is_created_and_must_be_writable() {
        let dir = std::env::temp_dir().join(format!("rustmusic-validate-{}", uuid::Uuid::new_v4())).join("sous-dossier");
        assert!(validate_writable_dir(&dir.display().to_string()));
        assert!(dir.is_dir());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "le fichier d'essai est effacé");
        std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();

        // Un fichier n'est pas un dossier.
        let file = std::env::temp_dir().join(format!("rustmusic-validate-{}.txt", uuid::Uuid::new_v4()));
        std::fs::write(&file, b"x").unwrap();
        assert!(!validate_writable_dir(&file.display().to_string()));
        std::fs::remove_file(&file).unwrap();
    }

    #[test]
    fn sizes_and_parallelism_have_bounds() {
        assert!(validate_cache_size(0));
        assert!(validate_cache_size(10 * 1024 * 1024 * 1024));
        assert!(!validate_cache_size(MAX_CACHE_BYTES + 1));
        assert!(validate_max_parallel(1));
        assert!(validate_max_parallel(MAX_PARALLEL));
        assert!(!validate_max_parallel(0));
        assert!(!validate_max_parallel(MAX_PARALLEL + 1));
    }
}
