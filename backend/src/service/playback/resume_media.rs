//! La radio ou l'épisode laissé dans le lecteur : retrouvé à la prochaine ouverture,
//! devant la file (larevuegeek/rustmusic-desktop#110).

use serde::Serialize;
use sqlx::SqlitePool;

use crate::entity::podcast::podcast::LatestEpisode;
use crate::entity::radio::radio::{RadioRecent, RadioView};
use crate::repository::podcast::podcast_repository::PodcastRepository;
use crate::repository::queue::queue_state_repository::QueueStateRepository;
use crate::repository::radio::radio_repository::RadioRepository;
use crate::service::podcast::podcast_service;
use crate::service::radio::radio_service;

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum ResumeMedia {
    Radio { radio: RadioRecent, radio_id: Option<i64> },
    Episode { episode: LatestEpisode, speed: f64 },
}

/// Retient ce qui occupe le lecteur ; rien des deux : la file reprend sa place.
pub async fn remember(pool: &SqlitePool, profile_id: i64, radio_url: Option<&str>, episode_id: Option<i64>) -> Result<(), String> {
    QueueStateRepository::update_media(pool, profile_id, radio_url, episode_id).await.map_err(|e| e.to_string())
}

/// `None` : rien à retrouver, ou fonction coupée dans les réglages.
pub async fn find(pool: &SqlitePool, profile_id: i64) -> Result<Option<ResumeMedia>, String> {
    let (radio_url, episode_id) = QueueStateRepository::media(pool, profile_id).await.map_err(|e| e.to_string())?;
    if let Some(url) = radio_url.filter(|_| radio_service::ensure_enabled().is_ok()) {
        let favorites = RadioRepository::find_by_profile(pool, profile_id).await.map_err(|e| e.to_string())?;
        let recent = RadioRepository::recent(pool, profile_id).await.map_err(|e| e.to_string())?;
        return Ok(station(&url, favorites, recent));
    }
    let Some(id) = episode_id.filter(|_| podcast_service::ensure_enabled().is_ok()) else { return Ok(None) };
    let Some(episode) = PodcastRepository::episode_of_profile(pool, profile_id, id).await.map_err(|e| e.to_string())? else {
        return Ok(None);
    };
    let speed = PodcastRepository::speed_of_episode(pool, id).await.ok().flatten().and_then(|(_, s)| s).unwrap_or(1.0);
    Ok(Some(ResumeMedia::Episode { episode, speed }))
}

/// Une favorite, sinon une des dernières écoutées.
fn station(url: &str, favorites: Vec<RadioView>, recent: Vec<RadioRecent>) -> Option<ResumeMedia> {
    let heard = recent.into_iter().find(|r| r.stream_url == url);
    if let Some(f) = favorites.iter().find(|f| f.stream_url == url) {
        let radio = RadioRecent {
            id: f.id,
            uuid: f.uuid.clone(),
            name: f.name.clone(),
            stream_url: f.stream_url.clone(),
            homepage: f.homepage.clone(),
            favicon_url: f.favicon_url.clone(),
            logo_path: f.logo_path.clone().or_else(|| heard.and_then(|r| r.logo_path)),
            country_code: f.country_code.clone(),
            tags: f.tags.clone(),
            codec: f.codec.clone(),
            bitrate: f.bitrate,
            played_at: f.last_played_at.clone().unwrap_or_default(),
        };
        return Some(ResumeMedia::Radio { radio, radio_id: Some(f.id) });
    }
    let radio = heard?;
    let radio_id = favorites.iter().find(|f| f.uuid.is_some() && f.uuid == radio.uuid).map(|f| f.id);
    Some(ResumeMedia::Radio { radio, radio_id })
}

#[cfg(test)]
mod tests;
