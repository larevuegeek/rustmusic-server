//! Encodeurs : FLAC (sans perte, compressé) et WAVE (PCM brut), pour le transcodage.
pub(in crate::audio) mod bit_writer;
pub mod flac;
mod wav_encoder;
pub use wav_encoder::{WavSampleFormat, wav_header, write_wav_float, write_wav_int};
