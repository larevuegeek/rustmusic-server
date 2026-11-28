//! PCM non compressé : description commune aux conteneurs WAVE et AIFF.
mod pcm_layout;
pub(in crate::audio) use pcm_layout::{PcmEncoding, PcmLayout};
