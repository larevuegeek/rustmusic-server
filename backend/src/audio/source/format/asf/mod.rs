//! Conteneur ASF (.wma, .asf) : détection, en-tête, paquets et lecture des objets média.
mod asf_format_detector;
mod asf_header;
mod asf_object;
mod asf_packet;
mod asf_reader;
#[cfg(test)]
pub(in crate::audio) mod asf_test_file;
pub(in crate::audio) use asf_format_detector::detect_asf_format;
pub(in crate::audio) use asf_header::{AsfAudioStream, read_asf_codec};
pub(in crate::audio) use asf_reader::AsfReader;

#[cfg(test)]
#[path = "asf_reader_tests.rs"]
mod tests;
