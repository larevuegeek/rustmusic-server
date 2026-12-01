//! Radios en HLS : listes `.m3u8` (maître → variante, puis segments), et son extrait des segments,
//! MPEG-TS (démultiplexé ici) ou AAC/MP3 brut précédé d'une étiquette ID3.

/// Une variante d'une liste maître.
#[derive(Debug, Clone, PartialEq)]
pub struct Variant {
    pub uri: String,
    pub bandwidth: u64,
    pub codecs: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub uri: String,
    /// Titre annoncé dans `#EXTINF` (rare), affiché comme un titre ICY.
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Media {
    pub target_duration: f64,
    /// Numéro du premier segment de la liste.
    pub sequence: u64,
    pub segments: Vec<Segment>,
    pub ended: bool,
    /// Fragments MP4 (`#EXT-X-MAP`) : autre conteneur, pas encore lu.
    pub fmp4: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Playlist {
    Master(Vec<Variant>),
    Media(Media),
}

fn join(base: &str, uri: &str) -> String {
    reqwest::Url::parse(base).and_then(|b| b.join(uri)).map(|u| u.to_string()).unwrap_or_else(|_| uri.to_string())
}

/// `CLÉ=value,CLÉ="value, avec virgule"` → valeur de `key`.
fn attribute(list: &str, key: &str) -> Option<String> {
    let mut rest = list;
    while !rest.is_empty() {
        let (k, after) = rest.split_once('=')?;
        let (value, next) = match after.strip_prefix('"') {
            Some(quoted) => {
                let end = quoted.find('"')?;
                (&quoted[..end], quoted[end + 1..].trim_start_matches(','))
            }
            None => after.split_once(',').unwrap_or((after, "")),
        };
        if k.trim().eq_ignore_ascii_case(key) {
            return Some(value.to_string());
        }
        rest = next;
    }
    None
}

pub fn parse(text: &str, base: &str) -> Result<Playlist, String> {
    if !text.trim_start().starts_with("#EXTM3U") {
        return Err("ce n'est pas une liste HLS".into());
    }
    let mut variants = Vec::new();
    let mut media = Media { target_duration: 6.0, sequence: 0, segments: Vec::new(), ended: false, fmp4: false };
    let mut pending_variant: Option<(u64, Option<String>)> = None;
    let mut pending_title: Option<String> = None;
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(attrs) = line.strip_prefix("#EXT-X-STREAM-INF:") {
            let bandwidth = attribute(attrs, "BANDWIDTH").and_then(|b| b.parse().ok()).unwrap_or(0);
            pending_variant = Some((bandwidth, attribute(attrs, "CODECS")));
        } else if let Some(v) = line.strip_prefix("#EXT-X-TARGETDURATION:") {
            media.target_duration = v.trim().parse().unwrap_or(6.0);
        } else if let Some(v) = line.strip_prefix("#EXT-X-MEDIA-SEQUENCE:") {
            media.sequence = v.trim().parse().unwrap_or(0);
        } else if line.starts_with("#EXT-X-ENDLIST") {
            media.ended = true;
        } else if line.starts_with("#EXT-X-MAP") {
            media.fmp4 = true;
        } else if let Some(v) = line.strip_prefix("#EXTINF:") {
            // `durée,title` : un titre ordinaire, pas une suite de `clé=value`.
            pending_title = v.split_once(',').map(|(_, t)| t.trim()).filter(|t| !t.is_empty() && !t.contains('=')).map(str::to_string);
        } else if !line.starts_with('#') {
            match pending_variant.take() {
                Some((bandwidth, codecs)) => variants.push(Variant { uri: join(base, line), bandwidth, codecs }),
                None => media.segments.push(Segment { uri: join(base, line), title: pending_title.take() }),
            }
        }
    }
    Ok(if variants.is_empty() { Playlist::Media(media) } else { Playlist::Master(variants) })
}

/// La variante à écouter : AAC-LC ou MP3 de préférence (l'AAC+ n'est lu qu'étouffé), au plus haut débit.
pub fn pick(variants: &[Variant]) -> Option<&Variant> {
    let he_aac = |v: &&Variant| v.codecs.as_deref().is_some_and(|c| c.contains("mp4a.40.5") || c.contains("mp4a.40.29"));
    variants
        .iter()
        .filter(|v| !he_aac(v))
        .max_by_key(|v| v.bandwidth)
        .or_else(|| variants.iter().max_by_key(|v| v.bandwidth))
}

/// Format du flux d'après la variante (pour la fiche de la station).
pub fn codec_label(codecs: Option<&str>) -> Option<&'static str> {
    let c = codecs?;
    Some(if c.contains("mp4a.40.5") || c.contains("mp4a.40.29") {
        "AAC+"
    } else if c.contains("mp4a.40.34") || c.contains("mp4a.6b") {
        "MP3"
    } else if c.contains("mp4a") {
        "AAC"
    } else {
        return None;
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn master_then_media_playlists() {
        let master = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=64000,CODECS=\"mp4a.40.5\"\nlow.m3u8\n\
                      #EXT-X-STREAM-INF:BANDWIDTH=192000,CODECS=\"mp4a.40.2\"\nhifi/live.m3u8\n\
                      #EXT-X-STREAM-INF:BANDWIDTH=320000,CODECS=\"mp4a.40.29\"\nhe.m3u8\n";
        let Ok(Playlist::Master(v)) = parse(master, "https://radio.example/fip/master.m3u8?id=1") else { panic!() };
        let best = pick(&v).unwrap();
        assert_eq!(best.uri, "https://radio.example/fip/hifi/live.m3u8");
        assert_eq!(codec_label(best.codecs.as_deref()), Some("AAC"));

        let media = "#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXT-X-MEDIA-SEQUENCE:812\n#EXTINF:4.0,\nseg812.aac\n#EXTINF:4.0,Daft Punk - One More Time\nseg813.aac\n";
        let Ok(Playlist::Media(m)) = parse(media, "https://radio.example/fip/hifi/live.m3u8") else { panic!() };
        assert_eq!((m.target_duration, m.sequence, m.segments.len(), m.fmp4, m.ended), (4.0, 812, 2, false, false));
        assert_eq!(m.segments[1].uri, "https://radio.example/fip/hifi/seg813.aac");
        assert_eq!(m.segments[1].title.as_deref(), Some("Daft Punk - One More Time"));
        assert!(parse("<html>", "https://x").is_err());
    }

}
