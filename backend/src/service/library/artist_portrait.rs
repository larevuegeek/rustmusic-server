//! Portraits d'artistes : recherche automatique sur Deezer (un artiste, ou en lot avec progression),
//! et portrait choisi par l'utilisateur : image du disque, image trouvée en ligne (Deezer, Wikipédia), ou retiré.
//! Les passes Deezer automatiques ne cherchent que les artistes sans portrait : ce choix n'est pas écrasé.

use serde::Serialize;
use sqlx::SqlitePool;
use std::path::PathBuf;

use crate::repository::artist::artist_repository::ArtistRepository;
use crate::repository::library::composer_repository::ComposerRepository;
use crate::service::library::composer;
use crate::utils::http::command_reply::CommandError;
use crate::utils::http::public_url::{is_public_url, public_redirects, PublicResolver};
use crate::utils::library::image_fetch::{download, search_first, PORTRAIT_FETCH};
use crate::utils::library::thumbnail_helper::save_artist_image;

pub(crate) fn portraits_dir() -> PathBuf {
    let mut folder = crate::app::platform::paths::app_data_dir();
    folder.push("covers");
    folder.push("artists");
    folder
}

pub(crate) fn client_deezer(seconds: u64) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(seconds))
        .build()
        .map_err(|e| format!("HTTP client error: {}", e))
}

const PORTRAIT_FIELDS: &[&str] = &["picture_xl", "picture_big", "picture_medium"];

/// Portrait Deezer d'un nom : `Ok(None)` introuvable, `Err` passager (réseau, quota, téléchargement).
pub(crate) async fn deezer_portrait(client: &reqwest::Client, name: &str) -> Result<Option<Vec<u8>>, String> {
    let url = format!("https://api.deezer.com/search/artist?q={}&limit=1", urlencoding::encode(name));
    let Some(image) = search_first(client, &url, PORTRAIT_FIELDS).await? else { return Ok(None) };
    download(client, &image).await.map(Some).ok_or_else(|| "téléchargement".to_string())
}

/// Ce qu'une passe de récupération rapporte à l'interface.
#[derive(Serialize)]
pub struct RecoverySummary {
    pub found: u32,
    /// Pannes passagères (réseau, quota) : ces éléments seront recherchés à la prochaine passe.
    pub errors: u32,
    pub cancelled: bool,
}

/// Portrait Deezer d'un artiste. En base : chemin = trouvé, "" = introuvable, NULL = à chercher.
pub async fn fetch_artist_image(
    pool: &SqlitePool,
    artist_id: String,
    artist_name: String,
) -> Result<Option<String>, String> {
    match ArtistRepository::get_image_url(pool, &artist_id)
        .await
        .map_err(|e| format!("DB error: {}", e))?
    {
        Some(url) if !url.is_empty() => return Ok(Some(url)),
        Some(_) => return Ok(None),
        None => {}
    }

    let client = client_deezer(3)?;
    let url = format!("https://api.deezer.com/search/artist?q={}&limit=1", urlencoding::encode(&artist_name));
    let image = match search_first(&client, &url, PORTRAIT_FIELDS).await {
        Ok(Some(image)) => image,
        Ok(None) => {
            ArtistRepository::update_image_url(pool, &artist_id, "")
                .await
                .map_err(|e| format!("Mise à jour du portrait impossible : {}", e))?;
            return Ok(None);
        }
        Err(e) => {
            tracing::warn!("[portraits] '{}' : {}", artist_name, e);
            return Ok(None);
        }
    };

    // Téléchargement raté : rien d'enregistré, la prochaine visite réessaiera.
    let Some(bytes) = download(&client, &image).await else { return Ok(None) };
    let name = format!("artist_{}.jpg", artist_id.replace('-', ""));
    let path_part = save_artist_image(&portraits_dir(), &name, &bytes)?;
    ArtistRepository::update_image_url(pool, &artist_id, &path_part)
        .await
        .map_err(|e| format!("Mise à jour du portrait impossible : {}", e))?;
    Ok(Some(path_part))
}

/// Portraits manquants, en lot, avec progression. `force` : relance aussi les artistes
/// restés sans résultat — les portraits déjà trouvés ne sont pas retéléchargés.
pub async fn fetch_all_artist_images(
    pool: &SqlitePool,
    force: Option<bool>,
) -> Result<RecoverySummary, CommandError> {
    let Some(token) = PORTRAIT_FETCH.start() else { return Err(CommandError::conflict("portrait_fetch_running", "Une recherche de portraits est déjà en cours.")) };

    if force.unwrap_or(false) {
        ArtistRepository::reset_not_found_images(pool)
            .await
            .map_err(|e| format!("DB error reset: {}", e))?;
        ComposerRepository::reset_not_found(pool)
            .await
            .map_err(|e| format!("DB error reset: {}", e))?;
    }

    let artists = ArtistRepository::find_without_image(pool)
        .await
        .map_err(|e| format!("DB error: {}", e))?;
    let composers = composer::without_photo(pool)
        .await
        .map_err(|e| format!("DB error: {}", e))?;
    let total = artists.len() + composers.len();
    if total == 0 {
        return Ok(RecoverySummary { found: 0, errors: 0, cancelled: false });
    }

    let client = client_deezer(5)?;
    let folder = portraits_dir();
    let mut found: u32 = 0;
    let mut errors: u32 = 0;

    for (i, artist) in artists.iter().enumerate() {
        if token.is_cancelled() {
            break;
        }
        crate::app::events::emit("artist-image-progress", serde_json::json!({ "current": i, "total": total, "name": artist.name }));

        let url = format!("https://api.deezer.com/search/artist?q={}&limit=1", urlencoding::encode(&artist.name));
        match search_first(&client, &url, PORTRAIT_FIELDS).await {
            Ok(None) => {
                if let Err(e) = ArtistRepository::update_image_url(pool, &artist.id, "").await {
                    tracing::warn!("[portraits] '{}' : absence de portrait non enregistrée : {e}", artist.name);
                }
            }
            Ok(Some(image)) => {
                let name = format!("artist_{}.jpg", artist.id.replace('-', ""));
                let saved = match download(&client, &image).await {
                    Some(bytes) => save_artist_image(&folder, &name, &bytes).ok(),
                    None => None,
                };
                match saved {
                    Some(path_part) => {
                        found += 1;
                        if let Err(e) = ArtistRepository::update_image_url(pool, &artist.id, &path_part).await {
                            tracing::warn!("[portraits] '{}' : portrait non enregistré : {e}", artist.name);
                        }
                        crate::app::events::emit("artist-image-ready", serde_json::json!({ "artist_id": artist.id, "image_url": path_part }));
                    }
                    None => errors += 1,
                }
            }
            Err(e) => {
                // Laissé à NULL : il sera recherché à la prochaine passe.
                errors += 1;
                tracing::warn!("[portraits] '{}' : {}", artist.name, e);
                if e.contains("Quota") {
                    token.sleep(5000).await;
                }
            }
        }

        // Une respiration entre deux artistes : Deezer limite le débit.
        token.sleep(500).await;
    }

    for (j, name) in composers.iter().enumerate() {
        if token.is_cancelled() {
            break;
        }
        crate::app::events::emit("artist-image-progress", serde_json::json!({ "current": artists.len() + j, "total": total, "name": name }));
        match deezer_portrait(&client, name).await {
            Ok(None) => {
                if let Err(e) = composer::save_photo(pool, name, "").await {
                    tracing::warn!("[portraits] compositeur '{}' : absence de portrait non enregistrée : {e}", name);
                }
            }
            Ok(Some(bytes)) => match save_artist_image(&folder, &composer::photo_file(name), &bytes) {
                Ok(path_part) => {
                    found += 1;
                    if let Err(e) = composer::save_photo(pool, name, &path_part).await {
                        tracing::warn!("[portraits] compositeur '{}' : portrait non enregistré : {e}", name);
                    }
                    crate::app::events::emit("composer-image-ready", serde_json::json!({ "name": name, "image_url": path_part }));
                }
                Err(_) => errors += 1,
            },
            Err(e) => {
                errors += 1;
                tracing::warn!("[portraits] compositeur '{}' : {}", name, e);
                if e.contains("Quota") {
                    token.sleep(5000).await;
                }
            }
        }
        token.sleep(500).await;
    }

    // `current` compte les artistes déjà traités : la tâche reste visible pendant le dernier,
    // et cette dernière progression (aussi après une annulation) la retire de la barre d'état.
    crate::app::events::emit("artist-image-progress", serde_json::json!({ "current": total, "total": total, "name": "" }));
    crate::app::events::emit("artist-image-complete", serde_json::json!({
        "found": found, "total": total, "errors": errors, "cancelled": token.is_cancelled(),
    }));
    Ok(RecoverySummary { found, errors, cancelled: token.is_cancelled() })
}

/// Wikimedia demande un client identifié ; aucune donnée personnelle.
const USER_AGENT: &str = concat!("RustMusic/", env!("CARGO_PKG_VERSION"), " (https://rustmusic.dev)");

#[derive(Debug, Serialize)]
pub struct PortraitCandidate {
    /// "deezer" | "wikipedia"
    pub source: &'static str,
    pub title: String,
    /// Fans (Deezer) ou description de l'article (Wikipédia).
    pub detail: Option<String>,
    pub thumb: String,
    pub full: String,
}

fn client(seconds: u64) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(std::time::Duration::from_secs(seconds))
        // L'adresse vient d'un administrateur : jamais le réseau local, même par redirection
        .dns_resolver(PublicResolver)
        .redirect(public_redirects())
        .build()
        .map_err(|e| e.to_string())
}

/// Enregistre l'image (miniatures comprises), met la base à jour et prévient l'interface.
async fn store(pool: &SqlitePool, artist_id: &str, bytes: &[u8]) -> Result<String, CommandError> {
    image::guess_format(bytes).map_err(|_| CommandError::invalid("file_not_image", "Ce fichier n'est pas une image."))?;
    // Nom neuf à chaque fois : l'ancien fichier reste en cache dans l'interface.
    let name = format!("artist_{}_{}.jpg", artist_id.replace('-', ""), chrono::Utc::now().timestamp_millis());
    let path = save_artist_image(&portraits_dir(), &name, bytes)?;
    ArtistRepository::update_image_url(pool, artist_id, &path).await.map_err(|e| e.to_string())?;
    crate::app::events::emit("artist-image-ready", serde_json::json!({ "artist_id": artist_id, "image_url": path }));
    Ok(path)
}

pub async fn set_artist_image(pool: &SqlitePool, artist_id: String, image_path: String) -> Result<String, CommandError> {
    let bytes = std::fs::read(&image_path).map_err(|e| format!("{image_path} : {e}"))?;
    store(pool, &artist_id, &bytes).await
}

/// Une image choisie parmi les résultats de `search_artist_portraits`.
pub async fn apply_artist_image_url(pool: &SqlitePool, artist_id: String, url: String) -> Result<String, CommandError> {
    if !url.starts_with("https://") || !is_public_url(&url).await {
        return Err(CommandError::invalid("image_url_refused", "Adresse d'image refusée : seules les images publiques en https sont acceptées."));
    }
    let bytes = download(&client(15)?, &url).await.ok_or_else(|| CommandError::unavailable("image_download_failed", "Téléchargement de l'image impossible."))?;
    store(pool, &artist_id, &bytes).await
}

/// Sans portrait : "" (cherché sans résultat), que les passes Deezer ne reprennent pas, sauf « Relancer ».
pub async fn clear_artist_image(pool: &SqlitePool, artist_id: String) -> Result<(), String> {
    ArtistRepository::update_image_url(pool, &artist_id, "").await.map_err(|e| e.to_string())?;
    crate::app::events::emit("artist-image-ready", serde_json::json!({ "artist_id": artist_id, "image_url": "" }));
    Ok(())
}

/// Portraits possibles : Deezer, puis Wikipédia dans la langue de l'interface et en anglais.
/// Une source qui ne répond pas est ignorée ; les deux en panne, c'est une erreur.
pub async fn search_artist_portraits(query: String, lang: Option<String>) -> Result<Vec<PortraitCandidate>, String> {
    let query = query.trim().to_string();
    if query.is_empty() {
        return Ok(vec![]);
    }
    let lang = lang.filter(|l| l.len() <= 3 && l.chars().all(|c| c.is_ascii_lowercase())).unwrap_or_else(|| "en".into());
    let http = client(8)?;
    let mut langs = vec![lang.clone()];
    if lang != "en" {
        langs.push("en".into());
    }
    let (deezer, wiki) = tokio::join!(deezer(&http, &query), async {
        let mut all = Vec::new();
        let mut failed = 0;
        for l in &langs {
            match wikipedia(&http, l, &query).await {
                Ok(found) => all.extend(found),
                Err(e) => {
                    failed += 1;
                    tracing::warn!("[portraits] Wikipédia {l} : {e}");
                }
            }
        }
        if failed == langs.len() { Err("wikipedia".to_string()) } else { Ok(all) }
    });
    if let (Err(a), Err(b)) = (&deezer, &wiki) {
        return Err(format!("{a} ; {b}"));
    }
    let mut out = deezer.unwrap_or_default();
    // Une même image (article présent dans les deux langues) une seule fois.
    for c in wiki.unwrap_or_default() {
        if !out.iter().any(|o| o.full == c.full) {
            out.push(c);
        }
    }
    Ok(out)
}

async fn deezer(http: &reqwest::Client, query: &str) -> Result<Vec<PortraitCandidate>, String> {
    let wanted = query.to_lowercase();
    let url = format!("https://api.deezer.com/search/artist?q={}&limit=12", urlencoding::encode(query));
    let json: serde_json::Value = http.get(&url).send().await.map_err(|e| e.to_string())?.json().await.map_err(|e| e.to_string())?;
    let mut found: Vec<(bool, u64, PortraitCandidate)> = json["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| {
            let thumb = a["picture_medium"].as_str()?.to_string();
            let full = a["picture_xl"].as_str().or(a["picture_big"].as_str())?.to_string();
            // L'image par défaut de Deezer (silhouette) : pas un portrait.
            if full.contains("/artist//") {
                return None;
            }
            let title = a["name"].as_str().unwrap_or_default().to_string();
            let fans = a["nb_fan"].as_u64().unwrap_or(0);
            let candidate = PortraitCandidate { source: "deezer", detail: Some(fans.to_string()), title, thumb, full };
            Some((candidate.title.to_lowercase() == wanted, fans, candidate))
        })
        .collect();
    // Deezer classe mal les homonymes : le nom exact d'abord, puis les plus suivis.
    found.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    Ok(found.into_iter().map(|(_, _, c)| c).collect())
}

/// Mot ajouté à la recherche Wikipédia : sans lui, « Muse » donne aussi les Muses de la mythologie.
fn music_hint(lang: &str) -> &'static str {
    match lang {
        "fr" => "musique",
        "es" => "música",
        "de" => "Musik",
        "it" => "musica",
        "ru" => "музыка",
        _ => "music",
    }
}

async fn wikipedia(http: &reqwest::Client, lang: &str, query: &str) -> Result<Vec<PortraitCandidate>, String> {
    let url = format!(
        "https://{lang}.wikipedia.org/w/api.php?action=query&format=json&formatversion=2&generator=search&gsrsearch={}&gsrlimit=4\
         &prop=pageimages|description&piprop=thumbnail|original&pithumbsize=400",
        urlencoding::encode(&format!("{query} {}", music_hint(lang)))
    );
    let json: serde_json::Value = http.get(&url).send().await.map_err(|e| e.to_string())?.json().await.map_err(|e| e.to_string())?;
    let mut pages: Vec<&serde_json::Value> = json["query"]["pages"].as_array().into_iter().flatten().collect();
    pages.sort_by_key(|p| p["index"].as_u64().unwrap_or(u64::MAX));
    Ok(pages
        .into_iter()
        .filter_map(|p| {
            let full = p["original"]["source"].as_str()?.to_string();
            // Logos et pictogrammes en SVG : pas des photos.
            if full.to_lowercase().ends_with(".svg") {
                return None;
            }
            Some(PortraitCandidate {
                source: "wikipedia",
                title: p["title"].as_str().unwrap_or_default().to_string(),
                detail: p["description"].as_str().map(str::to_string),
                thumb: p["thumbnail"]["source"].as_str().unwrap_or(&full).to_string(),
                full,
            })
        })
        .collect())
}
