//! Paroles trouvées avec le fichier, avant toute recherche en ligne.

use super::{embedded, lyricsfile, sidecar};
use crate::entity::audio_lyrics::lyrics::LyricsSource;

/// Paroles locales : leur source, puis le texte brut ou le LRC synchronisé, et le
/// Lyricsfile (mot à mot) s'il y en a un de lisible à côté.
#[derive(Debug, PartialEq)]
pub struct LocalLyrics {
    pub source: LyricsSource,
    pub plain: Option<String>,
    pub synced: Option<String>,
    pub lyricsfile: Option<String>,
}

/// Tags du fichier puis `.lrc` posé à côté ; une version synchronisée passe avant une
/// version en texte brut, d'où qu'elle vienne. Un `.lyricsfile.yaml` s'y ajoute, et
/// tient lieu de `.lrc` quand il n'y a rien d'autre de synchronisé.
/// Rien pour une piste d'image SACD : pas de tags de paroles, pas de `.lrc` par piste.
pub fn read_local_lyrics(audio_path: &str) -> Option<LocalLyrics> {
    if crate::utils::files::track_path::is_image_track(audio_path) {
        return None;
    }
    let found = choose(embedded::read_embedded_lyrics(audio_path), sidecar::read_sidecar_lrc(audio_path));
    with_lyricsfile(found, sidecar::read_sidecar_lyricsfile(audio_path))
}

fn with_lyricsfile(found: Option<LocalLyrics>, raw: Option<String>) -> Option<LocalLyrics> {
    let Some(file) = raw.as_deref().and_then(lyricsfile::parse) else {
        return found;
    };
    let lrc = file.to_lrc();
    Some(match found {
        Some(mut got) => {
            if got.synced.is_none() && lrc.is_some() {
                (got.source, got.plain, got.synced) = (LyricsSource::Sidecar, None, lrc);
            }
            LocalLyrics { lyricsfile: raw, ..got }
        }
        None => LocalLyrics { source: LyricsSource::Sidecar, plain: if lrc.is_none() { file.plain } else { None }, synced: lrc, lyricsfile: raw },
    })
}

fn choose(embedded: Option<String>, sidecar: Option<String>) -> Option<LocalLyrics> {
    let found = [(LyricsSource::Embedded, embedded), (LyricsSource::Sidecar, sidecar)];
    let found: Vec<_> = found.into_iter().filter_map(|(s, t)| t.map(|t| (s, t))).collect();
    let synced = found.iter().position(|(_, t)| sidecar::has_synced_timestamps(t));
    let (source, text) = found.into_iter().nth(synced.unwrap_or(0))?;
    Some(match synced {
        Some(_) => LocalLyrics { source, plain: None, synced: Some(text), lyricsfile: None },
        None => LocalLyrics { source, plain: Some(text), synced: None, lyricsfile: None },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LRC: &str = "[00:01.00] Un\n[00:02.00] Deux";

    #[test]
    fn the_tags_come_before_the_lrc_file() {
        let got = choose(Some(LRC.into()), Some("[00:05.00] Autre".into())).unwrap();
        assert_eq!(got, LocalLyrics { source: LyricsSource::Embedded, plain: None, synced: Some(LRC.into()), lyricsfile: None });
    }

    #[test]
    fn a_synced_lrc_file_beats_plain_text_in_the_tags() {
        let got = choose(Some("Un\nDeux".into()), Some(LRC.into())).unwrap();
        assert_eq!(got, LocalLyrics { source: LyricsSource::Sidecar, plain: None, synced: Some(LRC.into()), lyricsfile: None });
    }

    #[test]
    fn plain_text_is_kept_when_nothing_is_synced() {
        let got = choose(Some("Un\nDeux".into()), None).unwrap();
        assert_eq!(got, LocalLyrics { source: LyricsSource::Embedded, plain: Some("Un\nDeux".into()), synced: None, lyricsfile: None });
        assert_eq!(choose(None, None), None);
    }

    const YAML: &str = "version: '1.0'\nmetadata:\n  title: T\n  artist: A\nlines:\n  - text: 'Un'\n    start_ms: 1000\n";

    #[test]
    fn a_lyricsfile_stands_in_for_a_missing_lrc() {
        let got = with_lyricsfile(choose(Some("Un".into()), None), Some(YAML.into())).unwrap();
        assert_eq!(got, LocalLyrics { source: LyricsSource::Sidecar, plain: None, synced: Some("[00:01.00]Un".into()), lyricsfile: Some(YAML.into()) });
        let alone = with_lyricsfile(None, Some(YAML.into())).unwrap();
        assert_eq!(alone.synced.as_deref(), Some("[00:01.00]Un"));
    }

    #[test]
    fn a_lyricsfile_keeps_the_lrc_it_sits_with() {
        let got = with_lyricsfile(choose(None, Some(LRC.into())), Some(YAML.into())).unwrap();
        assert_eq!((got.synced.as_deref(), got.lyricsfile.is_some()), (Some(LRC), true));
        // Illisible : comme s'il n'était pas là.
        assert_eq!(with_lyricsfile(choose(None, Some(LRC.into())), Some("x".into())).unwrap().lyricsfile, None);
    }
}
