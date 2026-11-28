mod flac_identification;
mod flac_stream_info;
pub(in crate::audio) use flac_identification::identify_ogg_flac;
pub(in crate::audio) use flac_stream_info::{FlacStreamInfo, STREAM_INFO_LEN, parse_flac_stream_info};
