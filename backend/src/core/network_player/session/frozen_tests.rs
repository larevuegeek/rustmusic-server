//! Ce que reçoit un lecteur qui lit nos fichiers, figé avant la conversion en WAV : mêmes
//! commandes, mêmes adresses, mêmes en-têtes, mêmes octets. `RUSTMUSIC_FREEZE=1` réécrit la référence.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::fake_renderer::{block_on, Behaviour, Failure, FakeRenderer};
use super::*;
use crate::app::events;

const REFERENCE: &str = "tests/network/as_is.txt";

pub(super) fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join(name)
}

/// Un DSF factice : le lecteur le reçoit sans que RustMusic le décode.
fn dsf() -> PathBuf {
    let path = std::env::temp_dir().join("rustmusic-fige.dsf");
    std::fs::write(&path, b"DSD essai").unwrap();
    path
}

/// L'adresse change à chaque publication : seules sa forme et son extension comptent.
fn stable(text: &str) -> String {
    let address = regex::Regex::new(r"http://127\.0\.0\.1:\d+/(stream|art)/[0-9a-f]{32}").unwrap();
    address.replace_all(text, "http://HOTE/$1/JETON").into_owned()
}

/// Attend l'événement `name` (le dernier publié sous ce nom), dans le délai.
pub(super) async fn event(name: &str, wait: Duration) -> Option<serde_json::Value> {
    let until = Instant::now() + wait;
    while Instant::now() < until {
        if let Some(payload) = events::latest(name) {
            return Some(payload);
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    None
}

/// Lecteur choisi, événements des essais précédents oubliés.
pub(super) async fn choose(fake: &FakeRenderer) {
    select(Some(fake.renderer())).await;
    events::clear(&["track-advanced", "playback-ended", "network-player-error"]);
}

/// Joue `path` et rend tout ce que le lecteur a reçu.
async fn transcript(path: &Path, sinks: Option<&'static str>) -> String {
    let fake = FakeRenderer::start(Behaviour { sinks, plays: Duration::from_secs(60), ..Behaviour::default() }).await;
    choose(&fake).await;
    let result = play(path.to_path_buf()).await;
    let mut out = format!("== {} | {}\n", path.file_name().unwrap().to_string_lossy(), sinks.unwrap_or("(muet)"));
    if let Err(e) = result {
        out.push_str(&format!("refus : {e}\n"));
    } else {
        let got = fake.last_fetched(1).await;
        out.push_str(&format!("HTTP {}, {} octets, md5 {:x}\n", got.status, got.body.len(), md5::compute(&got.body)));
        let mut headers: Vec<_> = got.headers.iter().filter(|(n, _)| !["date", "last-modified", "etag"].contains(&n.as_str())).collect();
        headers.sort_by_key(|(n, _)| n.as_str().to_string());
        for (name, value) in headers {
            out.push_str(&format!("{name}: {}\n", value.to_str().unwrap()));
        }
    }
    select(None).await;
    for (action, body) in fake.calls() {
        out.push_str(&format!("{action} {}\n", stable(&body)));
    }
    out
}

const EVERYTHING: &str = "http-get:*:audio/mpeg:DLNA.ORG_PN=MP3,http-get:*:audio/x-flac:*,http-get:*:audio/wav:*,http-get:*:audio/mp4:*,\
http-get:*:audio/aiff:*,http-get:*:audio/ogg:*,http-get:*:audio/x-dsd:*";

#[test]
fn a_player_that_reads_our_files_gets_exactly_what_it_always_got() {
    let files = ["alac_long.m4a", "flac16.flac", "flac24.flac", "ac3_51.ac3"].map(fixture);
    let cue = PathBuf::from(crate::core::cue::virtual_path::build(fixture("flac16.flac").to_str().unwrap(), 57));
    crate::service::library::cue_bounds::tests_registry().lock().unwrap().insert(cue.to_string_lossy().into(), crate::core::cue::bounds::CueBounds { start: 3, end: Some(9) });

    let seen = block_on(async {
        let mut out = String::new();
        for file in files.iter().chain([&dsf()]) {
            // Tout annoncé, rien annoncé, service absent, joker.
            for sinks in [Some(EVERYTHING), Some(""), None, Some("http-get:*:*:*")] {
                out.push_str(&transcript(file, sinks).await);
            }
        }
        // Format absent, FLAC annoncé : converti en FLAC comme avant, WAV annoncé ou non.
        for sinks in ["http-get:*:audio/x-flac:*", "http-get:*:audio/x-flac:*,http-get:*:audio/wav:*"] {
            for file in [fixture("alac_long.m4a"), fixture("ac3_51.ac3"), cue.clone()] {
                out.push_str(&transcript(&file, Some(sinks)).await);
            }
        }
        // Piste CUE vers un lecteur de WAV seul, et ni le format ni une conversion possible.
        out.push_str(&transcript(&cue, Some("http-get:*:audio/wav:*")).await);
        for file in [fixture("alac_long.m4a"), dsf()] {
            out.push_str(&transcript(&file, Some("http-get:*:audio/mpeg:*")).await);
        }
        out
    });
    let reference = Path::new(env!("CARGO_MANIFEST_DIR")).join(REFERENCE);
    if std::env::var_os("RUSTMUSIC_FREEZE").is_some() {
        std::fs::create_dir_all(reference.parent().unwrap()).unwrap();
        std::fs::write(&reference, &seen).unwrap();
    }
    let expected = std::fs::read_to_string(&reference).unwrap().replace("\r\n", "\n");
    for (now, before) in seen.lines().zip(expected.lines()) {
        assert_eq!(now, before);
    }
    assert_eq!(seen.len(), expected.len());
}

#[test]
fn the_player_still_chains_and_ends_tracks_itself() {
    block_on(async {
        let fake = FakeRenderer::start(Behaviour { sinks: Some(EVERYTHING), plays: Duration::from_secs(2), ..Behaviour::default() }).await;
        choose(&fake).await;
        let (first, second) = (fixture("flac16.flac"), fixture("alac_long.m4a"));
        let before = advances();
        play(first).await.unwrap();
        set_next(Some(second.clone())).await;
        assert_eq!(event("track-advanced", Duration::from_secs(6)).await, Some(second.to_string_lossy().into()));
        assert_eq!(event("playback-ended", Duration::from_secs(8)).await, Some(second.to_string_lossy().into()));
        assert_eq!(advances(), before + 1);
        select(None).await;
        assert_eq!(fake.loaded_mimes(), ["audio/flac"]);
        assert_eq!(fake.count("SetNextAVTransportURI"), 1);
    });
}

#[test]
fn a_refusal_without_wav_stays_the_same_error() {
    block_on(async {
        let sinks = "http-get:*:audio/mp4:*,http-get:*:audio/mpeg:*";
        let fails = vec![("audio/mp4", Failure::Refuses(714))];
        let fake = FakeRenderer::start(Behaviour { sinks: Some(sinks), fails, plays: Duration::from_secs(60) }).await;
        choose(&fake).await;
        let error = play(fixture("alac_long.m4a")).await.unwrap_err();
        assert_eq!(error, "SetAVTransportURI refusé (500 Internal Server Error) : 714 essai");
        // Une fois, puis arrêt et second essai de la même adresse.
        assert_eq!(fake.loaded_mimes(), ["audio/mp4", "audio/mp4"]);
        select(None).await;
    });
}

#[test]
fn a_player_that_never_starts_is_still_reported_after_ten_seconds() {
    block_on(async {
        let fails = vec![("audio/mp4", Failure::NeverStarts)];
        let fake = FakeRenderer::start(Behaviour { sinks: Some("http-get:*:audio/mp4:*"), fails, plays: Duration::from_secs(60) }).await;
        choose(&fake).await;
        play(fixture("alac_long.m4a")).await.unwrap();
        let started = Instant::now();
        let error = event("network-player-error", Duration::from_secs(20)).await;
        assert_eq!(error, Some("Ampli d'essai n'a pas démarré la lecture".into()));
        assert!(started.elapsed() > Duration::from_secs(9) && snapshot().ended);
        assert_eq!(fake.loaded_mimes(), ["audio/mp4"]);
        select(None).await;
    });
}
