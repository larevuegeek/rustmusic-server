//! Place libre sur le disque d'un dossier (affichée dans l'administration du cache).

use std::path::Path;

/// Octets disponibles pour le serveur sur le volume de `dir` ; `None` si inconnu.
#[cfg(windows)]
pub fn free_bytes(dir: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let mut available = 0u64;
    // SAFETY : chaîne terminée par un zéro, pointeurs vers des u64 locaux (ou nuls).
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut available, std::ptr::null_mut(), std::ptr::null_mut()) };
    (ok != 0).then_some(available)
}

/// Octets disponibles pour le serveur sur le volume de `dir` (`df -Pk`) ; `None` si inconnu.
#[cfg(not(windows))]
pub fn free_bytes(dir: &Path) -> Option<u64> {
    let output = std::process::Command::new("df").arg("-Pk").arg(dir).output().ok()?;
    if !output.status.success() {
        return None;
    }
    parse_df(&String::from_utf8_lossy(&output.stdout))
}

/// La colonne « Available » (en Kio) de la sortie POSIX de `df -Pk`.
#[cfg_attr(windows, allow(dead_code))]
fn parse_df(output: &str) -> Option<u64> {
    let line = output.lines().nth(1)?;
    let kib: u64 = line.split_whitespace().nth(3)?.parse().ok()?;
    Some(kib * 1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_posix_df_output() {
        let output = "Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/sda1 100 40 60 40% /\n";
        assert_eq!(parse_df(output), Some(60 * 1024));
        assert_eq!(parse_df("rien"), None);
    }

    #[test]
    fn the_temp_dir_has_some_room() {
        assert!(free_bytes(&std::env::temp_dir()).is_some_and(|free| free > 0));
    }
}
