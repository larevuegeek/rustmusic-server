mod ogg_format_detector;
pub(in crate::audio) use ogg_format_detector::detect_ogg_format;
mod ogg_codec_detector;
pub(in crate::audio) use ogg_codec_detector::read_ogg_codec;
mod ogg_crc;
#[cfg(test)]
pub(in crate::audio) use ogg_crc::ogg_crc32;
mod ogg_packet_reader;
mod ogg_page;
mod ogg_reader;
mod ogg_stream_scan;
pub(in crate::audio) use ogg_packet_reader::{OggPacketReader, OggStreamEvent};
pub(in crate::audio) use ogg_page::{OGG_NO_GRANULE, completed_packets};
pub(in crate::audio) use ogg_reader::{OGG_PROBE_CHUNK, OGG_STREAM_CHUNK, OggPage, OggReader};
pub(in crate::audio) use ogg_stream_scan::{
    OggBosPage, read_ogg_last_granule, read_ogg_stream_start,
};

