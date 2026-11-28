mod flac_format_detector;
mod flac_metadata_reader;
mod raw_flac_detector;
pub(in crate::audio) use flac_format_detector::detect_flac_format;
pub(in crate::audio) use raw_flac_detector::find_raw_flac_frames;
pub(in crate::audio) use flac_metadata_reader::{FlacMetadata, FlacSeekPoint, read_flac_metadata};
