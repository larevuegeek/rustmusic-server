//! En-têtes et identification des codecs ; aucun décodage des échantillons.

pub mod ac3;
pub mod alac;
mod audio_codec_detector;
pub mod dsd;
pub mod dts;
pub mod flac;
pub mod mpeg_audio;
pub mod opus;
pub mod pcm;
pub mod vorbis;
pub use audio_codec_detector::detect_audio_codec;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioCodec {
    Flac,
    Mp1,
    Mp2,
    Mp3,
    Aac,
    Alac,
    Pcm,
    /// G.711 loi A (téléphonie, 8 bits compandés).
    G711Alaw,
    /// G.711 loi µ.
    G711Mulaw,
    Vorbis,
    Opus,
    Wma,
    Dsd,
    Dst,
    Ape,
    Dts,
    Ac3,
    Eac3,
    Unknown,
}
