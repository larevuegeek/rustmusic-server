//! Exploration du système de fichiers du serveur.
//!
//! Utilisé par le wizard d'installation, et réutilisable partout où il
//! faut choisir un dossier côté serveur (ajout d'une bibliothèque depuis
//! les réglages, etc.).

use std::path::Path;

use serde::Serialize;

/// Nature d'une entrée de l'explorateur — le frontend choisit l'icône.
/// Les natures de lecteur (fixe, amovible, réseau, CD) ne viennent que de Windows.
#[derive(Debug, Serialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum EntryKind {
    Dir,
    Fixed,
    Removable,
    Network,
    Cdrom,
}

/// Un sous-dossier listé par l'explorateur.
#[derive(Debug, Serialize)]
pub struct BrowseDirEntry {
    pub name: String,
    pub path: String,
    pub kind: EntryKind,
}

/// Résultat d'une exploration — miroir de `BrowseData` côté frontend
/// (`frontend/src/lib/types/request/install.ts`).
///
/// `path` est `None` sur la liste des lecteurs ; `parent` vaut `""` sur un
/// lecteur (`C:\`) pour signifier « remonter à la liste des lecteurs ».
#[derive(Debug, Serialize)]
pub struct BrowseData {
    pub path: Option<String>,
    pub parent: Option<String>,
    pub dirs: Vec<BrowseDirEntry>,
}

pub struct ExplorerService;

impl ExplorerService {
    /// La racine de l'explorateur : les lecteurs présents (Windows) ou `/`.
    pub fn list_roots() -> BrowseData {
        #[cfg(target_os = "windows")]
        {
            use windows_sys::Win32::Storage::FileSystem::GetLogicalDrives;

            let mask = unsafe { GetLogicalDrives() }; // bitmask, aucun accès disque

            let dirs = (0..26u32)
                .filter(|bit| mask & (1 << bit) != 0)
                .map(|bit| Self::drive_entry(format!("{}:\\", (b'A' + bit as u8) as char)))
                .collect();

            BrowseData { path: None, parent: None, dirs }
        }

        #[cfg(not(target_os = "windows"))]
        {
            Self::list_dir(Path::new("/"))
        }
    }

    /// Entrée d'un lecteur, comme dans l'explorateur Windows :
    /// « Data (D:) » via le label du volume, « \\NAS\musique (V:) » via le
    /// mapping réseau, sinon un libellé par type — et la nature du lecteur
    /// pour l'icône côté frontend.
    #[cfg(target_os = "windows")]
    fn drive_entry(root: String) -> BrowseDirEntry {
        use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
        use windows_sys::Win32::System::WindowsProgramming::{
            DRIVE_CDROM, DRIVE_FIXED, DRIVE_REMOTE, DRIVE_REMOVABLE,
        };

        let letter = root[..2].to_owned(); // "C:"
        let root_wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();

        //GetDriveTypeW ne touche pas le disque : sans risque de blocage
        let drive_type = unsafe { GetDriveTypeW(root_wide.as_ptr()) };

        let (name, kind) = match drive_type {
            DRIVE_FIXED => (
                match Self::volume_label(&root_wide) {
                    Some(label) => format!("{label} ({letter})"),
                    None => format!("Disque local ({letter})"),
                },
                EntryKind::Fixed,
            ),

            DRIVE_REMOVABLE => (
                match Self::volume_label(&root_wide) {
                    Some(label) => format!("{label} ({letter})"),
                    None => format!("Disque amovible ({letter})"),
                },
                EntryKind::Removable,
            ),

            //Jamais de GetVolumeInformationW sur un lecteur réseau (un
            //serveur éteint bloquerait plusieurs secondes) : le chemin
            //distant, lu dans la table locale des mappings, fait un
            //meilleur label de toute façon.
            DRIVE_REMOTE => (
                match Self::network_remote_path(&letter) {
                    Some(remote) => format!("{remote} ({letter})"),
                    None => root.clone(),
                },
                EntryKind::Network,
            ),

            DRIVE_CDROM => (format!("Lecteur CD ({letter})"), EntryKind::Cdrom),

            _ => (root.clone(), EntryKind::Fixed),
        };

        BrowseDirEntry { name, path: root, kind }
    }

    /// Chemin distant d'un lecteur mappé (`\\serveur\partage`), lu dans la
    /// table locale des connexions — aucun accès réseau.
    #[cfg(target_os = "windows")]
    fn network_remote_path(letter: &str) -> Option<String> {
        use windows_sys::Win32::NetworkManagement::WNet::WNetGetConnectionW;

        let local: Vec<u16> = letter.encode_utf16().chain(std::iter::once(0)).collect();
        let mut remote = [0u16; 1024];
        let mut len = remote.len() as u32;

        let status = unsafe {
            WNetGetConnectionW(local.as_ptr(), remote.as_mut_ptr(), &mut len)
        };

        if status != 0 {
            return None;
        }

        let end = remote.iter().position(|&c| c == 0).unwrap_or(0);

        (end > 0).then(|| String::from_utf16_lossy(&remote[..end]))
    }

    /// Label du volume (`GetVolumeInformationW`), `None` si absent ou illisible.
    #[cfg(target_os = "windows")]
    fn volume_label(root_wide: &[u16]) -> Option<String> {
        use windows_sys::Win32::Storage::FileSystem::GetVolumeInformationW;

        //MAX_PATH + 1 : taille maximale documentée d'un label de volume
        let mut label = [0u16; 261];

        let ok = unsafe {
            GetVolumeInformationW(
                root_wide.as_ptr(),
                label.as_mut_ptr(),
                label.len() as u32,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                0,
            )
        };

        if ok == 0 {
            return None;
        }

        let len = label.iter().position(|&c| c == 0).unwrap_or(0);

        (len > 0).then(|| String::from_utf16_lossy(&label[..len]))
    }

    /// Les sous-dossiers d'un dossier, triés par nom — dossiers cachés et
    /// illisibles ignorés silencieusement, jamais les fichiers.
    pub fn list_dir(dir: &Path) -> BrowseData {
        let mut dirs: Vec<BrowseDirEntry> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.file_type().map(|t| t.is_dir()).unwrap_or(false))
            .map(|entry| BrowseDirEntry {
                name: entry.file_name().to_string_lossy().into_owned(),
                path: entry.path().to_string_lossy().into_owned(),
                kind: EntryKind::Dir,
            })
            .filter(|entry| !entry.name.starts_with('.'))
            .collect();

        dirs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

        //Sur un lecteur Windows (C:\), parent = "" : « remonter » ramène à
        //la liste des lecteurs. Sous Unix, la racine / n'a pas de parent.
        let parent = match dir.parent() {
            Some(p) => Some(p.to_string_lossy().into_owned()),
            None if cfg!(target_os = "windows") => Some(String::new()),
            None => None,
        };

        BrowseData {
            path: Some(dir.to_string_lossy().into_owned()),
            parent,
            dirs,
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_dir_returns_sorted_directories_only() {
        let temp = std::env::temp_dir();
        let data = ExplorerService::list_dir(&temp);

        assert!(data.path.is_some());
        assert!(data.parent.is_some());

        let names: Vec<&str> = data.dirs.iter().map(|d| d.name.as_str()).collect();
        let mut sorted = names.clone();
        sorted.sort_by_key(|n| n.to_lowercase());

        assert_eq!(names, sorted);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn list_roots_finds_at_least_one_drive() {
        let data = ExplorerService::list_roots();

        assert!(data.path.is_none());
        assert!(data.parent.is_none());
        assert!(!data.dirs.is_empty());
    }
}
