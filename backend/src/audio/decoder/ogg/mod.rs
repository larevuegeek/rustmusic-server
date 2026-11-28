//! Décodage des fichiers Ogg : datation des paquets, rognage et déplacement, codecs Vorbis et FLAC.
mod ogg_decoder;
mod ogg_packet_codec;
pub(in crate::audio) use ogg_decoder::open_ogg_decoder;
