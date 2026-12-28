//! Durée d'un morceau relue quand on le lance : celle gardée par un ancien scan peut être
//! absente ou fausse (long MP3 sans index, FLAC enregistré en direct…).

use std::path::PathBuf;

use sqlx::SqlitePool;

use crate::repository::library::library_track_repository::LibraryTrackRepository;
use crate::utils::files::track_path::is_virtual;

/// Corrige la bibliothèque d'après le fichier. La durée trouvée, si elle a changé quelque chose.
pub async fn correct(pool: &SqlitePool, path: &str) -> Option<f64> {
    // Piste CUE ou d'image SACD : sa durée est celle de son passage, pas du fichier.
    if is_virtual(path) {
        return None;
    }
    let file = PathBuf::from(path);
    let read = tokio::task::spawn_blocking(move || karbon_audio::metadata::read_metadata(&file)).await.ok()?;
    let seconds = read.ok()?.properties.duration()?.as_secs_f64();
    if seconds <= 0.0 {
        return None;
    }
    match LibraryTrackRepository::correct_duration(pool, path, seconds).await {
        Ok(changed) => changed.then_some(seconds),
        Err(e) => {
            tracing::warn!("Durée non corrigée pour {path} : {e}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;

    /// Un WAV silencieux de `seconds` secondes (mono, 8 kHz, 8 bits).
    fn wav(seconds: u32) -> Vec<u8> {
        let size = seconds * 8000;
        let mut out = Vec::from(*b"RIFF");
        out.extend((36 + size).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16u32.to_le_bytes());
        for v in [1u16, 1] {
            out.extend(v.to_le_bytes());
        }
        for v in [8000u32, 8000] {
            out.extend(v.to_le_bytes());
        }
        for v in [1u16, 8] {
            out.extend(v.to_le_bytes());
        }
        out.extend(b"data");
        out.extend(size.to_le_bytes());
        out.resize(44 + size as usize, 128);
        out
    }

    #[tokio::test]
    async fn a_wrong_duration_is_corrected_once_with_its_album() {
        let file = std::env::temp_dir().join(format!("rustmusic-duration-{}.wav", uuid::Uuid::new_v4()));
        std::fs::write(&file, wav(90)).unwrap();
        let path = file.to_string_lossy().into_owned();
        let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
        for sql in [
            "INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'Socle')",
            "INSERT INTO library (id, profil_id, name) VALUES (1, 1, 'L')",
            "INSERT INTO artists (id, name, name_normalized, sort_name) VALUES ('ar', 'A', 'a', 'A')",
            "INSERT INTO library_albums (id, library_id, artist_id, title, title_normalized) VALUES ('al', 1, 'ar', 'x', 'x')",
        ] {
            sqlx::query(sql).execute(&pool).await.unwrap();
        }
        sqlx::query("INSERT INTO library_files (id, library_id, path, filename) VALUES ('f1', 1, ?, 'set')").bind(&path).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO library_cache (id, path) VALUES (1, ?)").bind(&path).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO library_tracks (id, library_id, file_id, library_album_id, title, title_normalized, duration) VALUES ('t1', 1, 'f1', 'al', 'Set', 'set', 1)")
            .execute(&pool).await.unwrap();

        assert_eq!(correct(&pool, &path).await, Some(90.0));
        let durations: (f64, f64, f64) = sqlx::query_as(
            "SELECT (SELECT duration FROM library_tracks), (SELECT duration FROM library_cache), (SELECT total_duration FROM library_albums)",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(durations, (90.0, 90.0, 90.0));

        assert_eq!(correct(&pool, &path).await, None, "déjà juste");
        assert_eq!(correct(&pool, &format!("{path}#cue/1")).await, None, "passage d'un fichier");
        std::fs::remove_file(&file).unwrap();
        assert_eq!(correct(&pool, &path).await, None, "fichier absent");
    }
}
