//! Serveur HTTP qui sert au lecteur réseau les fichiers de la lecture en cours.
//!
//! Il ne répond qu'à des jetons aléatoires enregistrés par la session : jamais à
//! un chemin de fichier. Indépendant du serveur DLNA de bibliothèque, qu'on peut
//! laisser éteint.
//!
//! Un fichier que le lecteur sait lire part tel quel (plages d'octets). Sinon (DSD
//! sur un ampli qui ne le lit pas, piste d'image SACD, APE…), il part converti au fil
//! de l'eau dans le format choisi par la session (FLAC, WAVE ou AAC), réduit en stéréo
//! si la source a plus de canaux que le lecteur n'en accepte. Un flux converti se
//! parcourt par le temps (`TimeSeekRange.dlna.org`), pas par les octets. Un morceau entier
//! converti en WAV a sa taille connue d'avance et ses plages d'octets, comme un fichier.

use std::net::Ipv4Addr;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use axum::body::Body;
use axum::extract::{Path as UrlPath, Request};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use tower::ServiceExt;
use tower_http::services::{ServeDir, ServeFile};

use karbon_audio::library::TrackRef;
use karbon_audio::streaming::{ClientFormats, StreamFormat, StreamOptions};

use super::wav_stream::WavPlan;
use crate::core::dlna_server::http::time_seek;
use crate::utils::files::audio_formats::mime_of_extension;
use crate::utils::files::track_path::track_ref;
use crate::utils::http::audio_response::audio_response;

/// Port préféré (règle de pare-feu stable) ; un port libre sinon.
const PREFERRED_PORT: u16 = 8201;
/// Jetons gardés : la file récente suffit, les plus anciens sont oubliés.
const MAX_ENTRIES: usize = 64;
/// Pochettes gardées en mémoire : celles des dernières pistes seulement.
const MAX_COVERS: usize = 8;
/// Seek à l'octet et diffusion en continu, annoncés au lecteur (mêmes drapeaux que le serveur DLNA).
pub use crate::core::dlna_server::content_directory::didl::DLNA_FEATURES as DLNA_FLAGS;
/// Flux converti : taille inconnue, saut par le temps seulement (OP=10), contenu converti (CI=1).
pub use crate::core::dlna_server::content_directory::didl::DLNA_TRANSCODED;

/// Canaux d'un flux converti quand le lecteur n'en dit rien : la stéréo, que tous lisent.
pub const DEFAULT_MAX_CHANNELS: u16 = 2;

/// Conversion d'une piste pour le lecteur : format, et canaux au plus (au-delà, réduits
/// en stéréo selon BS.775).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Conversion {
    pub format: StreamFormat,
    pub max_channels: u16,
}

#[cfg(test)]
impl Conversion {
    /// Conversion vers `format`, en stéréo au plus.
    pub fn stereo(format: StreamFormat) -> Self {
        Self { format, max_channels: DEFAULT_MAX_CHANNELS }
    }
}

#[derive(Clone)]
struct Entry {
    token: String,
    /// La piste (fichier, ou piste d'image SACD).
    track: TrackRef,
    /// Converti ainsi ; `None` : le fichier tel quel.
    transcode: Option<Conversion>,
    /// Servi en WAV de taille connue (avant `transcode`).
    wav: Option<WavPlan>,
    /// Durée de la piste, rendue au lecteur après un saut temporel.
    duration: Option<f64>,
    mime: String,
    /// Image et son type, servis à `/art/{token}`.
    cover: Option<std::sync::Arc<(Vec<u8>, String)>>,
}

static ENTRIES: Mutex<Vec<Entry>> = Mutex::new(Vec::new());
static PORT: OnceLock<u16> = OnceLock::new();

fn entries() -> std::sync::MutexGuard<'static, Vec<Entry>> {
    ENTRIES.lock().unwrap_or_else(|e| e.into_inner())
}

/// Ce que le lecteur doit charger pour un fichier.
#[derive(Debug, Clone)]
pub struct Published {
    pub url: String,
    pub cover_url: Option<String>,
    pub mime: String,
    /// Quatrième champ du `protocolInfo` : saut à l'octet (tel quel) ou par le temps (converti).
    pub features: &'static str,
}

/// Démarre le serveur au premier appel ; rend son port.
pub async fn ensure_started() -> Result<u16, String> {
    if let Some(port) = PORT.get() {
        return Ok(*port);
    }
    let listener = match tokio::net::TcpListener::bind(("0.0.0.0", PREFERRED_PORT)).await {
        Ok(l) => l,
        Err(_) => tokio::net::TcpListener::bind(("0.0.0.0", 0))
            .await
            .map_err(|e| format!("serveur de diffusion : {e}"))?,
    };
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    if PORT.set(port).is_err() {
        // Un autre appel l'a démarré entre-temps : on garde le sien.
        return Ok(*PORT.get().unwrap());
    }
    let app = Router::new()
        .route("/stream/{token}", get(stream))
        .route("/art/{token}", get(art));
    tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, app).await {
            tracing::error!("Serveur de diffusion arrêté : {e}");
        }
    });
    tracing::info!("📡 Serveur de diffusion réseau : port {port}");
    Ok(port)
}

/// Rend une adresse que `host` (notre IP vue du lecteur) peut servir pour `path`
/// (chemin de bibliothèque), tel quel ou converti selon `transcode`. `duration` (secondes)
/// sert à répondre à un saut temporel.
pub async fn publish(
    path: &Path,
    cover: Option<(Vec<u8>, String)>,
    host: Ipv4Addr,
    transcode: Option<Conversion>,
    duration: Option<f64>,
) -> Result<Published, String> {
    let track = track_ref(&path.to_string_lossy());
    let (ext, mime) = match transcode.map(|c| c.format) {
        Some(StreamFormat::Wav) => ("wav".to_string(), "audio/wav".to_string()),
        Some(StreamFormat::Aac) => ("aac".to_string(), "audio/aac".to_string()),
        Some(_) => ("flac".to_string(), "audio/flac".to_string()),
        None => {
            let ext = track.path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            let mime = mime_of_extension(&ext).to_string();
            (ext, mime)
        }
    };
    let features = if transcode.is_some() { DLNA_TRANSCODED } else { DLNA_FLAGS };
    add(Entry { token: String::new(), track, transcode, wav: None, duration, mime, cover: cover.map(std::sync::Arc::new) }, &ext, features, host).await
}

/// Le fichier tel quel, sous le nom que le lecteur donne à son format.
pub async fn publish_as(path: &Path, mime: &str, cover: Option<(Vec<u8>, String)>, host: Ipv4Addr) -> Result<Published, String> {
    let track = track_ref(&path.to_string_lossy());
    let ext = track.path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let entry = Entry { token: String::new(), track, transcode: None, wav: None, duration: None, mime: mime.to_string(), cover: cover.map(std::sync::Arc::new) };
    add(entry, &ext, DLNA_FLAGS, host).await
}

/// Le morceau entier converti en WAV à mesure que le lecteur le demande.
pub async fn publish_wav(path: &Path, plan: &WavPlan, mime: &str, cover: Option<(Vec<u8>, String)>, host: Ipv4Addr) -> Result<Published, String> {
    let track = track_ref(&path.to_string_lossy());
    let entry = Entry { token: String::new(), track, transcode: None, wav: Some(plan.clone()), duration: None, mime: mime.to_string(), cover: cover.map(std::sync::Arc::new) };
    add(entry, "wav", DLNA_FLAGS, host).await
}

async fn add(entry: Entry, ext: &str, features: &'static str, host: Ipv4Addr) -> Result<Published, String> {
    let port = ensure_started().await?;
    let mime = entry.mime.clone();
    let has_cover = entry.cover.is_some();
    // Jeton neuf à chaque publication : la même piste rejouée (répéter une)
    // doit avoir une autre adresse, sinon l'enchaînement est indiscernable.
    let token = {
        let mut list = entries();
        let token = uuid::Uuid::new_v4().simple().to_string();
        list.push(Entry { token: token.clone(), ..entry });
        if list.len() > MAX_ENTRIES {
            list.remove(0);
        }
        let keep_from = list.len().saturating_sub(MAX_COVERS);
        for old in &mut list[..keep_from] {
            old.cover = None;
        }
        token
    };

    // L'extension dans l'adresse rassure les lecteurs qui la regardent.
    let base = format!("http://{host}:{port}");
    Ok(Published {
        url: format!("{base}/stream/{token}.{ext}"),
        cover_url: has_cover.then(|| format!("{base}/art/{token}")),
        mime,
        features,
    })
}

fn find(token: &str) -> Option<Entry> {
    let token = token.split('.').next().unwrap_or(token);
    entries().iter().find(|e| e.token == token).cloned()
}

async fn stream(UrlPath(token): UrlPath<String>, request: Request<Body>) -> Response {
    let Some(entry) = find(&token) else { return StatusCode::NOT_FOUND.into_response() };
    let seek = entry.transcode.and_then(|_| time_seek::requested(request.headers()));
    tracing::debug!(
        "📡 Lecteur réseau : {} (piste {}, {}, plage {}{})",
        entry.track.path.display(),
        entry.track.track,
        entry.transcode.map_or(if entry.wav.is_some() { "converti en WAV" } else { "tel quel" }.to_string(), |c| format!("converti {:?}, {} canaux au plus", c.format, c.max_channels)),
        request.headers().get(header::RANGE).and_then(|v| v.to_str().ok()).unwrap_or("aucune"),
        seek.map_or(String::new(), |s| format!(", depuis {:.1} s", s.start))
    );
    let (mut response, features) = match entry.transcode {
        None => match &entry.wav {
            Some(plan) => (serve_wav(plan, request).await, DLNA_FLAGS),
            None => (serve(&entry.track.path, request).await, DLNA_FLAGS),
        },
        Some(_) if seek.is_some_and(|s| time_seek::beyond_end(&s, entry.duration)) => {
            return StatusCode::RANGE_NOT_SATISFIABLE.into_response();
        }
        Some(Conversion { format, max_channels }) => {
            let start_seconds = seek.map_or(0.0, |s| s.start);
            let options = StreamOptions {
                format,
                start_seconds,
                bitrate: (format == StreamFormat::Aac).then_some(320_000),
                ..StreamOptions::default()
            };
            let client = ClientFormats::any().with_max_channels(Some(max_channels));
            match audio_response(entry.track.clone(), options, &client, request.headers()).await {
                Ok(mut response) => {
                    if seek.is_some() {
                        time_seek::answer(response.headers_mut(), start_seconds, entry.duration);
                    }
                    (response, DLNA_TRANSCODED)
                }
                Err(e) => {
                    tracing::warn!("📡 Conversion impossible pour le lecteur réseau : {e}");
                    return StatusCode::INTERNAL_SERVER_ERROR.into_response();
                }
            }
        }
    };
    let headers = response.headers_mut();
    if let Ok(v) = HeaderValue::from_str(&entry.mime) {
        headers.insert(header::CONTENT_TYPE, v);
    }
    headers.insert("transferMode.dlna.org", HeaderValue::from_static("Streaming"));
    headers.insert("contentFeatures.dlna.org", HeaderValue::from_static(features));
    response
}

async fn art(UrlPath(token): UrlPath<String>) -> Response {
    match find(&token).and_then(|e| e.cover) {
        Some(cover) => ([(header::CONTENT_TYPE, cover.1.clone())], cover.0.clone()).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Fichier servi avec plages, dates et `HEAD` (tower-http).
async fn serve(path: &Path, request: Request<Body>) -> Response {
    // `ServeFile` ne renvoie jamais d'erreur (`Infallible`) : une lecture ratée est une réponse.
    match ServeFile::new(path).oneshot(request).await {
        Ok(resp) => resp.map(Body::new).into_response(),
        Err(never) => match never {},
    }
}

/// Morceau converti, avec les mêmes plages, dates et `HEAD` qu'un fichier.
async fn serve_wav(plan: &WavPlan, request: Request<Body>) -> Response {
    let service = ServeDir::with_backend("", plan.clone()).append_index_html_on_directories(false).with_buf_chunk_size(64 * 1024);
    match service.oneshot(request).await {
        Ok(resp) => resp.map(Body::new).into_response(),
        Err(never) => match never {},
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::network_player::session::fake_renderer::block_on;

    #[test]
    fn serves_only_published_files_with_dlna_headers() {
        // Le serveur vit sur le runtime commun à ces essais.
        block_on(published_files_only());
    }

    async fn published_files_only() {
        let dir = std::env::temp_dir().join(format!("rm-media-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("piste.flac");
        std::fs::write(&file, b"fLaC0123456789").unwrap();

        let p = publish(&file, None, Ipv4Addr::LOCALHOST, None, None).await.unwrap();
        assert!(p.url.ends_with(".flac"));
        assert_eq!((p.mime.as_str(), p.features), ("audio/flac", DLNA_FLAGS));
        // Republié (répéter une) : nouvelle adresse, l'ancienne reste servie.
        let again = publish(&file, None, Ipv4Addr::LOCALHOST, None, None).await.unwrap();
        assert_ne!(again.url, p.url);

        let client = reqwest::Client::new();
        assert_eq!(client.get(&again.url).send().await.unwrap().status(), 200);
        let r = client.get(&p.url).header("Range", "bytes=4-7").send().await.unwrap();
        assert_eq!(r.status(), 206);
        assert_eq!(r.headers()["content-type"], "audio/flac");
        assert_eq!(r.headers()["transfermode.dlna.org"], "Streaming");
        assert_eq!(r.bytes().await.unwrap().as_ref(), b"0123");

        let port = ensure_started().await.unwrap();
        let missing = client.get(format!("http://127.0.0.1:{port}/stream/inconnu.flac")).send().await.unwrap();
        assert_eq!(missing.status(), 404);
        let _ = std::fs::remove_dir_all(&dir);

        // Même test : le serveur vit sur le runtime du premier test qui le démarre.
        a_converted_stream_seeks_by_time_and_folds_to_stereo().await;
    }

    /// Un WAVE 5.1 d'une seconde, converti pour un lecteur : stéréo, et saut par le temps.
    async fn a_converted_stream_seeks_by_time_and_folds_to_stereo() {
        use karbon_audio::decoder::{open_audio_decoder_from, DecoderOptions};
        use karbon_audio::encoder::{wav_header, write_wav_int, WavSampleFormat};

        let dir = std::env::temp_dir().join(format!("rm-media-seek-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("surround.wav");
        let planes: Vec<Vec<i32>> = (0..6).map(|c| (0..48_000).map(|n| ((n * (c + 3) * 37) % 20_000) - 10_000).collect()).collect();
        let slices: Vec<&[i32]> = planes.iter().map(Vec::as_slice).collect();
        let mut data = Vec::new();
        write_wav_int(&slices, 16, &mut data);
        let mut bytes = wav_header(48_000, 6, WavSampleFormat::Int { bits: 16 }, Some(data.len() as u64));
        bytes.extend(data);
        std::fs::write(&file, bytes).unwrap();

        let p = publish(&file, None, Ipv4Addr::LOCALHOST, Some(Conversion::stereo(StreamFormat::Flac)), Some(1.0)).await.unwrap();
        assert!(p.url.ends_with(".flac"));
        assert_eq!(p.features, DLNA_TRANSCODED);
        assert!(p.features.starts_with("DLNA.ORG_OP=10;"));

        let client = reqwest::Client::new();
        let decode = |body: &[u8]| {
            let mut decoder = open_audio_decoder_from(Box::new(std::io::Cursor::new(body.to_vec())), DecoderOptions::default()).unwrap();
            let channels = decoder.spec().channels;
            let mut frames = 0;
            while let Some(block) = decoder.next_block().unwrap() {
                frames += block.frames;
            }
            (channels, frames)
        };

        // Sans saut : tout le morceau, réduit en stéréo, sans en-tête de saut.
        let r = client.get(&p.url).send().await.unwrap();
        assert_eq!(r.status(), 200);
        assert!(r.headers().get("timeseekrange.dlna.org").is_none());
        assert_eq!(r.headers()["contentfeatures.dlna.org"], DLNA_TRANSCODED);
        assert_eq!(decode(&r.bytes().await.unwrap()), (2, 48_000));

        // Saut à 0,5 s (forme h:mm:ss) : la seconde moitié, et la plage servie en réponse.
        let r = client.get(&p.url).header("TimeSeekRange.dlna.org", "npt=0:00:00.500-").send().await.unwrap();
        assert_eq!(r.status(), 200);
        assert_eq!(r.headers()["timeseekrange.dlna.org"], "npt=0.500-1.000/1.000");
        assert_eq!(decode(&r.bytes().await.unwrap()), (2, 24_000));

        // Au-delà de la fin : refusé.
        let r = client.get(&p.url).header("TimeSeekRange.dlna.org", "npt=5-").send().await.unwrap();
        assert_eq!(r.status(), 416);

        // Fichier servi tel quel : l'en-tête est ignoré, le fichier part entier.
        let as_is = publish(&file, None, Ipv4Addr::LOCALHOST, None, Some(1.0)).await.unwrap();
        let r = client.get(&as_is.url).header("TimeSeekRange.dlna.org", "npt=0.5-").send().await.unwrap();
        assert_eq!(r.status(), 200);
        assert!(r.headers().get("timeseekrange.dlna.org").is_none());
        assert_eq!(r.bytes().await.unwrap().len() as u64, std::fs::metadata(&file).unwrap().len());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
