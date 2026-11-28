mod aiff_format_detector;
pub(in crate::audio) use aiff_format_detector::detect_aiff_format;
mod aiff_codec_detector;
pub(in crate::audio) use aiff_codec_detector::read_aiff_codec;
mod aiff_reader;
pub(in crate::audio) use aiff_reader::{extended_to_u32, read_aiff_layout};
