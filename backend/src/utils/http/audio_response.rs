//! Réponse HTTP d'un fichier audio (moteur karbon-audio) : servi tel quel avec
//! reprise par `Range` quand le client sait le lire, sinon transcodé au fil de
//! l'eau dans le meilleur format qu'il accepte (FLAC, WAVE, puis AAC). Partagée
//! par les morceaux, les épisodes, Subsonic, le serveur DLNA et les lecteurs réseau.
//!
//! Un navigateur lit FLAC, WAVE, MP3, AAC, Vorbis et Opus. Une application dit ce
//! qu'elle décode par l'en-tête `X-RustMusic-Codecs` (ou `?codecs=`, pour un lecteur
//! qui ne pose pas d'en-tête) : `flac,alac,mp3,aac,dsd…` (voir `ClientCodec`).
//!
//! Conversions : quand la même conversion a déjà été faite pour un téléchargement, le
//! fichier du cache part à la place du flux (taille connue, reprise par `Range`). Une
//! conversion au fil de l'eau occupe une place de la limite des conversions simultanées
//! jusqu'à la fin de l'envoi (ou le départ du client) ; tout est pris : 503 après 10 s.
//! [`download_response`] convertit d'abord en entier dans le cache, puis sert le fichier.

use std::io::{Read, SeekFrom};

use axum::body::Body;
use axum::http::header::{ACCEPT_RANGES, CACHE_CONTROL, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, RANGE};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::Response;
use karbon::error::{AppError, AppResult};
use karbon_audio::library::TrackRef;
use karbon_audio::streaming::{AudioStream, ClientFormats, StreamOptions, open_stream_for};
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio_stream::StreamExt;
use tokio_stream::wrappers::ReceiverStream;

use crate::service::transcode::cache_key::{CacheVariant, OutputFormat, SourceStamp};
use crate::service::transcode::conversion_limit::{BUSY_MESSAGE, ConversionPermit, WAIT, limiter};
use crate::service::transcode::transcode_cache::{self, CachedFile, FillError};
use crate::utils::http::api_error::ApiResult;
use crate::utils::http::command_reply::CommandError;

/// Taille des blocs envoyés au navigateur.
const CHUNK: usize = 64 * 1024;

/// En-tête de diagnostic : d'où vient un fichier converti (`hit`, `stored`, `temporary`).
const CACHE_HEADER: &str = "x-transcode-cache";

/// Débits AAC acceptés, en kbit/s : en dessous, la musique s'abîme trop ; au-dessus,
/// autant écouter sans perte.
const LOSSY_KBPS: std::ops::RangeInclusive<u32> = 32..=320;

/// Débit d'un flux AAC (bits par seconde) demandé en kbit/s, borné.
pub fn lossy_bitrate(kbps: u32) -> u32 {
    kbps.clamp(*LOSSY_KBPS.start(), *LOSSY_KBPS.end()) * 1000
}

/// En-tête où une application annonce les formats qu'elle décode.
pub const CODECS_HEADER: &str = "x-rustmusic-codecs";

/// Ce que décode le client de la requête : `?codecs=`, sinon l'en-tête
/// `X-RustMusic-Codecs`, sinon un navigateur. Une liste sans aucun format connu
/// compte comme absente.
pub fn client_formats(headers: &HeaderMap, query: Option<&str>) -> ClientFormats {
    query
        .or_else(|| headers.get(CODECS_HEADER).and_then(|value| value.to_str().ok()))
        .map(ClientFormats::parse)
        .filter(|formats| !formats.is_empty())
        .unwrap_or_else(ClientFormats::browser)
}

/// Le flux d'une piste, ouvert hors du runtime async (lecture d'en-têtes, éventuel
/// décodeur), avec l'état du fichier source quand il est transcodé (clé du cache).
async fn open_audio(track: TrackRef, options: StreamOptions, client: ClientFormats) -> ApiResult<(AudioStream, Option<SourceStamp>)> {
    tokio::task::spawn_blocking(move || {
        let stream = open_stream_for(track.clone(), &options, &client)?;
        let stamp = if stream.is_transcoded() { SourceStamp::read(&track.path).ok() } else { None };
        Ok::<_, std::io::Error>((stream, stamp))
    })
    .await
    .map_err(|e| AppError::internal(e, "Lecture impossible"))?
    .map_err(|e| match e.kind() {
        std::io::ErrorKind::Unsupported => CommandError::invalid(
            "no_common_format",
            "Aucun format commun : le client doit lire au moins le FLAC, le WAVE ou l'AAC.",
        )
        .into(),
        _ => AppError::internal(e, "Lecture impossible").into(),
    })
}

/// La conversion qu'un flux transcodé représente, si elle peut venir du cache.
fn variant_of(track: &TrackRef, options: &StreamOptions, stream: &AudioStream, stamp: Option<SourceStamp>) -> Option<CacheVariant> {
    let format = OutputFormat::from_mime(stream.mime_type())?;
    CacheVariant::of(track, options, format, stream.spec(), stamp?)
}

/// Une place pour convertir, ou le refus (503) après l'attente.
async fn conversion_permit() -> ApiResult<ConversionPermit<'static>> {
    limiter().acquire(WAIT).await.ok_or_else(|| CommandError::unavailable("conversions_busy", BUSY_MESSAGE).into())
}

pub async fn audio_response(track: impl Into<TrackRef>, options: StreamOptions, client: &ClientFormats, headers: &HeaderMap) -> ApiResult<Response> {
    let track: TrackRef = track.into();
    let (stream, stamp) = open_audio(track.clone(), options.clone(), client.clone()).await?;

    if !stream.is_transcoded() {
        return Ok(stream_response(stream, headers, None)?);
    }

    //Déjà convertie pour un téléchargement : le fichier, avec reprise par plage
    let cache = transcode_cache::global();
    if let (Some(cache), Some(variant)) = (cache, variant_of(&track, &options, &stream, stamp))
        && let Some(file) = cache.lookup(&variant).await
    {
        match file_response(&file, headers).await {
            Ok(response) => return Ok(response),
            Err(e) => tracing::debug!("Fichier du cache indisponible ({}), conversion au fil de l'eau : {e}", file.path.display()),
        }
    }

    let permit = conversion_permit().await?;
    Ok(stream_response(stream, headers, Some(permit))?)
}

/// Téléchargement : le fichier tel quel s'il n'est pas converti ; converti, le fichier
/// complet du cache des conversions (converti maintenant s'il n'y est pas), avec sa
/// taille et la reprise par `Range`. Cache coupé : conversion au fil de l'eau. Les refus
/// portent un code (`conversions_busy`…) que les applications traduisent.
pub async fn download_response(track: TrackRef, options: StreamOptions, client: &ClientFormats, headers: &HeaderMap, track_id: Option<String>) -> ApiResult<Response> {
    let (stream, stamp) = open_audio(track.clone(), options.clone(), client.clone()).await?;

    if !stream.is_transcoded() {
        return Ok(stream_response(stream, headers, None)?);
    }

    let cache = transcode_cache::global().filter(|cache| cache.enabled());
    let (Some(cache), Some(variant)) = (cache, variant_of(&track, &options, &stream, stamp)) else {
        let permit = limiter().acquire(WAIT).await.ok_or_else(busy)?;
        return Ok(stream_response(stream, headers, Some(permit))?);
    };
    drop(stream);

    //Un fichier évincé entre la conversion et l'envoi : une seconde chance
    for _ in 0..2 {
        let file = cache.fetch(variant.clone(), track.clone(), track_id.clone()).await.map_err(|e| match e {
            FillError::Busy => busy(),
            FillError::Failed => AppError::Failure("Conversion du morceau impossible.".into()).into(),
        })?;
        match file_response(&file, headers).await {
            Ok(response) => return Ok(response),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(AppError::internal(e, "Lecture impossible").into()),
        }
    }
    Err(CommandError::unavailable("transcode_cache_entry_evicted", "Le fichier converti vient d'être retiré du cache, réessayez.").into())
}

/// Refus quand toutes les places de conversion restent prises.
fn busy() -> crate::utils::http::api_error::ApiError {
    CommandError::unavailable("conversions_busy", BUSY_MESSAGE).into()
}

/// Un fichier converti (cache ou temporaire), avec sa taille et la reprise par `Range`.
async fn file_response(file: &CachedFile, headers: &HeaderMap) -> std::io::Result<Response> {
    let mut handle = tokio::fs::File::open(&file.path).await?;
    let total = handle.metadata().await?.len();

    let response = Response::builder()
        .header(CONTENT_TYPE, file.format.mime_type())
        .header(CACHE_CONTROL, "private, no-transform")
        .header(ACCEPT_RANGES, "bytes")
        .header(CACHE_HEADER, file.origin.header());

    let (response, start, length) = match parse_range(headers) {
        Some((start, end)) => match byte_span(start, end, total) {
            Some((start, end)) => {
                let length = end - start + 1;
                let response = response
                    .status(StatusCode::PARTIAL_CONTENT)
                    .header(CONTENT_RANGE, format!("bytes {start}-{end}/{total}"))
                    .header(CONTENT_LENGTH, length);
                (response, start, length)
            }
            None => {
                return response
                    .status(StatusCode::RANGE_NOT_SATISFIABLE)
                    .header(CONTENT_RANGE, format!("bytes */{total}"))
                    .body(Body::empty())
                    .map_err(std::io::Error::other);
            }
        },
        None => (response.header(CONTENT_LENGTH, total), 0, total),
    };

    if start > 0 {
        handle.seek(SeekFrom::Start(start)).await?;
    }

    //Le fichier temporaire vit tant que la réponse l'envoie
    let keep = file.keep.clone();
    let body = tokio_util::io::ReaderStream::with_capacity(handle.take(length), CHUNK).map(move |chunk| {
        let _hold = keep.as_ref();
        chunk
    });

    response.body(Body::from_stream(body)).map_err(std::io::Error::other)
}

/// Plage d'octets demandée, bornée au fichier ; `None` si elle tombe hors du fichier.
fn byte_span(start: u64, end: Option<u64>, total: u64) -> Option<(u64, u64)> {
    if start >= total {
        return None;
    }
    let end = end.unwrap_or(total - 1).min(total - 1);
    (end >= start).then_some((start, end))
}

/// Un flux ouvert : le fichier tel quel (avec reprise par `Range`), ou la conversion au
/// fil de l'eau, qui garde sa place (`permit`) jusqu'à la fin de l'envoi.
fn stream_response(mut stream: AudioStream, headers: &HeaderMap, permit: Option<ConversionPermit<'static>>) -> AppResult<Response> {
    let total = stream.content_length();

    //Reprise : seulement sur un fichier servi tel quel (taille connue)
    let span = match (parse_range(headers), total) {
        (Some((start, end)), Some(total)) => byte_span(start, end, total).map(|(start, end)| (start, end, total)),
        _ => None,
    };

    let mut response = Response::builder()
        .header(CONTENT_TYPE, stream.mime_type())
        .header(CACHE_CONTROL, "private, no-transform");

    //Combien d'octets envoyer (None = jusqu'à la fin du flux transcodé)
    let mut remaining: Option<u64> = None;
    let mut seek_to = 0;

    match (span, total) {
        (Some((start, end, total)), _) => {
            let length = end - start + 1;
            remaining = Some(length);
            seek_to = start;
            response = response
                .status(StatusCode::PARTIAL_CONTENT)
                .header(ACCEPT_RANGES, "bytes")
                .header(CONTENT_RANGE, format!("bytes {start}-{end}/{total}"))
                .header(CONTENT_LENGTH, length);
        }
        (None, Some(total)) => {
            response = response.header(ACCEPT_RANGES, "bytes").header(CONTENT_LENGTH, total);
        }
        (None, None) => {
            response = response.header("x-transcoded", HeaderValue::from_static("1"));
        }
    }

    //Lecture bloquante dans un thread, poussée vers le corps de la réponse
    let (sender, receiver) = tokio::sync::mpsc::channel::<std::io::Result<Vec<u8>>>(8);

    tokio::task::spawn_blocking(move || {
        //La place de la conversion est rendue à la sortie de ce thread : fin du flux,
        //erreur, ou client parti
        let _permit = permit;
        let mut buffer = vec![0u8; CHUNK];

        if seek_to > 0
            && let Err(error) = stream.seek_bytes(seek_to)
        {
            let _ = sender.blocking_send(Err(error));
            return;
        }

        loop {
            let want = remaining.map_or(CHUNK, |left| (left as usize).min(CHUNK));
            if want == 0 {
                break;
            }

            let chunk = match stream.read(&mut buffer[..want]) {
                Ok(0) => break,
                Ok(count) => {
                    if let Some(left) = remaining.as_mut() {
                        *left -= count as u64;
                    }
                    Ok(buffer[..count].to_vec())
                }
                Err(error) => Err(error),
            };

            let failed = chunk.is_err();

            //Client parti (piste suivante, onglet fermé) : on arrête de lire
            if sender.blocking_send(chunk).is_err() || failed {
                break;
            }
        }
    });

    response
        .body(Body::from_stream(ReceiverStream::new(receiver)))
        .map_err(|e| AppError::internal(e, "Réponse impossible"))
}

/// `Range: bytes=début-[fin]` (un seul intervalle, la forme qu'envoient les navigateurs).
pub fn parse_range(headers: &HeaderMap) -> Option<(u64, Option<u64>)> {
    let value = headers.get(RANGE)?.to_str().ok()?.strip_prefix("bytes=")?;
    let (start, end) = value.split_once('-')?;

    let start = start.trim().parse().ok()?;
    let end = end.trim();
    let end = if end.is_empty() { None } else { Some(end.parse().ok()?) };

    Some((start, end))
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::transcode::transcode_cache::CacheOrigin;

    #[test]
    fn reads_browser_ranges() {
        let mut headers = HeaderMap::new();
        headers.insert(RANGE, HeaderValue::from_static("bytes=100-"));
        assert_eq!(parse_range(&headers), Some((100, None)));

        headers.insert(RANGE, HeaderValue::from_static("bytes=0-1023"));
        assert_eq!(parse_range(&headers), Some((0, Some(1023))));

        headers.insert(RANGE, HeaderValue::from_static("items=0-1"));
        assert_eq!(parse_range(&headers), None);
    }

    #[test]
    fn byte_spans_stay_inside_the_file() {
        assert_eq!(byte_span(0, None, 10), Some((0, 9)));
        assert_eq!(byte_span(4, Some(100), 10), Some((4, 9)));
        assert_eq!(byte_span(10, None, 10), None);
        assert_eq!(byte_span(5, Some(2), 10), None);
    }

    #[tokio::test]
    async fn converted_files_are_served_with_their_length_and_ranges() {
        let path = std::env::temp_dir().join(format!("rustmusic-range-{}.flac", uuid::Uuid::new_v4()));
        std::fs::write(&path, (0..100u8).collect::<Vec<u8>>()).unwrap();
        let file = CachedFile { path: path.clone(), format: OutputFormat::Flac, origin: CacheOrigin::Hit, keep: None };

        let response = file_response(&file, &HeaderMap::new()).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[CONTENT_LENGTH], "100");
        assert_eq!(response.headers()[ACCEPT_RANGES], "bytes");
        assert_eq!(response.headers()[CONTENT_TYPE], "audio/flac");

        let mut headers = HeaderMap::new();
        headers.insert(RANGE, HeaderValue::from_static("bytes=90-"));
        let response = file_response(&file, &headers).await.unwrap();
        assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(response.headers()[CONTENT_RANGE], "bytes 90-99/100");
        let body = axum::body::to_bytes(response.into_body(), 1024).await.unwrap();
        assert_eq!(body.as_ref(), (90..100u8).collect::<Vec<u8>>().as_slice());

        headers.insert(RANGE, HeaderValue::from_static("bytes=100-"));
        let response = file_response(&file, &headers).await.unwrap();
        assert_eq!(response.status(), StatusCode::RANGE_NOT_SATISFIABLE);

        std::fs::remove_file(&path).unwrap();
    }
}
