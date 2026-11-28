//! Décodeur Vorbis I : en-têtes, livres de codes, planchers, résidus et synthèse.
mod vorbis_bit_reader;
mod vorbis_codebook;
mod vorbis_decoder;
mod vorbis_floor;
mod vorbis_imdct;
mod vorbis_residue;
mod vorbis_setup;
pub(in crate::audio) use vorbis_decoder::VorbisDecoder;
pub(in crate::audio) use vorbis_setup::is_vorbis_identification;
