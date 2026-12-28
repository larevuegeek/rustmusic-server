//! AirPlay 2 de bout en bout, sur un faux appareil à code (127.0.0.1) : il ne connaît aucun
//! bon code et ne reconnaît aucune association.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use karbon_audio::output::airplay::{Airplay2Device, AirplayEndpoint};

use super::*;
use crate::core::network_player::session::fake_renderer::block_on;
use crate::service::output::NetworkOutputService;
use crate::test_support::TestServer;

const ID: &str = "airplay:0011223344AA@Salon";
/// « état » d'une Apple TV qui demande un code.
const FLAGS_CODE: u64 = 0x644;

/// Texte de clés valable, inventé.
fn exported_keys() -> String {
    let hex = |text: &str| text.bytes().map(|b| format!("{b:02x}")).collect::<String>();
    format!("airplay2-1:{}:{}:{}:{}", hex("essai"), "11".repeat(32), hex("appareil"), "22".repeat(32))
}

struct FakeDevice {
    choice: AirplayChoice,
    requests: Arc<AtomicUsize>,
}

impl FakeDevice {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut device = Airplay2Device::at("Salon", Ipv4Addr::LOCALHOST, listener.local_addr().unwrap().port());
        device.id = ID.into();
        device.flags = FLAGS_CODE;
        let requests = Arc::new(AtomicUsize::new(0));
        let seen = Arc::clone(&requests);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let seen = Arc::clone(&seen);
                std::thread::spawn(move || serve(stream, &seen));
            }
        });
        Self { choice: AirplayChoice::Endpoint(Box::new(AirplayEndpoint::from(device))), requests }
    }
}

fn serve(stream: TcpStream, requests: &AtomicUsize) -> Option<()> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut writer = stream;
    loop {
        let (mut head, mut sequence, mut length) = (String::new(), String::new(), 0);
        if reader.read_line(&mut head).ok()? == 0 {
            return None;
        }
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).ok()?;
            match line.trim().split_once(": ") {
                Some(("CSeq", value)) => sequence = value.to_string(),
                Some(("Content-Length", value)) => length = value.parse().ok()?,
                Some(_) => {}
                None => break,
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).ok()?;
        requests.fetch_add(1, Ordering::Relaxed);
        // Champs TLV : 6 l'étape, 2 le sel, 3 la clé publique, 7 l'erreur (2 : mauvais code).
        let first_step = body.windows(3).any(|w| w == [6, 1, 1]);
        let (status, answer) = match head.split(' ').nth(1)? {
            "/pair-pin-start" => ("200 OK", Vec::new()),
            "/pair-setup" if first_step => {
                let key = [&[3, 255][..], &[7; 255], &[3, 129], &[7; 129]].concat();
                ("200 OK", [&[6, 1, 2, 2, 16][..], &[9; 16], &key].concat())
            }
            "/pair-setup" | "/pair-verify" => ("200 OK", vec![6, 1, 4, 7, 1, 2]),
            _ => ("404 Not Found", Vec::new()),
        };
        let mut out = format!("RTSP/1.0 {status}\r\nCSeq: {sequence}\r\nContent-Length: {}\r\n\r\n", answer.len()).into_bytes();
        out.extend(answer);
        writer.write_all(&out).ok()?;
    }
}

/// Une seconde de silence, 16 bits stéréo 44,1 kHz.
fn silence() -> std::path::PathBuf {
    let data = vec![0u8; 44_100 * 4];
    let mut wav = [&b"RIFF"[..], &(36 + data.len() as u32).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &[1, 0, 2, 0]].concat();
    wav.extend([&44_100u32.to_le_bytes()[..], &176_400u32.to_le_bytes(), &[4, 0, 16, 0], b"data", &(data.len() as u32).to_le_bytes(), &data].concat());
    let path = std::env::temp_dir().join(format!("rustmusic-airplay2-{}.wav", std::process::id()));
    std::fs::write(&path, wav).unwrap();
    path
}

fn code_of<T>(result: Result<T, CommandError>) -> Option<&'static str> {
    result.err().and_then(|e| e.code())
}

#[test]
fn only_the_last_pairing_accepts_a_code() {
    let mut slot = Slot { attempt: 0, waiting: None };
    let first = slot.begin();
    assert!(slot.wait_code(first, "premier"));
    let second = slot.begin();
    assert_eq!(slot.take(first), None);
    assert!(!slot.wait_code(first, "en retard"), "abandonné pendant la connexion");
    assert!(slot.wait_code(second, "second"));
    slot.cancel(first);
    assert_eq!(slot.take(second), Some("second"), "un onglet resté ouvert n'annule que la sienne");
    assert_eq!(slot.take(second), None, "un code ne sert qu'une fois");
    assert!(slot.wait_code(second, "second"));
    slot.cancel(second);
    assert_eq!(slot.take(second), None);
    assert_ne!(slot.attempt, second);
}

/// Choisir un appareil vide aussi la session UPnP : un essai à la fois avec les siens.
#[test]
fn a_device_with_a_code_from_pairing_to_a_forgotten_association() {
    block_on(from_pairing_to_a_forgotten_association());
}

async fn from_pairing_to_a_forgotten_association() {
    let server = TestServer::empty().await;
    let pool = server.state.db.pool();
    let fake = FakeDevice::start();
    network_player::set_airplay_enabled(true).await.unwrap();
    network_player::set_airplay2_enabled(true).await;
    network_player::add_found(fake.choice.clone());
    let choose = |airplay1| network_player::network_player_select(pool, Some(ID.into()), airplay1);

    // Sans clés : dit tout de suite, la sortie d'avant reste, rien ne s'affiche sur l'appareil.
    assert_eq!(code_of(choose(false).await), Some("airplay_pairing_required"));
    assert_eq!(code_of(choose(true).await), Some("airplay_pairing_required"), "pas d'AirPlay 1 sur cet appareil");
    assert!(network_player::network_player_selected().is_none());
    assert_eq!(fake.requests.load(Ordering::Relaxed), 0);
    assert_eq!(code_of(start("airplay:inconnu@Autre").await), Some("airplay_device_unknown"));

    // Code faux : il faut repartir de zéro.
    let started = start(ID).await.unwrap();
    assert!(started.name == "Salon" && !started.airplay1);
    assert_eq!(code_of(finish(pool, started.attempt, "0000".into()).await), Some("airplay_wrong_code"));
    assert_eq!(code_of(finish(pool, started.attempt, "0000".into()).await), Some("airplay_pairing_expired"));
    let started = start(ID).await.unwrap();
    cancel(started.attempt);
    assert_eq!(code_of(finish(pool, started.attempt, "0000".into()).await), Some("airplay_pairing_expired"));
    assert!(network_player::network_player_selected().is_none());
    assert_eq!(network_player::paired_count(pool).await.unwrap(), 0);

    // Associé (le faux appareil ne sait pas aller jusque-là) : gardé, choisi, mémorisé.
    let credentials = || AirplayCredentials::import(&exported_keys()).unwrap();
    let attempt = slot().begin();
    complete(pool, attempt, fake.choice.clone(), credentials()).await.unwrap();
    assert_eq!(network_player::network_player_selected().unwrap().id, ID);
    assert_eq!(network_player::paired_count(pool).await.unwrap(), 1);
    let kept: String = sqlx::query_scalar("SELECT value FROM settings WHERE key = 'airplay2_keys:0011223344AA'").fetch_one(pool).await.unwrap();
    assert_eq!(kept, exported_keys());

    // Les clés ne sortent ni par l'export des réglages, ni par l'état de l'appareil.
    let export = crate::service::export::settings_transfer::export_settings_and_playlists(pool).await.unwrap();
    let status = NetworkOutputService::status().await.to_string();
    for text in [&export, &status] {
        assert!(!text.contains("airplay2_keys") && !text.contains(&"11".repeat(32)) && !text.contains(&"22".repeat(32)));
    }

    // L'appareil ne reconnaît plus l'association : dit à l'interface, clés effacées.
    let track = silence();
    NetworkOutputService::play(vec![track.clone()], 0).await.unwrap();
    let limit = Instant::now() + Duration::from_secs(20);
    let status = loop {
        let status = NetworkOutputService::status().await;
        // La file s'arrête au tour de suivi d'après l'échec.
        let done = !status["error"].is_null() && status["playing"] == false && network_player::paired_count(pool).await.unwrap() == 0;
        if done || Instant::now() > limit {
            break status;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    assert_eq!(status["error"]["code"], "airplay_pairing_required");
    assert_eq!((&status["device"]["airplay2"], &status["playing"]), (&false.into(), &false.into()));
    assert_eq!(network_player::paired_count(pool).await.unwrap(), 0);
    assert_eq!(code_of(choose(false).await), Some("airplay_pairing_required"));

    // Annulée pendant la vérification : les clés restent, la sortie ne bouge pas.
    network_player::network_player_select(pool, None, false).await.unwrap();
    let attempt = slot().begin();
    cancel(attempt);
    assert_eq!(code_of(complete(pool, attempt, fake.choice.clone(), credentials()).await), Some("airplay_pairing_expired"));
    assert!(network_player::network_player_selected().is_none());
    assert!(choose(false).await.unwrap().is_some(), "déjà associé : plus de code");

    // « Oublier les appareils associés », puis réglage éteint.
    network_player::forget_paired(pool).await.unwrap();
    assert_eq!(network_player::paired_count(pool).await.unwrap(), 0);
    assert_eq!(network_player::network_player_selected().unwrap().id, ID);
    network_player::set_airplay2_enabled(false).await;
    assert!(network_player::network_player_selected().is_none());
    assert_eq!(code_of(start(ID).await), Some("airplay_device_unknown"));

    network_player::set_airplay_enabled(false).await.unwrap();
    let _ = std::fs::remove_file(track);
    server.cleanup().await;
}

#[test]
fn a_client_without_airplay_2_keeps_the_setting() {
    let request = |json: &str| serde_json::from_str::<crate::request::output::output::NetworkSettingsRequest>(json).unwrap().airplay2;
    assert_eq!(request(r#"{"upnp": true, "airplay": true, "amp": false}"#), None);
    assert_eq!(request(r#"{"upnp": true, "airplay": true, "amp": false, "airplay2": false}"#), Some(false));
}
