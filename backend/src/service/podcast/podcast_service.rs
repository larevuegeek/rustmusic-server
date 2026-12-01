//! Podcasts : abonnement, rafraîchissement des flux, vérification de fond.
//! Coupé dans les réglages, rien ne part sur le réseau.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use std::time::{Duration, Instant};

use sqlx::SqlitePool;

use crate::core::podcast::chapters::{self, Chapter};
use crate::core::podcast::download;
use crate::core::podcast::fetch::{self, Outcome};
use crate::repository::settings::settings_repository::SettingsRepository;
use crate::core::podcast::feed;
use crate::utils::library::{image_fetch, thumbnail_helper};
use crate::repository::podcast::podcast_repository::PodcastRepository;
use crate::utils::date::sql_datetime::sql_datetime;
use crate::core::podcast::directory::{self, DirectoryResult};
use crate::entity::podcast::podcast::{DownloadView, EpisodeView, LatestEpisode, PodcastPreview, PodcastView};

/// Réglage « Podcasts » : désactivé par défaut.
pub const ENABLED_KEY: &str = "podcasts";
/// Vitesse de lecture des émissions qui n'en ont pas encore de propre.
pub const SPEED_KEY: &str = "podcast_speed";
/// Délai entre deux vérifications de fond de tous les flux.
/// Réglage de la vérification de fond : `never`, `1h`, `6h` (défaut), `24h`.
pub const REFRESH_KEY: &str = "podcast_refresh";

fn refresh_every(setting: Option<&str>) -> Option<Duration> {
    let hours = match setting.unwrap_or("6h") {
        "never" => return None,
        "1h" => 1,
        "24h" => 24,
        _ => 6,
    };
    Some(Duration::from_secs(hours * 3600))
}

static ENABLED: AtomicBool = AtomicBool::new(false);

fn notify(event: &str, payload: i64) {
    crate::app::events::emit(event, payload);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

pub fn ensure_enabled() -> Result<(), String> {
    if enabled() { Ok(()) } else { Err("podcasts désactivés dans les réglages".into()) }
}

/// S'abonne au flux (ou retrouve l'abonnement existant) ; renvoie l'id du podcast.
pub async fn subscribe(pool: &SqlitePool, profile_id: i64, raw_url: &str) -> Result<i64, String> {
    ensure_enabled()?;
    let url = fetch::normalize_url(raw_url)?;
    if let Some(id) = PodcastRepository::find_id_by_url(pool, profile_id, &url).await.map_err(|e| e.to_string())? {
        return Ok(id);
    }
    let Outcome::Fresh(got) = fetch::fetch(&url, None, None).await? else {
        return Err("flux vide".into());
    };
    let parsed = feed::parse(&got.body)?;
    let id = PodcastRepository::insert(pool, profile_id, &url, &parsed, got.etag.as_deref(), got.last_modified.as_deref())
        .await
        .map_err(|e| e.to_string())?;
    tracing::info!("🎙️  Abonné à « {} » ({} épisodes)", parsed.title, parsed.episodes.len());
    if let Some(image) = parsed.image_url.as_deref() {
        fetch_cover(pool, id, image).await;
    }
    Ok(id)
}

/// Bilan d'un import OPML.
#[derive(Debug, Default, serde::Serialize)]
pub struct OpmlImport {
    pub added: usize,
    pub existing: usize,
    pub failed: usize,
}

/// Abonne le profil aux flux d'un fichier OPML, quatre à la fois ; ceux déjà suivis sont comptés à part.
pub async fn import_opml(pool: &SqlitePool, profile_id: i64, xml: &str) -> Result<OpmlImport, String> {
    ensure_enabled()?;
    let mut summary = OpmlImport::default();
    let mut todo = Vec::new();
    for o in crate::core::podcast::opml::parse(xml) {
        let known = match fetch::normalize_url(&o.feed_url) {
            Ok(url) => PodcastRepository::find_id_by_url(pool, profile_id, &url).await.ok().flatten().is_some(),
            Err(_) => false,
        };
        if known {
            summary.existing += 1;
        } else {
            todo.push(o.feed_url);
        }
    }
    for chunk in todo.chunks(4) {
        let mut set = tokio::task::JoinSet::new();
        for url in chunk {
            let (pool, url) = (pool.clone(), url.clone());
            set.spawn(async move { (subscribe(&pool, profile_id, &url).await, url) });
        }
        while let Some(done) = set.join_next().await {
            match done {
                Ok((Ok(_), _)) => summary.added += 1,
                Ok((Err(e), url)) => {
                    tracing::warn!("[podcasts] OPML : {url} ignoré : {e}");
                    summary.failed += 1;
                }
                Err(_) => summary.failed += 1,
            }
        }
    }
    Ok(summary)
}

/// Les abonnements du profil en OPML.
pub async fn export_opml(pool: &SqlitePool, profile_id: i64) -> Result<(String, usize), String> {
    let items = PodcastRepository::opml_items(pool, profile_id).await.map_err(|e| e.to_string())?;
    Ok((crate::core::podcast::opml::build(&items), items.len()))
}

/// Aperçu d'un flux sans s'y abonner : rien n'est enregistré.
pub async fn preview(raw_url: &str) -> Result<crate::entity::podcast::podcast::PodcastPreview, String> {
    use crate::entity::podcast::podcast::{PodcastPreview, PreviewEpisode};
    ensure_enabled()?;
    let url = fetch::normalize_url(raw_url)?;
    let Outcome::Fresh(got) = fetch::fetch(&url, None, None).await? else {
        return Err("flux vide".into());
    };
    let f = feed::parse(&got.body)?;
    let mut episodes = f.episodes;
    // Le flux n'est pas toujours dans l'ordre : les plus récents d'abord.
    episodes.sort_by_key(|e| std::cmp::Reverse(e.published_at));
    Ok(PodcastPreview {
        episode_count: episodes.len(),
        episodes: episodes
            .into_iter()
            .take(8)
            .map(|e| PreviewEpisode {
                title: e.title,
                summary: e.summary,
                published_at: e.published_at.map(sql_datetime),
                duration: e.duration,
            })
            .collect(),
        title: f.title,
        author: f.author,
        description: f.description,
        image_url: f.image_url,
        link: f.link,
    })
}

/// Relit un flux ; renvoie le nombre d'épisodes parus depuis.
pub async fn refresh_one(pool: &SqlitePool, podcast_id: i64) -> Result<usize, String> {
    ensure_enabled()?;
    let state = PodcastRepository::feed_state(pool, podcast_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or("podcast inconnu")?;
    match fetch::fetch(&state.feed_url, state.etag.as_deref(), state.last_modified.as_deref()).await? {
        Outcome::NotModified => {
            PodcastRepository::touch(pool, podcast_id).await.map_err(|e| e.to_string())?;
            Ok(0)
        }
        Outcome::Fresh(got) => {
            let parsed = feed::parse(&got.body)?;
            let added = PodcastRepository::update(pool, podcast_id, &parsed, got.etag.as_deref(), got.last_modified.as_deref())
                .await
                .map_err(|e| e.to_string())?;
            if added > 0 {
                auto_download(pool, podcast_id, added).await;
            }
            // Pochette absente ou changée par l'éditeur.
            if let Some(image) = parsed.image_url.as_deref() {
                if state.cover_path.is_none() || state.image_url.as_deref() != Some(image) {
                    fetch_cover(pool, podcast_id, image).await;
                }
            }
            Ok(added)
        }
    }
}

/// Podcast en téléchargement automatique : ses nouveaux épisodes (ceux parus à l'instant) se téléchargent.
async fn auto_download(pool: &SqlitePool, podcast_id: i64, added: usize) {
    let ids = PodcastRepository::auto_download_candidates(pool, podcast_id, added as i64).await.unwrap_or_default();
    for id in ids {
        match download_episode(pool, id).await {
            Ok(()) => tracing::info!("🎙️  Téléchargement automatique de l'épisode {id}"),
            Err(e) => tracing::warn!("🎙️  Téléchargement automatique impossible ({id}) : {e}"),
        }
    }
}

/// Délai avant d'effacer un épisode écouté : `never`, `now`, `24h` (défaut), `7d`, `30d`.
pub const CLEANUP_KEY: &str = "podcast_cleanup";

fn cleanup_hours(setting: Option<&str>) -> Option<i64> {
    match setting.unwrap_or("24h") {
        "never" => None,
        "now" => Some(0),
        "7d" => Some(7 * 24),
        "30d" => Some(30 * 24),
        _ => Some(24),
    }
}

/// Efface les épisodes téléchargés écoutés depuis le délai choisi ; rend les octets libérés.
pub async fn cleanup_played(pool: &SqlitePool) -> u64 {
    let setting = SettingsRepository::get(pool, CLEANUP_KEY).await.ok().flatten();
    let Some(hours) = cleanup_hours(setting.as_deref()) else { return 0 };
    let mut freed = 0;
    for id in PodcastRepository::played_downloads(pool, hours).await.unwrap_or_default() {
        // Un fichier encore ouvert (en lecture) refuse l'effacement : il partira au passage suivant.
        if let Ok(Some(bytes)) = delete_download(pool, id).await {
            freed += bytes;
        }
    }
    freed
}

/// Pochettes : `covers/podcasts/{full,1x,2x}/<id>.jpg`, rangées comme les portraits d'artistes.
fn covers_dir() -> PathBuf {
    let mut dir = crate::app::platform::paths::app_data_dir();
    dir.push("covers");
    dir.push("podcasts");
    dir
}

/// Télécharge et range la pochette ; un échec laisse simplement le podcast sans image.
async fn fetch_cover(pool: &SqlitePool, id: i64, url: &str) {
    let download = image_fetch::download(fetch::client(), url);
    let Ok(Some(bytes)) = tokio::time::timeout(Duration::from_secs(15), download).await else {
        tracing::warn!("[podcasts] pochette injoignable : {url}");
        return;
    };
    if image::guess_format(&bytes).is_err() {
        tracing::warn!("[podcasts] pochette illisible : {url}");
        return;
    }
    match thumbnail_helper::save_artist_image(&covers_dir(), &format!("{id}.jpg"), &bytes) {
        Ok(path) => {
            if let Err(e) = PodcastRepository::set_cover(pool, id, &path).await {
                tracing::warn!("[podcasts] pochette du podcast {id} non retenue en base : {e}");
            }
        }
        Err(e) => tracing::warn!("[podcasts] pochette non enregistrée : {e}"),
    }
}

/// Retire la pochette d'un podcast quitté, miniatures comprises.
pub fn remove_cover(id: i64) {
    for size in ["full", "1x", "2x"] {
        let _ = std::fs::remove_file(covers_dir().join(size).join(format!("{id}.jpg")));
    }
}

// =========================================
// LECTURE
// =========================================

/// Réglage « mode de lecture » : `stream` (pendant le téléchargement) ou `download` (après).
pub const PLAY_MODE_KEY: &str = "podcast_play_mode";

/// L'épisode lu à `path`, s'il s'agit d'un chemin du cache des podcasts.
pub async fn episode_by_path(pool: &SqlitePool, path: &Path) -> Option<i64> {
    if !download::is_episode_path(path) {
        return None;
    }
    PodcastRepository::find_by_path(pool, &path.to_string_lossy()).await.ok().flatten()
}

/// Lance (ou rejoint) le téléchargement de l'épisode `id` vers `path`.
async fn start_download(pool: &SqlitePool, id: i64, path: &Path) -> Result<std::sync::Arc<download::Download>, String> {
    if let Some(dl) = download::get(path) {
        return Ok(dl);
    }
    let ep = PodcastRepository::playable(pool, id).await.map_err(|e| e.to_string())?.ok_or("épisode inconnu")?;
    let pool = pool.clone();
    Ok(download::start(&ep.audio_url, path.to_path_buf(), move |result| {
        crate::app::platform::runtime::spawn(async move {
            if let Ok(p) = result {
                if let Err(e) = PodcastRepository::set_file(&pool, id, Some(&p.to_string_lossy())).await {
                    tracing::warn!("[podcasts] fichier téléchargé de l'épisode {id} non retenu en base : {e}");
                }
                notify("podcast-downloaded", id);
            }
        });
    }))
}

/// Télécharge un épisode sans l'écouter ; l'interface est prévenue à la fin (`podcast-downloaded`).
pub async fn download_episode(pool: &SqlitePool, id: i64) -> Result<(), String> {
    ensure_enabled()?;
    let ep = PodcastRepository::episode(pool, id).await.map_err(|e| e.to_string())?.ok_or("épisode inconnu")?;
    let path = PathBuf::from(&ep.path);
    if path.exists() {
        return Ok(());
    }
    start_download(pool, id, &path).await.map(|_| ())
}

/// Efface le fichier d'un épisode ; il reste dans la liste, prêt à être retéléchargé.
/// `None` : rien à effacer (pas de fichier, ou téléchargement en cours qu'on laisse finir).
pub async fn delete_download(pool: &SqlitePool, id: i64) -> Result<Option<u64>, String> {
    let ep = PodcastRepository::episode(pool, id).await.map_err(|e| e.to_string())?.ok_or("épisode inconnu")?;
    let Some(file) = ep.file_path else { return Ok(None) };
    if download::get(Path::new(&file)).is_some() {
        return Ok(None);
    }
    let size = std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
    match std::fs::remove_file(&file) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("fichier non supprimé : {e}")),
    }
    if let Some(dir) = Path::new(&file).parent() {
        // Retiré seulement s'il est vide.
        let _ = std::fs::remove_dir(dir);
    }
    PodcastRepository::set_file(pool, id, None).await.map_err(|e| e.to_string())?;
    Ok(Some(size))
}

/// Vide les téléchargements du profil (ou d'un podcast) ; `played_only` : les écoutés seulement.
/// Renvoie (fichiers effacés, octets libérés).
pub async fn delete_downloads(pool: &SqlitePool, profile_id: i64, podcast_id: Option<i64>, played_only: bool) -> Result<(usize, u64), String> {
    let list = PodcastRepository::downloads(pool, profile_id, podcast_id).await.map_err(|e| e.to_string())?;
    let (mut count, mut bytes) = (0, 0);
    for d in list.into_iter().filter(|d| !played_only || d.played) {
        if let Ok(Some(n)) = delete_download(pool, d.id).await {
            count += 1;
            bytes += n;
        }
    }
    Ok((count, bytes))
}

/// Épisodes téléchargés, avec leur taille sur le disque.
pub async fn downloads(pool: &SqlitePool, profile_id: i64) -> Result<Vec<crate::entity::podcast::podcast::DownloadView>, String> {
    let mut list = PodcastRepository::downloads(pool, profile_id, None).await.map_err(|e| e.to_string())?;
    for d in &mut list {
        d.size = std::fs::metadata(&d.file_path).map(|m| m.len()).unwrap_or(0);
    }
    Ok(list)
}

/// Chapitres d'un épisode : déjà connus, sinon fichier JSON du flux, sinon trames ID3 du MP3 (retenus ensuite).
pub async fn chapters(pool: &SqlitePool, path: &Path) -> Vec<Chapter> {
    let Some(id) = episode_by_path(pool, path).await else { return Vec::new() };
    let Ok(Some((known, url))) = PodcastRepository::chapters_of(pool, id).await else { return Vec::new() };
    if let Some(json) = known {
        return serde_json::from_str(&json).unwrap_or_default();
    }
    let mut found = match url {
        Some(url) => json_chapters(&url).await,
        None => None,
    };
    if found.as_ref().is_none_or(|c| c.is_empty()) {
        found = id3_chapters(path).await.or(found);
    }
    let Some(list) = found else { return Vec::new() };
    if let Err(e) = PodcastRepository::set_chapters(pool, id, &serde_json::to_string(&list).unwrap_or_else(|_| "[]".into())).await {
        tracing::warn!("[podcasts] chapitres de l'épisode {id} non retenus : {e}");
    }
    list
}

async fn json_chapters(url: &str) -> Option<Vec<Chapter>> {
    let res = fetch::client().get(url).timeout(Duration::from_secs(15)).send().await.ok()?;
    if !res.status().is_success() {
        return None;
    }
    Some(chapters::parse_json(&res.text().await.ok()?))
}

/// Tag ID3 en tête du fichier, pendant le téléchargement (attend les octets manquants) ou une fois en place.
async fn id3_chapters(path: &Path) -> Option<Vec<Chapter>> {
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || match download::reader(&path) {
        Some(reader) => chapters::from_reader(reader.ok()?),
        None => chapters::from_reader(std::fs::File::open(&path).ok()?),
    })
    .await
    .ok()
    .flatten()
}

/// Vitesse d'un épisode : celle de son émission, sinon celle des réglages ; `None` hors podcast.
pub async fn speed_for(pool: &SqlitePool, path: &Path) -> Option<f32> {
    let id = episode_by_path(pool, path).await?;
    let own = PodcastRepository::speed_of_episode(pool, id).await.ok().flatten().and_then(|(_, s)| s);
    let speed = match own {
        Some(s) => s as f32,
        None => SettingsRepository::get(pool, SPEED_KEY).await.ok().flatten().and_then(|v| v.parse().ok()).unwrap_or(1.0),
    };
    Some(speed)
}

/// Nouvelle vitesse pour l'épisode en cours, retenue pour son émission.
pub async fn set_speed(pool: &SqlitePool, path: &Path, speed: f32) -> Result<(), String> {
    // Le navigateur applique la vitesse (playbackRate) : le serveur la retient
    let speed = speed.clamp(0.5, 3.0);
    let Some(id) = episode_by_path(pool, path).await else { return Ok(()) };
    if let Some((podcast_id, _)) = PodcastRepository::speed_of_episode(pool, id).await.map_err(|e| e.to_string())? {
        PodcastRepository::set_speed(pool, podcast_id, speed as f64).await.map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Fichiers d'un podcast quitté : à lister avant de l'effacer de la base, à supprimer après.
pub async fn files_of(pool: &SqlitePool, podcast_id: i64) -> Vec<String> {
    PodcastRepository::files_of(pool, podcast_id).await.unwrap_or_default()
}

/// Téléchargements en cours arrêtés : sinon ils finiraient après coup, en orphelins.
pub fn remove_files(files: &[String]) {
    for f in files {
        download::cancel(Path::new(f));
        let _ = std::fs::remove_file(f);
        if let Some(dir) = Path::new(f).parent() {
            // Retiré seulement s'il est vide.
            let _ = std::fs::remove_dir(dir);
        }
    }
}

/// Relit tous les flux, l'un après l'autre ; un flux en panne n'arrête pas les autres.
pub async fn refresh_all(pool: &SqlitePool) -> usize {
    let Ok(states) = PodcastRepository::all_feed_states(pool).await else { return 0 };
    let mut added = 0;
    for s in states {
        if !enabled() {
            break;
        }
        match refresh_one(pool, s.id).await {
            Ok(n) => added += n,
            Err(e) => tracing::warn!("[podcasts] {} : {e}", s.feed_url),
        }
    }
    added
}

/// Vérification de fond : peu après l'activation, puis selon le réglage (toutes les 6 h par défaut, ou jamais).
/// L'interface est prévenue par `podcasts-updated` quand des épisodes paraissent.
pub fn start_background(pool: SqlitePool) {
    crate::app::platform::runtime::spawn(async move {
        let mut last: Option<Instant> = None;
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            if !enabled() {
                continue;
            }
            let freed = cleanup_played(&pool).await;
            if freed > 0 {
                tracing::info!("🎙️  Ménage des épisodes écoutés : {} Mo libérés", freed / 1_000_000);
                crate::app::events::emit("podcast-downloaded", 0);
            }
            let setting = SettingsRepository::get(&pool, REFRESH_KEY).await.ok().flatten();
            let Some(every) = refresh_every(setting.as_deref()) else { continue };
            if last.is_some_and(|t| t.elapsed() < every) {
                continue;
            }
            last = Some(Instant::now());
            let added = refresh_all(&pool).await;
            if added > 0 {
                tracing::info!("🎙️  {added} nouvel(s) épisode(s)");
                crate::app::events::emit("podcasts-updated", added);
            }
        }
    });
}

// ============================================================================
// Recherche, abonnements, épisodes, progression d'écoute
// ============================================================================

fn db(e: sqlx::Error) -> String {
    e.to_string()
}

pub async fn podcast_search(term: String, country: String) -> Result<Vec<DirectoryResult>, String> {
    ensure_enabled()?;
    directory::search(&term, &country).await
}

/// Les plus écoutés du moment ; `genre` : identifiant de catégorie Apple.
pub async fn podcast_top(country: String, genre: Option<u32>) -> Result<Vec<DirectoryResult>, String> {
    ensure_enabled()?;
    directory::top(&country, genre).await
}

/// Épisodes à écouter du profil : commencés, puis nouveaux.
pub async fn get_podcast_latest(pool: &SqlitePool, profile_id: i64, limit: Option<i64>) -> Result<Vec<LatestEpisode>, String> {
    PodcastRepository::latest(pool, profile_id, limit.unwrap_or(20)).await.map_err(db)
}

/// Aperçu d'un flux avant l'abonnement.
pub async fn podcast_preview(url: String) -> Result<PodcastPreview, String> {
    preview(&url).await
}

/// Télécharge automatiquement les nouveaux épisodes de ce podcast (ceux qui paraîtront).
pub async fn set_podcast_auto_download(pool: &SqlitePool, podcast_id: i64, on: bool) -> Result<(), String> {
    PodcastRepository::set_auto_download(pool, podcast_id, on).await.map_err(db)
}

pub async fn set_podcast_pinned(pool: &SqlitePool, podcast_id: i64, pinned: bool) -> Result<(), String> {
    PodcastRepository::set_pinned(pool, podcast_id, pinned).await.map_err(db)
}

pub async fn podcast_subscribe(pool: &SqlitePool, profile_id: i64, url: String) -> Result<PodcastView, String> {
    let id = subscribe(pool, profile_id, &url).await?;
    PodcastRepository::find_one(pool, id).await.map_err(db)?.ok_or_else(|| "podcast introuvable".into())
}

pub async fn podcast_unsubscribe(pool: &SqlitePool, podcast_id: i64) -> Result<(), String> {
    let files = files_of(pool, podcast_id).await;
    PodcastRepository::delete(pool, podcast_id).await.map_err(db)?;
    remove_cover(podcast_id);
    remove_files(&files);
    Ok(())
}

pub async fn get_podcasts(pool: &SqlitePool, profile_id: i64) -> Result<Vec<PodcastView>, String> {
    PodcastRepository::find_by_profile(pool, profile_id).await.map_err(db)
}

pub async fn get_podcast(pool: &SqlitePool, podcast_id: i64) -> Result<Option<PodcastView>, String> {
    PodcastRepository::find_one(pool, podcast_id).await.map_err(db)
}

pub async fn get_podcast_episodes(pool: &SqlitePool, podcast_id: i64) -> Result<Vec<EpisodeView>, String> {
    PodcastRepository::episodes(pool, podcast_id).await.map_err(db)
}

pub async fn get_podcast_episode(pool: &SqlitePool, episode_id: i64) -> Result<Option<EpisodeView>, String> {
    PodcastRepository::episode(pool, episode_id).await.map_err(db)
}

/// Relit un flux (`podcast_id`) ou tous ; renvoie le nombre d'épisodes parus.
pub async fn podcast_refresh(pool: &SqlitePool, podcast_id: Option<i64>) -> Result<usize, String> {
    match podcast_id {
        Some(id) => refresh_one(pool, id).await,
        None => {
            ensure_enabled()?;
            Ok(refresh_all(pool).await)
        }
    }
}

pub async fn podcast_set_position(pool: &SqlitePool, episode_id: i64, position: f64) -> Result<(), String> {
    PodcastRepository::set_position(pool, episode_id, position).await.map_err(db)
}

pub async fn podcast_set_played(pool: &SqlitePool, episode_id: i64, played: bool) -> Result<(), String> {
    PodcastRepository::set_played(pool, episode_id, played).await.map_err(db)
}

/// Vitesse de l'épisode en cours (retenue pour son émission).
pub async fn podcast_set_speed(pool: &SqlitePool, path: String, speed: f32) -> Result<(), String> {
    set_speed(pool, std::path::Path::new(&path), speed).await
}

/// Chapitres de l'épisode `path` (vide s'il n'en a pas).
pub async fn podcast_chapters(pool: &SqlitePool, path: String) -> Result<Vec<crate::core::podcast::chapters::Chapter>, String> {
    Ok(chapters(pool, std::path::Path::new(&path)).await)
}

/// Vitesse retenue pour l'émission de l'épisode `path` (sinon la vitesse par défaut).
pub async fn podcast_speed(pool: &SqlitePool, path: String) -> Option<f32> {
    speed_for(pool, std::path::Path::new(&path)).await
}

/// Retire une émission de « À écouter » jusqu'à son prochain épisode.
pub async fn podcast_hide_from_listen(pool: &SqlitePool, podcast_id: i64) -> Result<(), String> {
    PodcastRepository::hide_from_listen(pool, podcast_id).await.map_err(db)
}

/// Vide « À écouter » (les émissions reviennent avec leur prochain épisode).
pub async fn podcast_empty_listen(pool: &SqlitePool, profile_id: i64) -> Result<(), String> {
    PodcastRepository::hide_all_from_listen(pool, profile_id).await.map_err(db)
}

/// Efface l'historique d'écoute des podcasts du profil.
pub async fn podcast_clear_history(pool: &SqlitePool, profile_id: i64) -> Result<(), String> {
    PodcastRepository::clear_history(pool, profile_id).await.map_err(db)
}

pub async fn podcast_set_all_played(pool: &SqlitePool, podcast_id: i64) -> Result<(), String> {
    PodcastRepository::set_all_played(pool, podcast_id).await.map_err(db)
}

/// Télécharge un épisode sans l'écouter.
pub async fn podcast_download(pool: &SqlitePool, episode_id: i64) -> Result<(), String> {
    download_episode(pool, episode_id).await
}

/// Efface le fichier téléchargé d'un épisode ; renvoie les octets libérés.
pub async fn podcast_delete_download(pool: &SqlitePool, episode_id: i64) -> Result<u64, String> {
    delete_download(pool, episode_id).await.map(Option::unwrap_or_default)
}

/// Vide les téléchargements (d'un podcast, ou de tous) ; renvoie (fichiers, octets).
pub async fn podcast_delete_downloads(
    pool: &SqlitePool,
    profile_id: i64,
    podcast_id: Option<i64>,
    played_only: bool,
) -> Result<(usize, u64), String> {
    delete_downloads(pool, profile_id, podcast_id, played_only).await
}

pub async fn get_podcast_downloads(pool: &SqlitePool, profile_id: i64) -> Result<Vec<DownloadView>, String> {
    downloads(pool, profile_id).await
}

/// Au lancement : lit le réglage et démarre la vérification de fond.
pub async fn init(pool: &SqlitePool) {
    let on = SettingsRepository::get(pool, ENABLED_KEY).await.ok().flatten().as_deref() == Some("true");
    set_enabled(on);
    start_background(pool.clone());
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;

    #[test]
    fn refresh_delays() {
        assert_eq!(refresh_every(None), Some(Duration::from_secs(6 * 3600)));
        assert_eq!(refresh_every(Some("never")), None);
        assert_eq!(refresh_every(Some("1h")), Some(Duration::from_secs(3600)));
        assert_eq!(refresh_every(Some("24h")), Some(Duration::from_secs(24 * 3600)));
    }

    #[test]
    fn cleanup_delays() {
        assert_eq!(cleanup_hours(None), Some(24));
        assert_eq!(cleanup_hours(Some("never")), None);
        assert_eq!(cleanup_hours(Some("now")), Some(0));
        assert_eq!(cleanup_hours(Some("7d")), Some(168));
    }

    #[tokio::test]
    async fn only_old_enough_played_downloads_are_picked() {
        let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
        sqlx::query("INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'Socle')").execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO podcasts (id, profil_id, feed_url, title, auto_download) VALUES (1, 1, 'http://f', 'P', 1)").execute(&pool).await.unwrap();
        // 1 : écouté il y a 2 jours ; 2 : écouté à l'instant ; 3 : pas écouté ; 4 : écouté mais pas téléchargé ; 5 : nouveau.
        for (id, played, ago, file, new) in [(1, 1, "-48 hours", true, 0), (2, 1, "0 hours", true, 0), (3, 0, "", true, 0), (4, 1, "-48 hours", false, 0), (5, 0, "", false, 1)] {
            sqlx::query(
                "INSERT INTO podcast_episodes (id, podcast_id, guid, title, audio_url, played, played_at, file_path, is_new, published_at)
                 VALUES (?1, 1, ?1, 't', 'http://a', ?2, CASE WHEN ?2 THEN datetime('now', ?3) END, ?4, ?5, datetime('now', '-' || ?1 || ' days'))",
            )
            .bind(id).bind(played).bind(ago).bind(file.then_some("x.mp3")).bind(new)
            .execute(&pool).await.unwrap();
        }
        assert_eq!(PodcastRepository::played_downloads(&pool, 24).await.unwrap(), vec![1]);
        let mut now = PodcastRepository::played_downloads(&pool, 0).await.unwrap();
        now.sort();
        assert_eq!(now, vec![1, 2]);
        assert_eq!(PodcastRepository::auto_download_candidates(&pool, 1, 3).await.unwrap(), vec![5]);
    }
}
