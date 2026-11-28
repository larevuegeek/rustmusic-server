mod mpeg4_format_detector;
pub(in crate::audio) use mpeg4_format_detector::detect_mpeg4_format;
mod mpeg4_codec_detector;
pub(in crate::audio) use mpeg4_codec_detector::read_mpeg4_codec;
mod mpeg4_box;
mod mpeg4_reader;
mod mpeg4_sample_table;
mod mpeg4_track;
#[cfg(test)]
pub(in crate::audio) mod mpeg4_test_file;
pub(in crate::audio) use mpeg4_reader::{Mpeg4Packet, Mpeg4Reader};
pub(in crate::audio) use mpeg4_track::{Mpeg4Codec, Mpeg4Track};
#[cfg(test)]
pub(in crate::audio) use mpeg4_track::{Mpeg4Edit, Mpeg4Smpb};

#[cfg(test)]
#[path = "mpeg4_reader_tests.rs"]
mod tests;
