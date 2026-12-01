//! Clé d'un fichier converti : ce qui le rend unique (la source dans son état du moment,
//! le format et ses limites), condensé en 32 caractères hexadécimaux. Le fichier est rangé
//! sous `<clé>.<flac|wav|aac>` ; une conversion en cours sous `<clé>.<ext>.<jeton>.part`.

use std::path::Path;
use std::time::UNIX_EPOCH;

use karbon_audio::decoder::{AudioSpec, SampleFormat};
use karbon_audio::library::TrackRef;
use karbon_audio::streaming::StreamOptions;

use crate::utils::files::track_path::library_path;

/// Format d'un fichier converti.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OutputFormat {
    Flac,
    Wav,
    Aac,
}

impl OutputFormat {
    pub const ALL: [Self; 3] = [Self::Flac, Self::Wav, Self::Aac];

    /// Extension du fichier, et nom du format dans l'index.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Flac => "flac",
            Self::Wav => "wav",
            Self::Aac => "aac",
        }
    }

    pub fn mime_type(self) -> &'static str {
        match self {
            Self::Flac => "audio/flac",
            Self::Wav => "audio/wav",
            Self::Aac => "audio/aac",
        }
    }

    /// Depuis le type MIME d'un flux transcodé (`AudioStream::mime_type`).
    pub fn from_mime(mime: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|format| format.mime_type() == mime)
    }

    pub fn from_extension(extension: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|format| format.extension() == extension)
    }
}

/// Taille et date de modification du fichier source : un fichier retouché (tags,
/// remplacement) change de clé, l'ancienne conversion finit purgée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceStamp {
    pub size: u64,
    /// Nanosecondes depuis 1970.
    pub modified: u128,
}

impl SourceStamp {
    /// Lit l'état du fichier sur le disque (l'image entière pour une piste SACD).
    pub fn read(file: &Path) -> std::io::Result<Self> {
        let meta = std::fs::metadata(file)?;
        let modified = meta.modified()?.duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        Ok(Self { size: meta.len(), modified })
    }
}

/// Une conversion précise d'une piste, décrite par ce qu'elle produit : deux demandes
/// qui donnent le même fichier (mêmes fréquence, canaux, profondeur, débit) partagent
/// l'entrée, quelles que soient les limites qui y ont mené.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheVariant {
    /// Chemin en bibliothèque, virtuel pour une piste SACD (`…/album.iso#sacd:stereo/3`).
    pub library_path: String,
    pub source: SourceStamp,
    pub format: OutputFormat,
    /// Débit AAC demandé (bits par seconde) ; `None` sans perte ou au débit par défaut.
    pub bitrate: Option<u32>,
    /// Fréquence produite.
    pub sample_rate: u32,
    /// Canaux produits (le multicanal réduit en stéréo pour un client qui le demande).
    pub channels: u16,
    /// Profondeur produite ; `None` avec perte.
    pub bits: Option<u8>,
}

impl CacheVariant {
    /// La conversion que produit un flux transcodé (`output` : sa forme,
    /// `AudioStream::spec`), si elle peut venir du cache : départ au début, sans
    /// égaliseur (un fichier complet, identique pour tout le monde).
    pub fn of(track: &TrackRef, options: &StreamOptions, format: OutputFormat, output: AudioSpec, source: SourceStamp) -> Option<Self> {
        if !cacheable(options) {
            return None;
        }
        Some(Self {
            library_path: library_path(&track.path.to_string_lossy(), track.track),
            source,
            format,
            bitrate: if format == OutputFormat::Aac { options.bitrate } else { None },
            sample_rate: output.sample_rate,
            channels: output.channels,
            bits: match (format, output.format) {
                (OutputFormat::Aac, _) => None,
                (_, SampleFormat::Int { bits }) => Some(bits),
                _ => None,
            },
        })
    }

    /// La clé : condensé MD5 de tout ce qui distingue le fichier produit.
    pub fn key(&self) -> String {
        let text = format!(
            "v1\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
            self.library_path,
            self.source.size,
            self.source.modified,
            self.format.extension(),
            self.bitrate.map_or_else(String::new, |b| b.to_string()),
            self.sample_rate,
            self.channels,
            self.bits.map_or_else(String::new, |b| b.to_string()),
        );
        format!("{:x}", md5::compute(text.as_bytes()))
    }
}

/// Un flux peut-il venir du cache (ou y aller) ?
pub fn cacheable(options: &StreamOptions) -> bool {
    options.start_seconds <= 0.0 && options.equalizer.as_ref().is_none_or(|settings| settings.is_neutral())
}

/// Une clé bien formée : 32 chiffres hexadécimaux minuscules.
pub fn is_key(value: &str) -> bool {
    value.len() == 32 && value.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Nom du fichier d'une entrée.
pub fn file_name(key: &str, format: OutputFormat) -> String {
    format!("{key}.{}", format.extension())
}

/// Nom d'un fichier en cours d'écriture (un jeton par conversion : deux fichiers
/// temporaires de la même clé ne se marchent pas dessus).
pub fn part_name(key: &str, format: OutputFormat) -> String {
    let token = uuid::Uuid::new_v4().simple().to_string();
    format!("{key}.{}.{}.part", format.extension(), &token[..12])
}

/// Ce qu'est un fichier du dossier du cache, d'après son nom. Les autres fichiers ne
/// sont jamais touchés (le dossier peut être partagé).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CacheFileName {
    /// `<clé>.<ext>` : une entrée.
    Entry { key: String, format: OutputFormat },
    /// `<clé>.<ext>.<jeton>.part` : une conversion interrompue (ou en cours).
    Part,
}

pub fn parse_file_name(name: &str) -> Option<CacheFileName> {
    let mut parts = name.split('.');
    let key = parts.next()?;
    let format = OutputFormat::from_extension(parts.next()?)?;
    if !is_key(key) {
        return None;
    }
    match (parts.next(), parts.next(), parts.next()) {
        (None, _, _) => Some(CacheFileName::Entry { key: key.to_string(), format }),
        (Some(token), Some("part"), None) if !token.is_empty() && token.bytes().all(|b| b.is_ascii_alphanumeric()) => Some(CacheFileName::Part),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use karbon_audio::streaming::StreamFormat;

    const FLAC_88: AudioSpec = AudioSpec { sample_rate: 88_200, channels: 2, format: SampleFormat::Int { bits: 24 } };

    fn variant() -> CacheVariant {
        CacheVariant {
            library_path: "/music/a.dsf".into(),
            source: SourceStamp { size: 1000, modified: 42 },
            format: OutputFormat::Flac,
            bitrate: None,
            sample_rate: 88_200,
            channels: 2,
            bits: Some(24),
        }
    }

    #[test]
    fn the_key_is_stable_and_well_formed() {
        let key = variant().key();
        assert!(is_key(&key), "{key}");
        assert_eq!(key, variant().key());
    }

    #[test]
    fn every_ingredient_changes_the_key() {
        let base = variant().key();
        let changes: Vec<CacheVariant> = vec![
            CacheVariant { library_path: "/music/b.dsf".into(), ..variant() },
            CacheVariant { source: SourceStamp { size: 1001, modified: 42 }, ..variant() },
            CacheVariant { source: SourceStamp { size: 1000, modified: 43 }, ..variant() },
            CacheVariant { format: OutputFormat::Wav, ..variant() },
            CacheVariant { format: OutputFormat::Aac, bitrate: Some(160_000), bits: None, ..variant() },
            CacheVariant { sample_rate: 44_100, ..variant() },
            CacheVariant { channels: 6, ..variant() },
            CacheVariant { bits: Some(16), ..variant() },
        ];
        let mut keys: Vec<String> = changes.iter().map(CacheVariant::key).collect();
        keys.push(base);
        let count = keys.len();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), count);
    }

    #[test]
    fn sacd_tracks_of_one_image_have_their_own_keys() {
        let stamp = SourceStamp { size: 5, modified: 1 };
        let options = StreamOptions { format: StreamFormat::Auto, ..StreamOptions::default() };
        let one = crate::utils::files::track_path::track_ref("/sacd/a.iso#sacd:stereo/1");
        let two = crate::utils::files::track_path::track_ref("/sacd/a.iso#sacd:stereo/2");
        let one = CacheVariant::of(&one, &options, OutputFormat::Flac, FLAC_88, stamp).unwrap();
        let two = CacheVariant::of(&two, &options, OutputFormat::Flac, FLAC_88, stamp).unwrap();
        assert_eq!(one.library_path, "/sacd/a.iso#sacd:stereo/1");
        assert_ne!(one.key(), two.key());
    }

    #[test]
    fn lossless_ignores_the_bitrate_and_seeks_are_not_cached() {
        let track = TrackRef::from("/m/a.ape");
        let stamp = SourceStamp { size: 5, modified: 1 };
        let options = StreamOptions { bitrate: Some(128_000), ..StreamOptions::default() };
        let flac = CacheVariant::of(&track, &options, OutputFormat::Flac, FLAC_88, stamp).unwrap();
        assert_eq!((flac.bitrate, flac.bits), (None, Some(24)));
        let aac_spec = AudioSpec { sample_rate: 44_100, channels: 2, format: SampleFormat::Float };
        let aac = CacheVariant::of(&track, &options, OutputFormat::Aac, aac_spec, stamp).unwrap();
        assert_eq!((aac.bitrate, aac.bits), (Some(128_000), None));
        let seek = StreamOptions { start_seconds: 12.0, ..StreamOptions::default() };
        assert!(CacheVariant::of(&track, &seek, OutputFormat::Flac, FLAC_88, stamp).is_none());
    }

    #[test]
    fn file_names_are_recognised_strictly() {
        let key = variant().key();
        assert_eq!(parse_file_name(&file_name(&key, OutputFormat::Aac)), Some(CacheFileName::Entry { key: key.clone(), format: OutputFormat::Aac }));
        assert_eq!(parse_file_name(&part_name(&key, OutputFormat::Flac)), Some(CacheFileName::Part));
        assert_eq!(parse_file_name("01 - Intro.flac"), None);
        assert_eq!(parse_file_name(&format!("{key}.mp3")), None);
        assert_eq!(parse_file_name(&format!("{}.flac", key.to_uppercase())), None);
        assert_eq!(parse_file_name(&format!("{key}.flac.bak")), None);
        assert_eq!(parse_file_name(&format!("{key}.flac..part")), None);
    }
}
