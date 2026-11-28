mod mpeg_audio_format_detector;
mod mpeg_audio_reader;
pub(in crate::audio) use mpeg_audio_format_detector::detect_mpeg_audio_format;
pub(in crate::audio) use mpeg_audio_reader::*;
