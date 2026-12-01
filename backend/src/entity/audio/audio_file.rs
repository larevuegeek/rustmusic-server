use serde::{Deserialize, Serialize};

use crate::entity::audio::audio_tags::AudioTags;

#[derive(Serialize, Deserialize, Debug)]
pub struct AudioFile {
    pub path: String,
    pub audio_format: AudioFormat,
    pub file_size: u64,
    pub duration: f32,
    pub bits_per_sample: u32,
    pub bitrate: u32,
    pub sample_rate: u32,
    pub channels: usize,
    pub track_id: Option<u32>,
    pub tags: AudioTags,
}

impl Default for AudioFile {
    fn default() -> Self {
        Self {
            path: String::new(),
            audio_format: AudioFormat::Unknown,
            file_size: 0,
            duration: 0.0,
            bits_per_sample: 0,
            bitrate: 0,
            sample_rate: 0,
            channels: 0,
            track_id: None,
            tags: AudioTags::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Debug)]
pub enum AudioFormat {
    MP3,
    FLAC,
    OGG,
    ALAC,
    AAC,
    DFF,
    DSF,
    WAV,
    AIFF,
    // Formats ajoutés par le moteur karbon-audio (absents de la 0.5)
    MP1,
    MP2,
    OPUS,
    W64,
    AU,
    CAF,
    MKA,
    APE,
    WMA,
    WavPack,
    TTA,
    Musepack,
    SACD,
    DTS,
    AC3,
    EAC3,
    AMR,
    Unknown,
}

impl AudioFormat {
    /// Le format d'après le libellé court de karbon-audio (`FLAC`, `MP3`, `AC-3`…).
    pub fn from_label(label: &str) -> Self {
        match label.to_ascii_uppercase().as_str() {
            "MP3" | "MPEG" => Self::MP3,
            "MP2" => Self::MP2,
            "MP1" => Self::MP1,
            "FLAC" => Self::FLAC,
            "VORBIS" | "OGG" => Self::OGG,
            "OPUS" => Self::OPUS,
            "ALAC" => Self::ALAC,
            "AAC" | "MP4" => Self::AAC,
            "DFF" => Self::DFF,
            "DSF" => Self::DSF,
            "WAV" => Self::WAV,
            "W64" => Self::W64,
            "AIFF" => Self::AIFF,
            "AU" => Self::AU,
            "CAF" => Self::CAF,
            "MKA" => Self::MKA,
            "APE" => Self::APE,
            "WMA" => Self::WMA,
            "WAVPACK" => Self::WavPack,
            "TTA" => Self::TTA,
            "MUSEPACK" => Self::Musepack,
            "SACD" => Self::SACD,
            "DTS" => Self::DTS,
            "AC-3" => Self::AC3,
            "E-AC-3" => Self::EAC3,
            "AMR" | "AMR-WB" => Self::AMR,
            _ => Self::Unknown,
        }
    }
}

impl AudioFile {
}
