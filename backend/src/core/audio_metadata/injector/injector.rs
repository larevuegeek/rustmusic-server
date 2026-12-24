//! Point d'entrée public de l'écriture de tags.
//!
//! Même contrat que l'injecteur de la 0.5 (`apply`, `is_writable`,
//! `InjectError`), mais l'écriture elle-même est confiée à karbon-audio :
//! `read_tags` relit le fichier, on y applique le [`TagEdit`], puis
//! `write_tags` réécrit le bloc de tags au format natif du fichier.
//!
//! # Ce que ce module garantit à l'appelant
//! - **Rien n'est écrit si rien ne change** (cf. [`TagEdit::is_empty`]).
//! - **Un format non géré échoue proprement**, sans jamais toucher au fichier.
//! - **Une image inconnue est refusée** avant toute écriture.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use karbon_audio::tags::{
    load_picture, read_tags, write_tags, Id3v2Version, Picture, PictureData, PictureKind, TagKey, Tags, WriteOptions,
};

use crate::core::audio_metadata::injector::edit::{ExistingImage, FieldEdit, ImageSource, TagEdit};
use crate::core::audio_metadata::injector::image_prep;
use crate::core::cue::virtual_path;
use crate::utils::files::track_path;
use crate::utils::http::command_reply::CommandError;

/// Code d'erreur d'une modification demandée sur une piste de feuille CUE.
pub const CUE_TRACK_READ_ONLY: &str = "cue_track_read_only";

/// Échecs possibles d'une écriture de tags.
#[derive(Debug)]
pub enum InjectError {
    /// Le format du fichier ne sait pas encore recevoir de tags.
    UnsupportedFormat(String),
    /// Piste d'une feuille CUE : ses tags viennent de la feuille, le fichier porte tout l'album.
    CueTrack,
    /// Le fichier est illisible, mal formé, ou son bloc de tags est invalide.
    Malformed(String),
    /// La modification demandée est incohérente — typiquement une image
    /// référencée qui n'existe pas dans le fichier.
    InvalidRequest(String),
    /// Échec d'entrée/sortie (droits, disque plein, fichier verrouillé…).
    Io(String),
}

impl std::fmt::Display for InjectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InjectError::UnsupportedFormat(m) => {
                write!(f, "Écriture de tags non prise en charge pour ce format : {m}")
            }
            InjectError::CueTrack => f.write_str("Piste d'une feuille CUE : ses tags sont en lecture seule."),
            InjectError::Malformed(m) => write!(f, "Fichier illisible ou mal formé : {m}"),
            InjectError::InvalidRequest(m) => write!(f, "Modification impossible : {m}"),
            InjectError::Io(m) => write!(f, "Erreur d'écriture : {m}"),
        }
    }
}

impl std::error::Error for InjectError {}

impl From<InjectError> for CommandError {
    fn from(e: InjectError) -> Self {
        match e {
            InjectError::CueTrack => CommandError::invalid(CUE_TRACK_READ_ONLY, e.to_string()),
            other => CommandError::Internal(other.to_string()),
        }
    }
}

impl From<std::io::Error> for InjectError {
    fn from(e: std::io::Error) -> Self {
        match e.kind() {
            std::io::ErrorKind::Unsupported => InjectError::UnsupportedFormat(e.to_string()),
            std::io::ErrorKind::InvalidData | std::io::ErrorKind::UnexpectedEof => InjectError::Malformed(e.to_string()),
            _ => InjectError::Io(e.to_string()),
        }
    }
}

/// Extensions dont karbon-audio sait réécrire les tags.
const WRITABLE: &[&str] = &[
    "mp3", "mp2", "flac", "ogg", "oga", "opus", "spx", "wav", "aif", "aiff", "aifc", "dff", "dsf", "caf",
    "m4a", "m4b", "mp4", "alac", "wma", "asf", "mka", "webm", "ape", "wv", "tta", "mpc", "aac", "ac3", "dts",
];

/// Refus d'écrire dans une image SACD : karbon-audio ne sait pas réécrire une image disque.
pub const SACD_IMAGE_READ_ONLY: &str = "image SACD (.iso) : ses pistes sont en lecture seule, karbon-audio ne sait pas écrire de tags dans une image disque";

/// Une image SACD, ou l'une de ses pistes (`album.iso#sacd:stereo/3`) ?
fn is_sacd_image(path: &Path) -> bool {
    path.to_str().is_some_and(|p| track_path::is_image_track(p) || track_path::is_image_file(p))
}

/// Refus d'un lot qui contient une piste de feuille CUE, avant toute écriture.
pub fn refuse_cue_tracks<'a>(mut paths: impl Iterator<Item = &'a String>) -> Result<(), InjectError> {
    if paths.any(|path| virtual_path::is_virtual(path)) { Err(InjectError::CueTrack) } else { Ok(()) }
}

/// Applique une modification de tags au fichier.
pub fn apply(path: &Path, edit: &TagEdit) -> Result<(), InjectError> {
    if virtual_path::is_virtual_path(path) {
        return Err(InjectError::CueTrack);
    }
    if is_sacd_image(path) {
        return Err(InjectError::UnsupportedFormat(SACD_IMAGE_READ_ONLY.to_string()));
    }
    if edit.is_empty() {
        tracing::debug!("🏷  Aucune modification demandée sur {}", path.display());
        return Ok(());
    }
    if !path.is_file() {
        return Err(InjectError::Io(format!("fichier introuvable : {}", path.display())));
    }
    if !is_writable(path) {
        return Err(InjectError::UnsupportedFormat(extension(path).unwrap_or_else(|| "inconnu".into())));
    }

    let mut tags = read_tags(path)?;

    set_text(&mut tags, TagKey::Title, &edit.title);
    set_text(&mut tags, TagKey::Artist, &edit.artist);
    set_text(&mut tags, TagKey::Album, &edit.album);
    set_text(&mut tags, TagKey::AlbumArtist, &edit.album_artist);
    set_text(&mut tags, TagKey::Date, &edit.year);
    set_text(&mut tags, TagKey::Genre, &edit.genre);
    set_text(&mut tags, TagKey::Comment, &edit.comment);
    set_text(&mut tags, TagKey::Composer, &edit.composer);
    set_number(&mut tags, TagKey::TrackNumber, &edit.track_number);
    set_number(&mut tags, TagKey::TrackTotal, &edit.total_tracks);
    set_number(&mut tags, TagKey::DiscNumber, &edit.disc_number);
    set_number(&mut tags, TagKey::DiscTotal, &edit.total_discs);

    if edit.images.is_change() {
        let loaded = loaded_pictures(path, &tags)?;
        let existing: Vec<ExistingImage> = loaded
            .iter()
            .map(|(id, picture)| ExistingImage {
                id: id.clone(),
                picture_type: picture.kind.code(),
                description: picture.description.clone(),
            })
            .collect();

        if let Some(slots) = edit.images.resolve(&existing) {
            let mut pictures = Vec::with_capacity(slots.len());
            for slot in slots {
                let kind = PictureKind::from_code(u32::from(slot.picture_type));
                let picture = match slot.source {
                    ImageSource::Existing(id) => {
                        let (_, found) = loaded
                            .iter()
                            .find(|(known, _)| *known == id)
                            .ok_or_else(|| InjectError::InvalidRequest(format!("image {id} absente du fichier")))?;
                        Picture { kind, description: slot.description, ..found.clone() }
                    }
                    ImageSource::New { data, mime_type, .. } => Picture {
                        kind,
                        mime: mime_type,
                        description: slot.description,
                        data: PictureData::Loaded(data),
                    },
                };
                pictures.push(picture);
            }
            tags.pictures = pictures;
        }
    }

    // Version ID3v2 du fichier gardée : une 2.3 reste lisible par les vieux lecteurs.
    write_tags(path, &tags, &WriteOptions { id3v2_version: Id3v2Version::Original, ..WriteOptions::default() })?;
    Ok(())
}

/// Sert à l'interface : ne pas proposer « Modifier les tags » sur un fichier
/// qu'on ne saura pas réenregistrer.
pub fn is_writable(path: &Path) -> bool {
    !virtual_path::is_virtual_path(path) && !is_sacd_image(path) && extension(path).is_some_and(|ext| WRITABLE.contains(&ext.as_str()))
}

fn extension(path: &Path) -> Option<String> {
    path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase)
}

fn set_text(tags: &mut Tags, key: TagKey, edit: &FieldEdit<String>) {
    match edit {
        FieldEdit::Keep => {}
        FieldEdit::Clear => tags.remove(&key),
        FieldEdit::Set(value) => tags.set(key, value.trim()),
    }
}

fn set_number(tags: &mut Tags, key: TagKey, edit: &FieldEdit<u16>) {
    match edit {
        FieldEdit::Keep => {}
        FieldEdit::Clear => tags.remove(&key),
        FieldEdit::Set(value) => tags.set(key, value.to_string()),
    }
}

/// Les images du fichier, chargées, avec leur identifiant de contenu.
fn loaded_pictures(path: &Path, tags: &Tags) -> Result<Vec<(String, Picture)>, InjectError> {
    let mut source = BufReader::new(File::open(path)?);
    tags.pictures
        .iter()
        .map(|picture| {
            let data = load_picture(&mut source, picture)?;
            let id = image_prep::image_id(&data);
            Ok((id, Picture { data: PictureData::Loaded(data), ..picture.clone() }))
        })
        .collect()
}

/// Les images intégrées au fichier, chargées, dans leur ordre d'apparition.
/// Aucune pour une piste d'image SACD (le disque n'en porte pas) ni de feuille CUE (celles de l'album).
pub fn read_pictures(path: &Path) -> Result<Vec<(String, Picture)>, InjectError> {
    if is_sacd_image(path) || virtual_path::is_virtual_path(path) {
        return Ok(Vec::new());
    }
    let tags = read_tags(path)?;
    loaded_pictures(path, &tags)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::audio_metadata::injector::edit::{ImagePlan, ImageSlot};

    fn fixture(name: &str, test: &str) -> std::path::PathBuf {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name);
        let target = std::env::temp_dir().join(format!("rm_inject_{}_{test}_{name}", std::process::id()));
        std::fs::copy(&source, &target).unwrap();
        target
    }

    #[test]
    fn writes_text_fields_and_cover() {
        let path = fixture("flac16.flac", "write");
        let edit = TagEdit {
            title: FieldEdit::Set("Nouveau titre".into()),
            track_number: FieldEdit::Set(7),
            genre: FieldEdit::Clear,
            images: ImagePlan::SetCover(ImageSlot {
                source: ImageSource::New { data: vec![0xFF, 0xD8, 0xFF, 0xD9], mime_type: "image/jpeg".into(), width: 1, height: 1 },
                picture_type: 3,
                description: String::new(),
            }),
            ..Default::default()
        };
        apply(&path, &edit).unwrap();

        let tags = read_tags(&path).unwrap();
        assert_eq!(tags.get(&TagKey::Title), Some("Nouveau titre"));
        assert_eq!(tags.get(&TagKey::TrackNumber), Some("7"));
        assert!(tags.get(&TagKey::Genre).is_none());
        let pictures = read_pictures(&path).unwrap();
        assert_eq!(pictures.len(), 1);
        assert_eq!(pictures[0].1.kind, PictureKind::FrontCover);
        let _ = std::fs::remove_file(path);
    }

    /// La version ID3v2 d'un MP3 est gardée ; 2.3 pour un fichier sans tag.
    #[test]
    fn an_mp3_keeps_its_id3v2_version() {
        // Trames MPEG-1 Layer III, 128 kb/s, 44,1 kHz : 417 octets chacune.
        let frame: Vec<u8> = [0xFF, 0xFB, 0x90, 0x00].into_iter().chain(std::iter::repeat_n(0, 413)).collect();
        let audio = frame.repeat(8);
        for (before, after) in [(Some(Id3v2Version::V23), 3), (Some(Id3v2Version::V24), 4), (None, 3)] {
            let path = std::env::temp_dir().join(format!("rm_inject_{}_id3_{before:?}.mp3", std::process::id()));
            std::fs::write(&path, &audio).unwrap();
            if let Some(version) = before {
                let mut tags = Tags::default();
                tags.set(TagKey::Artist, "Artiste");
                write_tags(&path, &tags, &WriteOptions { id3v2_version: version, ..WriteOptions::default() }).unwrap();
            }
            apply(&path, &TagEdit { title: FieldEdit::Set("Été".into()), ..Default::default() }).unwrap();
            let bytes = std::fs::read(&path).unwrap();
            assert_eq!((&bytes[..3], bytes[3]), (&b"ID3"[..], after), "{before:?}");
            assert!(bytes.ends_with(&audio), "son intact");
            let tags = read_tags(&path).unwrap();
            assert_eq!(tags.get(&TagKey::Title), Some("Été"));
            assert_eq!(tags.get(&TagKey::Artist), before.map(|_| "Artiste"));
            let _ = std::fs::remove_file(path);
        }
    }

    #[test]
    fn a_sacd_image_track_is_read_only() {
        let path = Path::new("/m/Album.iso#sacd:stereo/3");
        assert!(!is_writable(path));
        assert!(!is_writable(Path::new("/m/Album.iso")));
        let edit = TagEdit { title: FieldEdit::Set("Titre".into()), ..Default::default() };
        let error = apply(path, &edit).unwrap_err();
        assert!(matches!(error, InjectError::UnsupportedFormat(_)));
        assert!(error.to_string().contains("image SACD"), "{error}");
        assert!(read_pictures(path).unwrap().is_empty());
    }

    #[test]
    fn refuses_unknown_image() {
        let path = fixture("flac16.flac", "refuse");
        let edit = TagEdit {
            images: ImagePlan::Replace(vec![ImageSlot { source: ImageSource::Existing("absent".into()), picture_type: 3, description: String::new() }]),
            ..Default::default()
        };
        assert!(matches!(apply(&path, &edit), Err(InjectError::InvalidRequest(_))));
        let _ = std::fs::remove_file(path);
    }
}
