//! Essais sur de vraies stations, sans carte son : le lecteur de karbon-audio joue la
//! radio par le fournisseur du serveur dans une sortie muette qui mesure le son reçu.
//! Ignorés par défaut (réseau) : `cargo test -p rustmusic-server live_ -- --ignored --nocapture`.

use std::io;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use karbon_audio::decoder::{AudioBlock, AudioPlanes, AudioSpec};
use karbon_audio::output::{AudioOutput, HardwareFormat, HardwareSample, OutputOptions, OutputState};
use karbon_audio::player::{AudioPlayer, OutputOpener, PlaybackState, PlayerOptions};
use sqlx::SqlitePool;

use super::*;

/// Ce que la sortie muette a reçu : trames et crête.
#[derive(Default)]
struct Heard {
    frames: AtomicU64,
    peak: Mutex<f32>,
}

struct NullOutput {
    format: HardwareFormat,
    state: OutputState,
    played: u64,
    heard: Arc<Heard>,
}

impl AudioOutput for NullOutput {
    fn format(&self) -> &HardwareFormat {
        &self.format
    }
    fn state(&self) -> OutputState {
        self.state
    }
    fn set_dither(&mut self, _enabled: bool) {}
    fn write(&mut self, block: &AudioBlock<'_>, offset: usize) -> io::Result<usize> {
        let frames = block.frames - offset;
        let peak = match block.planes {
            AudioPlanes::Float(planes) => planes.iter().flat_map(|p| p[offset..block.frames].iter()).fold(0f32, |m, s| m.max(s.abs())),
            AudioPlanes::Int(planes) => {
                let full = match block.spec.format {
                    karbon_audio::decoder::SampleFormat::Int { bits } => (1i64 << (bits - 1)) as f32,
                    _ => 1.0,
                };
                planes.iter().flat_map(|p| p[offset..block.frames].iter()).fold(0f32, |m, s| m.max((*s as f32 / full).abs()))
            }
            AudioPlanes::Dsd(_) => 0.0,
        };
        let mut known = self.heard.peak.lock().unwrap();
        *known = known.max(peak);
        self.heard.frames.fetch_add(frames as u64, Ordering::Relaxed);
        self.played += frames as u64;
        self.state = OutputState::Playing;
        Ok(frames)
    }
    fn drain(&mut self) -> io::Result<()> {
        self.state = OutputState::Stopped;
        Ok(())
    }
    fn pause(&mut self) -> io::Result<()> {
        self.state = OutputState::Paused;
        Ok(())
    }
    fn resume(&mut self) -> io::Result<()> {
        self.state = OutputState::Playing;
        Ok(())
    }
    fn flush(&mut self) -> io::Result<()> {
        self.played = 0;
        Ok(())
    }
    fn played_frames(&self) -> io::Result<u64> {
        Ok(self.played)
    }
    fn latency_frames(&self) -> io::Result<u64> {
        Ok(0)
    }
    fn close(&mut self) -> io::Result<()> {
        self.state = OutputState::Closed;
        Ok(())
    }
}

fn null_opener(heard: Arc<Heard>) -> OutputOpener {
    Arc::new(move |spec: AudioSpec, _options: &OutputOptions| {
        let format = HardwareFormat {
            sample_rate: spec.sample_rate,
            channels: spec.channels,
            sample: HardwareSample::F32Le,
            valid_bits: 32,
            exclusive: false,
            bit_perfect: false,
            dop: false,
            period_frames: 1024,
            buffer_frames: 4096,
            note: None,
        };
        Ok(Box::new(NullOutput { format, state: OutputState::Stopped, played: 0, heard: heard.clone() }) as Box<dyn AudioOutput>)
    })
}

/// Une station Ogg de l'annuaire Radio Browser (la plus écoutée qui répond).
async fn ogg_station() -> Option<String> {
    let url = "https://all.api.radio-browser.info/json/stations/search?codec=OGG&order=clickcount&reverse=true&limit=10&hidebroken=true";
    let list: Vec<serde_json::Value> = relay_client().get(url).send().await.ok()?.json().await.ok()?;
    list.iter().filter_map(|s| s["url_resolved"].as_str()).find(|u| u.starts_with("http")).map(str::to_string)
}

/// Joue `url` 12 s dans la sortie muette et rend ce qui a été entendu.
async fn listen(url: &str) -> (karbon_audio::player::PlayerStatus, u64, f32, Option<LocalRadio>) {
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    let heard = Arc::new(Heard::default());
    let sources = provider(Handle::current(), pool);
    let opener = null_opener(heard.clone());
    let player = tokio::task::spawn_blocking(move || AudioPlayer::with_output(PlayerOptions::default(), opener, Some(sources))).await.unwrap().unwrap();
    set_station(Some(LocalRadio { station: "essai".into(), stream_url: url.into(), logo: None, title: None, profile_id: 0 }));
    player.play(radio_path(url)).unwrap();
    tokio::time::sleep(Duration::from_secs(12)).await;
    let status = player.status();
    let station = station_heard(&status);
    let _ = player.stop();
    let peak = *heard.peak.lock().unwrap();
    (status, heard.frames.load(Ordering::Relaxed), peak, station)
}

async fn check(label: &str, url: &str) -> Option<String> {
    let (status, frames, peak, station) = listen(url).await;
    let rate = status.source.map_or(0, |s| s.sample_rate);
    println!("── {label} : {url}");
    println!("   état {:?}, position {:.1} s, durée {:?}", status.state, status.position_seconds, status.duration_seconds);
    println!("   chaîne {:?}", status.chain);
    println!("   reçu {frames} trames ({:.1} s), crête {peak:.3}", frames as f64 / f64::from(rate.max(1)));
    println!("   tags du flux : {:?}", status.stream_tags.as_ref().map(|t| (t.title(), t.artist())));
    println!("   titre : {:?} ; erreur : {:?}", station.as_ref().and_then(|s| s.title.as_ref()), status.last_error);
    assert_eq!(status.state, PlaybackState::Playing, "{label} : la lecture s'est arrêtée ({:?})", status.last_error);
    assert!(frames > u64::from(rate) * 5, "{label} : moins de 5 s de son en 12 s");
    assert!(peak > 0.01, "{label} : rien que du silence");
    station.and_then(|s| s.title)
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "réseau : vraies stations"]
async fn live_radios_play_through_the_server_provider() {
    check("MP3", "https://icecast.radiofrance.fr/fip-midfi.mp3").await;
    check("AAC", "https://icecast.radiofrance.fr/fip-hifi.aac").await;
    // Station qui annonce ses titres (icy-metaint) : le titre doit remonter.
    let title = check("MP3 + ICY", "https://mangoradio.stream.laut.fm/mangoradio").await;
    assert!(title.is_some(), "titre ICY non remonté");
    match ogg_station().await {
        Some(url) => {
            check("Ogg", &url).await;
        }
        None => println!("── Ogg : aucune station trouvée dans l'annuaire"),
    }
}

/// Fréquence du cœur AAC, lue dans le premier en-tête ADTS suivi d'un autre.
async fn adts_core_rate(url: &str) -> Option<u32> {
    const RATES: [u32; 9] = [96_000, 88_200, 64_000, 48_000, 44_100, 32_000, 24_000, 22_050, 16_000];
    let mut response = relay_client().get(url).send().await.ok()?;
    let mut data = Vec::new();
    while data.len() < 16 * 1024 {
        data.extend_from_slice(&response.chunk().await.ok()??);
    }
    let sync = |i: usize| data.get(i) == Some(&0xFF) && data.get(i + 1).is_some_and(|b| b & 0xF6 == 0xF0);
    (0..data.len().saturating_sub(7)).find_map(|i| {
        let length = usize::from(data[i + 3] & 3) << 11 | usize::from(data[i + 4]) << 3 | usize::from(data[i + 5] >> 5);
        (sync(i) && sync(i + length)).then(|| RATES.get(usize::from(data[i + 2] >> 2 & 15)).copied())?
    })
}

/// AAC+ : le cœur du flux est à demi-fréquence, le son entier (SBR) sort au double.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "réseau : vraie station"]
async fn live_aac_plus_plays_at_full_rate() {
    let url = "https://ice1.somafm.com/groovesalad-64-aac";
    let core = adts_core_rate(url).await.expect("en-tête ADTS");
    let (status, _, peak, _) = listen(url).await;
    let rate = status.source.map(|s| s.sample_rate);
    println!("cœur {core} Hz, sortie {rate:?}, crête {peak:.3}");
    assert!(core <= 24_000, "la station n'est plus en AAC+");
    assert_eq!(rate, Some(core * 2), "aigus perdus");
    assert!(peak > 0.01, "rien que du silence");
}

#[test]
#[ignore = "matériel : sorties audio de la machine"]
fn live_output_capabilities() {
    println!("défaut : {:?}", karbon_audio::output::device_capabilities(None));
    for device in karbon_audio::output::list_output_devices().unwrap() {
        println!("{} : {:?}", device.name, karbon_audio::output::device_capabilities(Some(&device.id)));
    }
}
