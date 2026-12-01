//! Les formats audio que le lecteur sait décoder : une seule liste pour l'ouverture d'un
//! fichier, l'import, le scan, l'explorateur de dossiers et le serveur DLNA.

use std::path::Path;

use karbon_audio::source::format::{AudioFileFormat, expect_audio_format};

/// Conteneurs surtout vidéo : karbon-audio en lit le son, mais un dossier de musique
/// qui en contient (clips, concerts filmés) ne doit pas les indexer comme des morceaux.
const VIDEO_CONTAINERS: [&str; 4] = ["mkv", "webm", "mp4", "m4v"];

/// L'extension (sans le point, casse indifférente) d'un format lu ? « .FLAC » ou « .Mp3 »
/// de vieux rips comptent aussi.
///
/// La liste suit karbon-audio (FLAC, WAVE, MP3, AAC/ALAC, Vorbis, Opus, AIFF, DSD, APE,
/// WavPack, TTA, Musepack, WMA, DTS, AC-3…) : un décodeur ajouté au moteur est
/// indexé sans rien changer ici. Les images SACD (`.iso`) sont listées à part
/// (`track_path::is_image_file`), l'AAC brut (`.aac`) se reconnaît à son contenu.
pub fn is_audio_extension(ext: &str) -> bool {
    let ext = ext.to_ascii_lowercase();
    if VIDEO_CONTAINERS.contains(&ext.as_str()) {
        return false;
    }
    ext == "aac" || !matches!(expect_audio_format(&format!("x.{ext}")), AudioFileFormat::Unknown | AudioFileFormat::SacdIso)
}

/// Le fichier porte-t-il l'extension d'un format lu ?
pub fn is_audio_path(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()).is_some_and(is_audio_extension)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_decoded_format_is_listed_whatever_its_case() {
        for ext in ["wav", "WAV", "Flac", "opus", "aiff", "aif", "aac", "dff", "dsf", "ape", "wv", "tta", "mpc", "wma", "m4a", "dts"] {
            assert!(is_audio_extension(ext), "{ext}");
        }
        assert!(is_audio_path(Path::new("C:/Musique/Album/01 - Intro.WAV")));
        assert!(!is_audio_path(Path::new("C:/Musique/Album/Album.cue")));
        assert!(!is_audio_path(Path::new("C:/Musique/Album/sans_extension")));
        // Vidéos et images SACD (listées à part), extensions inconnues.
        for ext in ["mkv", "mp4", "webm", "iso", "cue", "jpg"] {
            assert!(!is_audio_extension(ext), "{ext}");
        }
    }
}
