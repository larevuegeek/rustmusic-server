//! L'analyse d'un fichier pour l'import, sur le moteur karbon-audio.
//!
//! Même interface que l'`AudioAnalyser` de RustMusic 0.5 (Symphonia) : le
//! code d'import porté de la 0.5 l'appelle tel quel. Ici, la lecture des tags
//! et des propriétés est celle de `karbon_audio::library::scan_file`, qui
//! couvre tous les formats du moteur (DSD, SACD, APE, WMA, DTS…).

use std::path::{Path, PathBuf};

use karbon_audio::decoder::TrackId;
use karbon_audio::library::{LibraryTrack, scan_file};
use karbon_audio::metadata::read_track_metadata;
use karbon_audio::tags::{PictureKind, TagKey, Tags};

use crate::core::cue::sheets::CueSheets;
use crate::core::cue::{split, virtual_path};
use crate::entity::audio::audio_file::{AudioFile, AudioFormat};
use crate::entity::audio::audio_tags::{AttachedImage, AudioTags, ImageType};
use crate::utils::files::track_path;
use crate::utils::library::image_fetch::readable_image;

/// Tag des artistes multiples (une valeur par artiste).
pub const ARTISTS_TAG: &str = "ARTISTS";

/// Noms de pochette cherchés dans le dossier d'un morceau, par ordre de préférence.
const FOLDER_COVERS: [&str; 6] = ["cover", "folder", "front", "album", "albumart", "albumartsmall"];
const COVER_EXTENSIONS: [&str; 4] = ["jpg", "jpeg", "png", "webp"];

pub struct AudioAnalyser;

impl AudioAnalyser {

    /// Propriétés et tags d'un morceau, avec sa pochette intégrée. `path` est un chemin
    /// de bibliothèque : un fichier, ou une piste d'image SACD (`album.iso#sacd:stereo/3`),
    /// dont seule cette piste est lue, ou une piste de feuille CUE (`album.flac#cue/3`).
    pub fn analyse_for_import(path: &Path) -> Result<AudioFile, String> {
        let library_path = path.to_string_lossy();
        let (file, track) = track_path::split(&library_path);
        if track != TrackId::WHOLE {
            let metadata = read_track_metadata(file, track).map_err(|e| e.to_string())?;
            let modified = std::fs::metadata(file).ok().and_then(|m| m.modified().ok());
            let record = LibraryTrack::from_metadata(file, track, metadata, modified);
            return Ok(image_track_file(&record));
        }

        if let Some((audio, number)) = virtual_path::parse(&library_path) {
            let whole = Self::analyse_for_import(Path::new(audio))?;
            return split::find(whole, &CueSheets::beside(Path::new(audio)), number).ok_or_else(|| format!("piste absente de la feuille CUE : {library_path}"));
        }

        let track = scan_file(path)
            .map_err(|e| e.to_string())?
            .into_iter()
            .next()
            .ok_or_else(|| format!("aucune piste lisible dans {}", path.display()))?;

        Ok(to_audio_file(&track, true))
    }

    /// Tous les morceaux d'un fichier du disque, avec leur piste : un seul pour un fichier
    /// ordinaire (son chemin), un par piste pour une image SACD (chemin `…iso#sacd:stereo/3`,
    /// voir `track_path`). C'est l'analyse du scan.
    pub fn analyse_tracks_for_import(path: &Path) -> Result<Vec<(TrackId, AudioFile)>, String> {
        let tracks = scan_file(path).map_err(|e| e.to_string())?;
        if tracks.is_empty() {
            return Err(format!("aucune piste lisible dans {}", path.display()));
        }
        Ok(tracks
            .iter()
            .map(|record| {
                let audio = if record.track == TrackId::WHOLE { to_audio_file(record, true) } else { image_track_file(record) };
                (record.track, audio)
            })
            .collect())
    }

    /// Analyse complète d'un fichier (fiche d'un morceau) : comme
    /// `analyse_for_scan`.
    pub fn analyse_audio_file(path: &Path) -> Result<AudioFile, String> {
        Self::analyse_for_scan(path)
    }

    /// Comme `analyse_for_import`, avec la pochette du dossier quand le fichier
    /// n'en a pas (import d'un fichier seul).
    pub fn analyse_for_scan(path: &Path) -> Result<AudioFile, String> {
        let mut audio = Self::analyse_for_import(path)?;

        // Le dossier du fichier sur le disque (celui de l'image pour une piste de SACD).
        let library_path = path.to_string_lossy();
        let file = Path::new(track_path::fs_path(&library_path));
        if audio.tags.attached_images.is_empty()
            && let Some(cover) = file.parent().and_then(Self::find_folder_cover)
            && let Ok(image) = Self::read_cover_file(&cover)
        {
            audio.tags.attached_images.push(image);
        }

        Ok(audio)
    }

    /// La pochette du dossier (`cover.jpg`, `folder.png`…), casse ignorée.
    pub fn find_folder_cover(folder: &Path) -> Option<PathBuf> {
        let entries: Vec<PathBuf> = std::fs::read_dir(folder)
            .ok()?
            .filter_map(|entry| entry.ok().map(|e| e.path()))
            .filter(|p| p.is_file())
            .collect();

        FOLDER_COVERS.iter().find_map(|name| {
            entries
                .iter()
                .find(|p| {
                    let stem = p.file_stem().and_then(|s| s.to_str()).map(str::to_ascii_lowercase);
                    let ext = p.extension().and_then(|s| s.to_str()).map(str::to_ascii_lowercase);
                    stem.as_deref() == Some(*name) && ext.is_some_and(|e| COVER_EXTENSIONS.contains(&e.as_str()))
                })
                .cloned()
        })
    }

    /// Une image de pochette lue sur le disque.
    pub fn read_cover_file(path: &Path) -> Result<AttachedImage, String> {
        let data = std::fs::read(path).map_err(|e| e.to_string())?;
        let mime = match path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
            Some("png") => "image/png",
            Some("webp") => "image/webp",
            _ => "image/jpeg",
        };

        Ok(AttachedImage {
            image_type: Some(ImageType::CoverFront),
            mime_type: mime.to_string(),
            description: None,
            image_data: data,
            image_src: path.display().to_string(),
        })
    }
}

/// Une piste d'image SACD : son chemin de bibliothèque (`…iso#sacd:stereo/3`), et à
/// défaut de texte sur le disque, « Piste 3 » et son numéro dans la zone.
fn image_track_file(record: &LibraryTrack) -> AudioFile {
    let mut audio = to_audio_file(record, true);
    audio.path = track_path::library_path(&record.path.display().to_string(), record.track);
    if audio.tags.title.as_deref().is_none_or(|t| t.trim().is_empty()) {
        audio.tags.title = Some(format!("Piste {}", record.track.number));
    }
    if audio.tags.track_number.is_none() {
        audio.tags.track_number = Some(record.track.number);
    }
    audio
}

/// La note d'un fichier en étoiles, arrondie à la demie. `None` : pas de note, ou zéro.
pub fn stars(tags: &Tags) -> Option<f64> {
    tags.rating().map(|r| (f64::from(r) * 10.0).round().clamp(0.0, 10.0) / 2.0)
}

/// Une fiche karbon-audio au format de la 0.5. `with_cover` : charge les
/// octets de la pochette intégrée (pour les miniatures de l'import).
pub fn to_audio_file(track: &LibraryTrack, with_cover: bool) -> AudioFile {
    let get = |key: TagKey| track.tags.get(&key).map(str::to_string).filter(|v| !v.trim().is_empty());
    let number = |value: Option<u32>| value.and_then(|n| u16::try_from(n).ok());

    let mut tags = AudioTags::new();
    tags.title = track.title.clone();
    tags.artist = track.artist.clone();
    tags.album = track.album.clone();
    tags.album_artist = track.album_artist.clone();
    tags.genre = track.genre.clone();
    tags.year = track.year.map(|y| y.to_string()).or_else(|| track.date.clone());
    tags.track_number = number(track.track_number);
    tags.total_tracks = number(track.track_total);
    tags.disc_number = number(track.disc_number);
    tags.total_discs = number(track.disc_total);
    tags.duration = track.duration_seconds.map(|d| d.round() as u32);
    tags.comment = get(TagKey::Comment);
    tags.composer = get(TagKey::Composer);
    tags.publisher = get(TagKey::Label);
    tags.encoded_by = get(TagKey::EncodedBy);
    tags.encoding_settings = get(TagKey::EncoderSettings);
    tags.bpm = get(TagKey::Bpm);
    tags.language = get(TagKey::Language);
    tags.media_type = get(TagKey::Media);
    tags.copyright = get(TagKey::Copyright);
    tags.conductor = get(TagKey::Conductor);
    tags.lyricist = get(TagKey::Lyricist);
    tags.remix_artist = get(TagKey::Remixer);
    tags.arranged_by = get(TagKey::Arranger);
    tags.interpreted_by = get(TagKey::Performer);
    tags.mood = get(TagKey::Mood);
    tags.isrc = get(TagKey::Isrc);
    tags.subtitle = get(TagKey::Subtitle);
    tags.key = get(TagKey::InitialKey);
    tags.lyrics = get(TagKey::Lyrics);
    tags.rating = stars(&track.tags);
    tags.compilation = get(TagKey::Compilation).map(|v| matches!(v.trim(), "1" | "true" | "TRUE" | "yes"));

    //Plusieurs artistes dans le tag : une valeur ARTISTS par artiste (0.5)
    let artists = track.tags.get_all(&TagKey::Artist);
    if artists.len() >= 2 {
        tags.custom_tags.extend(artists.iter().map(|a| (ARTISTS_TAG.to_string(), a.clone())));
    }

    //Les autres champs, par nom (MUSICBRAINZ_*, noms natifs…)
    for (name, values) in &track.extra_tags {
        tags.custom_tags.extend(values.iter().map(|v| (name.clone(), v.clone())));
    }

    if with_cover
        && let Some(picture) = &track.cover
        && let Ok(Some(data)) = track.load_cover()
        // Sans image lisible, la pochette du dossier prend la suite.
        && readable_image(&data).is_some()
    {
        tags.attached_images.push(AttachedImage {
            image_type: Some(if picture.kind == PictureKind::FrontCover { ImageType::CoverFront } else { ImageType::Other }),
            mime_type: picture.mime.clone(),
            description: (!picture.description.is_empty()).then(|| picture.description.clone()),
            image_data: data,
            image_src: String::new(),
        });
    }

    AudioFile {
        path: track.path.display().to_string(),
        audio_format: AudioFormat::from_label(&track.audio_format),
        file_size: track.file_size,
        duration: track.duration_seconds.unwrap_or(0.0) as f32,
        bits_per_sample: track.bits_per_sample.map(u32::from).unwrap_or(0),
        bitrate: track.bitrate.unwrap_or(0) / 1000,
        sample_rate: track.sample_rate,
        channels: track.channels as usize,
        track_id: None,
        tags,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un AC-3 brut n'annonce pas sa durée : elle est estimée d'après ses premières trames.
    #[test]
    fn a_raw_ac3_file_has_a_duration_and_a_bitrate() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ac3_51.ac3");
        let audio = AudioAnalyser::analyse_for_scan(&path).unwrap();
        assert!(audio.duration > 0.0 && audio.bitrate > 0, "{} s, {} kb/s", audio.duration, audio.bitrate);
        assert_eq!(audio.channels, 6);
    }

    /// Le FLAC d'essai, avec ces images à la suite de son premier bloc.
    fn flac_with_pictures(pictures: &[(u32, &[u8])]) -> Vec<u8> {
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/flac16.flac");
        let mut head = std::fs::read(source).unwrap();
        let audio = head.split_off(42);
        let last = head[4] & 0x80;
        head[4] &= 0x7F;
        for (i, (kind, data)) in pictures.iter().enumerate() {
            let mime = b"image/jpeg";
            let mut body = [kind.to_be_bytes(), (mime.len() as u32).to_be_bytes()].concat();
            body.extend(mime);
            body.extend([0; 20]);
            body.extend((data.len() as u32).to_be_bytes());
            body.extend(*data);
            let flag = if i + 1 == pictures.len() { last } else { 0 };
            head.extend((((u32::from(flag) | 6) << 24) | body.len() as u32).to_be_bytes());
            head.extend(body);
        }
        [head, audio].concat()
    }

    /// Du texte rangé à la place d'une image : la pochette du dossier.
    #[test]
    fn a_picture_that_is_not_an_image_leaves_its_place() {
        let dir = std::env::temp_dir().join(format!("rm-illisible-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("01.flac");
        let image = || AudioAnalyser::analyse_for_scan(&file).unwrap().tags.attached_images.pop().map(|image| image.image_data);
        std::fs::write(&file, flac_with_pictures(&[(3, b"\xFF\xD8\xFFDISQUE")])).unwrap();
        assert_eq!(image().as_deref(), Some(&b"\xFF\xD8\xFFDISQUE"[..]));
        std::fs::write(&file, flac_with_pictures(&[(3, b"Rip")])).unwrap();
        assert_eq!(image(), None);
        std::fs::write(dir.join("cover.jpg"), b"\xFF\xD8\xFFDOSSIER").unwrap();
        assert_eq!(image().as_deref(), Some(&b"\xFF\xD8\xFFDOSSIER"[..]));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
