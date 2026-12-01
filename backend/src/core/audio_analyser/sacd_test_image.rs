//! Image SACD synthétique pour les tests : TOC maître, zone stéréo de deux pistes en DSD
//! brut (sans DST). Même construction que les tests de karbon-audio (`decoder/sacd/tests`,
//! réservés à la caisse) : trames 0 à 2 pour la piste 1, le reste pour la piste 2.

const SECTOR: usize = 2048;
/// DSD64 : octets par canal et par trame (1/75 s).
const FRAME_BYTES: usize = 4704;
const AREA_TOC: usize = 544;
const FIRST_AUDIO: usize = 600;

fn put_u32(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
}

/// Instant en minutes, secondes, trames.
fn time(frame: usize) -> [u8; 3] {
    [(frame / 75 / 60) as u8, (frame / 75 % 60) as u8, (frame % 75) as u8]
}

/// Secteurs audio : chaque trame découpée en paquets, au plus 7 paquets et 7 débuts de
/// trame par secteur, comme sur un disque.
fn pack_frames(frames: &[Vec<u8>]) -> Vec<[u8; SECTOR]> {
    const INFO: usize = 3;
    let mut sectors = Vec::new();
    let (mut frame, mut offset) = (0, 0);
    while frame < frames.len() {
        let mut packets: Vec<(bool, usize, usize, usize)> = Vec::new();
        let mut starts = Vec::new();
        let mut used = 1;
        while frame < frames.len() && packets.len() < 7 {
            let start = offset == 0;
            let overhead = 2 + if start { INFO } else { 0 };
            if used + overhead >= SECTOR || (start && starts.len() == 7) {
                break;
            }
            let len = (frames[frame].len() - offset).min(SECTOR - used - overhead).min(2047);
            packets.push((start, frame, offset, len));
            if start {
                starts.push(frame);
            }
            used += overhead + len;
            offset += len;
            if offset == frames[frame].len() {
                frame += 1;
                offset = 0;
            }
        }
        let mut sector = [0u8; SECTOR];
        sector[0] = (packets.len() as u8) << 5 | (starts.len() as u8) << 2;
        let mut position = 1;
        for &(start, _, _, len) in &packets {
            sector[position] = u8::from(start) << 7 | 2 << 3 | (len >> 8) as u8;
            sector[position + 1] = len as u8;
            position += 2;
        }
        for &start in &starts {
            sector[position..position + 3].copy_from_slice(&time(start));
            position += INFO;
        }
        for &(_, index, offset, len) in &packets {
            sector[position..position + len].copy_from_slice(&frames[index][offset..offset + len]);
            position += len;
        }
        sectors.push(sector);
    }
    sectors
}

/// Image d'une zone stéréo de `frames` trames (au moins 4), en deux pistes : 3 trames,
/// puis le reste.
pub fn stereo_image(frames: usize) -> Vec<u8> {
    assert!(frames >= 4, "deux pistes : au moins 4 trames");
    // Silence DSD (0x69), un octet par canal et par position.
    let frame_data: Vec<Vec<u8>> = (0..frames).map(|_| vec![0x69; FRAME_BYTES * 2]).collect();
    let audio = pack_frames(&frame_data);
    let last = FIRST_AUDIO + audio.len() - 1;
    let mut image = vec![0u8; (last + 1) * SECTOR];

    for sector in [510, 520] {
        let master = &mut image[sector * SECTOR..(sector + 1) * SECTOR];
        master[..8].copy_from_slice(b"SACDMTOC");
        put_u32(master, 0x40, AREA_TOC as u32);
        put_u32(master, 0x44, (AREA_TOC + 10) as u32);
        master[0x54..0x56].copy_from_slice(&3u16.to_be_bytes());
    }
    for copy in [AREA_TOC, AREA_TOC + 10] {
        let toc = &mut image[copy * SECTOR..(copy + 3) * SECTOR];
        toc[..8].copy_from_slice(b"TWOCHTOC");
        toc[0x14] = 4;
        toc[0x15] = 2;
        toc[0x20] = 2;
        toc[0x40..0x43].copy_from_slice(&time(frames));
        toc[0x45] = 2;
        put_u32(toc, 0x48, FIRST_AUDIO as u32);
        put_u32(toc, 0x4C, last as u32);
        let (lists, rest) = toc[SECTOR..].split_at_mut(SECTOR);
        lists[..8].copy_from_slice(b"SACDTRL1");
        put_u32(lists, 8, FIRST_AUDIO as u32);
        put_u32(lists, 12, (FIRST_AUDIO + 4) as u32);
        put_u32(lists, 8 + 4 * 255, 4);
        put_u32(lists, 12 + 4 * 255, (audio.len() - 4) as u32);
        rest[..8].copy_from_slice(b"SACDTRL2");
        rest[8..11].copy_from_slice(&time(0));
        rest[12..15].copy_from_slice(&time(3));
        rest[8 + 4 * 255..11 + 4 * 255].copy_from_slice(&time(3));
        rest[12 + 4 * 255..15 + 4 * 255].copy_from_slice(&time(frames - 3));
    }
    for (index, sector) in audio.iter().enumerate() {
        image[(FIRST_AUDIO + index) * SECTOR..][..SECTOR].copy_from_slice(sector);
    }
    image
}
