//! Chapitres d'un épisode : fichier JSON (Podcasting 2.0), liste du flux (Podlove) ou trames ID3 du MP3.

use std::io::Read;

use serde::{Deserialize, Serialize};


#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Chapter {
    /// Secondes depuis le début de l'épisode.
    pub start: f64,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// Rangés dans l'ordre, doublons de début retirés ; moins de deux chapitres n'en font pas.
pub fn tidy(mut list: Vec<Chapter>) -> Vec<Chapter> {
    list.retain(|c| c.start.is_finite() && c.start >= 0.0);
    list.sort_by(|a, b| a.start.total_cmp(&b.start));
    list.dedup_by(|b, a| (b.start - a.start).abs() < 0.5);
    if list.len() < 2 {
        list.clear();
    }
    list
}

/// `{"chapters": [{"startTime": 0, "title": "…", "url": "…", "toc": false}]}` ; `toc: false` = caché de la liste.
pub fn parse_json(body: &str) -> Vec<Chapter> {
    #[derive(Deserialize)]
    struct File {
        #[serde(default)]
        chapters: Vec<Entry>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Entry {
        start_time: f64,
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        url: Option<String>,
        #[serde(default)]
        toc: Option<bool>,
    }
    let Ok(file) = serde_json::from_str::<File>(body) else { return Vec::new() };
    tidy(
        file.chapters
            .into_iter()
            .filter(|e| e.toc != Some(false))
            .map(|e| Chapter { start: e.start_time, title: e.title.unwrap_or_default().trim().to_string(), url: web_url(e.url) })
            .collect(),
    )
}

/// `01:02:03.500`, `02:03`, `123.5` → secondes.
pub fn parse_time(raw: &str) -> Option<f64> {
    let mut total = 0.0;
    for part in raw.trim().split(':') {
        let v: f64 = part.trim().parse().ok()?;
        total = total * 60.0 + v;
    }
    (total >= 0.0).then_some(total)
}

/// Lien de chapitre : site web seulement.
pub fn web_url(url: Option<String>) -> Option<String> {
    url.map(|u| u.trim().to_string()).filter(|u| u.starts_with("https://") || u.starts_with("http://"))
}

/// Trames CHAP en tête de fichier (le tag ID3 y est). `None` : tag illisible ou incomplet.
pub fn from_reader(mut reader: impl Read) -> Option<Vec<Chapter>> {
    let mut head = [0u8; 10];
    reader.read_exact(&mut head).ok()?;
    if &head[0..3] != b"ID3" {
        return Some(Vec::new());
    }
    let size = head[6..10].iter().fold(0usize, |acc, b| (acc << 7) | (*b as usize & 0x7F));
    let mut blob = head.to_vec();
    blob.resize(10 + size, 0);
    reader.read_exact(&mut blob[10..]).ok()?;
    Some(tidy(
        id3_chapters(&blob)
            .into_iter()
            .map(|(ms, title)| Chapter { start: ms as f64 / 1000.0, title, url: None })
            .collect(),
    ))
}

/// Trames CHAP d'un tag ID3v2.3/2.4 complet (en-tête compris) : (début en ms, titre).
fn id3_chapters(tag: &[u8]) -> Vec<(u32, String)> {
    let version = tag[3];
    let mut pos = 10;
    // En-tête étendu (drapeau 0x40) : sauté
    if tag[5] & 0x40 != 0 && tag.len() >= 14 {
        let size = if version == 4 { synchsafe(&tag[10..14]) } else { u32::from_be_bytes([tag[10], tag[11], tag[12], tag[13]]) as usize + 4 };
        pos += size;
    }

    let mut out = Vec::new();
    for (id, body) in frames(tag, pos, version) {
        if id == *b"CHAP"
            && let Some(chapter) = decode_chap(body, version)
        {
            out.push(chapter);
        }
    }
    out.sort_by_key(|c| c.0);
    out
}

/// Les trames (identifiant, contenu) à partir de `pos`, jusqu'au remplissage.
fn frames(data: &[u8], mut pos: usize, version: u8) -> Vec<([u8; 4], &[u8])> {
    let mut out = Vec::new();
    while pos + 10 <= data.len() && data[pos] != 0 {
        let id: [u8; 4] = [data[pos], data[pos + 1], data[pos + 2], data[pos + 3]];
        let size = if version == 4 { synchsafe(&data[pos + 4..pos + 8]) } else { u32::from_be_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]]) as usize };
        pos += 10;
        let Some(body) = data.get(pos..pos + size) else { break };
        out.push((id, body));
        pos += size;
    }
    out
}

/// CHAP : identifiant (terminé par 0), début, fin, 2 décalages (u32), puis sous-trames (dont TIT2).
fn decode_chap(body: &[u8], version: u8) -> Option<(u32, String)> {
    let id_end = body.iter().position(|&b| b == 0)?;
    let pos = id_end + 1;
    let start = u32::from_be_bytes(body.get(pos..pos + 4)?.try_into().ok()?);
    let title = frames(body, pos + 16, version)
        .into_iter()
        .find(|(id, _)| id == b"TIT2")
        .map(|(_, text)| decode_text(text))
        .unwrap_or_default();
    Some((start, title))
}

/// Texte ID3 : octet d'encodage (0 Latin-1, 1 UTF-16 avec BOM, 2 UTF-16BE, 3 UTF-8) puis le texte.
fn decode_text(frame: &[u8]) -> String {
    let Some((&encoding, text)) = frame.split_first() else { return String::new() };
    let utf16 = |bytes: &[u8], big: bool| {
        let units: Vec<u16> = bytes.chunks_exact(2).map(|c| if big { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) }).collect();
        String::from_utf16_lossy(&units)
    };
    let value = match encoding {
        0 => text.iter().map(|&b| b as char).collect(),
        1 if text.starts_with(&[0xFF, 0xFE]) => utf16(&text[2..], false),
        1 if text.starts_with(&[0xFE, 0xFF]) => utf16(&text[2..], true),
        1 | 2 => utf16(text, true),
        _ => String::from_utf8_lossy(text).into_owned(),
    };
    value.trim_matches(char::from(0)).trim().to_string()
}

fn synchsafe(bytes: &[u8]) -> usize {
    bytes.iter().fold(0usize, |acc, b| (acc << 7) | (*b as usize & 0x7F))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_chapters_skip_hidden_ones_and_sort() {
        let body = r#"{"version":"1.2.0","chapters":[
            {"startTime": 120.5, "title": "Le sujet", "url": "https://ex.com"},
            {"startTime": 0, "title": "Intro"},
            {"startTime": 60, "title": "Pub", "toc": false},
            {"startTime": 300, "title": "Fin", "url": "javascript:alert(1)"}]}"#;
        let c = parse_json(body);
        assert_eq!(c.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["Intro", "Le sujet", "Fin"]);
        assert_eq!(c[1].url.as_deref(), Some("https://ex.com"));
        assert_eq!(c[2].url, None);
        assert!(parse_json("pas du json").is_empty());
    }

    #[test]
    fn times_and_single_chapter() {
        assert_eq!(parse_time("01:02:03.500"), Some(3723.5));
        assert_eq!(parse_time("02:03"), Some(123.0));
        assert_eq!(parse_time("abc"), None);
        assert!(tidy(vec![Chapter { start: 0.0, title: "Seul".into(), url: None }]).is_empty());
    }
}
