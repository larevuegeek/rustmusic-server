//! Radios : réglage d'activation, favoris, logos en cache.
//! Coupées dans les réglages, rien ne part sur le réseau.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use sqlx::SqlitePool;

use crate::core::podcast::fetch::client;
use crate::core::radio::directory::{self, RadioResult, StreamVariant};
use crate::core::radio::stream;
use crate::entity::radio::radio::{RadioRecent, RadioTitle, RadioView};
use crate::utils::library::image_fetch;
use crate::repository::radio::radio_repository::RadioRepository;
use crate::repository::settings::settings_repository::SettingsRepository;
use crate::utils::http::command_reply::CommandError;
use serde::Serialize;

/// Réglage « Radios » : désactivé par défaut.
pub const ENABLED_KEY: &str = "radios";
/// Côté le plus long d'un logo gardé.
const LOGO_SIDE: u32 = 256;
const LOGO_MAX_BYTES: usize = 3 * 1024 * 1024;

static ENABLED: AtomicBool = AtomicBool::new(false);

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

pub fn ensure_enabled() -> Result<(), String> {
    if ENABLED.load(Ordering::Relaxed) { Ok(()) } else { Err("radios désactivées dans les réglages".into()) }
}

/// Logos : `covers/radios/<md5 de l'address>.png`, partagés entre profils et annuaire.
fn logos_dir() -> PathBuf {
    let mut dir = crate::app::platform::paths::app_data_dir();
    dir.push("covers");
    dir.push("radios");
    dir
}

/// Miniature Wikimedia ramenée à une taille standard : les autres (« 1200px- ») sont refusées (HTTP 400).
fn standard_thumb(url: &str) -> String {
    if !url.contains("upload.wikimedia.org/") || !url.contains("/thumb/") {
        return url.to_string();
    }
    let Some((dir, file)) = url.rsplit_once('/') else { return url.to_string() };
    match file.split_once("px-") {
        Some((size, rest)) if size.ends_with(|c: char| c.is_ascii_digit()) => {
            // « langfr-1280px-… » : le préfixe de langue reste.
            let prefix = size.trim_end_matches(|c: char| c.is_ascii_digit());
            format!("{dir}/{prefix}330px-{rest}")
        }
        _ => url.to_string(),
    }
}

/// Logo de la station en cache (PNG, transparence gardée) ; `None` s'il est introuvable ou illisible.
pub async fn logo(url: &str) -> Option<String> {
    // Échecs retenus pour la session : un logo cassé n'est pas redemandé à chaque affichage.
    static FAILED: Mutex<Option<HashSet<String>>> = Mutex::new(None);
    if !url.starts_with("http") {
        return None;
    }
    let path = logos_dir().join(format!("{:x}.png", md5::compute(url)));
    if path.exists() {
        return Some(path.to_string_lossy().into_owned());
    }
    if FAILED.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashSet::new).contains(url) {
        return None;
    }
    let saved = async {
        let bytes = tokio::time::timeout(Duration::from_secs(10), image_fetch::download(client(), &standard_thumb(url))).await.ok()??;
        if bytes.len() > LOGO_MAX_BYTES {
            return None;
        }
        let target = path.clone();
        tokio::task::spawn_blocking(move || {
            let img = image::load_from_memory(&bytes).ok()?;
            let img = if img.width() > LOGO_SIDE || img.height() > LOGO_SIDE { img.thumbnail(LOGO_SIDE, LOGO_SIDE) } else { img };
            std::fs::create_dir_all(target.parent()?).ok()?;
            img.save_with_format(&target, image::ImageFormat::Png).ok()
        })
        .await
        .ok()?
    }
    .await;
    if saved.is_some() {
        Some(path.to_string_lossy().into_owned())
    } else {
        FAILED.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashSet::new).insert(url.to_string());
        None
    }
}

/// Ajoute la station aux favoris du profil, logo compris ; déjà là, la rend telle quelle.
pub async fn add(pool: &SqlitePool, profile_id: i64, station: &RadioResult) -> Result<RadioView, String> {
    let id = RadioRepository::add(pool, profile_id, station).await.map_err(|e| e.to_string())?;
    let current = RadioRepository::find_one(pool, id).await.map_err(|e| e.to_string())?.ok_or("radio introuvable")?;
    if current.logo_path.is_none()
        && let Some(url) = station.favicon.as_deref()
        && let Some(path) = logo(url).await
        && let Err(e) = RadioRepository::set_logo(pool, id, &path).await
    {
        tracing::warn!("📻 Logo de la radio {id} non retenu en base : {e}");
    }
    RadioRepository::find_one(pool, id).await.map_err(|e| e.to_string())?.ok_or_else(|| "radio introuvable".into())
}

// ============================================================================
// Annuaire, adresse collée, favoris
// ============================================================================

fn db(e: sqlx::Error) -> String {
    e.to_string()
}

pub async fn radio_search(term: String, country: Option<String>, tag: Option<String>) -> Result<Vec<RadioResult>, String> {
    ensure_enabled()?;
    directory::search(&term, country.as_deref(), tag.as_deref()).await
}

/// Les plus écoutées d'un pays ; `tag` : un genre (jazz, news…).
pub async fn radio_top(country: String, tag: Option<String>) -> Result<Vec<RadioResult>, String> {
    ensure_enabled()?;
    directory::top(&country, tag.as_deref()).await
}

/// Décrit une adresse collée (flux direct, .m3u, .pls).
pub async fn radio_resolve(url: String) -> Result<RadioResult, String> {
    ensure_enabled()?;
    stream::resolve(&url).await
}

/// Logo d'une station de l'annuaire, mis en cache ; `None` sans logo lisible.
pub async fn radio_logo(url: String) -> Result<Option<String>, String> {
    ensure_enabled()?;
    Ok(logo(&url).await)
}

pub async fn get_radios(pool: &SqlitePool, profile_id: i64) -> Result<Vec<RadioView>, String> {
    RadioRepository::find_by_profile(pool, profile_id).await.map_err(db)
}

pub async fn radio_add(pool: &SqlitePool, profile_id: i64, station: RadioResult) -> Result<RadioView, String> {
    ensure_enabled()?;
    add(pool, profile_id, &station).await
}

pub async fn radio_remove(pool: &SqlitePool, radio_id: i64) -> Result<(), String> {
    RadioRepository::delete(pool, radio_id).await.map_err(db)
}

pub async fn radio_rename(pool: &SqlitePool, radio_id: i64, name: String) -> Result<(), CommandError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(CommandError::invalid("name_empty", "Le nom ne peut pas être vide."));
    }
    Ok(RadioRepository::rename(pool, radio_id, name).await.map_err(db)?)
}

pub async fn reorder_radios(pool: &SqlitePool, profile_id: i64, ids: Vec<i64>) -> Result<(), String> {
    RadioRepository::reorder(pool, profile_id, &ids).await.map_err(db)
}

/// Une radio commence dans le navigateur : retenue comme « écoutée » et dans
/// « Dernières écoutées » ; le flux passe ensuite par le relais du serveur.
pub async fn radio_play(pool: &SqlitePool, profile_id: i64, station: RadioResult, radio_id: Option<i64>) -> Result<(), String> {
    ensure_enabled()?;
    *listening().lock().unwrap_or_else(|e| e.into_inner()) =
        Some(Listening { profile_id, station: station.name.clone(), stream_url: station.stream_url.clone(), last_title: None });
    if let Some(id) = radio_id {
        RadioRepository::set_played(pool, id).await.map_err(db)?;
    }
    // Tout de suite : le relais ne sert que les stations écoutées ou favorites
    RadioRepository::record_recent(pool, profile_id, &station, None).await.map_err(db)?;
    let pool = pool.clone();
    crate::app::platform::runtime::spawn(async move {
        if let Some(uuid) = station.uuid.as_deref() {
            directory::count_click(uuid).await;
        }
        let logo = match station.favicon.as_deref() {
            Some(url) => logo(url).await,
            None => None,
        };
        if RadioRepository::record_recent(&pool, profile_id, &station, logo.as_deref()).await.is_ok() {
            crate::app::events::emit("radios-recent-updated", profile_id);
        }
    });
    Ok(())
}

/// Radios écoutées récemment, la dernière d'abord.
pub async fn get_radio_recent(pool: &SqlitePool, profile_id: i64) -> Result<Vec<RadioRecent>, String> {
    RadioRepository::recent(pool, profile_id).await.map_err(db)
}

/// La station écoutée et le dernier titre noté : un titre n'est enregistré qu'une fois.
struct Listening {
    profile_id: i64,
    station: String,
    stream_url: String,
    last_title: Option<String>,
}

fn listening() -> &'static std::sync::Mutex<Option<Listening>> {
    static NOW: std::sync::OnceLock<std::sync::Mutex<Option<Listening>>> = std::sync::OnceLock::new();
    NOW.get_or_init(Default::default)
}

/// Titre à noter : ni vide, ni le nom de la station (certaines l'annoncent entre deux morceaux).
fn worth_recording(title: &str, station: &str) -> bool {
    let t = title.trim();
    !t.is_empty() && !t.eq_ignore_ascii_case(station.trim()) && t.chars().any(char::is_alphanumeric)
}

#[derive(Serialize)]
pub struct RadioStatus {
    /// Titre annoncé par la station pour ce qu'on entend.
    pub title: Option<String>,
    pub station: String,
}

/// Le relais a lu un titre dans le flux (métadonnées ICY) : noté une fois dans l'historique.
pub async fn note_title(pool: &SqlitePool, profile_id: i64, stream_url: &str, title: &str) {
    let record = {
        let mut now = listening().lock().unwrap_or_else(|e| e.into_inner());
        match now.as_mut() {
            Some(l) if l.profile_id == profile_id && l.stream_url == stream_url && l.last_title.as_deref() != Some(title) => {
                l.last_title = Some(title.to_string());
                worth_recording(title, &l.station).then(|| l.station.clone())
            }
            _ => None,
        }
    };
    if let Some(station) = record
        && RadioRepository::record_title(pool, profile_id, &station, stream_url, title).await.is_ok()
    {
        crate::app::events::emit("radio-titles-updated", profile_id);
    }
}

/// La radio écoutée par ce profil et son dernier titre ; `None` sans radio.
pub fn radio_status(profile_id: i64) -> Option<RadioStatus> {
    let now = listening().lock().unwrap_or_else(|e| e.into_inner());
    now.as_ref()
        .filter(|l| l.profile_id == profile_id)
        .map(|l| RadioStatus { title: l.last_title.clone(), station: l.station.clone() })
}

/// Les versions du flux d'une station, pour choisir la qualité.
pub async fn radio_variants(name: String, country: Option<String>) -> Result<Vec<StreamVariant>, String> {
    directory::variants(&name, country.as_deref()).await
}

/// Une favorite change de flux (autre format, autre débit de la même station).
pub async fn radio_set_stream(pool: &SqlitePool, radio_id: i64, variant: StreamVariant) -> Result<(), String> {
    RadioRepository::set_stream(pool, radio_id, &variant).await.map_err(db)
}

/// Titres passés à l'antenne, le plus récent d'abord.
pub async fn get_radio_titles(pool: &SqlitePool, profile_id: i64) -> Result<Vec<RadioTitle>, String> {
    RadioRepository::titles(pool, profile_id, 100).await.map_err(db)
}

pub async fn clear_radio_titles(pool: &SqlitePool, profile_id: i64) -> Result<(), String> {
    RadioRepository::clear_titles(pool, profile_id).await.map_err(db)
}

/// Efface l'historique : dernières radios écoutées et titres passés (les favorites restent).
pub async fn clear_radio_history(pool: &SqlitePool, profile_id: i64) -> Result<(), String> {
    RadioRepository::clear_history(pool, profile_id).await.map_err(db)
}

/// Au lancement : lit le réglage.
pub async fn init(pool: &SqlitePool) {
    let on = SettingsRepository::get(pool, ENABLED_KEY).await.ok().flatten().as_deref() == Some("true");
    set_enabled(on);
}

#[cfg(test)]
mod tests {
    #[test]
    fn standard_wikimedia_thumbs() {
        let a = "https://upload.wikimedia.org/wikipedia/commons/thumb/f/fb/Logo.svg/langfr-1280px-Logo.svg.png";
        assert_eq!(super::standard_thumb(a), "https://upload.wikimedia.org/wikipedia/commons/thumb/f/fb/Logo.svg/langfr-330px-Logo.svg.png");
        let b = "https://upload.wikimedia.org/wikipedia/fr/thumb/d/d5/FIP.svg/1024px-FIP.svg.png";
        assert_eq!(super::standard_thumb(b), "https://upload.wikimedia.org/wikipedia/fr/thumb/d/d5/FIP.svg/330px-FIP.svg.png");
        assert_eq!(super::standard_thumb("https://ex.com/1200px-logo.png"), "https://ex.com/1200px-logo.png");
    }

    #[tokio::test]
    #[ignore = "réseau"]
    async fn real_logo() {
        let url = "https://upload.wikimedia.org/wikipedia/fr/thumb/d/d5/FIP_logo_2005.svg/1024px-FIP_logo_2005.svg.png";
        let path = super::logo(url).await.expect("logo");
        let img = image::open(&path).unwrap();
        println!("{path} : {}x{}", img.width(), img.height());
        assert!(img.width() <= super::LOGO_SIDE && img.height() <= super::LOGO_SIDE);
    }
}

#[cfg(test)]
mod title_tests {
    use super::worth_recording;

    #[test]
    fn station_names_and_blanks_are_not_titles() {
        assert!(worth_recording("Daft Punk - Around the World", "FIP"));
        assert!(!worth_recording("  ", "FIP"));
        assert!(!worth_recording("fip", "FIP"));
        assert!(!worth_recording(" - ", "FIP"));
    }
}
