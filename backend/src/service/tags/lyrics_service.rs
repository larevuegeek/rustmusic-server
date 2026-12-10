use sqlx::SqlitePool;
use crate::repository::library::library_files_repository::LibraryFilesRepository;

use crate::core::audio_lyrics::{local_lyrics, lrclib_client, lyricsfile};
use crate::entity::audio_lyrics::lyrics::{Lyrics, LyricsSource, LyricsUpsert, SaveFormat};
use crate::query::track::track_list_row::TrackListRow;
use crate::utils::http::command_reply::CommandError;
use crate::repository::audio_lyrics::lyrics_repository::LyricsRepository;
use crate::repository::library::library_track_repository::LibraryTrackRepository;

/// Récupère le `library_files.id` d'un chemin sans décoder l'entité LibraryFile
/// complète (qui a un champ `modified_at` parfois stocké en INTEGER mais déclaré
/// en `Option<String>` dans l'entity → conflit de décodage).
async fn find_file_id_by_path(
    pool: &sqlx::SqlitePool,
    path: &str,
) -> Result<Option<String>, sqlx::Error> {
    LibraryFilesRepository::find_id_by_path(pool, path).await
}

/// Récupère les paroles d'un morceau via son chemin de fichier audio.
///
/// On accepte le `path` plutôt qu'un track_id parce que le player garde
/// le `path` en référence stable, alors que l'identifiant d'une piste de la file
/// n'est pas `library_tracks.id`.
///
/// Cascade :
/// 1. Lookup library_files via path → file_id
/// 2. Lookup library_tracks via file_id → métadonnées + library_track_id
/// 3. Cache DB, s'il vient du fichier, d'une saisie ou du serveur
/// 4. Paroles du fichier : tags, puis `.lrc` à côté (elles remplacent un cache LRCLIB)
/// 5. Sinon, cache LRCLIB ou « none » tel quel
/// 6. LRCLIB en ligne
/// 8. Sinon → marque `source=none` pour ne pas re-spammer
///
/// Un Lyricsfile découpé en mots est rendu lu, dans `word_lines`. Des paroles du fichier
/// sans mots prennent ceux déjà trouvés sur LRCLIB (`lookup_words`), sinon le signalent.
pub async fn get_lyrics(
    pool: &SqlitePool,
    path: String,
) -> Result<Option<Lyrics>, CommandError> {
    Ok(load_lyrics(pool, path).await?.map(with_words))
}

fn with_words(mut lyrics: Lyrics) -> Lyrics {
    let file = lyrics.lyricsfile.as_deref().and_then(lyricsfile::parse);
    (lyrics.lines_file, lyrics.words_file) = files_used(&lyrics, file.as_ref());
    if let Some(file) = file.filter(|f| f.has_words()) {
        lyrics.word_lines = file.lines;
    } else if from_files(&lyrics) {
        match lyrics.online_words.as_deref().and_then(lyricsfile::parse).filter(|f| f.has_words()) {
            Some(online) => {
                lyrics.word_lines = online.lines;
                lyrics.words_online = true;
            }
            None => lyrics.words_lookup = lyrics.online_words_checked_at.is_none(),
        }
    }
    lyrics
}

/// Paroles lues dans les fichiers du morceau : tags, `.lrc`, `.lyricsfile.yaml`.
fn from_files(lyrics: &Lyrics) -> bool {
    matches!(lyrics.source, LyricsSource::Sidecar | LyricsSource::Embedded)
}

/// Mot à mot de LRCLIB pour des paroles du fichier qui n'en ont pas (#70) : le texte et
/// les lignes restent ceux du fichier. Cherché une fois par morceau, trouvé ou non ;
/// LRCLIB injoignable, rien n'est noté (ce sera pour une prochaine écoute). Des mots
/// d'une autre version du morceau, au texte trop différent, sont écartés.
pub async fn lookup_words(
    pool: &SqlitePool,
    path: String,
) -> Result<Option<Lyrics>, CommandError> {
    let Some(lyrics) = load_lyrics(pool, path.clone()).await? else {
        return Ok(None);
    };
    if !with_words(lyrics.clone()).words_lookup {
        return Ok(Some(with_words(lyrics)));
    }

    let track = track_of(pool, &path).await?;
    let artist = track.artist.unwrap_or_default();
    let found = if artist.is_empty() || track.title.is_empty() {
        None
    } else {
        let duration = track.duration.unwrap_or(0.0).round() as u32;
        match lrclib_client::fetch_lyrics(&artist, &track.title, track.album.as_deref(), duration).await {
            Ok(resp) => resp.and_then(|r| word_synced(r.lyricsfile)).filter(|yaml| same_song(&lyrics, yaml)),
            Err(e) => {
                tracing::warn!("LRCLIB (mots) injoignable pour {} : {}", path, e);
                return Ok(Some(Lyrics { words_lookup: false, ..with_words(lyrics) }));
            }
        }
    };

    LyricsRepository::set_online_words(pool, &lyrics.track_id, found.as_deref())
        .await
        .map_err(|e| format!("DB error : {}", e))?;
    let checked = Some(chrono::Utc::now().timestamp());
    Ok(Some(with_words(Lyrics { online_words: found, online_words_checked_at: checked, ..lyrics })))
}

/// Les mots de LRCLIB vont avec les lignes du fichier : au moins 60 % de ces lignes se
/// retrouvent dans celles de LRCLIB, à la casse, la ponctuation et aux espaces près.
fn same_song(lyrics: &Lyrics, yaml: &str) -> bool {
    let Some(file) = lyricsfile::parse(yaml) else {
        return false;
    };
    let online: std::collections::HashSet<String> = file.lines.iter().map(|l| comparable(&l.text)).filter(|t| !t.is_empty()).collect();
    let local: Vec<String> = lyrics
        .synced
        .as_deref()
        .or(lyrics.plain.as_deref())
        .unwrap_or_default()
        .lines()
        .map(|l| comparable(without_tags(l)))
        .filter(|t| !t.is_empty())
        .collect();
    let hits = local.iter().filter(|l| online.contains(*l)).count();
    !local.is_empty() && hits * 10 >= local.len() * 6
}

/// Ligne LRC sans ses balises de tête (`[00:12.34]`, `[ar:…]`).
fn without_tags(line: &str) -> &str {
    let mut rest = line.trim_start();
    while let (true, Some(end)) = (rest.starts_with('['), rest.find(']')) {
        rest = rest[end + 1..].trim_start();
    }
    rest
}

fn comparable(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Fichiers posés à côté du morceau d'où sortent les lignes puis les mots, par leur
/// extension. Seules des paroles lues avec le fichier en ont : leur Lyricsfile est alors
/// celui posé à côté (celui de LRCLIB reste en `source=lrclib`).
fn files_used(lyrics: &Lyrics, file: Option<&lyricsfile::Lyricsfile>) -> (Option<String>, Option<String>) {
    use crate::core::audio_lyrics::sidecar::{LRC_EXT, LYRICSFILE_EXT};
    if !matches!(lyrics.source, LyricsSource::Sidecar | LyricsSource::Embedded) {
        return (None, None);
    }
    // Lignes tirées du Lyricsfile, faute de `.lrc` (voir `local_lyrics::with_lyricsfile`).
    let from_yaml = file.is_some_and(|f| match &lyrics.synced {
        Some(synced) => f.to_lrc().as_ref() == Some(synced),
        None => f.lines.is_empty() && f.plain.is_some() && f.plain == lyrics.plain,
    });
    let lines = match lyrics.source {
        LyricsSource::Sidecar => Some(if from_yaml { LYRICSFILE_EXT } else { LRC_EXT }),
        _ => None,
    };
    let words = file.filter(|f| f.has_words()).map(|_| LYRICSFILE_EXT);
    (lines.map(Into::into), words.map(Into::into))
}

/// Lyricsfile de LRCLIB : gardé seulement s'il apporte les mots, le reste est déjà
/// dans `syncedLyrics` et `plainLyrics`.
fn word_synced(raw: Option<String>) -> Option<String> {
    raw.filter(|y| lyricsfile::parse(y).is_some_and(|f| f.has_words()))
}

/// Piste d'un chemin : `library_files` puis `library_tracks`.
async fn track_of(pool: &SqlitePool, path: &str) -> Result<TrackListRow, String> {
    let file_id = find_file_id_by_path(pool, path)
        .await
        .map_err(|e| format!("DB error : {}", e))?
        .ok_or_else(|| format!("Fichier introuvable en base : {}", path))?;

    LibraryTrackRepository::find_track_view_by_file_id(pool, &file_id)
        .await
        .map_err(|e| format!("DB error : {}", e))?
        .ok_or_else(|| format!("Track introuvable pour ce fichier : {}", path))
}

async fn load_lyrics(
    pool: &SqlitePool,
    path: String,
) -> Result<Option<Lyrics>, CommandError> {

    // 1-2. Fichier puis piste
    let track = track_of(pool, &path).await?;

    let track_id = track.id.clone();

    // 3. Cache DB : paroles du fichier, saisies ou du serveur, gardées telles quelles.
    let cached = LyricsRepository::find_by_track_id(pool, &track_id).await.ok().flatten();
    if let Some(c) = &cached {
        if !matches!(c.source, LyricsSource::Lrclib | LyricsSource::None) {
            return Ok(cached);
        }
    }

    // 4. Paroles du fichier : elles passent avant LRCLIB, même déjà en cache.
    let audio_path = track.path.clone();
    let local = tokio::task::spawn_blocking(move || local_lyrics::read_local_lyrics(&audio_path)).await.ok().flatten();
    if let Some(found) = local {
        let saved = LyricsRepository::upsert(
            pool,
            LyricsUpsert {
                track_id: track_id.clone(),
                plain: found.plain,
                synced: found.synced,
                source: found.source,
                lrclib_id: None,
                lyricsfile: found.lyricsfile,
            },
        )
        .await
        .map_err(|e| format!("DB upsert error : {}", e))?;
        return Ok(Some(saved));
    }

    // 5. Déjà cherché en ligne.
    if cached.is_some() {
        return Ok(cached);
    }

    let artist = track.artist.unwrap_or_default();
    let title = track.title.clone();

    // 6. LRCLIB
    let album = track.album;
    let duration = track.duration.unwrap_or(0.0).round() as u32;

    if artist.is_empty() || title.is_empty() {
        if let Err(e) = LyricsRepository::mark_not_found(pool, &track_id).await {
            tracing::warn!("Paroles : absence non notée pour {} : {}", path, e);
        }
        return Ok(None);
    }

    match lrclib_client::fetch_lyrics(&artist, &title, album.as_deref(), duration).await {
        Ok(Some(resp)) => {
            let saved = LyricsRepository::upsert(
                pool,
                LyricsUpsert {
                    track_id: track_id.clone(),
                    plain: resp.plain_lyrics,
                    synced: resp.synced_lyrics,
                    source: LyricsSource::Lrclib,
                    lrclib_id: resp.id,
                    lyricsfile: word_synced(resp.lyricsfile),
                },
            )
            .await
            .map_err(|e| format!("DB upsert error : {}", e))?;

            Ok(Some(saved))
        }
        Ok(None) => {
            if let Err(e) = LyricsRepository::mark_not_found(pool, &track_id).await {
                tracing::warn!("Paroles : absence non notée pour {} : {}", path, e);
            }
            Ok(None)
        }
        Err(e) => {
            tracing::warn!("LRCLIB fetch failed for {}: {}", path, e);
            Err(CommandError::unavailable("lyrics_lrclib_unreachable", "LRCLIB ne répond pas, réessayez plus tard."))
        }
    }
}

/// Force un re-fetch en supprimant le cache puis en relançant `get_lyrics`.
pub async fn refresh_lyrics(
    pool: &SqlitePool,
    path: String,
) -> Result<Option<Lyrics>, CommandError> {
    // On a besoin du track_id pour delete : même lookup que get_lyrics
    let track = track_of(pool, &path).await?;

    LyricsRepository::delete_by_track_id(pool, &track.id)
        .await
        .map_err(|e| format!("DB delete error : {}", e))?;

    get_lyrics(pool, path).await
}

/// Écrit à côté du fichier audio les paroles trouvées sur LRCLIB : `.lrc`,
/// `.lyricsfile.yaml` ou les deux. Un fichier déjà là n'est jamais remplacé.
/// Rend les noms des fichiers écrits ; au prochain affichage, ce sont eux qui servent.
pub async fn save_lyrics(
    pool: &SqlitePool,
    path: String,
    format: SaveFormat,
) -> Result<Vec<String>, CommandError> {
    let track = track_of(pool, &path).await?;
    if crate::utils::files::track_path::is_image_track(&track.path) {
        return Err(CommandError::invalid(
            "lyrics_image_track",
            "Cette piste fait partie d'une image disque : pas de fichier de paroles à elle.",
        ));
    }
    let lyrics = LyricsRepository::find_by_track_id(pool, &track.id)
        .await
        .map_err(|e| format!("DB error : {}", e))?
        .filter(|l| l.source == LyricsSource::Lrclib || (from_files(l) && l.online_words.is_some()))
        .ok_or_else(|| CommandError::not_found("lyrics_nothing_to_save", "Pas de paroles de LRCLIB à enregistrer pour ce morceau."))?;

    let files = match lyrics.source {
        LyricsSource::Lrclib => files_to_save(&lyrics, format),
        _ => online_words_to_save(&lyrics, format),
    };
    let audio_path = track.path.clone();
    let written = tokio::task::spawn_blocking(move || write_new(&audio_path, files))
        .await
        .map_err(|e| format!("Écriture interrompue : {}", e))??;

    // Mots posés à côté de paroles du fichier : relues avec eux au prochain affichage.
    if lyrics.source != LyricsSource::Lrclib && !written.is_empty() {
        LyricsRepository::delete_by_track_id(pool, &track.id)
            .await
            .map_err(|e| format!("DB delete error : {}", e))?;
    }
    Ok(written)
}

/// Mots de LRCLIB à côté de paroles du fichier : seulement le `.lyricsfile.yaml`, les
/// lignes sont déjà dans le fichier. Le format « .lrc seul » n'en veut pas.
fn online_words_to_save(lyrics: &Lyrics, format: SaveFormat) -> Vec<(&'static str, String)> {
    use crate::core::audio_lyrics::sidecar::LYRICSFILE_EXT;
    match format {
        SaveFormat::Lrc => Vec::new(),
        SaveFormat::Lyricsfile | SaveFormat::Both => word_synced(lyrics.online_words.clone()).map(|y| (LYRICSFILE_EXT, y)).into_iter().collect(),
    }
}

/// (extension, contenu) des fichiers à écrire. Sans mots, le Lyricsfile cède la
/// place au `.lrc` ; un `.lrc` sans horodatage garde le texte brut.
fn files_to_save(lyrics: &Lyrics, format: SaveFormat) -> Vec<(&'static str, String)> {
    use crate::core::audio_lyrics::sidecar::{LRC_EXT, LYRICSFILE_EXT};
    let lrc = lyrics.synced.clone().or_else(|| lyrics.plain.clone()).filter(|t| !t.trim().is_empty()).map(|t| (LRC_EXT, t));
    let yaml = word_synced(lyrics.lyricsfile.clone()).map(|y| (LYRICSFILE_EXT, y));
    match format {
        SaveFormat::Lrc => lrc.into_iter().collect(),
        SaveFormat::Lyricsfile => yaml.or(lrc).into_iter().collect(),
        SaveFormat::Both => lrc.into_iter().chain(yaml).collect(),
    }
}

fn write_new(audio_path: &str, files: Vec<(&'static str, String)>) -> Result<Vec<String>, CommandError> {
    // Dossier en lecture seule, disque plein… : le nom et la cause restent dans le message.
    let refused = |name: &str, e: std::io::Error| {
        tracing::warn!("Paroles : écriture de {} impossible : {}", name, e);
        CommandError::conflict("lyrics_write_refused", format!("Écriture impossible : {} ({})", name, e))
    };
    use std::io::Write;
    let mut written = Vec::new();
    for (extension, content) in files {
        let target = std::path::Path::new(audio_path).with_extension(extension);
        let name = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let file = std::fs::OpenOptions::new().write(true).create_new(true).open(&target);
        match file {
            Ok(mut file) => {
                file.write_all(content.as_bytes()).map_err(|e| refused(&name, e))?;
                written.push(name);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(refused(&name, e)),
        }
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORDS: &str = "version: '1.0'\nmetadata:\n  title: T\n  artist: A\nlines:\n  - text: 'Un deux'\n    start_ms: 0\n    words:\n      - text: 'Un '\n        start_ms: 0\n      - text: 'deux'\n        start_ms: 400\n";
    const LINES: &str = "version: '1.0'\nmetadata:\n  title: T\n  artist: A\nlines:\n  - text: 'Un deux'\n    start_ms: 0\n";

    fn lyrics(synced: Option<&str>, yaml: Option<&str>) -> Lyrics {
        Lyrics {
            track_id: "t".into(),
            plain: Some("Un deux".into()),
            synced: synced.map(Into::into),
            source: LyricsSource::Lrclib,
            fetched_at: 0,
            lrclib_id: None,
            lyricsfile: yaml.map(Into::into),
            word_lines: Vec::new(),
            lines_file: None,
            words_file: None,
            online_words: None,
            online_words_checked_at: None,
            words_online: false,
            words_lookup: false,
        }
    }

    fn files(source: LyricsSource, synced: Option<&str>, yaml: Option<&str>) -> (Option<String>, Option<String>) {
        let l = with_words(Lyrics { source, ..lyrics(synced, yaml) });
        (l.lines_file, l.words_file)
    }

    fn local(yaml: Option<&str>, online: Option<&str>, checked: Option<i64>) -> Lyrics {
        Lyrics { source: LyricsSource::Sidecar, online_words: online.map(Into::into), online_words_checked_at: checked, ..lyrics(Some("[00:00.00]Un deux"), yaml) }
    }

    #[test]
    fn file_lines_take_the_words_found_on_lrclib() {
        let l = with_words(local(None, Some(WORDS), Some(1)));
        assert!(l.words_online && !l.words_lookup);
        assert_eq!((l.word_lines.len(), l.lines_file.as_deref(), l.words_file), (1, Some("lrc"), None));
        // Le Lyricsfile posé à côté passe avant.
        let l = with_words(local(Some(WORDS), Some(WORDS), Some(1)));
        assert!(!l.words_online && !l.words_lookup);
    }

    #[test]
    fn lrclib_is_asked_once_for_words() {
        assert!(with_words(local(None, None, None)).words_lookup);
        assert!(!with_words(local(None, None, Some(1))).words_lookup);
        // Rien à demander : mots déjà là, ou paroles venues de LRCLIB.
        assert!(!with_words(local(Some(WORDS), None, None)).words_lookup);
        assert!(!with_words(lyrics(Some("[00:00.00]Un deux"), None)).words_lookup);
    }

    #[test]
    fn words_of_another_version_are_left_out() {
        let mine = |synced: &str| Lyrics { synced: Some(synced.into()), ..local(None, None, None) };
        assert!(same_song(&mine("[ar:A]\n[00:00.00][00:10.00] Un, DEUX !"), WORDS));
        assert!(!same_song(&mine("[00:00.00]Tout autre chose\n[00:02.00]Encore"), WORDS));
        assert!(!same_song(&mine("[ar:A]"), WORDS));
    }

    #[test]
    fn only_the_words_are_written_beside_file_lyrics() {
        let l = local(None, Some(WORDS), Some(1));
        assert!(online_words_to_save(&l, SaveFormat::Lrc).is_empty());
        assert_eq!(online_words_to_save(&l, SaveFormat::Both).iter().map(|f| f.0).collect::<Vec<_>>(), vec!["lyricsfile.yaml"]);
        assert!(online_words_to_save(&local(None, Some(LINES), Some(1)), SaveFormat::Lyricsfile).is_empty());
    }

    #[test]
    fn the_badge_names_the_file_actually_read() {
        let (lrc, yaml) = (Some("lrc".to_string()), Some("lyricsfile.yaml".to_string()));
        // `.lrc` pour les lignes, `.lyricsfile.yaml` pour les mots.
        assert_eq!(files(LyricsSource::Sidecar, Some("[00:00.00]Autre"), Some(WORDS)), (lrc.clone(), yaml.clone()));
        // Lignes tirées du Lyricsfile, faute de `.lrc`.
        assert_eq!(files(LyricsSource::Sidecar, Some("[00:00.00]Un deux"), Some(WORDS)), (yaml.clone(), yaml.clone()));
        assert_eq!(files(LyricsSource::Sidecar, Some("[00:00.00]Un deux"), None), (lrc, None));
        // Lignes des tags, mots du Lyricsfile posé à côté.
        assert_eq!(files(LyricsSource::Embedded, Some("[00:00.00]Autre"), Some(WORDS)), (None, yaml));
        // Le Lyricsfile de LRCLIB n'est pas un fichier à côté du morceau.
        assert_eq!(files(LyricsSource::Lrclib, Some("[00:00.00]Un deux"), Some(WORDS)), (None, None));
    }

    fn extensions(lyrics: &Lyrics, format: SaveFormat) -> Vec<&'static str> {
        files_to_save(lyrics, format).into_iter().map(|(e, _)| e).collect()
    }

    #[test]
    fn the_format_decides_which_files_are_written() {
        let both = lyrics(Some("[00:00.00]Un deux"), Some(WORDS));
        assert_eq!(extensions(&both, SaveFormat::Lrc), vec!["lrc"]);
        assert_eq!(extensions(&both, SaveFormat::Lyricsfile), vec!["lyricsfile.yaml"]);
        assert_eq!(extensions(&both, SaveFormat::Both), vec!["lrc", "lyricsfile.yaml"]);
    }

    #[test]
    fn without_words_the_lrc_stands_in() {
        let lines_only = lyrics(Some("[00:00.00]Un deux"), Some(LINES));
        assert_eq!(extensions(&lines_only, SaveFormat::Lyricsfile), vec!["lrc"]);
        assert_eq!(extensions(&lines_only, SaveFormat::Both), vec!["lrc"]);
        // Texte brut seulement : un `.lrc` sans horodatage.
        let plain = lyrics(None, None);
        assert_eq!(files_to_save(&plain, SaveFormat::Lrc), vec![("lrc", "Un deux".to_string())]);
    }

    #[test]
    fn an_existing_file_is_never_replaced() {
        let dir = std::env::temp_dir().join(format!("rm_save_lyrics_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let audio = dir.join("Chanson.flac");
        std::fs::write(dir.join("Chanson.lrc"), "mien").unwrap();
        let files = vec![("lrc", "lrclib".to_string()), ("lyricsfile.yaml", WORDS.to_string())];
        let written = write_new(audio.to_str().unwrap(), files).unwrap();
        assert_eq!(written, vec!["Chanson.lyricsfile.yaml"]);
        assert_eq!(std::fs::read_to_string(dir.join("Chanson.lrc")).unwrap(), "mien");
        let _ = std::fs::remove_dir_all(dir);
    }
}
