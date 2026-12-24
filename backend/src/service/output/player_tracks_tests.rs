//! Un album CUE dans le lecteur de la carte son : pistes bout à bout, DSD gardé en DSD.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use karbon_audio::decoder::{AudioBlock, AudioPlanes, AudioSpec, DecoderOptions, SampleFormat, TrackId, open_audio_track};
use karbon_audio::encoder::{WavSampleFormat, wav_header};
use karbon_audio::library::TrackRef;
use karbon_audio::output::{AudioOutput, HardwareFormat, HardwareSample, OutputOptions, OutputState};
use karbon_audio::player::{AudioPlayer, EventSubscription, KeepOutput, OutputOpener, PlayerEvent, PlayerOptions};

use super::{library_path_of, player_track, player_tracks};
use crate::core::cue::bounds::CueBounds;
use crate::service::library::cue_bounds;

/// Silence DSD, bit de poids fort en tête.
const DSD_SILENCE: u8 = 0x69;

/// Ce qu'une fausse carte son a reçu : les ouvertures, et le canal gauche.
#[derive(Default)]
struct Received {
    opened: Vec<AudioSpec>,
    ints: Vec<i32>,
    dsd: Vec<u8>,
}

struct FakeCard {
    format: HardwareFormat,
    state: OutputState,
    played: u64,
    received: Arc<Mutex<Received>>,
}

impl AudioOutput for FakeCard {
    fn format(&self) -> &HardwareFormat {
        &self.format
    }
    fn state(&self) -> OutputState {
        self.state
    }
    fn set_dither(&mut self, _: bool) {}
    fn write(&mut self, block: &AudioBlock<'_>, offset: usize) -> io::Result<usize> {
        // Plus vite qu'une vraie carte, assez lent pour qu'un déplacement arrive en cours de piste.
        std::thread::sleep(Duration::from_millis(5));
        let mut received = self.received.lock().unwrap();
        match &block.planes {
            AudioPlanes::Int(planes) => received.ints.extend_from_slice(&planes[0][offset..block.frames]),
            AudioPlanes::Dsd(planes) => received.dsd.extend_from_slice(&planes[0][offset / 8..block.frames / 8]),
            // DSD converti, et fondu après un déplacement : ramenés à l'échelle du 16 bits.
            AudioPlanes::Float(planes) => received.ints.extend(planes[0][offset..block.frames].iter().map(|v| (v * 32_768.0).round() as i32)),
        }
        self.state = OutputState::Playing;
        self.played += (block.frames - offset) as u64;
        Ok(block.frames - offset)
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

/// `dsd` : la carte accepte le DSD, sinon elle le refuse (AirPlay, carte ordinaire).
fn player(dsd: bool) -> (AudioPlayer, Arc<Mutex<Received>>) {
    let received = Arc::new(Mutex::new(Received::default()));
    let shared = Arc::clone(&received);
    let opener: OutputOpener = Arc::new(move |spec: AudioSpec, options: &OutputOptions| -> io::Result<Box<dyn AudioOutput>> {
        let is_dsd = spec.format == SampleFormat::Dsd;
        if is_dsd && !dsd {
            return Err(io::Error::new(io::ErrorKind::Unsupported, "DSD refusé"));
        }
        shared.lock().unwrap().opened.push(spec);
        let format = HardwareFormat {
            sample_rate: if is_dsd { spec.sample_rate / 16 } else { spec.sample_rate },
            channels: spec.channels,
            sample: HardwareSample::S32Le,
            valid_bits: if is_dsd { 24 } else { 32 },
            exclusive: options.exclusive,
            bit_perfect: true,
            dop: is_dsd,
            period_frames: 1024,
            buffer_frames: 4096,
            note: None,
        };
        Ok(Box::new(FakeCard { format, state: OutputState::Stopped, played: 0, received: Arc::clone(&shared) }))
    });
    let options = PlayerOptions { keep_output_after_stop: KeepOutput::NEVER, ..PlayerOptions::default() };
    (AudioPlayer::with_output(options, opener, None).unwrap(), received)
}

/// Attend un événement du lecteur, vingt secondes au plus.
fn wait_for(events: &EventSubscription, wanted: impl Fn(&PlayerEvent) -> bool) {
    let limit = Instant::now() + Duration::from_secs(20);
    while Instant::now() < limit {
        if let Some(event) = events.next_timeout(Duration::from_millis(200))
            && wanted(&event)
        {
            return;
        }
    }
    panic!("événement du lecteur jamais reçu");
}

/// Joue `tracks` jusqu'au bout.
fn play_through(player: &AudioPlayer, tracks: Vec<TrackRef>) {
    let events = player.subscribe();
    player.play_all(tracks, 0).unwrap();
    wait_for(&events, |event| matches!(event, PlayerEvent::QueueFinished));
}

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("rustmusic-player-tracks-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    /// Trois secondes de bruit en 16 bits.
    fn wav(&self) -> PathBuf {
        let (frames, mut seed) = (44_100 * 3u32, 1u32);
        let mut bytes = wav_header(44_100, 2, WavSampleFormat::Int { bits: 16 }, Some(u64::from(frames) * 4));
        for _ in 0..frames * 2 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            bytes.extend_from_slice(&((seed >> 16) as i16 / 4).to_le_bytes());
        }
        self.write("album.wav", &bytes)
    }

    /// DSF stéréo DSD64, d'octets variés qui ne valent jamais le silence DSD.
    fn dsf(&self, blocks: usize) -> PathBuf {
        let data_len = blocks * 2 * 4096;
        let mut file = b"DSD ".to_vec();
        for value in [28u64, (28 + 52 + 12 + data_len) as u64, 0] {
            file.extend_from_slice(&value.to_le_bytes());
        }
        file.extend_from_slice(b"fmt ");
        file.extend_from_slice(&52u64.to_le_bytes());
        for value in [1u32, 0, 2, 2, 2_822_400, 1] {
            file.extend_from_slice(&value.to_le_bytes());
        }
        file.extend_from_slice(&((blocks * 4096 * 8) as u64).to_le_bytes());
        file.extend_from_slice(&4096u32.to_le_bytes());
        file.extend_from_slice(&0u32.to_le_bytes());
        file.extend_from_slice(b"data");
        file.extend_from_slice(&((12 + data_len) as u64).to_le_bytes());
        file.extend((0..data_len).map(|index| {
            let value = (index * 7 + index / 251) as u8;
            if value.reverse_bits() == DSD_SILENCE { value.wrapping_add(1) } else { value }
        }));
        self.write("album.dsf", &file)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Les pistes `#cue/1`… de `file`, leurs bornes connues comme après un scan.
fn cue(file: &Path, cuts: &[(u64, Option<u64>)]) -> Vec<PathBuf> {
    let mut known = cue_bounds::tests_registry().lock().unwrap();
    cuts.iter()
        .enumerate()
        .map(|(index, &(start, end))| {
            let path = format!("{}#cue/{}", file.display(), index + 1);
            known.insert(path.clone(), CueBounds { start, end });
            PathBuf::from(path)
        })
        .collect()
}

/// Canal gauche du fichier entier.
fn left(file: &Path) -> Received {
    let mut decoder = open_audio_track(file, TrackId::WHOLE, DecoderOptions::default()).unwrap();
    let mut all = Received::default();
    while let Some(block) = decoder.next_block().unwrap() {
        match &block.planes {
            AudioPlanes::Int(planes) => all.ints.extend_from_slice(&planes[0][..block.frames]),
            AudioPlanes::Dsd(planes) => all.dsd.extend_from_slice(&planes[0][..block.frames / 8]),
            AudioPlanes::Float(_) => unreachable!(),
        }
    }
    all
}

#[tokio::test]
async fn cue_tracks_play_end_to_end_without_a_gap() {
    let folder = Folder::new();
    let file = folder.wav();
    let paths = cue(&file, &[(0, Some(37)), (37, Some(150)), (150, None)]);
    let (player, received) = player(true);
    play_through(&player, player_tracks(&paths).await);

    let received = received.lock().unwrap();
    assert_eq!(received.opened.len(), 1, "carte ouverte une seule fois");
    assert!(received.ints == left(&file).ints, "les pistes bout à bout sont l'album");
    // L'interface retrouve chaque piste, pas l'album.
    let shown: Vec<PathBuf> = player.queue().items.iter().map(library_path_of).collect();
    assert_eq!(shown, paths);
}

#[tokio::test]
async fn cue_tracks_of_a_dsd_album_stay_in_dsd() {
    let folder = Folder::new();
    let file = folder.dsf(48);
    let paths = cue(&file, &[(0, Some(12)), (12, Some(25)), (25, None)]);
    let (player, received) = player(true);
    play_through(&player, player_tracks(&paths).await);

    let received = received.lock().unwrap();
    assert_eq!(received.opened.iter().map(|s| s.format).collect::<Vec<_>>(), [SampleFormat::Dsd], "une seule ouverture, en DSD");
    let music: Vec<u8> = received.dsd.iter().copied().filter(|&byte| byte != DSD_SILENCE).collect();
    assert!(music == left(&file).dsd, "octets DSD du fichier, sans trou ni doublon");
}

/// AirPlay et les cartes sans DSD : converti, comme un fichier DSD entier.
#[tokio::test]
async fn a_card_without_dsd_receives_pcm() {
    let folder = Folder::new();
    let paths = cue(&folder.dsf(24), &[(0, Some(12)), (12, None)]);
    let (player, received) = player(false);
    play_through(&player, player_tracks(&paths[1..]).await);
    let received = received.lock().unwrap();
    assert!(!received.opened.is_empty() && received.opened.iter().all(|s| s.format != SampleFormat::Dsd));
    assert!(received.dsd.is_empty() && !received.ints.is_empty());
}

#[tokio::test]
async fn seeking_stays_inside_the_cue_track() {
    let folder = Folder::new();
    let file = folder.wav();
    let paths = cue(&file, &[(0, Some(75)), (75, Some(150)), (150, None)]);
    let track = player_track(&paths[1].to_string_lossy()).await;
    let range = track.range.unwrap();
    assert_eq!((track.path.as_path(), range.start, range.end), (file.as_path(), 75, Some(150)));

    let (player, received) = player(true);
    let events = player.subscribe();
    player.play_all([track], 0).unwrap();
    wait_for(&events, |event| matches!(event, PlayerEvent::TrackStarted { .. }));
    player.seek(0.5).unwrap();
    wait_for(&events, |event| matches!(event, PlayerEvent::QueueFinished));
    let (received, album) = (received.lock().unwrap(), left(&file).ints);
    let end = &album[44_100 * 3 / 2 + 4_410..44_100 * 2];
    assert!(received.ints.ends_with(end), "la piste finit à sa borne, pas à la fin du fichier");
}

/// Une piste retirée de la bibliothèque : sautée, jamais l'album entier.
#[tokio::test]
async fn a_track_without_known_bounds_is_skipped() {
    let folder = Folder::new();
    let file = folder.wav();
    let known = cue(&file, &[(0, Some(37))]);
    let unknown = PathBuf::from(format!("{}#cue/9", file.display()));
    let (player, received) = player(true);
    play_through(&player, player_tracks([&unknown, &known[0]]).await);
    assert_eq!(received.lock().unwrap().ints.len(), 37 * 44_100 / 75);
}

#[tokio::test]
async fn sacd_and_ordinary_tracks_keep_their_library_path() {
    let (player, _) = player(true);
    let paths = ["/m/a.iso#sacd:stereo/3", "/m/b.flac"].map(PathBuf::from);
    let tracks = player_tracks(&paths).await;
    assert_eq!((tracks[0].path.as_path(), tracks[1].range), (Path::new("/m/a.iso"), None));
    player.enqueue_all(tracks).unwrap();
    assert_eq!(player.queue().items.iter().map(library_path_of).collect::<Vec<_>>(), paths);
}
