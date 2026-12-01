//! Parcours des dossiers d'une bibliothèque (vue Dossiers) : contenu d'un dossier importé,
//! pistes sous un sous-dossier, tags d'un fichier.

use sqlx::SqlitePool;
use std::path::PathBuf;

use crate::entity::audio::file_tags_info::FileTagsInfo;
use crate::entity::library::dir_entry::DirEntry;
use crate::query::track::track_list_row::TrackListRow;
use crate::repository::library::library_dirs_repository::LibraryDirRepository;
use crate::repository::library::library_files_repository::LibraryFilesRepository;
use crate::repository::library::library_track_repository::LibraryTrackRepository;
use crate::utils::files::audio_formats::is_audio_extension;
use crate::utils::files::track_path;
use crate::utils::http::command_reply::CommandError;

/// Pistes sous un sous-dossier quelconque (sélection d'un dossier dans la vue Dossiers).
pub async fn get_tracks_under_path(
    pool: &SqlitePool,
    library_id: i64,
    path: String,
) -> Result<Vec<TrackListRow>, String> {
    LibraryTrackRepository::find_tracks_under_path(pool, library_id, &path)
        .await
        .map_err(|e| format!("Lecture des morceaux du dossier impossible : {}", e))
}

// ============================================================================
// EXPLORATEUR DE FICHIERS (restreint aux dossiers importés)
// ============================================================================


pub async fn list_directory(
    pool: &SqlitePool,
    library_id: i64,
    path: String,
) -> Result<Vec<DirEntry>, String> {

    // Vérifier que le chemin demandé est bien dans un dossier importé de cette bibliothèque
    let dirs = LibraryDirRepository::find_all_by_library_id(pool, library_id)
        .await
        .map_err(|e| format!("Lecture des dossiers impossible : {}", e))?;

    let dir_paths: Vec<String> = dirs.into_iter().map(|d| d.path).collect();
    let (base, entries) = tokio::task::spawn_blocking(move || read_library_directory(&dir_paths, &path))
        .await
        .map_err(|e| e.to_string())??;

    // Une image SACD indexée se montre piste par piste, sous le chemin de chacune.
    let mut entries = expand_images(pool, library_id, entries).await;

    // Titre, artiste, durée et pochette connus de la bibliothèque : la file d'attente en hérite.
    let paths: Vec<String> = entries.iter().filter(|e| !e.is_dir).map(|e| e.path.clone()).collect();
    let mut records = LibraryTrackRepository::find_entries_by_paths(pool, Some(library_id), &paths).await;
    for e in entries.iter_mut().filter(|e| !e.is_dir) {
        if let Some(f) = records.remove(&e.path) {
            e.title = f.title;
            e.artist = f.artist;
            e.duration = f.duration;
            e.thumbnail_path = f.thumbnail_path;
            e.track_id = f.track_id;
        }
    }

    // Sous-dossiers : pochettes et qualité de leur contenu, en une requête.
    if entries.iter().any(|e| e.is_dir) {
        let mut previews = crate::service::library::folder_preview::subfolder_previews(pool, library_id, &base.to_string_lossy()).await;
        for e in entries.iter_mut().filter(|e| e.is_dir) {
            e.preview = previews.remove(&e.name);
        }
    }

    Ok(entries)
}

/// Chaque image SACD dont la bibliothèque connaît les pistes devient une entrée par piste
/// (`album.iso#sacd:stereo/3`), à sa place dans la liste ; non indexée, elle reste telle quelle.
async fn expand_images(pool: &SqlitePool, library_id: i64, entries: Vec<DirEntry>) -> Vec<DirEntry> {
    let mut expanded = Vec::with_capacity(entries.len());
    for entry in entries {
        if entry.is_dir || !track_path::is_image_file(&entry.path) {
            expanded.push(entry);
            continue;
        }
        let tracks = LibraryFilesRepository::image_track_paths(pool, library_id, &entry.path).await.unwrap_or_default();
        if tracks.is_empty() {
            expanded.push(entry);
            continue;
        }
        expanded.extend(image_track_entries(&entry, tracks));
    }
    expanded
}

/// Les entrées des pistes d'une image, dans l'ordre du disque.
fn image_track_entries(image: &DirEntry, mut tracks: Vec<String>) -> Vec<DirEntry> {
    tracks.sort_by_key(|path| track_path::track_order(track_path::split(path).1));
    tracks
        .into_iter()
        .map(|path| DirEntry {
            name: format!("{} [{}]", image.name, track_path::split(&path).1),
            path,
            ..image.clone()
        })
        .collect()
}

/// Contenu d'un dossier d'une bibliothèque, lu sur le disque (bloquant) : le dossier
/// de base rendu, et ses sous-dossiers et fichiers audio, triés.
fn read_library_directory(dir_paths: &[String], path: &str) -> Result<(PathBuf, Vec<DirEntry>), CommandError> {
    // Canonicalize le chemin demandé pour éviter les path traversal (../../)
    let canonical_path = std::fs::canonicalize(path)
        .map_err(|e| format!("Chemin invalide : {}", e))?;

    // Les chemins rendus gardent la forme du dossier importé : canonicalize change
    // un lecteur réseau (S:\) en \\?\UNC\…, que la bibliothèque ne reconnaît pas.
    let mut base: Option<PathBuf> = None;
    let mut depth = 0usize;
    for d in dir_paths {
        let Ok(canonical_dir) = std::fs::canonicalize(d) else { continue };
        if let Ok(rest) = canonical_path.strip_prefix(&canonical_dir) {
            let n = canonical_dir.as_os_str().len();
            if base.is_none() || n > depth {
                depth = n;
                base = Some(if rest.as_os_str().is_empty() { PathBuf::from(d) } else { PathBuf::from(d).join(rest) });
            }
        }
    }

    let Some(base) = base else {
        return Err(CommandError::invalid("folder_outside_library", "Ce dossier n'est pas dans la bibliothèque."));
    };


    // Lire le contenu du dossier
    let read_dir = std::fs::read_dir(&canonical_path)
        .map_err(|e| format!("Lecture du dossier impossible : {}", e))?;

    let mut entries: Vec<DirEntry> = Vec::new();

    for entry in read_dir.flatten() {
        let file_type = match entry.file_type() {
            Ok(ft) => ft,
            Err(_) => continue,
        };

        let name = entry.file_name().to_string_lossy().to_string();

        // Ignorer les fichiers/dossiers cachés (commencent par .)
        if name.starts_with('.') { continue; }

        let entry_path = entry.path();
        let path_string = base.join(&name).to_string_lossy().to_string();

        if file_type.is_dir() {
            entries.push(DirEntry {
                name,
                path: path_string,
                is_dir: true,
                size: 0,
                extension: None,
                title: None,
                artist: None,
                duration: None,
                thumbnail_path: None,
                track_id: None,
                preview: None,
            });
        } else if file_type.is_file() {
            let ext = entry_path.extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_lowercase());

            // Ne montrer que les fichiers audio (et les images SACD, développées en pistes)
            if let Some(ref ext_str) = ext {
                if is_audio_extension(ext_str) || track_path::is_image_file(&name) {
                    let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                    entries.push(DirEntry {
                        name,
                        path: path_string,
                        is_dir: false,
                        size,
                        extension: ext,
                        title: None,
                        artist: None,
                        duration: None,
                        thumbnail_path: None,
                        track_id: None,
                        preview: None,
                    });
                }
            }
        }
    }

    // Trier : dossiers d'abord, puis fichiers, alphabétiquement
    entries.sort_by(|a, b| {
        match (a.is_dir, b.is_dir) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        }
    });

    Ok((base, entries))
}

/// Tags d'un morceau ; pour une piste d'image SACD, ceux de la piste, et le nom, la taille
/// et l'extension de l'image.
pub fn get_file_tags(path: String) -> Result<FileTagsInfo, String> {
    use crate::core::audio_analyser::audio_analyser::AudioAnalyser;

    let file_buf = PathBuf::from(track_path::fs_path(&path));
    let metadata = std::fs::metadata(&file_buf).map_err(|e| format!("Lecture des métadonnées impossible : {}", e))?;
    let audio_file = AudioAnalyser::analyse_audio_file(&PathBuf::from(&path)).map_err(|e| e.to_string())?;

    let filename = file_buf.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
    let extension = file_buf.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase()).unwrap_or_default();

    let cover = audio_file.tags.attached_images.first()
        .map(|img| img.image_src.clone())
        .filter(|src| !src.is_empty());

    Ok(FileTagsInfo {
        path,
        filename,
        extension,
        size: metadata.len(),
        title: audio_file.tags.title,
        artist: audio_file.tags.artist,
        album: audio_file.tags.album,
        album_artist: audio_file.tags.album_artist,
        year: audio_file.tags.year,
        genre: audio_file.tags.genre,
        track_number: audio_file.tags.track_number,
        disc_number: audio_file.tags.disc_number,
        duration: audio_file.duration,
        bitrate: audio_file.bitrate,
        sample_rate: audio_file.sample_rate,
        bits_per_sample: audio_file.bits_per_sample,
        channels: audio_file.channels,
        audio_format: format!("{:?}", audio_file.audio_format),
        cover,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, path: &str) -> DirEntry {
        DirEntry {
            name: name.into(), path: path.into(), is_dir: false, size: 42, extension: Some("iso".into()),
            title: None, artist: None, duration: None, thumbnail_path: None, track_id: None, preview: None,
        }
    }

    #[test]
    fn an_image_is_listed_track_by_track_in_disc_order() {
        let image = file("Album.iso", "/m/Album.iso");
        let tracks = ["/m/Album.iso#sacd:stereo/10", "/m/Album.iso#sacd:stereo/2", "/m/Album.iso#sacd:stereo/1"];
        let entries = image_track_entries(&image, tracks.iter().map(|t| t.to_string()).collect());
        let paths: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(paths, ["/m/Album.iso#sacd:stereo/1", "/m/Album.iso#sacd:stereo/2", "/m/Album.iso#sacd:stereo/10"]);
        assert_eq!(entries[1].name, "Album.iso [stereo/2]");
        assert!(entries.iter().all(|e| !e.is_dir && e.size == 42));
    }

    #[tokio::test]
    async fn only_indexed_images_are_expanded() {
        use sqlx::sqlite::SqlitePoolOptions;
        let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
        sqlx::query("INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'T')").execute(&pool).await.unwrap();
        sqlx::query("INSERT OR IGNORE INTO library (id, profil_id, name) VALUES (1, 1, 'L')").execute(&pool).await.unwrap();
        // Deux pistes de « Album.iso », une d'une image voisine au nom proche.
        for (id, path) in [("f1", "/m/Album.iso#sacd:stereo/2"), ("f2", "/m/Album.iso#sacd:stereo/1"), ("f3", "/m/Album.iso.iso#sacd:stereo/1")] {
            sqlx::query("INSERT INTO library_files (id, library_id, path, filename, extension, size, status) VALUES (?, 1, ?, 'Album.iso', 'iso', 1, 'indexed')")
                .bind(id).bind(path).execute(&pool).await.unwrap();
        }
        let entries = vec![file("Album.iso", "/m/Album.iso"), file("Neuf.iso", "/m/Neuf.iso"), file("a.flac", "/m/a.flac")];
        let paths: Vec<String> = expand_images(&pool, 1, entries).await.into_iter().map(|e| e.path).collect();
        assert_eq!(paths, ["/m/Album.iso#sacd:stereo/1", "/m/Album.iso#sacd:stereo/2", "/m/Neuf.iso", "/m/a.flac"]);
    }
}
