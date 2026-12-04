//! Essai sur la carte son par défaut, réglages par défaut (exclusif) : une tonalité
//! 16 bit / 44,1 kHz puis une 24 bit / 96 kHz, enchaînées, avec pause et déplacement.
//! Ignoré par défaut (son sur la carte) :
//! `cargo test -p rustmusic-server live_sound_card -- --ignored --nocapture`

use std::path::PathBuf;
use std::time::{Duration, Instant};

use karbon_audio::player::PlaybackState;
use sqlx::SqlitePool;

use super::*;

/// Tonalité stéréo à −20 dB, entiers de `bits` (16 ou 24), 50 ms de fondu à chaque bout.
fn tone(name: &str, hz: f64, rate: u32, bits: u16, seconds: u32) -> PathBuf {
    let frames = rate * seconds;
    let bytes = u32::from(bits / 8);
    let full = f64::from((1u32 << (bits - 1)) - 1);
    let mut data = Vec::with_capacity((frames * bytes * 2) as usize);
    for i in 0..frames {
        let fade = (f64::from(i.min(frames - 1 - i)) / (f64::from(rate) * 0.05)).min(1.0);
        let value = ((f64::from(i) * hz * std::f64::consts::TAU / f64::from(rate)).sin() * 0.1 * fade * full) as i32;
        for _ in 0..2 {
            data.extend_from_slice(&value.to_le_bytes()[..bytes as usize]);
        }
    }
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&rate.to_le_bytes());
    wav.extend_from_slice(&(rate * bytes * 2).to_le_bytes());
    wav.extend_from_slice(&((bytes * 2) as u16).to_le_bytes());
    wav.extend_from_slice(&bits.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
    wav.extend_from_slice(&data);
    let path = std::env::temp_dir().join(name);
    std::fs::write(&path, wav).unwrap();
    path
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "son sur la carte son par défaut"]
async fn live_sound_card() {
    // Base vide : les réglages par défaut (sortie par défaut, exclusif, volume 1).
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    let a = tone("rustmusic-card-16-44.wav", 440.0, 44_100, 16, 6);
    let b = tone("rustmusic-card-24-96.wav", 660.0, 96_000, 24, 6);
    let player = LocalOutputService::player(&pool).await.expect("carte son");
    player.play_all([a.clone(), b.clone()], 0).unwrap();

    let started = Instant::now();
    let mut formats = Vec::new();
    let mut paused_once = false;
    while started.elapsed() < Duration::from_secs(25) {
        tokio::time::sleep(Duration::from_millis(500)).await;
        let s = player.status();
        if let Some(hw) = s.hardware.as_ref() {
            let seen = (hw.sample_rate, hw.valid_bits, hw.exclusive, hw.bit_perfect, format!("{:?}", hw.sample), hw.note.clone());
            if formats.last() != Some(&seen) {
                println!("   format : {seen:?}");
                formats.push(seen);
            }
        }
        println!("   {:>5.1} s · {:?} · {:?} · position {:.2} / {:?} · erreur {:?}",
            started.elapsed().as_secs_f64(), s.state, s.path.as_ref().and_then(|p| p.file_name()), s.position_seconds, s.duration_seconds, s.last_error);
        if !paused_once && s.position_seconds > 2.0 {
            paused_once = true;
            player.toggle_pause().unwrap();
            tokio::time::sleep(Duration::from_secs(1)).await;
            println!("   pause : {:?} à {:.2} s", player.status().state, player.status().position_seconds);
            player.toggle_pause().unwrap();
            player.seek(4.0).unwrap();
        }
        if s.state == PlaybackState::Idle && started.elapsed() > Duration::from_secs(3) {
            break;
        }
    }
    let _ = player.stop();
    let _ = std::fs::remove_file(a);
    let _ = std::fs::remove_file(b);
    assert!(formats.iter().any(|f| f.0 == 44_100), "le 44,1 kHz n'a pas été ouvert");
    assert!(formats.iter().any(|f| f.0 == 96_000), "le 96 kHz n'a pas été ouvert");
    assert!(formats.iter().all(|f| f.2 && f.3), "pas exclusif bit-perfect : {formats:?}");
}
