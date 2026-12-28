//! Essai sur un vrai appareil AirPlay du réseau, par le même chemin que l'interface :
//! deux tonalités enchaînées (pause, reprise, déplacement), puis deux radios.
//! Ignoré par défaut (son sur l'appareil) :
//! `cargo test -p rustmusic-server live_airplay -- --ignored --nocapture`
//! `RUSTMUSIC_AIRPLAY=<morceau du nom>` choisit l'appareil (sinon le premier trouvé).

use std::path::PathBuf;
use std::time::Duration;

use sqlx::SqlitePool;

use super::*;
use crate::core::network_player::airplay::choice::AirplayChoice;
use crate::core::network_player::airplay::device::discover;

/// Tonalité stéréo 16 bits 44,1 kHz à −20 dB, avec 50 ms de fondu à chaque bout.
fn tone(name: &str, hz: f32, seconds: u32) -> PathBuf {
    let rate = 44_100u32;
    let frames = rate * seconds;
    let mut data = Vec::with_capacity(frames as usize * 4);
    for i in 0..frames {
        let fade = (i.min(frames - 1 - i) as f32 / (rate as f32 * 0.05)).min(1.0);
        let sample = ((i as f32 * hz * std::f32::consts::TAU / rate as f32).sin() * 0.1 * fade * 32_767.0) as i16;
        data.extend_from_slice(&sample.to_le_bytes());
        data.extend_from_slice(&sample.to_le_bytes());
    }
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&rate.to_le_bytes());
    wav.extend_from_slice(&(rate * 4).to_le_bytes());
    wav.extend_from_slice(&4u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
    wav.extend_from_slice(&data);
    let path = std::env::temp_dir().join(name);
    std::fs::write(&path, wav).unwrap();
    path
}

async fn show(label: &str) -> Value {
    let status = NetworkOutputService::status().await;
    println!(
        "   {label:<22} index {} · lecture {} · pause {} · position {:.1} s / {:.1} s · volume {} · radio {} · titre {}",
        status["index"], status["playing"], status["paused"], status["position"].as_f64().unwrap_or(0.0),
        status["duration"].as_f64().unwrap_or(0.0), status["volume"], status["radio"], status["radio_title"],
    );
    status
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "son sur un appareil AirPlay du réseau"]
async fn live_airplay() {
    let wanted = std::env::var("RUSTMUSIC_AIRPLAY").unwrap_or_default().to_lowercase();
    let devices = discover(Duration::from_secs(4)).await;
    for d in &devices {
        println!("AirPlay : {} ({}, {}:{}, chiffrement {:?}, affiche {:?})", d.name, d.model, d.ip, d.port, d.encryption, d.shows);
    }
    let device = devices.into_iter().find(|d| d.name.to_lowercase().contains(&wanted)).expect("aucun appareil AirPlay trouvé");
    println!("── Appareil choisi : {}", device.name);

    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    local_radio::init(&pool);
    airplay_output::select(Some(AirplayChoice::Classic(device)), None);

    // ── Deux morceaux enchaînés ──
    let a = tone("rustmusic-airplay-440.wav", 440.0, 8);
    let b = tone("rustmusic-airplay-660.wav", 660.0, 8);
    NetworkOutputService::play(vec![a, b], 0).await.expect("lecture AirPlay");
    NetworkOutputService::set_volume(40).await.unwrap();
    for second in 1..=5 {
        tokio::time::sleep(Duration::from_secs(1)).await;
        show(&format!("t+{second} s")).await;
    }
    NetworkOutputService::toggle().await.unwrap();
    tokio::time::sleep(Duration::from_secs(2)).await;
    let paused = show("en pause (2 s)").await;
    assert_eq!(paused["paused"], true, "la pause n'a pas pris");
    NetworkOutputService::toggle().await.unwrap();
    NetworkOutputService::seek(6.0).await.unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    show("reprise + saut à 6 s").await;
    let mut switched = false;
    for second in 1..=10 {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let status = show(&format!("suite t+{second} s")).await;
        switched |= status["index"] == 1;
    }
    assert!(switched, "pas d'enchaînement sur le deuxième morceau");
    NetworkOutputService::stop().await;

    // ── Radios ──
    for (station, url) in [("FIP", "https://icecast.radiofrance.fr/fip-midfi.mp3"), ("Mango Radio (ICY)", "https://mangoradio.stream.laut.fm/mangoradio")] {
        println!("── Radio {station}");
        NetworkOutputService::play_radio(url, station, None, None, 0).await.expect("radio AirPlay");
        let mut last = Value::Null;
        for second in [3, 6, 9, 12] {
            tokio::time::sleep(Duration::from_secs(3)).await;
            last = show(&format!("t+{second} s")).await;
        }
        assert!(last["position"].as_f64().unwrap_or(0.0) > 3.0, "{station} : la position n'avance pas");
        NetworkOutputService::stop().await;
    }

    airplay_output::select(None, None);
}

/// Fin de file : la dernière piste doit être entendue jusqu'au bout (latence ~2 s comprise).
#[tokio::test(flavor = "multi_thread")]
#[ignore = "son sur un appareil AirPlay du réseau"]
async fn live_airplay_end_of_queue() {
    let wanted = std::env::var("RUSTMUSIC_AIRPLAY").unwrap_or_default().to_lowercase();
    let device = discover(Duration::from_secs(4)).await.into_iter().find(|d| d.name.to_lowercase().contains(&wanted)).expect("aucun appareil AirPlay trouvé");
    airplay_output::select(Some(AirplayChoice::Classic(device)), None);
    let a = tone("rustmusic-airplay-end.wav", 550.0, 6);
    let started = std::time::Instant::now();
    NetworkOutputService::play(vec![a], 0).await.expect("lecture AirPlay");
    NetworkOutputService::set_volume(40).await.unwrap();
    let mut first_sound = None;
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(500)).await;
        let Some(player) = airplay_output::current() else { break };
        let s = player.status();
        if first_sound.is_none() && s.position_seconds > 0.0 {
            first_sound = Some(started.elapsed().as_secs_f64());
        }
        println!("   {:>5.1} s · {:?} · position {:.2} · latence {} trames · erreur {:?}", started.elapsed().as_secs_f64(), s.state, s.position_seconds, s.latency_frames, s.last_error);
        if s.state == karbon_audio::player::PlaybackState::Idle && first_sound.is_some() {
            break;
        }
    }
    println!("   premier son entendu après {first_sound:?} s");
    NetworkOutputService::stop().await;
    airplay_output::select(None, None);
}
