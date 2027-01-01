//! Une fois après la mise à jour : la note écrite dans les fichiers n'était pas lue à l'import.
//! Elle se retrouve dans les tags gardés en base, sans rouvrir un seul fichier. Un morceau déjà
//! noté dans RustMusic garde sa note.

use karbon_audio::tags::{TagKey, Tags};
use sqlx::SqlitePool;

use crate::core::audio_analyser::audio_analyser::stars;
use crate::repository::library::library_track_repository::LibraryTrackRepository;
use crate::repository::settings::settings_repository::SettingsRepository;

/// Réglage posé une fois les notes reprises.
const CHECKED_KEY: &str = "file_ratings_checked";
/// Notes écrites dans une même transaction.
const BATCH: usize = 500;

pub async fn init(pool: SqlitePool) {
    match run(&pool).await {
        Ok(0) => {}
        Ok(n) => tracing::info!("⭐ {n} note(s) reprise(s) des tags des fichiers"),
        Err(e) => tracing::warn!("⭐ Notes des fichiers non reprises : {e}"),
    }
}

/// Rend le nombre de morceaux notés.
async fn run(pool: &SqlitePool) -> Result<u64, sqlx::Error> {
    if SettingsRepository::get(pool, CHECKED_KEY).await?.is_some() {
        return Ok(0);
    }
    let rated: Vec<(String, f64)> = LibraryTrackRepository::find_unrated_custom_tags(pool)
        .await?
        .into_iter()
        .filter_map(|(id, tags)| Some((id, rating_of(&tags)?)))
        .collect();
    let mut total = 0;
    for batch in rated.chunks(BATCH) {
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
        for (id, rating) in batch {
            total += LibraryTrackRepository::set_file_rating(&mut *tx, id, *rating).await?;
        }
        tx.commit().await?;
    }
    SettingsRepository::set(pool, CHECKED_KEY, "1").await?;
    Ok(total)
}

/// La note portée par des tags libres (`[["RATING", "5"], …]`).
fn rating_of(custom_tags: &str) -> Option<f64> {
    let mut tags = Tags::default();
    for (name, value) in serde_json::from_str::<Vec<(String, String)>>(custom_tags).ok()? {
        tags.add(TagKey::Native(name), value);
    }
    stars(&tags)
}

#[cfg(test)]
mod tests;
