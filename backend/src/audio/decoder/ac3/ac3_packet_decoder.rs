//! Décodeur de paquets AC-3 / E-AC-3 d'une piste MPEG-4 (ISO/IEC 14496-12, annexe F de
//! ETSI TS 102 366) : un échantillon = une unité d'accès (trame indépendante et dépendants).
//! La configuration de sortie vient de la box `dac3` ou `dec3` (§ F.4, F.6).

use super::ac3_frame_decoder::{Ac3FrameDecoder, split_unit};
use super::ac3_layout::{StreamLocations, chan_loc_mask};
use super::ac3_tables::SAMPLE_RATES;
use crate::audio::decoder::bit_reader::BitReader;
use crate::audio::decoder::{AudioBlock, AudioPlanes, AudioSpec, PacketDecoder, invalid_data};
use std::io;

pub(in crate::audio) struct Ac3PacketDecoder {
    frame: Ac3FrameDecoder,
}

/// Fréquence et emplacements annoncés par `dac3` (AC-3) ou `dec3` (E-AC-3).
fn read_config(eac3: bool, config: &[u8]) -> io::Result<(Option<u32>, u64)> {
    let mut reader = BitReader::new(config);
    if eac3 {
        reader.skip_bits(13 + 3)?; // data_rate, num_ind_sub
    }
    let fscod = reader.read_bits(2)? as usize;
    reader.skip_bits(5)?; // bsid
    if eac3 {
        reader.skip_bits(2)?; // reserved, asvc
    }
    reader.skip_bits(3)?; // bsmod
    let acmod = reader.read_bits(3)? as u8;
    let lfe = reader.read_bit()?;
    let mut mask = StreamLocations::new(acmod, lfe, None).mask();
    if eac3 {
        reader.skip_bits(3)?;
        if reader.read_bits(4)? > 0 {
            mask |= chan_loc_mask(reader.read_bits(9)? as u16);
        }
    }
    Ok((SAMPLE_RATES.get(fscod).copied(), mask))
}

impl Ac3PacketDecoder {
    /// `config` : contenu de la box `dac3` / `dec3` ; `sample_rate` : valeur de la piste.
    pub(in crate::audio) fn new(eac3: bool, config: &[u8], sample_rate: u32) -> io::Result<Self> {
        let (rate, mask) = read_config(eac3, config)?;
        let rate = rate.or((sample_rate > 0).then_some(sample_rate));
        let rate = rate.ok_or_else(|| invalid_data("Fréquence AC-3 inconnue"))?;
        Ok(Self {
            frame: Ac3FrameDecoder::new(rate, mask),
        })
    }
}

impl PacketDecoder for Ac3PacketDecoder {
    fn spec(&self) -> AudioSpec {
        self.frame.spec()
    }

    fn decode(&mut self, packet: &[u8]) -> io::Result<AudioBlock<'_>> {
        let samples = split_unit(packet).map_or(1536, |frames| frames.frames[0].1.samples());
        let frames = match self.frame.decode(packet) {
            Ok(frames) => frames,
            // Paquet illisible : masqué, la durée de la piste est conservée.
            Err(_) => self.frame.conceal(samples),
        };
        Ok(AudioBlock {
            spec: self.frame.spec(),
            frames,
            planes: AudioPlanes::Float(self.frame.planes()),
        })
    }

    fn reset(&mut self) {
        self.frame.reset();
    }
}
