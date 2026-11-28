//! Choix du décodeur d'après la sonde : le contenu décide, jamais l'extension.

use super::aac::RawAacDecoder;
use super::ac3::Ac3Decoder;
use super::ape::ApeDecoder;
use super::dsd::DsdDecoder;
use super::dst::DstDecoder;
use super::dts::DtsDecoder;
use super::flac::FlacDecoder;
use super::mpeg4::Mpeg4Decoder;
use super::mpeg_audio::MpegAudioDecoder;
use super::ogg::open_ogg_decoder;
use super::pcm::PcmDecoder;
use super::wma::WmaDecoder;
use super::{AudioDecoder, DecoderOptions, ReadSeek, unsupported};
use crate::audio::analyser::read_audio_analysis_from;
use crate::audio::source::codec::AudioCodec;
use crate::audio::source::format::aiff::read_aiff_layout;
use crate::audio::source::format::dff::{read_dff_dst_layout, read_dff_layout};
use crate::audio::source::format::dsf::read_dsf_layout;
use crate::audio::source::format::wave::read_wave_layout;
use crate::audio::source::format::{AudioFileFormat, AudioFormatResult};
use std::fs::File;
use std::io::{self, Seek, SeekFrom};
use std::path::Path;

pub fn open_audio_decoder(
    path: impl AsRef<Path>,
    options: DecoderOptions,
) -> io::Result<Box<dyn AudioDecoder>> {
    open_audio_decoder_from(Box::new(File::open(path)?), options)
}

/// Même choix depuis une source quelconque (fichier, partage réseau, tampon en mémoire).
pub fn open_audio_decoder_from(
    mut source: Box<dyn ReadSeek>,
    options: DecoderOptions,
) -> io::Result<Box<dyn AudioDecoder>> {
    let analysis = read_audio_analysis_from(&mut source)?;
    source.seek(SeekFrom::Start(0))?;
    let format = match analysis.format {
        AudioFormatResult::Detected(format) | AudioFormatResult::Candidate(format) => format,
        _ => return Err(unsupported("Format audio non reconnu")),
    };
    match (format, analysis.codec) {
        (AudioFileFormat::RawFlac, AudioCodec::Flac) => Ok(Box::new(FlacDecoder::from_raw_frames(source)?)),
        (AudioFileFormat::Ape, AudioCodec::Ape) => Ok(Box::new(ApeDecoder::from_source(source)?)),
        (AudioFileFormat::Dts, AudioCodec::Dts) => Ok(Box::new(DtsDecoder::from_source(source, options)?)),
        // DTS-CD : flux DTS dans le chunk data d'un WAVE annoncé PCM 16 bits stéréo.
        (AudioFileFormat::Wave, AudioCodec::Dts) => {
            let layout = read_wave_layout(&mut source)?;
            Ok(Box::new(DtsDecoder::from_range(source, layout.data_offset, layout.data_len)?))
        }
        (AudioFileFormat::Asf, AudioCodec::Wma) => Ok(Box::new(WmaDecoder::from_source(source, options)?)),
        (AudioFileFormat::Flac, AudioCodec::Flac) => Ok(Box::new(FlacDecoder::from_source(source)?)),
        (AudioFileFormat::Wave, AudioCodec::Pcm | AudioCodec::G711Alaw | AudioCodec::G711Mulaw) => {
            let layout = read_wave_layout(&mut source)?;
            Ok(Box::new(PcmDecoder::new(source, layout)?))
        }
        (AudioFileFormat::Wave, AudioCodec::Ac3 | AudioCodec::Eac3) => Ok(Box::new(Ac3Decoder::from_wave(source)?)),
        (AudioFileFormat::Ac3, AudioCodec::Ac3) | (AudioFileFormat::Eac3, AudioCodec::Eac3) => {
            Ok(Box::new(Ac3Decoder::from_source(source)?))
        }
        (AudioFileFormat::Aiff, AudioCodec::Pcm | AudioCodec::G711Alaw | AudioCodec::G711Mulaw) => {
            let layout = read_aiff_layout(&mut source)?;
            Ok(Box::new(PcmDecoder::new(source, layout)?))
        }
        (AudioFileFormat::MpegAudio, AudioCodec::Mp1 | AudioCodec::Mp2 | AudioCodec::Mp3) => {
            Ok(Box::new(MpegAudioDecoder::from_source(source, options)?))
        }
        (AudioFileFormat::Mpeg4, AudioCodec::Alac | AudioCodec::Aac | AudioCodec::Flac | AudioCodec::Ac3 | AudioCodec::Eac3 | AudioCodec::Opus) => {
            Ok(Box::new(Mpeg4Decoder::from_source(source, options)?))
        }
        (AudioFileFormat::Ogg, AudioCodec::Vorbis | AudioCodec::Flac | AudioCodec::Opus) => {
            open_ogg_decoder(source, options)
        }
        (AudioFileFormat::RawAac, AudioCodec::Aac) => Ok(Box::new(RawAacDecoder::from_source(source)?)),
        (AudioFileFormat::Dsf, AudioCodec::Dsd) => {
            let layout = read_dsf_layout(&mut source)?;
            Ok(Box::new(DsdDecoder::new(source, layout)?))
        }
        (AudioFileFormat::Dff, AudioCodec::Dst) => {
            let layout = read_dff_dst_layout(&mut source)?;
            Ok(Box::new(DstDecoder::new(source, layout)?))
        }
        (AudioFileFormat::Dff, AudioCodec::Dsd) => {
            let layout = read_dff_layout(&mut source)?;
            Ok(Box::new(DsdDecoder::new(source, layout)?))
        }
        _ => Err(unsupported("Décodage de ce format ou codec non pris en charge")),
    }
}
