//! Radios sur la carte son du serveur : karbon-audio lit le flux que le serveur lui
//! fournit (`SourceProvider`). Le flux est demandé avec ses métadonnées ICY, retirées
//! avant le décodage : le titre annoncé rejoint l'état du lecteur et l'historique du
//! profil. Une radio Ogg annonce le sien dans le flux (`status().stream_tags`), au
//! moment où il s'entend.
//!
//! Le même fournisseur sert la carte son et AirPlay ; mêmes gardes que le relais du
//! navigateur : adresses publiques seulement.

use std::collections::VecDeque;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use karbon_audio::decoder::{InputFormat, StreamInput, StreamKind};
use karbon_audio::player::{PlayerStatus, SourceProvider};
use serde::Serialize;
use sqlx::SqlitePool;
use tokio::runtime::Handle;
use tokio::sync::mpsc;

use crate::core::radio::icy::IcyDemuxer;
use crate::service::radio::radio_service;
use crate::utils::http::public_url::relay_client;

/// Chemin donné au lecteur pour une radio : jamais un fichier.
const PREFIX: &str = "rustmusic-radio:";
/// Son déjà lu gardé pour les retours en arrière du décodeur (en-têtes).
const KEEP_BEHIND: usize = 256 << 10;
/// Morceaux reçus d'avance, au plus (le décodeur en garde déjà plusieurs secondes).
const CHUNKS_AHEAD: usize = 64;

pub fn radio_path(stream_url: &str) -> PathBuf {
    PathBuf::from(format!("{PREFIX}{stream_url}"))
}

fn radio_url(path: &Path) -> Option<&str> {
    path.to_str()?.strip_prefix(PREFIX)
}

/// La station jouée par la carte son, telle que l'interface l'affiche.
#[derive(Debug, Clone, Serialize)]
pub struct LocalRadio {
    pub station: String,
    pub stream_url: String,
    pub logo: Option<String>,
    /// Morceau annoncé par la station (ICY), à défaut de tags dans le flux.
    pub title: Option<String>,
    #[serde(skip)]
    pub profile_id: i64,
}

fn now_playing() -> &'static Mutex<Option<LocalRadio>> {
    static NOW: OnceLock<Mutex<Option<LocalRadio>>> = OnceLock::new();
    NOW.get_or_init(Mutex::default)
}

pub fn set_station(radio: Option<LocalRadio>) {
    *now_playing().lock().unwrap_or_else(PoisonError::into_inner) = radio;
}

/// La station entendue, si le lecteur joue une radio ; le titre des tags du flux (Ogg)
/// passe avant celui des métadonnées ICY.
pub fn station_heard(status: &PlayerStatus) -> Option<LocalRadio> {
    let url = radio_url(status.path.as_deref()?)?;
    let mut radio = now_playing().lock().unwrap_or_else(PoisonError::into_inner).clone().filter(|r| r.stream_url == url)?;
    if let Some(tags) = status.stream_tags.as_ref()
        && let Some(title) = tags.title()
    {
        radio.title = Some(match tags.artist() {
            Some(artist) => format!("{artist} - {title}"),
            None => title.to_string(),
        });
    }
    Some(radio)
}

/// Runtime et base des requêtes de flux, retenus au démarrage du serveur.
static CONTEXT: OnceLock<(Handle, SqlitePool)> = OnceLock::new();

/// Au démarrage (dans le runtime) : les lecteurs créés ensuite savent ouvrir les radios.
pub fn init(pool: &SqlitePool) {
    let _ = CONTEXT.set((Handle::current(), pool.clone()));
}

/// Le fournisseur de flux à donner à un lecteur ; `None` avant `init`.
pub fn sources() -> Option<SourceProvider> {
    CONTEXT.get().map(|(handle, pool)| provider(handle.clone(), pool.clone()))
}

/// Les radios du lecteur : `rustmusic-radio:<adresse>` ouvre le flux, le reste est un fichier.
fn provider(handle: Handle, pool: SqlitePool) -> SourceProvider {
    Arc::new(move |path: &Path| radio_url(path).map(|url| open(&handle, &pool, url.to_string())))
}

/// Appelé par le fil de décodage du lecteur (hors du runtime) : la requête part sur le
/// runtime, la réponse revient par un canal.
fn open(handle: &Handle, pool: &SqlitePool, url: String) -> io::Result<StreamInput> {
    let (reply, answer) = std::sync::mpsc::channel();
    let request = url.clone();
    handle.spawn(async move {
        let _ = reply.send(relay_client().get(&request).header("Icy-MetaData", "1").send().await);
    });
    let response = answer
        .recv()
        .map_err(|_| io::Error::other("requête abandonnée"))?
        .map_err(|e| io::Error::other(format!("station injoignable : {e}")))?;
    if !response.status().is_success() {
        return Err(io::Error::other(format!("station injoignable (HTTP {})", response.status().as_u16())));
    }

    let content_type = response.headers().get(reqwest::header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or_default().to_ascii_lowercase();
    if content_type.contains("mpegurl") || url.to_ascii_lowercase().split('?').next().is_some_and(|p| p.ends_with(".m3u8")) {
        return Err(io::Error::new(io::ErrorKind::Unsupported, "flux HLS : choisissez une autre version de la station"));
    }
    let format = InputFormat::from_mime(&content_type).or_else(|| format_from_url(&url));
    let icy = response
        .headers()
        .get("icy-metaint")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|n| *n > 0)
        .map(IcyDemuxer::new);

    let (sender, receiver) = mpsc::channel(CHUNKS_AHEAD);
    handle.spawn(pump(response, icy, sender, pool.clone(), url));
    Ok(StreamInput { reader: Box::new(LiveReader::new(receiver)), kind: StreamKind::Live, format })
}

/// Format d'après l'extension, quand la station n'envoie pas de type utile.
fn format_from_url(url: &str) -> Option<InputFormat> {
    let path = url.split(['?', '#']).next()?.to_ascii_lowercase();
    match path.rsplit('.').next()? {
        "mp3" => Some(InputFormat::Mp3),
        "aac" | "aacp" => Some(InputFormat::Aac),
        "ogg" | "oga" | "opus" => Some(InputFormat::Ogg),
        "flac" => Some(InputFormat::Flac),
        _ => None,
    }
}

/// Reçoit le flux, retire les métadonnées ICY (titre noté), passe le son au lecteur.
/// S'arrête quand le lecteur lâche la radio (canal fermé) ou que la station raccroche.
async fn pump(mut response: reqwest::Response, mut icy: Option<IcyDemuxer>, sender: mpsc::Sender<Vec<u8>>, pool: SqlitePool, url: String) {
    while let Ok(Some(chunk)) = response.chunk().await {
        let audio = match icy.as_mut() {
            Some(icy) => {
                let (audio, title) = icy.feed(&chunk);
                if let Some(title) = title {
                    note_title(&pool, &url, title).await;
                }
                audio
            }
            None => chunk.to_vec(),
        };
        if !audio.is_empty() && sender.send(audio).await.is_err() {
            break;
        }
    }
}

async fn note_title(pool: &SqlitePool, url: &str, title: String) {
    let profile_id = {
        let mut now = now_playing().lock().unwrap_or_else(PoisonError::into_inner);
        match now.as_mut().filter(|r| r.stream_url == url) {
            Some(radio) => {
                radio.title = Some(title.clone());
                radio.profile_id
            }
            None => return,
        }
    };
    radio_service::note_title(pool, profile_id, url, &title).await;
}

/// Le flux vu comme un fichier sans fin : lecture bloquante jusqu'à l'arrivée des
/// octets, retour en arrière possible sur ce qui vient d'être lu.
struct LiveReader {
    receiver: mpsc::Receiver<Vec<u8>>,
    /// Octets gardés, le premier à la position `start` du flux.
    kept: VecDeque<u8>,
    start: u64,
    position: u64,
    ended: bool,
}

impl LiveReader {
    fn new(receiver: mpsc::Receiver<Vec<u8>>) -> Self {
        Self { receiver, kept: VecDeque::new(), start: 0, position: 0, ended: false }
    }

    fn end(&self) -> u64 {
        self.start + self.kept.len() as u64
    }

    /// Attend le morceau suivant ; faux à la fin du flux.
    fn fetch(&mut self) -> bool {
        if self.ended {
            return false;
        }
        match self.receiver.blocking_recv() {
            Some(chunk) => {
                self.kept.extend(chunk);
                // Seul ce qui précède de peu la position reste utile.
                let behind = (self.position - self.start) as usize;
                if behind > KEEP_BEHIND * 2 {
                    let drop = behind - KEEP_BEHIND;
                    self.kept.drain(..drop);
                    self.start += drop as u64;
                }
                true
            }
            None => {
                self.ended = true;
                false
            }
        }
    }
}

impl Read for LiveReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        while self.position >= self.end() {
            if !self.fetch() {
                return Ok(0);
            }
        }
        let offset = (self.position - self.start) as usize;
        let (front, back) = self.kept.as_slices();
        let available = if offset < front.len() { &front[offset..] } else { &back[offset - front.len()..] };
        let n = available.len().min(buf.len());
        buf[..n].copy_from_slice(&available[..n]);
        self.position += n as u64;
        Ok(n)
    }
}

impl Seek for LiveReader {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let target = match to {
            SeekFrom::Start(n) => n,
            SeekFrom::Current(delta) => self.position.checked_add_signed(delta).ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?,
            SeekFrom::End(_) => return Err(io::Error::new(io::ErrorKind::Unsupported, "flux en direct : pas de fin")),
        };
        if target < self.start {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "déjà sorti du tampon de la radio"));
        }
        while target > self.end() {
            if !self.fetch() {
                return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
            }
        }
        self.position = target;
        Ok(target)
    }
}

#[cfg(test)]
#[path = "local_radio_live_tests.rs"]
mod live_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn reader(chunks: &[&[u8]]) -> LiveReader {
        let (sender, receiver) = mpsc::channel(chunks.len().max(1));
        for chunk in chunks {
            sender.try_send(chunk.to_vec()).unwrap();
        }
        LiveReader::new(receiver)
    }

    #[test]
    fn reads_across_chunks_then_ends() {
        let mut r = reader(&[b"abc", b"def"]);
        let mut all = Vec::new();
        r.read_to_end(&mut all).unwrap();
        assert_eq!(all, b"abcdef");
    }

    #[test]
    fn goes_back_over_what_was_just_read() {
        let mut r = reader(&[b"header", b"audio"]);
        let mut head = [0u8; 6];
        r.read_exact(&mut head).unwrap();
        r.seek(SeekFrom::Start(0)).unwrap();
        let mut again = [0u8; 8];
        r.read_exact(&mut again).unwrap();
        assert_eq!(&again, b"headerau");
    }

    #[test]
    fn a_forward_seek_reads_ahead() {
        let mut r = reader(&[b"0123", b"4567"]);
        assert_eq!(r.seek(SeekFrom::Current(6)).unwrap(), 6);
        let mut rest = Vec::new();
        r.read_to_end(&mut rest).unwrap();
        assert_eq!(rest, b"67");
        assert!(r.seek(SeekFrom::End(0)).is_err());
    }

    #[test]
    fn radio_paths_are_recognised() {
        let path = radio_path("https://radio.example/live.mp3");
        assert_eq!(radio_url(&path), Some("https://radio.example/live.mp3"));
        assert_eq!(radio_url(Path::new("/music/a.flac")), None);
        assert_eq!(format_from_url("https://radio.example/live.aac?x=1"), Some(InputFormat::Aac));
    }
}
