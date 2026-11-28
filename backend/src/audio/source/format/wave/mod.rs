mod wave_format_detector;
pub(in crate::audio) use wave_format_detector::detect_wave_format;
mod wave_codec_detector;
pub(in crate::audio) use wave_codec_detector::read_wave_codec;
mod wave_reader;
pub(in crate::audio) use wave_reader::read_wave_layout;
