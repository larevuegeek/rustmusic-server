//! Métadonnées ICY (Shoutcast/Icecast) : demandées par `Icy-MetaData: 1`, elles
//! s'intercalent dans le flux tous les `icy-metaint` octets. Le relais les
//! retire avant d'envoyer le son au navigateur et en garde le titre.

/// Sépare le son des blocs de métadonnées, au fil des morceaux reçus.
pub struct IcyDemuxer {
    metaint: usize,
    /// Octets de son restant avant le prochain bloc.
    audio_left: usize,
    /// Bloc de métadonnées en cours : taille attendue et octets lus.
    meta: Option<(usize, Vec<u8>)>,
}

impl IcyDemuxer {
    pub fn new(metaint: usize) -> Self {
        Self { metaint, audio_left: metaint, meta: None }
    }

    /// Le son de ce morceau, et le titre annoncé si un bloc s'est terminé.
    pub fn feed(&mut self, mut data: &[u8]) -> (Vec<u8>, Option<String>) {
        let mut audio = Vec::with_capacity(data.len());
        let mut title = None;

        while !data.is_empty() {
            match self.meta.as_mut() {
                None if self.audio_left > 0 => {
                    let take = self.audio_left.min(data.len());
                    audio.extend_from_slice(&data[..take]);
                    self.audio_left -= take;
                    data = &data[take..];
                }
                // Octet de longueur : le bloc fait 16 × n octets (souvent 0)
                None => {
                    let size = data[0] as usize * 16;
                    data = &data[1..];
                    if size == 0 {
                        self.audio_left = self.metaint;
                    } else {
                        self.meta = Some((size, Vec::with_capacity(size)));
                    }
                }
                Some((size, block)) => {
                    let take = (*size - block.len()).min(data.len());
                    block.extend_from_slice(&data[..take]);
                    data = &data[take..];
                    if block.len() == *size {
                        title = stream_title(block).or(title);
                        self.meta = None;
                        self.audio_left = self.metaint;
                    }
                }
            }
        }

        (audio, title)
    }
}

/// `StreamTitle='Artiste - Titre';StreamUrl='…';` → `Artiste - Titre`.
fn stream_title(block: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(block);
    let start = text.find("StreamTitle='")? + "StreamTitle='".len();
    let rest = &text[start..];
    let end = rest.find("';").or_else(|| rest.rfind('\''))?;
    let title = rest[..end].trim();
    (!title.is_empty()).then(|| title.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(text: &str) -> Vec<u8> {
        let mut data = text.as_bytes().to_vec();
        data.resize(data.len().div_ceil(16) * 16, 0);
        let mut out = vec![(data.len() / 16) as u8];
        out.extend(data);
        out
    }

    #[test]
    fn metadata_is_removed_and_title_kept() {
        let mut stream = vec![1u8; 8];
        stream.extend(block("StreamTitle='Daft Punk - One More Time';"));
        stream.extend(vec![2u8; 8]);
        stream.push(0);
        stream.extend(vec![3u8; 4]);

        // Reçu en morceaux qui coupent les blocs n'importe où
        let mut icy = IcyDemuxer::new(8);
        let mut audio = Vec::new();
        let mut titles = Vec::new();
        for chunk in stream.chunks(5) {
            let (a, t) = icy.feed(chunk);
            audio.extend(a);
            titles.extend(t);
        }

        assert_eq!(audio, [vec![1u8; 8], vec![2u8; 8], vec![3u8; 4]].concat());
        assert_eq!(titles, vec!["Daft Punk - One More Time".to_string()]);
    }

    #[test]
    fn empty_titles_are_ignored() {
        assert_eq!(stream_title(b"StreamTitle='';\0\0"), None);
        assert_eq!(stream_title(b"StreamUrl='x';"), None);
    }
}
