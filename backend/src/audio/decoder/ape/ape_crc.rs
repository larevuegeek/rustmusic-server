//! CRC-32 des trames APE : polynôme IEEE 802.3 réfléchi (0xEDB88320), le même que ZIP,
//! calculé sur les échantillons tels qu'ils seraient écrits dans le WAV d'origine.
//! Quatre tables (« slicing-by-4 ») : un mot de 32 bits par itération.

const fn crc_tables() -> [[u32; 256]; 4] {
    let mut tables = [[0u32; 256]; 4];
    let mut index = 0;
    while index < 256 {
        let mut crc = index as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
            bit += 1;
        }
        tables[0][index] = crc;
        index += 1;
    }
    let mut index = 0;
    while index < 256 {
        let mut table = 1;
        while table < 4 {
            let previous = tables[table - 1][index];
            tables[table][index] = (previous >> 8) ^ tables[0][(previous & 0xFF) as usize];
            table += 1;
        }
        index += 1;
    }
    tables
}

static TABLES: [[u32; 256]; 4] = crc_tables();

/// Ajoute un octet à l'état (sans inversion finale).
#[inline(always)]
pub(super) fn crc_byte(crc: u32, byte: u8) -> u32 {
    (crc >> 8) ^ TABLES[0][((crc ^ u32::from(byte)) & 0xFF) as usize]
}

/// Ajoute quatre octets, dans l'ordre du petit-boutiste de `word`.
#[inline(always)]
pub(super) fn crc_word(crc: u32, word: u32) -> u32 {
    let value = crc ^ word;
    TABLES[3][(value & 0xFF) as usize]
        ^ TABLES[2][((value >> 8) & 0xFF) as usize]
        ^ TABLES[1][((value >> 16) & 0xFF) as usize]
        ^ TABLES[0][(value >> 24) as usize]
}

/// Ajoute les échantillons de `planes[..][..frames]`, entrelacés, sur `bytes` octets chacun
/// (8 bits : non signés, comme en WAV).
pub(super) fn crc_samples(mut crc: u32, planes: &[Vec<i32>], frames: usize, bytes: usize) -> u32 {
    match (planes, bytes) {
        ([left, right], 2) => {
            for (&l, &r) in left[..frames].iter().zip(&right[..frames]) {
                crc = crc_word(crc, (l as u32 & 0xFFFF) | ((r as u32) << 16));
            }
        }
        ([mono], 2) => {
            for &sample in &mono[..frames] {
                crc = crc_byte(crc_byte(crc, sample as u8), (sample >> 8) as u8);
            }
        }
        _ => {
            for index in 0..frames {
                for plane in planes {
                    let sample = plane[index];
                    if bytes == 1 {
                        crc = crc_byte(crc, (sample + 128) as u8);
                    } else {
                        for shift in 0..bytes {
                            crc = crc_byte(crc, (sample >> (8 * shift)) as u8);
                        }
                    }
                }
            }
        }
    }
    crc
}
