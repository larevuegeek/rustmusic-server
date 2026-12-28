//! Session de lecture sur un lecteur réseau : charge les pistes, suit la position
//! et parle à l'interface avec les mêmes événements que le lecteur local
//! (`playback-preparing`, `playback-ended`, `track-advanced`).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::control::{is_unreachable, Controller, TransportState};
use super::didl::{self, TrackMeta};
use super::discovery::Renderer;
use super::formats;
use super::interfaces::local_ip_toward;
use super::media::{self, Conversion};
use super::wav_stream::WavPlan;
use karbon_audio::streaming::{ClientFormats, StreamFormat};
use crate::utils::files::track_path::{fs_path, is_virtual};

/// Cadence d'interrogation du lecteur.
const POLL: Duration = Duration::from_millis(500);
/// Sans réponse pendant ce temps, le lecteur est déclaré perdu. En durée, pas en tours : débranché,
/// chaque demande met plusieurs secondes à échouer.
const LOST_AFTER: Duration = Duration::from_secs(10);

#[derive(Clone)]
struct Loaded {
    path: PathBuf,
    url: String,
    /// Durée lue dans le fichier ; 0 : inconnue.
    seconds: f64,
    /// Converti en WAV pour ce lecteur, et le format d'origine.
    wav: Option<(WavPlan, String)>,
    /// « ALAC → FLAC » quand le lecteur ne reçoit pas le fichier lui-même.
    converted: Option<String>,
}

#[derive(Default)]
struct State {
    controller: Option<Controller>,
    /// Qui reçoit lecture, pause et seek : la coordinatrice d'un groupe Sonos, sinon le lecteur choisi.
    transport: Option<Controller>,
    /// Types MIME que le lecteur accepte ; `None` tant qu'on ne les a pas demandés.
    sinks: Option<Vec<String>>,
    current: Option<Loaded>,
    /// Piste préparée pour un enchaînement fait par le lecteur.
    next: Option<Loaded>,
    /// Suite annoncée par l'interface avant que la piste en cours soit chargée.
    wanted_next: Option<PathBuf>,
    position: f64,
    duration: f64,
    paused: bool,
    /// Arrêt demandé : la fin qui suit n'est pas une fin de piste.
    user_stopped: bool,
    saw_playing: bool,
    ended_sent: bool,
    /// Muet et introuvable sur le réseau ; il peut revenir.
    lost: bool,
    /// Début de la lecture annoncé par le lecteur, et secondes avancées depuis.
    playing_since: Option<Instant>,
    heard: f64,
    /// Dernier saut demandé sur ce morceau.
    sought: f64,
    /// Second essai en WAV déjà fait pour ce morceau.
    retried: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    controller: None,
    transport: None,
    sinks: None,
    current: None,
    next: None,
    wanted_next: None,
    position: 0.0,
    duration: 0.0,
    paused: false,
    user_stopped: false,
    saw_playing: false,
    ended_sent: false,
    lost: false,
    playing_since: None,
    heard: 0.0,
    sought: 0.0,
    retried: false,
});
/// Compte les passages à la piste préparée faits par le lecteur lui-même.
static ADVANCES: AtomicU64 = AtomicU64::new(0);
/// Change à chaque chargement : l'ancienne boucle d'interrogation s'arrête.
static GENERATION: AtomicU64 = AtomicU64::new(0);
/// Change à chaque suite annoncée : une préparation dépassée n'est pas envoyée.
static NEXT_SEQ: AtomicU64 = AtomicU64::new(0);
/// Tours d'interrogation à l'arrêt avant toute lecture (~10 s) : chargement raté.
const NEVER_STARTED_AFTER: u32 = 20;
/// Avec une suite préparée, tours à l'arrêt tolérés (~2 s) avant de déclarer la fin : certains
/// lecteurs (WiiM) passent par STOPPED en enchaînant eux-mêmes sur la piste suivante.
const ADVANCE_GRACE: u32 = 4;
/// Tours à l'arrêt (~2 s) avant de croire un lecteur qui annonce lui-même une erreur.
const TROUBLE_AFTER: u32 = 4;
/// Arrêt sans avancer dans ce délai (s) : le lecteur n'a pas su lire le morceau.
const EARLY: f64 = 10.0;
/// Plus court, un arrêt rapide est une fin normale.
const SHORTEST: f64 = 8.0;

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Chemin fictif d'une radio diffusée vers le lecteur (pas un fichier).
pub const LIVE_PATH: &str = "radio:live";

/// Lecteur choisi : `None` revient à la sortie locale.
pub async fn select(renderer: Option<Renderer>) {
    let previous = {
        let mut s = state();
        // Celui qui jouait vraiment (coordinatrice d'un groupe Sonos, sinon le choisi).
        let previous = s.transport.take().or_else(|| s.controller.take());
        *s = State { controller: renderer.map(Controller::new), ..State::default() };
        previous
    };
    GENERATION.fetch_add(1, Ordering::Relaxed);
    if let Some(old) = previous {
        // Lecteur quitté : éteint ou déjà arrêté, il n'y a rien d'autre à faire.
        let _ = old.stop().await;
    }
}

/// Le lecteur choisi, s'il y en a un.
pub fn selected() -> Option<Renderer> {
    state().controller.as_ref().map(|c| c.renderer().clone())
}

fn controller() -> Result<Controller, String> {
    state().controller.clone().ok_or_else(|| "aucun lecteur réseau choisi".to_string())
}

/// Le lecteur qui exécute la lecture (coordinatrice d'un groupe Sonos, sinon le choisi).
fn transport() -> Result<Controller, String> {
    let s = state();
    s.transport.clone().or_else(|| s.controller.clone()).ok_or_else(|| "aucun lecteur réseau choisi".to_string())
}

/// Lance `path` sur le lecteur.
pub async fn play(path: PathBuf) -> Result<(), String> {
    let (ctl, generation) = begin().await?;
    finish(start(ctl, generation, path).await)
}

/// Un nouveau morceau (ou une radio) commence : le lecteur qui jouera, et le numéro de ce chargement.
async fn begin() -> Result<(Controller, u64), String> {
    let chosen = controller()?;
    // Numéro pris tout de suite : un arrêt pendant la recherche du groupe périme ce chargement.
    let generation = GENERATION.fetch_add(1, Ordering::Relaxed) + 1;
    // Le groupe Sonos a pu changer depuis le dernier morceau : on redemande.
    let ctl = match super::sonos::coordinator(chosen.renderer()).await {
        Some(coordinator) => Controller::new(coordinator),
        None => chosen,
    };
    {
        let mut s = state();
        s.transport = Some(ctl.clone());
        s.wanted_next = None;
    }
    crate::app::events::emit("playback-preparing", true);
    Ok((ctl, generation))
}

/// Un échec efface l'attente affichée par l'interface.
fn finish(result: Result<(), String>) -> Result<(), String> {
    if result.is_err() {
        crate::app::events::emit("playback-preparing", false);
    }
    result
}

/// Ce qui joue change : l'état repart de zéro.
fn set_current(loaded: Loaded, duration: f64) {
    let mut s = state();
    s.current = Some(loaded);
    s.next = None;
    s.position = 0.0;
    s.duration = duration;
    s.paused = false;
    s.user_stopped = false;
    s.saw_playing = false;
    s.ended_sent = false;
    s.lost = false;
    (s.playing_since, s.heard, s.sought, s.retried) = (None, 0.0, 0.0, false);
}

async fn start(ctl: Controller, generation: u64, path: PathBuf) -> Result<(), String> {
    let (loaded, meta, didl) = prepare(&ctl, &path, false).await?;
    // Une lecture plus récente a été demandée pendant la préparation.
    if GENERATION.load(Ordering::Relaxed) != generation {
        return Ok(());
    }
    set_current(loaded.clone(), meta.duration.unwrap_or(0.0));
    let ctl = match load_or_rediscover(ctl.clone(), &loaded.url, &didl, generation).await {
        Ok(Some(ctl)) => ctl,
        Ok(None) => return Ok(()),
        // Le lecteur refuse ce contenu : une seule fois, le même morceau en WAV.
        Err(e) if formats::refuses_format(&e) && may_retry(&state()) => match retry_as_wav(&ctl, generation).await {
            Retry::Loaded => ctl,
            Retry::Impossible | Retry::Failed => return Err(e),
        },
        Err(e) => return Err(e),
    };
    tracing::info!("📡 Lecture sur {} : {}", ctl.renderer().name, path.display());

    chain_wanted(&ctl).await;
    tokio::spawn(poll(ctl, generation));
    Ok(())
}

/// Suite annoncée pendant le chargement : préparée maintenant, si l'enchaînement est voulu.
async fn chain_wanted(ctl: &Controller) {
    let wanted = state().wanted_next.clone();
    if let Some(next) = wanted {
        let seq = NEXT_SEQ.load(Ordering::Relaxed);
        if let Err(e) = prepare_next(ctl, &next, seq).await {
            tracing::debug!("📡 Suite non préparée sur le lecteur : {e}");
        }
    }
}

/// Issue d'un second essai en WAV.
#[derive(PartialEq)]
enum Retry {
    /// Le lecteur a accepté le WAV.
    Loaded,
    /// Rien à convertir, ou pas de WAV pour ce lecteur : il n'a rien reçu.
    Impossible,
    /// Le WAV n'a pas fait mieux.
    Failed,
}

/// Un fichier parti tel quel, jamais réessayé et pas arrêté par l'utilisateur ?
fn may_retry(s: &State) -> bool {
    !s.retried
        && !s.user_stopped
        && s.current.as_ref().is_some_and(|c| c.wav.is_none() && c.path != Path::new(LIVE_PATH))
}

/// Le lecteur a dit jouer mais n'a pas avancé : format qu'il ne sait pas lire. Une pause ou un
/// morceau très court ne comptent pas.
fn failed_early(s: &State) -> bool {
    let seconds = s.current.as_ref().map_or(0.0, |c| c.seconds);
    let limit = EARLY.min(seconds / 2.0);
    may_retry(s)
        && !s.paused
        && seconds >= SHORTEST
        && s.heard < 1.0
        && s.playing_since.is_some_and(|t| t.elapsed().as_secs_f64() < limit)
}

/// Le morceau en cours a échoué tel quel : le même en WAV, retenu pour ce lecteur et ce format
/// jusqu'à la fermeture de l'application. En cas d'échec, tout redevient comme avant l'essai.
async fn retry_as_wav(ctl: &Controller, generation: u64) -> Retry {
    let (path, sought) = {
        let mut s = state();
        s.retried = true;
        let Some(current) = &s.current else { return Retry::Impossible };
        (current.path.clone(), s.sought)
    };
    let Ok((loaded, meta, didl)) = prepare(ctl, &path, true).await else { return Retry::Impossible };
    let Some((_, format)) = loaded.wav.clone() else { return Retry::Impossible };
    if GENERATION.load(Ordering::Relaxed) != generation {
        return Retry::Impossible;
    }
    tracing::warn!("📡 {} n'a pas lu {} tel quel, nouvel essai en WAV", ctl.renderer().name, path.display());
    crate::app::events::emit("playback-preparing", true);
    let (before, saw_playing) = {
        let s = state();
        (s.current.clone(), s.saw_playing)
    };
    formats::remember_failure(&ctl.renderer().id, &format);
    set_current(loaded.clone(), meta.duration.unwrap_or(0.0));
    {
        let mut s = state();
        (s.sought, s.retried) = (sought, true);
    }
    if let Err(e) = load(ctl, &loaded.url, &didl, generation).await {
        tracing::warn!("📡 WAV refusé aussi : {e}");
        formats::forget_failure(&ctl.renderer().id, &format);
        if GENERATION.load(Ordering::Relaxed) == generation {
            let mut s = state();
            (s.current, s.saw_playing) = (before, saw_playing);
        }
        if saw_playing {
            crate::app::events::emit("playback-preparing", false);
        }
        return Retry::Failed;
    }
    Retry::Loaded
}

/// Charge l'adresse et la joue ; injoignable, le lecteur est cherché sur le réseau (adresse ou
/// port changés) pour un nouvel essai. Rend le lecteur qui joue, `None` si un arrêt ou une
/// autre lecture ont été demandés entre-temps.
async fn load_or_rediscover(ctl: Controller, url: &str, didl: &str, generation: u64) -> Result<Option<Controller>, String> {
    let ctl = match load(&ctl, url, didl, generation).await {
        Ok(()) => ctl,
        Err(e) if is_unreachable(&e) => {
            tracing::warn!("📡 {} injoignable ({e}), recherche sur le réseau", ctl.renderer().name);
            let fresh = rediscover(&ctl).await.ok_or(e)?;
            load(&fresh, url, didl, generation).await?;
            fresh
        }
        Err(e) => return Err(e),
    };
    if GENERATION.load(Ordering::Relaxed) == generation {
        return Ok(Some(ctl));
    }
    // L'arrêt a pu arriver au lecteur avant notre « lecture » : il est redit.
    if state().user_stopped {
        let _ = ctl.stop().await;
    }
    Ok(None)
}

/// Adresse puis lecture. Certains lecteurs refusent une nouvelle adresse en pleine lecture :
/// arrêt puis nouvel essai.
async fn load(ctl: &Controller, url: &str, didl: &str, generation: u64) -> Result<(), String> {
    if let Err(e) = ctl.set_uri(url, didl).await {
        if is_unreachable(&e) {
            return Err(e);
        }
        tracing::debug!("📡 Nouvelle adresse refusée, arrêt puis nouvel essai : {e}");
        let _ = ctl.stop().await;
        ctl.set_uri(url, didl).await?;
    }
    if GENERATION.load(Ordering::Relaxed) != generation {
        return Ok(());
    }
    ctl.play().await
}

/// Le lecteur ne répond plus : on le cherche sur le réseau par son UDN (son port change
/// après un redémarrage) et on reprend avec sa nouvelle adresse.
async fn rediscover(ctl: &Controller) -> Option<Controller> {
    let id = ctl.renderer().id.clone();
    let found = super::discovery::discover(Duration::from_secs(3)).await.into_iter().find(|r| r.id == id);
    let Some(found) = found else {
        tracing::warn!("📡 {} introuvable sur le réseau", ctl.renderer().name);
        return None;
    };
    tracing::info!("📡 {} retrouvé : {}", found.name, found.av_transport);
    let fresh = Controller::new(found);
    let mut s = state();
    if s.controller.as_ref().is_some_and(|c| c.renderer().id == id) {
        s.controller = Some(fresh.clone());
    }
    if s.transport.as_ref().is_some_and(|c| c.renderer().id == id) {
        s.transport = Some(fresh.clone());
    }
    Some(fresh)
}

/// Radio sur le lecteur : il lit lui-même le flux (ni différé, ni titre ICY côté RustMusic).
/// Un Sonos veut ses radios MP3 en `x-rincon-mp3radio://` (il gère alors le flux sans fin).
pub async fn play_stream(url: &str, station: &str, codec: Option<&str>, logo: Option<&str>) -> Result<(), String> {
    let (ctl, generation) = begin().await?;
    finish(start_stream(ctl, generation, url, station, codec, logo).await)
}

async fn start_stream(ctl: Controller, generation: u64, url: &str, station: &str, codec: Option<&str>, logo: Option<&str>) -> Result<(), String> {
    let codec = codec.unwrap_or("mp3").to_ascii_lowercase();
    let sonos = ctl.renderer().manufacturer.to_ascii_lowercase().contains("sonos");
    let uri = match url.split_once("://") {
        Some((_, rest)) if sonos && codec == "mp3" => format!("x-rincon-mp3radio://{rest}"),
        _ => url.to_string(),
    };
    let hls = url.split(['?', '#']).next().unwrap_or(url).to_ascii_lowercase().ends_with(".m3u8");
    let mime = match codec.as_str() {
        _ if hls => "application/vnd.apple.mpegurl",
        "aac" | "aac+" => "audio/aac",
        "ogg" | "vorbis" | "opus" => "application/ogg",
        "flac" => "audio/flac",
        _ => "audio/mpeg",
    };
    let didl = super::didl::broadcast(station, &uri, mime, logo);
    if GENERATION.load(Ordering::Relaxed) != generation {
        return Ok(());
    }
    set_current(Loaded { path: PathBuf::from(LIVE_PATH), url: uri.clone(), seconds: 0.0, wav: None, converted: None }, 0.0);
    let Some(ctl) = load_or_rediscover(ctl, &uri, &didl, generation).await? else { return Ok(()) };
    tracing::info!("📡 Radio sur {} : {station}", ctl.renderer().name);
    tokio::spawn(poll(ctl, generation));
    Ok(())
}

/// Piste suivante annoncée par l'interface (`None` : plus rien après).
pub async fn set_next(path: Option<PathBuf>) {
    let seq = NEXT_SEQ.fetch_add(1, Ordering::Relaxed) + 1;
    state().wanted_next = path.clone();
    let Ok(ctl) = transport() else { return };
    if state().current.is_none() {
        return;
    }
    match path {
        Some(p) => {
            if let Err(e) = prepare_next(&ctl, &p, seq).await {
                tracing::debug!("📡 Suite non préparée sur le lecteur : {e}");
            }
        }
        _ => {
            // Suite retirée (fin de file, minuterie) : le lecteur l'oublie aussi.
            if state().next.take().is_some() {
                if let Err(e) = ctl.set_next_uri("", "").await {
                    tracing::debug!("📡 Suite non effacée sur le lecteur : {e}");
                }
            }
        }
    }
}

/// `seq` : la suite demandée ; si une autre l'a remplacée entre-temps, rien n'est envoyé.
async fn prepare_next(ctl: &Controller, path: &Path, seq: u64) -> Result<(), String> {
    if state().next.as_ref().is_some_and(|n| n.path == path) {
        return Ok(());
    }
    let (loaded, _, didl) = prepare(ctl, path, false).await?;
    if NEXT_SEQ.load(Ordering::Relaxed) != seq {
        return Ok(());
    }
    ctl.set_next_uri(&loaded.url, &didl).await?;
    state().next = Some(loaded);
    Ok(())
}

/// Publie `path` et prépare ses métadonnées. `failed` : le lecteur vient d'échouer dessus.
async fn prepare(ctl: &Controller, path: &Path, failed: bool) -> Result<(Loaded, TrackMeta, String), String> {
    let host = local_ip_toward(ctl.renderer().ip).ok_or("adresse locale introuvable vers le lecteur")?;
    let file = path.to_path_buf();
    let owned = file.clone();
    let (mut meta, cover) = tokio::task::spawn_blocking(move || read_meta(&owned))
        .await
        .map_err(|e| e.to_string())?;
    let (mut wav, mut converted) = (None, None);
    let (published, described) = match delivery(ctl, &file, meta.channels, failed).await? {
        Delivery::AsIs => (media::publish(&file, cover, host, None, meta.duration).await?, meta.clone()),
        Delivery::Renamed(mime) => (media::publish_as(&file, &mime, cover, host).await?, meta.clone()),
        Delivery::Converted { conversion, from } => {
            let format = match conversion.format {
                StreamFormat::Wav => "WAV",
                StreamFormat::Aac => "AAC",
                _ => "FLAC",
            };
            converted = Some(format!("{from} → {format}"));
            (media::publish(&file, cover, host, Some(conversion), meta.duration).await?, converted_meta(&meta, conversion))
        }
        Delivery::Wav { plan, mime, format } => {
            meta.duration = Some(plan.seconds());
            let described = TrackMeta {
                size: Some(plan.size()),
                sample_rate: Some(plan.rate),
                bits: Some(plan.bits),
                channels: Some(plan.channels as u32),
                ..meta.clone()
            };
            let published = media::publish_wav(&file, &plan, &mime, cover, host).await?;
            converted = Some(format!("{} → WAV", plan.codec));
            wav = Some((*plan, format));
            (published, described)
        }
    };
    meta.cover_url = published.cover_url.clone();
    let described = TrackMeta { cover_url: published.cover_url.clone(), ..described };
    let didl = didl::item(&described, &published.url, &published.mime, published.features);
    Ok((Loaded { path: path.to_path_buf(), url: published.url, seconds: meta.duration.unwrap_or(0.0), wav, converted }, meta, didl))
}

/// Ce qu'on annonce d'un flux converti : ni taille (inconnue), ni fréquence ou profondeur
/// (celles de la conversion, pas du fichier) ; canaux bornés par la conversion.
fn converted_meta(meta: &TrackMeta, conversion: Conversion) -> TrackMeta {
    TrackMeta {
        size: None,
        sample_rate: None,
        bits: None,
        channels: meta.channels.map(|c| c.min(u32::from(conversion.max_channels))),
        ..meta.clone()
    }
}

/// Sous quelle forme un morceau part vers le lecteur.
enum Delivery {
    /// Le fichier et son type habituel : le lecteur l'annonce, ou n'annonce rien.
    AsIs,
    /// Le fichier, sous le nom que le lecteur donne à son format.
    Renamed(String),
    /// Converti au fil de l'eau, sans taille connue ; `from` : le format d'origine.
    Converted { conversion: Conversion, from: String },
    /// Morceau entier converti en WAV de taille connue, `format` étant celui d'origine.
    Wav { plan: Box<WavPlan>, mime: String, format: String },
}

/// Tel quel dès que le lecteur annonce ce format, sinon le format de conversion qu'il accepte
/// (FLAC, puis WAV, puis un autre nom du format plutôt que l'AAC). Un format en échec sur ce
/// lecteur part en WAV. Une piste d'image SACD ou de feuille CUE est toujours convertie.
/// `channels` : canaux du fichier, s'ils sont connus.
async fn delivery(ctl: &Controller, path: &Path, channels: Option<u32>, failed: bool) -> Result<Delivery, String> {
    let (sinks, choice) = choose_format(ctl, path, channels).await;
    let player = &ctl.renderer().id;
    let as_is = matches!(choice, Ok(None));
    if as_is && !failed && !formats::any_failure(player) {
        return Ok(Delivery::AsIs);
    }
    let text = path.to_string_lossy();
    if is_virtual(&text) {
        let from = Path::new(fs_path(&text)).extension().and_then(|e| e.to_str()).unwrap_or("").to_uppercase();
        return choice.map(|conversion| conversion.map_or(Delivery::AsIs, |conversion| Delivery::Converted { conversion, from }));
    }
    let blocking = |e: tokio::task::JoinError| e.to_string();
    let owned = path.to_path_buf();
    let format = tokio::task::spawn_blocking(move || formats::format_of(&owned)).await.map_err(blocking)?;
    let wav_wanted = failed || formats::has_failed(player, &format);
    let target = choice.as_ref().ok().and_then(|c| *c);
    if as_is && !wav_wanted {
        return Ok(Delivery::AsIs);
    }
    let lossless = target.is_some_and(|c| matches!(c.format, StreamFormat::Flac | StreamFormat::Wav));
    if !wav_wanted && !lossless && channels.is_none_or(|c| c <= 2)
        && let Some(mime) = formats::other_name(&sinks, &format)
    {
        return Ok(Delivery::Renamed(mime));
    }
    // Le multicanal voulu par le lecteur reste au flux converti, ce WAV est stéréo au plus.
    let to_wav = wav_wanted || target.is_some_and(|c| c.format == StreamFormat::Wav && (c.max_channels <= 2 || channels.is_some_and(|n| n <= 2)));
    if to_wav && formats::convertible(&format) && let Some(mime) = formats::wav_name(&sinks) {
        let (owned, max_rate) = (path.to_path_buf(), formats::wav_max_rate(&sinks));
        match tokio::task::spawn_blocking(move || WavPlan::new(&owned, max_rate)).await.map_err(blocking)? {
            Ok(plan) => {
                tracing::info!("📡 {} converti en WAV {} Hz {} bits pour {}", path.display(), plan.rate, plan.bits, ctl.renderer().name);
                return Ok(Delivery::Wav { plan: Box::new(plan), mime, format });
            }
            Err(e) => tracing::warn!("📡 Conversion en WAV impossible : {e}"),
        }
    }
    choice.map(|conversion| conversion.map_or(Delivery::AsIs, |conversion| Delivery::Converted { conversion, from: format.to_uppercase() }))
}

/// Ce que le lecteur annonce, et son choix : tel quel (`None`) s'il lit le fichier, sinon le
/// format de conversion qu'il accepte (FLAC, puis WAVE, puis AAC).
async fn choose_format(ctl: &Controller, path: &Path, channels: Option<u32>) -> (Vec<String>, Result<Option<Conversion>, String>) {
    let known = state().sinks.clone();
    let sinks = match known {
        Some(s) => s,
        // Sans réponse : le fichier est tenté tel quel, et la liste redemandée au suivant.
        None => match ctl.sink_protocols().await {
            Ok(sinks) => {
                let mut mimes: Vec<&str> = sinks.iter().filter_map(|s| s.split(':').nth(2)).collect();
                mimes.sort_unstable();
                mimes.dedup();
                tracing::info!("📡 {} annonce lire : {}", ctl.renderer().name, if mimes.is_empty() { "rien".to_string() } else { mimes.join(", ") });
                state().sinks = Some(sinks.clone());
                sinks
            }
            Err(_) => Vec::new(),
        },
    };
    let path = path.to_string_lossy();
    let ext = Path::new(fs_path(&path)).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let choice = conversion_for(&sinks, &ext, !is_virtual(&path), channels)
        .map_err(|()| format!("{} ne lit ni les fichiers .{ext}, ni le FLAC, le WAVE ou l'AAC", ctl.renderer().name));
    (sinks, choice)
}

/// Le choix de [`choose_format`] d'après la liste du lecteur (vide : il ne dit rien,
/// on essaie le fichier, et le FLAC pour une piste d'image).
///
/// Canaux : une liste qui en déclare (`audio/L16;…;channels=2`) borne le fichier tel quel
/// comme le flux converti (un 5.1 est alors converti et réduit en stéréo) ; une liste
/// muette laisse passer le fichier tel quel, et le flux converti reste en stéréo.
fn conversion_for(sinks: &[String], ext: &str, whole_file: bool, channels: Option<u32>) -> Result<Option<Conversion>, ()> {
    let mime = crate::utils::files::audio_formats::mime_of_extension(ext).to_string();
    let declared = ClientFormats::from_words(sinks.iter().filter_map(|p| p.split(':').nth(2)));
    let fits = channels.is_none_or(|c| declared.max_channels().is_none_or(|max| c <= u32::from(max)));
    if whole_file && fits && supports(sinks, &mime) {
        return Ok(None);
    }
    let max_channels = declared.max_channels().unwrap_or(media::DEFAULT_MAX_CHANNELS);
    if sinks.is_empty() {
        return Ok(Some(Conversion { format: StreamFormat::Flac, max_channels }));
    }
    declared
        .transcode_target()
        .map(|format| Some(Conversion { format, max_channels }))
        .ok_or(())
}

/// Liste vide : le lecteur ne dit rien, on essaie. `audio/x-flac` vaut `audio/flac`.
fn supports(sinks: &[String], mime: &str) -> bool {
    // Paramètres (`;channels=2`…) écartés : seul le type compte ici.
    let norm = |m: &str| m.split(';').next().unwrap_or("").trim().to_ascii_lowercase().replace("/x-", "/");
    let wanted = norm(mime);
    sinks.is_empty()
        || sinks.iter().any(|p| p.split(':').nth(2).is_some_and(|m| m == "*" || norm(m) == wanted))
}

/// Titre, artiste, album, format et pochette intégrée, lus dans le fichier.
pub(crate) fn read_meta(path: &Path) -> (TrackMeta, Option<(Vec<u8>, String)>) {
    let fallback = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let Ok(file) = crate::core::audio_analyser::audio_analyser::AudioAnalyser::analyse_audio_file(&path.to_path_buf()) else {
        return (TrackMeta { title: fallback, ..Default::default() }, None);
    };
    let tags = file.tags;
    let cover = tags
        .attached_images
        .into_iter()
        .find(|i| !i.image_data.is_empty())
        .map(|i| (i.image_data, i.mime_type));
    let meta = TrackMeta {
        title: tags.title.filter(|t| !t.is_empty()).unwrap_or(fallback),
        artist: tags.artist,
        album: tags.album,
        album_artist: tags.album_artist,
        cover_url: None,
        duration: (file.duration > 0.0).then_some(file.duration as f64),
        size: Some(file.file_size),
        sample_rate: (file.sample_rate > 0).then_some(file.sample_rate),
        bits: (file.bits_per_sample > 0).then_some(file.bits_per_sample),
        channels: (file.channels > 0).then_some(file.channels as u32),
    };
    (meta, cover)
}

/// Lecture / pause.
pub async fn toggle_pause() -> Result<(), String> {
    let ctl = transport()?;
    let paused = state().paused;
    if paused { ctl.play().await? } else { ctl.pause().await? }
    state().paused = !paused;
    Ok(())
}

/// Arrêt demandé : aucune fin de piste ne sera annoncée.
pub async fn stop() -> Result<(), String> {
    {
        let mut s = state();
        s.user_stopped = true;
        s.current = None;
        s.next = None;
    }
    GENERATION.fetch_add(1, Ordering::Relaxed);
    transport()?.stop().await
}

pub async fn seek(seconds: f64) -> Result<(), String> {
    // Noté même si le lecteur refuse : un second essai en WAV reprendra là.
    state().sought = seconds;
    transport()?.seek(seconds).await?;
    state().position = seconds;
    Ok(())
}

/// Ce que suit la file du serveur.
pub struct Snapshot {
    /// Fin atteinte, ou piste jamais partie.
    pub ended: bool,
    pub paused: bool,
    /// Le lecteur a disparu du réseau.
    pub lost: bool,
    /// Voir [`advances`].
    pub advances: u64,
}

pub fn snapshot() -> Snapshot {
    let s = state();
    Snapshot { ended: s.ended_sent, paused: s.paused, lost: s.lost, advances: advances() }
}

/// Passages à la piste préparée faits par le lecteur lui-même, depuis le lancement.
pub fn advances() -> u64 {
    ADVANCES.load(Ordering::Relaxed)
}

/// « ALAC → WAV » quand le lecteur reçoit une conversion et non le fichier.
pub fn converted() -> Option<String> {
    state().current.as_ref().and_then(|c| c.converted.clone())
}

/// (position, durée) en secondes, pour la barre de progression.
pub fn progress() -> (f64, f64) {
    let s = state();
    (s.position, s.duration)
}

pub async fn volume() -> Option<u8> {
    controller().ok()?.volume().await.ok().flatten()
}

pub async fn set_volume(volume: u8) -> Result<(), String> {
    controller()?.set_volume(volume).await
}

/// Suit le lecteur : position, enchaînement fait par lui, fin de piste.
async fn poll(mut ctl: Controller, generation: u64) {
    // Première demande restée sans réponse, et lecteur déjà déclaré perdu.
    let mut silent_since: Option<Instant> = None;
    let mut lost = false;
    let mut idle = 0u32;
    let mut stopped = 0u32;
    let mut last_state = None;
    loop {
        tokio::time::sleep(POLL).await;
        if GENERATION.load(Ordering::Relaxed) != generation {
            return;
        }
        // L'une après l'autre : certains lecteurs supportent mal deux requêtes à la fois.
        let answers = match ctl.transport_info().await {
            Ok(transport) => ctl.position().await.map(|position| (transport, position)),
            Err(e) => Err(e),
        };
        let Ok(((transport, trouble), position)) = answers else {
            let since = *silent_since.get_or_insert_with(Instant::now);
            if !lost && since.elapsed() >= LOST_AFTER {
                lost = true;
                tracing::warn!("📡 {} ne répond plus, recherche sur le réseau", ctl.renderer().name);
                if let Some(fresh) = rediscover(&ctl).await {
                    ctl = fresh;
                    (silent_since, lost) = (None, false);
                    continue;
                }
                // Un autre morceau a pu être demandé pendant la recherche.
                let mut s = state();
                if GENERATION.load(Ordering::Relaxed) == generation {
                    s.lost = true;
                }
            }
            continue;
        };
        (silent_since, lost) = (None, false);
        if last_state != Some(transport) {
            tracing::info!("📡 {} : {transport:?} ({:.0} s)", ctl.renderer().name, position.elapsed.unwrap_or(0.0));
            last_state = Some(transport);
        }
        if GENERATION.load(Ordering::Relaxed) != generation {
            return;
        }

        // Échec sur un fichier qui ne part pas : un seul nouvel essai, en WAV.
        let failed = {
            let s = state();
            let silent = matches!(transport, TransportState::Stopped | TransportState::NoMedia);
            let never = !s.saw_playing && (idle + 1 == NEVER_STARTED_AFTER || (trouble && idle + 1 >= TROUBLE_AFTER));
            let at_once = s.saw_playing && !s.ended_sent && position.elapsed.is_some() && failed_early(&s) && (s.next.is_none() || stopped >= ADVANCE_GRACE);
            let skipped = failed_early(&s) && position.elapsed.is_some() && s.next.as_ref().is_some_and(|n| uri_matches(&position.track_uri, &n.url));
            may_retry(&s) && ((silent && (never || at_once)) || skipped)
        };
        if failed {
            let outcome = retry_as_wav(&ctl, generation).await;
            if GENERATION.load(Ordering::Relaxed) != generation {
                return;
            }
            if outcome == Retry::Loaded {
                (idle, stopped, last_state) = (0, 0, None);
                chain_wanted(&ctl).await;
            }
            if outcome != Retry::Impossible {
                continue;
            }
        }

        let mut events: Vec<(&str, String)> = Vec::new();
        let mut resume = None;
        {
            let mut s = state();
            s.lost = false;
            // Le lecteur est passé à la piste préparée : c'est un enchaînement.
            let advanced = s.next.as_ref().is_some_and(|n| uri_matches(&position.track_uri, &n.url));
            if advanced {
                tracing::info!("📡 {} est passé seul à la piste suivante", ctl.renderer().name);
                let next = s.next.take().unwrap();
                events.push(("track-advanced", next.path.to_string_lossy().to_string()));
                s.current = Some(next);
                s.wanted_next = None;
                s.ended_sent = false;
                s.duration = 0.0;
                (s.playing_since, s.heard, s.sought, s.retried) = (Some(Instant::now()), 0.0, 0.0, false);
                ADVANCES.fetch_add(1, Ordering::Relaxed);
            }
            if let Some(e) = position.elapsed {
                s.position = e;
                s.heard = s.heard.max(e - s.sought);
            }
            if let Some(d) = position.duration.filter(|d| *d > 0.0) {
                s.duration = d;
            }
            if !matches!(transport, TransportState::Stopped | TransportState::NoMedia) {
                stopped = 0;
            }
            match transport {
                // Suite préparée : on laisse au lecteur le temps de passer dessus lui-même.
                TransportState::Stopped | TransportState::NoMedia
                    if s.saw_playing && !s.user_stopped && !s.ended_sent && s.next.is_some() && stopped < ADVANCE_GRACE =>
                {
                    stopped += 1;
                }
                TransportState::Playing => {
                    if !s.saw_playing {
                        s.saw_playing = true;
                        s.playing_since = Some(Instant::now());
                        // Second essai : le saut demandé pendant le premier est refait.
                        resume = Some(s.sought).filter(|at| s.retried && *at > 0.0);
                        events.push(("playback-preparing", "false".into()));
                    }
                    s.paused = false;
                }
                TransportState::Paused => s.paused = true,
                TransportState::Stopped | TransportState::NoMedia
                    if s.saw_playing && !s.user_stopped && !s.ended_sent =>
                {
                    s.ended_sent = true;
                    // Le WAV s'arrête aussitôt lui aussi : le format n'était pas en cause.
                    if let Some((_, format)) = s.current.as_ref().filter(|_| s.retried && s.heard < 1.0).and_then(|c| c.wav.as_ref()) {
                        formats::forget_failure(&ctl.renderer().id, format);
                    }
                    tracing::info!(
                        "📡 Fin de piste sur {} ({})",
                        ctl.renderer().name,
                        if s.next.is_some() { "suite préparée non prise, RustMusic la charge" } else { "RustMusic charge la suite" }
                    );
                    let path = s.current.as_ref().map(|c| c.path.to_string_lossy().to_string()).unwrap_or_default();
                    events.push(("playback-ended", path));
                }
                // Jamais parti : le lecteur a refusé la piste sans le dire.
                TransportState::Stopped | TransportState::NoMedia if !s.saw_playing && !s.user_stopped => {
                    idle += 1;
                    if idle == NEVER_STARTED_AFTER {
                        // Converti sans plus de succès : le format n'était pas en cause.
                        if let Some((_, format)) = s.current.as_ref().and_then(|c| c.wav.as_ref()) {
                            formats::forget_failure(&ctl.renderer().id, format);
                        }
                        s.ended_sent = true;
                        events.push(("playback-preparing", "false".into()));
                        events.push(("network-player-error", format!("{} n'a pas démarré la lecture", ctl.renderer().name)));
                    }
                }
                _ => {}
            }
        }
        if let Some(at) = resume {
            let _ = ctl.seek(at).await;
        }
        for (name, payload) in events {
            tracing::debug!("📡 {name} {payload}");
            match name {
                "playback-preparing" => crate::app::events::emit(name, false),
                _ => crate::app::events::emit(name, payload),
            }
        }
    }
}

/// Le lecteur peut réécrire l'adresse (encodage, port) : on compare le jeton.
fn uri_matches(reported: &str, ours: &str) -> bool {
    let token = |u: &str| u.rsplit('/').next().unwrap_or("").split('.').next().unwrap_or("").to_string();
    !reported.is_empty() && token(reported) == token(ours)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_formats_against_the_renderer_list() {
        let sinks = vec!["http-get:*:audio/x-flac:*".to_string(), "http-get:*:audio/mpeg:DLNA.ORG_PN=MP3".to_string()];
        assert!(supports(&sinks, "audio/flac"));
        assert!(supports(&sinks, "audio/mpeg"));
        assert!(!supports(&sinks, "audio/x-dsd"));
        assert!(supports(&[], "audio/x-dsd"));
    }

    #[test]
    fn unsupported_files_are_converted_instead_of_refused() {
        let stereo = |format| Ok(Some(Conversion::stereo(format)));
        let flac_and_mp3 = vec!["http-get:*:audio/x-flac:*".to_string(), "http-get:*:audio/mpeg:*".to_string()];
        assert_eq!(conversion_for(&flac_and_mp3, "flac", true, Some(2)), Ok(None));
        assert_eq!(conversion_for(&flac_and_mp3, "dsf", true, Some(2)), stereo(StreamFormat::Flac));
        // Piste d'image SACD : jamais telle quelle.
        assert_eq!(conversion_for(&flac_and_mp3, "iso", false, None), stereo(StreamFormat::Flac));
        let wav_only = vec!["http-get:*:audio/wav:*".to_string()];
        assert_eq!(conversion_for(&wav_only, "ape", true, None), stereo(StreamFormat::Wav));
        let mp3_only = vec!["http-get:*:audio/mpeg:*".to_string()];
        assert_eq!(conversion_for(&mp3_only, "flac", true, None), Err(()));
        assert_eq!(conversion_for(&[], "iso", false, None), stereo(StreamFormat::Flac));
    }

    #[test]
    fn channels_follow_what_the_renderer_declares() {
        let flac = vec!["http-get:*:audio/x-flac:*".to_string()];
        // Liste muette sur les canaux : le 5.1 lisible part tel quel, un flux converti en stéréo.
        assert_eq!(conversion_for(&flac, "flac", true, Some(6)), Ok(None));
        assert_eq!(conversion_for(&flac, "dsf", true, Some(6)), Ok(Some(Conversion::stereo(StreamFormat::Flac))));
        // Lecteur stéréo déclaré : le 5.1 n'est jamais servi tel quel.
        let stereo_renderer = vec![
            "http-get:*:audio/x-flac:*".to_string(),
            "http-get:*:audio/L16;rate=44100;channels=2:DLNA.ORG_PN=LPCM".to_string(),
        ];
        assert_eq!(conversion_for(&stereo_renderer, "flac", true, Some(2)), Ok(None));
        assert_eq!(conversion_for(&stereo_renderer, "flac", true, Some(6)), Ok(Some(Conversion::stereo(StreamFormat::Flac))));
        // Lecteur qui déclare le multicanal : il le reçoit.
        let surround = vec!["http-get:*:audio/x-flac;channels=6:*".to_string()];
        assert_eq!(conversion_for(&surround, "flac", true, Some(6)), Ok(None));
        assert_eq!(conversion_for(&surround, "dsf", true, Some(6)), Ok(Some(Conversion { format: StreamFormat::Flac, max_channels: 6 })));

        let meta = TrackMeta { title: "x".into(), size: Some(10), sample_rate: Some(2_822_400), bits: Some(1), channels: Some(6), duration: Some(3.0), ..Default::default() };
        let shown = converted_meta(&meta, Conversion::stereo(StreamFormat::Flac));
        assert_eq!((shown.size, shown.sample_rate, shown.bits, shown.channels, shown.duration), (None, None, None, Some(2), Some(3.0)));
    }

    #[test]
    fn recognises_our_track_in_a_rewritten_uri() {
        let ours = "http://10.0.0.121:8201/stream/0a1b2c.flac";
        assert!(uri_matches("http://10.0.0.121:8201/stream/0a1b2c.flac", ours));
        assert!(uri_matches("http://10.0.0.121:8201/stream/0a1b2c", ours));
        assert!(!uri_matches("http://10.0.0.121:8201/stream/ffffff.flac", ours));
        assert!(!uri_matches("", ours));
    }
}

#[cfg(test)]
pub(crate) mod fake_renderer;
#[cfg(test)]
mod frozen_tests;
#[cfg(test)]
mod wav_tests;
