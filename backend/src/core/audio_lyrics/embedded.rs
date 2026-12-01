//! Paroles intégrées aux tags du fichier : USLT des MP3, LYRICS et UNSYNCEDLYRICS des FLAC et
//! Ogg, ©lyr des M4A, lyrics des APE et MKV ; USLT de l'ID3 des DSF et DFF.

use std::path::Path;

use karbon_audio::tags::{read_tags, TagKey};

/// Paroles non synchronisées intégrées au fichier (USLT, LYRICS, ©lyr…),
/// lues par karbon-audio quel que soit le format.
pub fn read_embedded_lyrics(audio_path: &str) -> Option<String> {
    let tags = read_tags(Path::new(audio_path)).ok()?;
    tags.get(&TagKey::Lyrics).map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// MP3 minimal : ID3v2.4 avec une trame USLT (UTF-8, langue « fra »), puis dix trames muettes.
    fn mp3_with_lyrics(lyrics: &str) -> Vec<u8> {
        let syncsafe = |n: u32| [(n >> 21) as u8 & 0x7F, (n >> 14) as u8 & 0x7F, (n >> 7) as u8 & 0x7F, n as u8 & 0x7F];
        let mut body = vec![3u8];
        body.extend_from_slice(b"fra\0");
        body.extend_from_slice(lyrics.as_bytes());
        let mut tag = b"USLT".to_vec();
        tag.extend_from_slice(&syncsafe(body.len() as u32));
        tag.extend_from_slice(&[0, 0]);
        tag.extend_from_slice(&body);
        let mut file = b"ID3\x04\x00\x00".to_vec();
        file.extend_from_slice(&syncsafe(tag.len() as u32));
        file.extend_from_slice(&tag);
        for _ in 0..10 {
            let mut mpeg = vec![0u8; 417];
            mpeg[..4].copy_from_slice(&[0xFF, 0xFB, 0x90, 0x00]);
            file.extend_from_slice(&mpeg);
        }
        file
    }

    #[test]
    fn the_uslt_frame_of_an_mp3_is_read() {
        let dir = std::env::temp_dir().join(format!("rustmusic-uslt-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("paroles.mp3");
        std::fs::write(&path, mp3_with_lyrics("[00:01.00] Un\nOne\n[00:02.00] Deux")).unwrap();
        let path = path.to_string_lossy().to_string();
        assert_eq!(read_embedded_lyrics(&path).as_deref(), Some("[00:01.00] Un\nOne\n[00:02.00] Deux"));
        assert_eq!(read_embedded_lyrics(&dir.join("absent.mp3").to_string_lossy()), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
