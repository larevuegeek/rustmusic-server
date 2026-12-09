use std::path::Path;

/// Extension des paroles ligne à ligne posées à côté du morceau.
pub const LRC_EXT: &str = "lrc";
/// Extension des paroles mot à mot posées à côté du morceau.
pub const LYRICSFILE_EXT: &str = "lyricsfile.yaml";

/// Cherche un fichier `.lrc` à côté du fichier audio.
/// Exemple : `Nirvana - Smells Like Teen Spirit.flac` → cherche
/// `Nirvana - Smells Like Teen Spirit.lrc` dans le même dossier.
///
/// Retourne le contenu brut du LRC (toutes lignes, timestamps inclus).
/// `None` si pas de fichier sidecar trouvé ou s'il est vide.
pub fn read_sidecar_lrc(audio_path: &str) -> Option<String> {
    let path = Path::new(audio_path);
    let lrc_path = path.with_extension(LRC_EXT);

    if !lrc_path.exists() {
        return None;
    }

    match std::fs::read_to_string(&lrc_path) {
        Ok(content) if !content.trim().is_empty() => Some(content),
        _ => None,
    }
}

/// Chemin du Lyricsfile d'un fichier audio : `Titre.flac` → `Titre.lyricsfile.yaml`.
pub fn lyricsfile_path(audio_path: &str) -> std::path::PathBuf {
    Path::new(audio_path).with_extension(LYRICSFILE_EXT)
}

/// Lyricsfile posé à côté du fichier audio, s'il n'est pas vide.
pub fn read_sidecar_lyricsfile(audio_path: &str) -> Option<String> {
    std::fs::read_to_string(lyricsfile_path(audio_path)).ok().filter(|c| !c.trim().is_empty())
}

/// Traductions posées à côté du fichier : `Titre.en.lrc`, `Titre.fr.lrc`…
/// Rend (langue, contenu) pour chaque fichier non vide, rangés par langue.
pub fn read_translations(audio_path: &str) -> Vec<(String, String)> {
    let path = Path::new(audio_path);
    let (Some(dir), Some(stem)) = (path.parent(), path.file_stem().and_then(|s| s.to_str())) else {
        return Vec::new();
    };
    let prefix = format!("{stem}.");
    let mut found: Vec<(String, String)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let lang = name.strip_prefix(&prefix)?.strip_suffix(".lrc")?.to_string();
            // Un code de langue : 2 ou 3 lettres, éventuellement une région (pt-BR)
            let code = lang.split(['-', '_']).next().unwrap_or("");
            if !(2..=3).contains(&code.len()) || !lang.chars().all(|c| c.is_ascii_alphabetic() || c == '-' || c == '_') || lang.len() > 8 {
                return None;
            }
            let content = std::fs::read_to_string(entry.path()).ok().filter(|c| !c.trim().is_empty())?;
            Some((lang, content))
        })
        .collect();
    found.sort();
    found
}

/// Heuristique : un contenu LRC contient au moins une ligne `[mm:ss.cs]…`
/// Sinon c'est probablement un .lrc "fake" qui ne contient que du texte brut.
pub fn has_synced_timestamps(content: &str) -> bool {
    content.lines().any(|line| {
        let trimmed = line.trim_start();
        trimmed.starts_with('[')
            && trimmed
                .chars()
                .nth(1)
                .map(|c| c.is_ascii_digit())
                .unwrap_or(false)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translations_sit_next_to_the_track() {
        let dir = std::env::temp_dir().join(format!("rm_lrc_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let audio = dir.join("Chanson.flac");
        std::fs::write(&audio, b"x").unwrap();
        std::fs::write(dir.join("Chanson.lrc"), "[00:01.00]Bonjour").unwrap();
        std::fs::write(dir.join("Chanson.en.lrc"), "[00:01.00]Hello").unwrap();
        std::fs::write(dir.join("Chanson.pt-BR.lrc"), "[00:01.00]Olá").unwrap();
        std::fs::write(dir.join("Chanson.live.extra.lrc"), "ignoré").unwrap();
        let found = read_translations(audio.to_str().unwrap());
        assert_eq!(found.iter().map(|(l, _)| l.as_str()).collect::<Vec<_>>(), vec!["en", "pt-BR"]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
