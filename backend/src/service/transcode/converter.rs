//! Conversion complète d'une piste vers un fichier, dans la forme exacte du flux
//! transcodé qu'elle remplace (fréquence, canaux, profondeur, débit : `CacheVariant`),
//! écrite d'un trait puis l'en-tête définitif réécrit (durée et MD5 du FLAC, tailles du
//! WAVE) : le fichier téléchargé se lit et se parcourt comme un fichier ordinaire.

use std::fs::File;
use std::io::{self, BufWriter, Seek, SeekFrom, Write};
use std::path::Path;

use karbon_audio::decoder::{AudioDecoder, DecoderOptions, SampleFormat, open_audio_track};
use karbon_audio::dsp::DownmixedDecoder;
use karbon_audio::library::TrackRef;
use karbon_audio::transcoder::{DsdPcmDecoder, TranscodeContainer, TranscodeOptions, Transcoder};

use super::cache_key::{CacheVariant, OutputFormat};

/// Convertit `track` dans `path` (créé ou remplacé), synchronisé sur le disque ; rend la
/// taille écrite. Bloquant : à lancer dans `spawn_blocking`. Une sortie qui ne serait pas
/// celle attendue (moteur changé) est refusée : `ErrorKind::InvalidData`.
pub fn convert_to_file(track: &TrackRef, variant: &CacheVariant, path: &Path) -> io::Result<u64> {
    let mut decoder: Box<dyn AudioDecoder> = open_audio_track(&track.path, track.track, DecoderOptions::default())?;
    let spec = decoder.spec();
    let mut sample_rate = Some(variant.sample_rate);

    // Moins de canaux que la source : réduits sur du PCM (le DSD est converti avant).
    if variant.channels < spec.channels {
        if spec.format == SampleFormat::Dsd {
            decoder = Box::new(DsdPcmDecoder::new(decoder, variant.sample_rate)?);
            sample_rate = None;
        }
        decoder = Box::new(DownmixedDecoder::new(decoder, variant.channels)?);
    }

    let container = match variant.format {
        OutputFormat::Flac => TranscodeContainer::Flac,
        OutputFormat::Wav => TranscodeContainer::Wav,
        OutputFormat::Aac => TranscodeContainer::Aac,
    };
    let mut options = TranscodeOptions::new(container);
    options.sample_rate = sample_rate;
    options.bitrate = variant.bitrate;
    options.bits = Some(variant.bits.unwrap_or(24));

    let mut transcoder = Transcoder::new(decoder, options)?;
    let same_bits = container.is_lossy() || Some(transcoder.bits()) == variant.bits;
    if transcoder.sample_rate() != variant.sample_rate || transcoder.output_channels() != variant.channels || !same_bits {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "La conversion ne donnerait pas la forme du flux attendu"));
    }

    let mut file = BufWriter::with_capacity(1 << 20, File::create(path)?);
    let written = io::copy(&mut transcoder, &mut file)?;
    if let Some((offset, header)) = transcoder.final_header() {
        file.seek(SeekFrom::Start(offset))?;
        file.write_all(&header)?;
    }
    let file = file.into_inner().map_err(|e| e.into_error())?;
    file.sync_all()?;
    Ok(written)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::service::transcode::cache_key::SourceStamp;

    /// Un WAVE 16 bits stéréo de `frames` images (une rampe), pour les tests.
    pub(crate) fn write_test_wav(path: &Path, sample_rate: u32, frames: u32) {
        let channels = 2u16;
        let data_len = frames * u32::from(channels) * 2;
        let mut bytes = Vec::with_capacity(44 + data_len as usize);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&channels.to_le_bytes());
        bytes.extend_from_slice(&sample_rate.to_le_bytes());
        bytes.extend_from_slice(&(sample_rate * u32::from(channels) * 2).to_le_bytes());
        bytes.extend_from_slice(&(channels * 2).to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        for frame in 0..frames {
            let sample = ((frame % 2000) as i16 - 1000) * 8;
            for _ in 0..channels {
                bytes.extend_from_slice(&sample.to_le_bytes());
            }
        }
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn a_converted_flac_has_its_final_header() {
        let dir = std::env::temp_dir().join(format!("rustmusic-convert-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("source.wav");
        write_test_wav(&source, 44_100, 44_100);
        let variant = CacheVariant {
            library_path: source.display().to_string(),
            source: SourceStamp::read(&source).unwrap(),
            format: OutputFormat::Flac,
            bitrate: None,
            sample_rate: 44_100,
            channels: 2,
            bits: Some(16),
        };
        let output = dir.join("out.flac");
        let size = convert_to_file(&TrackRef::from(source.clone()), &variant, &output).unwrap();
        let bytes = std::fs::read(&output).unwrap();
        assert_eq!(bytes.len() as u64, size);
        assert_eq!(&bytes[..4], b"fLaC");
        // STREAMINFO : 36 bits du nombre total d'images, après fréquence, voies et profondeur.
        let info = &bytes[8..42];
        let total = (u64::from(info[13] & 0x0f) << 32) | u64::from(u32::from_be_bytes([info[14], info[15], info[16], info[17]]));
        assert_eq!(total, 44_100);

        // Réduit en mono, comme pour un client qui le demande.
        let mono = CacheVariant { channels: 1, ..variant };
        convert_to_file(&TrackRef::from(source.clone()), &mono, &output).unwrap();
        let bytes = std::fs::read(&output).unwrap();
        assert_eq!((bytes[8 + 12] >> 1) & 0x07, 0, "un seul canal");

        // Une forme que le moteur ne produirait pas : refusée.
        let odd = CacheVariant { channels: 6, ..mono };
        assert_eq!(convert_to_file(&TrackRef::from(source), &odd, &output).unwrap_err().kind(), io::ErrorKind::InvalidData);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
