//! Coupe d'une piste : mêmes échantillons que le fichier, bout à bout sans trou ni doublon.

use std::io::Read;
use std::path::{Path, PathBuf};

use axum::http::header::{ACCEPT_RANGES, CONTENT_LENGTH, CONTENT_TYPE, RANGE};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use karbon_audio::decoder::{AudioDecoder, AudioPlanes, DecoderOptions, TrackId, open_audio_track};
use karbon_audio::library::TrackRef;
use karbon_audio::streaming::{ClientFormats, StreamFormat, StreamOptions};
use karbon_audio::transcoder::{TranscodeContainer, TranscodeOptions, Transcoder};

use super::bounds::CueBounds;
use super::decoder::CueDecoder;
use super::stream::CueStream;
use crate::service::library::cue_bounds;
use crate::utils::http::audio_response::audio_response;

const RATE: u32 = 44_100;
/// Trois pistes : des bornes qui ne tombent pas sur un bloc FLAC.
const CUTS: [CueBounds; 3] = [
    CueBounds { start: 0, end: Some(101) },
    CueBounds { start: 101, end: Some(260) },
    CueBounds { start: 260, end: None },
];

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("rustmusic-cut-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    /// Six secondes de bruit : aucun passage ne ressemble à un autre.
    fn wav(&self) -> PathBuf {
        let (frames, mut seed) = (RATE * 6, 1u32);
        let mut bytes = karbon_audio::encoder::wav_header(RATE, 2, karbon_audio::encoder::WavSampleFormat::Int { bits: 16 }, Some(u64::from(frames) * 4));
        for _ in 0..frames * 2 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            bytes.extend_from_slice(&((seed >> 16) as i16 / 4).to_le_bytes());
        }
        self.write("album.wav", &bytes)
    }

    fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn converted(&self, name: &str, container: TranscodeContainer) -> PathBuf {
        let decoder = open_audio_track(&self.wav(), TrackId::WHOLE, DecoderOptions::default()).unwrap();
        let mut bytes = Vec::new();
        Transcoder::new(decoder, TranscodeOptions::new(container)).unwrap().read_to_end(&mut bytes).unwrap();
        self.write(name, &bytes)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

/// Tous les échantillons, canaux entrelacés, en virgule flottante.
fn samples(decoder: &mut dyn AudioDecoder) -> Vec<f32> {
    let mut out = Vec::new();
    while let Some(block) = decoder.next_block().unwrap() {
        for frame in 0..block.frames {
            match &block.planes {
                AudioPlanes::Int(planes) => out.extend(planes.iter().map(|p| p[frame] as f32)),
                AudioPlanes::Float(planes) => out.extend(planes.iter().map(|p| p[frame])),
                AudioPlanes::Dsd(_) => panic!("DSD inattendu"),
            }
        }
    }
    out
}

fn whole(file: &Path) -> Vec<f32> {
    samples(open_audio_track(file, TrackId::WHOLE, DecoderOptions::default()).unwrap().as_mut())
}

fn pieces(file: &Path) -> Vec<Vec<f32>> {
    CUTS.iter().map(|bounds| samples(&mut CueDecoder::open(file, *bounds).unwrap())).collect()
}

#[test]
fn the_tracks_put_end_to_end_are_the_album() {
    let folder = Folder::new();
    for file in [folder.wav(), folder.converted("album.flac", TranscodeContainer::Flac)] {
        let pieces = pieces(&file);
        assert_eq!(pieces[0].len(), (101 * RATE as usize / 75) * 2);
        assert_eq!(pieces[1].len(), (260 * RATE as usize / 75 - 101 * RATE as usize / 75) * 2);
        assert!(pieces.concat() == whole(&file), "{}", file.display());
    }
}

/// Avec perte, le décodeur reprend en cours de fichier : même longueur, même son à très peu près.
#[test]
fn lossy_tracks_keep_the_length_and_the_sound() {
    let folder = Folder::new();
    for file in [folder.converted("album.aac", TranscodeContainer::Aac), fixture("opus_cuesheet.opus")] {
        let (joined, whole) = (pieces(&file).concat(), whole(&file));
        assert_eq!(joined.len(), whole.len(), "{}", file.display());
        let worst = joined.iter().zip(&whole).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        assert!(worst < 0.01, "{} : écart de {worst}", file.display());
    }
}

#[test]
fn seeking_stays_inside_the_track() {
    let folder = Folder::new();
    let file = folder.converted("album.flac", TranscodeContainer::Flac);
    let expected = &pieces(&file)[1];
    let mut track = CueDecoder::open(&file, CUTS[1]).unwrap();
    assert_eq!(track.total_frames(), Some(expected.len() as u64 / 2));
    assert_eq!(track.seek(12_345).unwrap(), 12_345);
    assert!(samples(&mut track) == expected[12_345 * 2..]);
    assert_eq!(track.seek(0).unwrap(), 0);
    assert!(samples(&mut track) == *expected);
    track.seek(u64::MAX / 4).unwrap();
    assert!(samples(&mut track).is_empty(), "au-delà de la fin : rien de la piste suivante");

    assert!(CueDecoder::open(&file, CueBounds { start: 75 * 60, end: None }).is_err(), "début après la fin du fichier");
}

fn streamed(file: &Path, bounds: CueBounds, options: &StreamOptions) -> (Vec<u8>, &'static str) {
    let mut stream = CueStream::open(file, bounds, options, &ClientFormats::browser()).unwrap();
    let mut bytes = Vec::new();
    stream.read_to_end(&mut bytes).unwrap();
    (bytes, stream.mime_type())
}

#[test]
fn the_stream_is_a_lossless_file_of_the_track_alone() {
    let folder = Folder::new();
    let file = folder.converted("album.flac", TranscodeContainer::Flac);
    let expected = &pieces(&file)[1];
    for (format, mime, name) in [(StreamFormat::Auto, "audio/flac", "p.flac"), (StreamFormat::Wav, "audio/wav", "p.wav")] {
        let (bytes, served) = streamed(&file, CUTS[1], &StreamOptions { format, ..StreamOptions::default() });
        assert_eq!(served, mime);
        assert!(whole(&folder.write(name, &bytes)) == *expected, "{mime}");
    }

    // Reprise à une seconde : la fin de la piste, rien de la suivante.
    let (bytes, _) = streamed(&file, CUTS[1], &StreamOptions { start_seconds: 1.0, ..StreamOptions::default() });
    let rest = whole(&folder.write("suite.flac", &bytes));
    assert!(!rest.is_empty() && rest.len() < expected.len() && *rest == expected[expected.len() - rest.len()..]);
    assert!((expected.len() - rest.len()) / 2 <= RATE as usize, "pas après la seconde demandée");
}

/// La réponse du serveur : la piste seule, jamais le fichier, même quand on demande l'original ou une plage.
#[tokio::test]
async fn the_server_never_sends_the_whole_file() {
    let folder = Folder::new();
    let file = folder.converted("album.flac", TranscodeContainer::Flac);
    let expected = pieces(&file)[1].clone();
    let path = format!("{}#cue/2", file.display());
    cue_bounds::tests_registry().lock().unwrap().insert(path.clone(), CUTS[1]);

    let mut ranged = HeaderMap::new();
    ranged.insert(RANGE, HeaderValue::from_static("bytes=0-99"));
    for (format, headers) in [(StreamFormat::Original, HeaderMap::new()), (StreamFormat::Auto, ranged)] {
        let options = StreamOptions { format, ..StreamOptions::default() };
        let response = audio_response(TrackRef::from(PathBuf::from(&path)), options, &ClientFormats::browser(), &headers).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[CONTENT_TYPE], "audio/flac");
        assert_eq!(response.headers()["x-transcoded"], "1");
        assert!(response.headers().get(CONTENT_LENGTH).is_none() && response.headers().get(ACCEPT_RANGES).is_none());
        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert!(whole(&folder.write("recu.flac", &body)) == expected);
    }

    // Piste sans bornes connues : une erreur, pas l'album.
    let unknown = format!("{}#cue/9", file.display());
    assert!(audio_response(TrackRef::from(PathBuf::from(unknown)), StreamOptions::default(), &ClientFormats::browser(), &HeaderMap::new()).await.is_err());
}

/// Le cache des conversions garde chaque piste à part, et une feuille corrigée change de clé.
#[tokio::test]
async fn each_track_has_its_own_cached_file() {
    use crate::service::transcode::cache_key::{CacheVariant, OutputFormat, SourceStamp};
    use crate::service::transcode::transcode_cache::{DEFAULT_MAX_BYTES, TranscodeCache};
    let server = crate::test_support::TestServer::empty().await;
    let folder = Folder::new();
    let file = folder.converted("album.flac", TranscodeContainer::Flac);
    let cache = std::sync::Arc::new(TranscodeCache::new(server.state.db.pool().clone(), folder.0.join("cache"), DEFAULT_MAX_BYTES));
    let variant = |n: usize| CacheVariant {
        library_path: format!("{}#cue/{n}", file.display()),
        source: SourceStamp::read(&file).unwrap(),
        format: OutputFormat::Flac,
        bitrate: None,
        sample_rate: RATE,
        channels: 2,
        bits: Some(16),
        cue: Some(CUTS[n - 1]),
    };
    let expected = pieces(&file);
    for n in 1..=3 {
        let track = TrackRef::from(PathBuf::from(variant(n).library_path));
        let cached = cache.fetch(variant(n), track, None).await.unwrap_or_else(|_| panic!("piste {n}"));
        assert!(whole(&cached.path) == expected[n - 1], "piste {n}");
    }
    assert_ne!(variant(1).key(), variant(2).key());
    assert_ne!(variant(2).key(), CacheVariant { cue: Some(CueBounds { start: 102, end: Some(260) }), ..variant(2) }.key());
    server.cleanup().await;
}
