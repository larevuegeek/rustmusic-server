//! Formats de fichiers : signatures, extensions et lecture des conteneurs.

pub mod aiff;
pub mod ape;
pub mod asf;
mod audio_format_detector;
mod audio_format_extension;
pub mod dff;
pub mod dsf;
pub mod flac;
pub mod mpeg4;
pub mod mpeg_audio;
pub mod ogg;
pub mod raw_aac;
pub mod wave;
pub use audio_format_detector::detect_audio_format;
pub use audio_format_extension::expect_audio_format;

#[derive(Debug, PartialEq, Eq)]
pub enum AudioFormatResult {
    Detected(AudioFileFormat),
    Candidate(AudioFileFormat),
    NeedMoreData { minimum_len: usize },
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioFileFormat {
    Flac,
    MpegAudio,
    Wave,
    Aiff,
    Mpeg4,
    Ogg,
    Asf,
    Dsf,
    Dff,
    Ape,
    Dts,
    Ac3,
    /// E-AC-3 (Dolby Digital Plus) brut.
    Eac3,
    /// AAC sans conteneur : ADTS ou ADIF.
    RawAac,
    /// Trames FLAC sans signature `fLaC` ni métadonnées.
    RawFlac,
    Unknown,
}

impl AudioFileFormat {
    pub fn initial_probe_len(&self) -> usize {
        match self {
            Self::Flac | Self::Ogg | Self::Dsf | Self::MpegAudio => 4,

            Self::Wave | Self::Aiff => 12,
            Self::Ac3 | Self::Eac3 => 8,

            Self::Dff | Self::Ape | Self::Dts | Self::Asf | Self::Mpeg4 | Self::RawAac | Self::RawFlac => 16,

            Self::Unknown => 4,
        }
    }
}
