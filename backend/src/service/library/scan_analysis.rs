//! Phase d'analyse d'un scan : ce que chaque fichier du disque devient (relu, repris
//! de la base, écarté), hors transaction et en parallèle.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use crate::core::audio_analyser::audio_analyser::AudioAnalyser;
use crate::core::cue::sheets::{Candidate, CueSheets, Lookup};
use crate::core::cue::split;
use crate::entity::audio::audio_file::AudioFile;
use crate::utils::files::track_path;
use crate::utils::library::thumbnail_helper::thumbnail_saver;

// ============================================================================
// RÉSULTAT D'ANALYSE D'UN FICHIER (phase CPU, sync, rayon-compatible)
// ============================================================================
// Cette struct transporte les données entre la phase d'analyse (parallèle)
// et la phase d'écriture DB (séquentielle dans la transaction).

pub struct FileAnalysisResult {
    pub path: String,
    pub filename: String,
    pub extension: String,
    pub size: i64,
    pub file_modified: Option<String>,
    pub audio_file: AudioFile,
    pub thumbnail_url: Option<String>,
    /// JSON gardé tel quel dans `library_cache.extra_tags` (bornes d'une piste CUE).
    pub extra_tags: Option<String>,
}

/// Pochettes de dossier (cover.jpg…) d'un import, cherchées une fois par dossier :
/// avant, chaque morceau testait 25 noms puis relisait l'image. Un seul fil la
/// cherche, les autres morceaux du dossier attendent son résultat.
#[derive(Default)]
pub(super) struct FolderCovers(Mutex<HashMap<PathBuf, Arc<OnceLock<Option<String>>>>>);

impl FolderCovers {
    fn thumbnail(&self, folder: &Path, covers_dir: &PathBuf) -> Option<String> {
        let cell = self.0.lock().ok()?.entry(folder.to_path_buf()).or_default().clone();
        cell
            .get_or_init(|| {
                let path_part = AudioAnalyser::find_folder_cover(folder)?;
                let image = AudioAnalyser::read_cover_file(&path_part).ok()?;
                if image.image_data.is_empty() {
                    return None;
                }
                thumbnail_saver(covers_dir, &image.image_data, false).ok()
            })
            .clone()
    }
}

/// Date de modification d'un fichier, en secondes, telle qu'enregistrée en base.
pub(crate) fn modified_secs(metadata: &std::fs::Metadata) -> Option<String> {
    metadata.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs().to_string())
}

/// Fichiers déjà indexés d'une bibliothèque, pour ne pas relire ce qui n'a pas bougé :
/// par chemin, et les pistes d'une image SACD ou d'une feuille CUE sous le chemin de leur fichier.
#[derive(Default)]
pub(super) struct ScanIndex {
    /// Chemin en base → (id du fichier, date de modification enregistrée).
    pub(super) files: HashMap<String, (String, Option<String>)>,
    /// Fichier sur le disque → ses pistes (chemin en base, id, date).
    pub(super) images: HashMap<String, Vec<(String, String, Option<String>)>>,
    sheets: CueSheets,
    /// Longs fichiers indexés avant la lecture des feuilles CUE intégrées : relus une fois.
    recheck: HashSet<String>,
    /// Fichiers écartés (`.iso` qui n'est pas un SACD) : chemin → (id, taille, date).
    pub(super) ignored: HashMap<String, (String, Option<i64>, Option<String>)>,
}

impl ScanIndex {
    /// Ajoute les feuilles CUE trouvées sur le disque.
    pub(super) fn with_sheets(mut self, sheets: CueSheets, recheck: HashSet<String>) -> Self {
        self.sheets = sheets;
        self.recheck = recheck;
        self
    }

    pub(super) fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// Ajoute les fichiers écartés à un index.
    pub(super) fn with_ignored(mut self, ignored: HashMap<String, (String, Option<i64>, Option<String>)>) -> Self {
        self.ignored = ignored;
        self
    }

    /// Fichier écarté à un scan précédent, et inchangé depuis (même taille, même date).
    fn still_ignored(&self, file: &str, size: i64, modified: Option<&str>) -> bool {
        self.ignored.get(file).is_some_and(|(_, known_size, known_date)| {
            modified.is_some() && *known_size == Some(size) && known_date.as_deref() == modified
        })
    }

    pub(super) fn new(files: HashMap<String, (String, Option<String>)>) -> Self {
        let mut images: HashMap<String, Vec<(String, String, Option<String>)>> = HashMap::new();
        for (path, (id, modified)) in &files {
            if track_path::is_virtual(path) {
                images.entry(track_path::fs_path(path).to_string()).or_default().push((path.clone(), id.clone(), modified.clone()));
            }
        }
        for tracks in images.values_mut() {
            tracks.sort_by_key(|(path, _, _)| track_path::part_order(path));
        }
        Self { files, images, ..Self::default() }
    }

    /// Les fichiers en base d'un fichier du disque, dans l'ordre des pistes : lui-même, ou
    /// les pistes d'une image SACD (jamais l'image seule, trace d'un ancien index) ou d'une feuille CUE.
    pub(super) fn known(&self, file: &str) -> Vec<(&str, Option<&str>)> {
        let whole = self.files.get(file).filter(|_| !track_path::is_image_file(file));
        let parts = self.images.get(file).into_iter().flatten().map(|(_, id, modified)| (id.as_str(), modified.as_deref()));
        whole.map(|(id, modified)| (id.as_str(), modified.as_deref())).into_iter().chain(parts).collect()
    }

    /// Le fichier a des pistes CUE en base.
    pub(super) fn has_cue_tracks(&self, file: &str) -> bool {
        self.images.contains_key(file) && !track_path::is_image_file(file)
    }

    /// Les ids d'un fichier à reprendre de la base : il n'a pas bougé, ni sa feuille CUE.
    fn unchanged(&self, file: &str, on_disk: &str, lookup: &Lookup<'_>) -> Option<Vec<String>> {
        let known = self.known(file);
        let ids = || known.iter().map(|(id, _)| id.to_string()).collect();
        let cut = self.has_cue_tracks(file);
        // Entier et découpé à la fois : incohérent, à refaire.
        if known.is_empty() || (cut && self.files.contains_key(file)) {
            return None;
        }
        let stamp = match lookup {
            // Feuille momentanément illisible : les pistes connues ne redeviennent pas un fichier entier.
            Lookup::Unread if cut => return Some(ids()),
            Lookup::Found(candidate) => cue_stamp(on_disk, &candidate.modified),
            _ if self.recheck.contains(file) => return None,
            _ => on_disk.to_string(),
        };
        known.iter().all(|(_, date)| *date == Some(stamp.as_str())).then(ids)
    }
}

/// Date enregistrée d'un fichier examiné avec une feuille `.cue` : la sienne, puis celle de la feuille.
fn cue_stamp(audio: &str, sheet: &str) -> String {
    format!("{audio};{sheet}")
}

/// La date du fichier audio seul, sans celle de sa feuille.
pub(super) fn audio_stamp(stamp: &str) -> &str {
    stamp.split(';').next().unwrap_or(stamp)
}

/// Sort de la phase d'analyse d'un fichier.
pub(super) enum Step {
    /// Déjà indexé et inchangé sur le disque : repris de la base (ids des fichiers en
    /// base, un par piste pour une image SACD).
    Unchanged(Vec<String>),
    /// Un morceau par piste du fichier.
    Analyse(Result<Vec<FileAnalysisResult>, String>),
    /// Écarté à un scan précédent et inchangé : ni relu, ni signalé.
    StillIgnored,
    /// Pas de la musique (`.iso` d'un CD-ROM, d'un DVD…) : écarté jusqu'à sa prochaine
    /// modification. Taille et date du fichier.
    NotAudio { size: i64, modified: Option<String> },
}

/// Un fichier indexé dont la date n'a pas bougé n'est pas relu : le rescan d'une
/// grande bibliothèque ne coûte plus qu'une date par fichier. Une image SACD inchangée
/// garde toutes ses pistes. Un `.iso` qui n'est pas un SACD est écarté une fois pour
/// toutes, tant que sa taille et sa date ne changent pas.
pub(super) fn analyse_or_reuse(
    file: &PathBuf,
    index: &ScanIndex,
    covers_dir: &PathBuf,
    covers: &FolderCovers,
) -> Step {
    let metadata = std::fs::metadata(file).ok();
    let on_disk = metadata.as_ref().and_then(modified_secs);
    if let Some(path) = file.to_str() {
        if let Some(size) = metadata.as_ref().map(|m| m.len() as i64)
            && index.still_ignored(path, size, on_disk.as_deref())
        {
            return Step::StillIgnored;
        }
        if let Some(ids) = on_disk.as_deref().and_then(|date| index.unchanged(path, date, &index.sheets.lookup(file))) {
            return Step::Unchanged(ids);
        }
    }
    let analysis = analyse_file_sync(file, index, covers_dir, covers);
    match (&analysis, &metadata) {
        (Err(_), Some(metadata)) if not_a_sacd_image(file) => {
            Step::NotAudio { size: metadata.len() as i64, modified: on_disk }
        }
        _ => Step::Analyse(analysis),
    }
}

/// Un `.iso` lu sans erreur et qui n'est pas une image SACD (CD-ROM, DVD…). Une lecture
/// ratée (disque réseau, droits) ne tranche pas : le fichier sera réessayé.
fn not_a_sacd_image(file: &Path) -> bool {
    use karbon_audio::source::format::{AudioFileFormat, AudioFormatResult};
    if !file.to_str().is_some_and(track_path::is_image_file) {
        return false;
    }
    match karbon_audio::analyser::read_audio_file(file) {
        Ok(AudioFormatResult::Detected(AudioFileFormat::SacdIso) | AudioFormatResult::Candidate(AudioFileFormat::SacdIso)) => false,
        Ok(_) => true,
        // En-tête trop court ou illisible : pas un SACD non plus.
        Err(e) => matches!(e.kind(), std::io::ErrorKind::InvalidData | std::io::ErrorKind::UnexpectedEof),
    }
}

/// Sous `catch_unwind` : un fichier qui fait paniquer l'analyse est ignoré, pas l'import.
fn without_panic<T>(path: &str, analyse: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(analyse)).unwrap_or_else(|_| {
        tracing::error!("⛔ PANIC attrapé lors de l'analyse de : {}", path);
        Err(format!("Panic during analysis of {}", path))
    })
}

// Analyse un fichier audio de manière synchrone (compatible rayon)
// Cette fonction fait le travail CPU : lire les métadonnées du FS,
// parser le fichier, extraire la cover. Un morceau par piste (image SACD, feuille CUE).
pub(super) fn analyse_file_sync(file: &Path, index: &ScanIndex, covers_dir: &PathBuf, covers: &FolderCovers) -> Result<Vec<FileAnalysisResult>, String> {
    without_panic(file.to_str().unwrap_or("?"), || analyse_file_inner(file, &index.sheets, covers_dir, covers))
}

/// Un seul morceau, par son chemin en bibliothèque (piste d'image SACD ou de feuille CUE comprise).
pub(super) fn analyse_track_sync(library_path: &str, covers_dir: &PathBuf, covers: &FolderCovers) -> Result<FileAnalysisResult, String> {
    without_panic(library_path, || {
        let file = Path::new(track_path::fs_path(library_path));
        if track_path::is_virtual(library_path) && !track_path::is_image_track(library_path) {
            let tracks = analyse_file_inner(file, &CueSheets::beside(file), covers_dir, covers)?;
            return tracks.into_iter().find(|t| t.path == library_path).ok_or_else(|| format!("Piste absente de la feuille CUE : {library_path}"));
        }
        let audio_file = AudioAnalyser::analyse_for_import(Path::new(library_path))?;
        analysis_result(file, audio_file, covers_dir, covers)
    })
}

fn analyse_file_inner(file: &Path, sheets: &CueSheets, covers_dir: &PathBuf, covers: &FolderCovers) -> Result<Vec<FileAnalysisResult>, String> {
    let path = file.to_str().ok_or("Chemin non UTF-8")?;
    let mut tracks = AudioAnalyser::analyse_tracks_for_import(file)?
        .into_iter()
        .map(|(_, audio_file)| analysis_result(file, audio_file, covers_dir, covers))
        .collect::<Result<Vec<_>, _>>()?;
    if tracks.len() != 1 || track_path::is_image_file(path) {
        return Ok(tracks);
    }
    let candidate = match sheets.lookup(file) {
        Lookup::Found(candidate) => Some(candidate),
        _ => None,
    };
    Ok(tracks.pop().map_or_else(Vec::new, |whole| cut(whole, candidate)))
}

/// Un fichier entier, ou les pistes que sa feuille CUE y découpe.
fn cut(mut whole: FileAnalysisResult, candidate: Option<&Candidate>) -> Vec<FileAnalysisResult> {
    if let Some(candidate) = candidate {
        whole.file_modified = whole.file_modified.map(|date| cue_stamp(&date, &candidate.modified));
    }
    let Some(pieces) = split::split(&whole.audio_file, candidate) else { return vec![whole] };
    pieces
        .into_iter()
        .map(|(audio_file, bounds)| FileAnalysisResult {
            path: audio_file.path.clone(),
            filename: whole.filename.clone(),
            extension: whole.extension.clone(),
            size: audio_file.file_size as i64,
            file_modified: whole.file_modified.clone(),
            audio_file,
            thumbnail_url: whole.thumbnail_url.clone(),
            extra_tags: Some(bounds.to_extra_tags()),
        })
        .collect()
}

/// Le résultat d'analyse d'un morceau du fichier `file` (sur le disque) : chemin en base
/// (celui de la piste pour une image SACD), nom, taille et date du fichier, pochette.
fn analysis_result(file: &Path, audio_file: AudioFile, covers_dir: &PathBuf, covers: &FolderCovers) -> Result<FileAnalysisResult, String> {
    let file_path = file.to_str().ok_or("Chemin non UTF-8")?;
    // Chemin du morceau : celui du fichier, ou de la piste dans l'image.
    let path = if track_path::is_image_track(&audio_file.path) { audio_file.path.clone() } else { file_path.to_string() };
    let filename = file.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
    let extension = file.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase()).unwrap_or_default();

    let metadata = std::fs::metadata(file).map_err(|e| format!("metadata: {}", e))?;
    let size = metadata.len() as i64;
    let file_modified = modified_secs(&metadata);

    // Pochette intégrée d'abord ; à défaut, celle du dossier, partagée par ses morceaux.
    let thumbnail_url = match audio_file.tags.attached_images.first() {
        Some(img) if img.image_data.is_empty() => None,
        Some(img) => thumbnail_saver(covers_dir, &img.image_data, false).ok(),
        None => file.parent().and_then(|folder| covers.thumbnail(folder, covers_dir)),
    };

    Ok(FileAnalysisResult { path, filename, extension, size, file_modified, audio_file, thumbnail_url, extra_tags: None })
}

/// Dossier d'album SACD des tests, partagé avec ceux de la phase d'écriture (`scan_store`).
#[cfg(test)]
pub(crate) mod test_folder {
    use std::path::PathBuf;

    /// Un dossier d'album avec une image SACD de deux pistes et sa pochette.
    pub(crate) struct SacdFolder {
        root: PathBuf,
        pub(crate) image: PathBuf,
        pub(crate) covers: PathBuf,
    }

    impl SacdFolder {
        pub(crate) fn new() -> Self {
            let root = std::env::temp_dir().join(format!("rustmusic-sacd-{}", uuid::Uuid::new_v4()));
            let album = root.join("Album");
            std::fs::create_dir_all(&album).unwrap();
            let image = album.join("Disque.iso");
            std::fs::write(&image, crate::core::audio_analyser::sacd_test_image::stereo_image(6)).unwrap();
            std::fs::write(album.join("cover.jpg"), b"\xFF\xD8\xFFpochette du dossier").unwrap();
            Self { covers: root.join("covers"), image, root }
        }

        pub(crate) fn image(&self) -> &str {
            self.image.to_str().unwrap()
        }

        pub(crate) fn track(&self, n: u16) -> String {
            format!("{}#sacd:stereo/{n}", self.image())
        }
    }

    impl Drop for SacdFolder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::test_folder::SacdFolder;

    // ─── Images SACD : une piste de bibliothèque par piste du disque ───

    #[test]
    fn an_image_gives_one_analysed_track_per_disc_track() {
        let folder = SacdFolder::new();
        let results = analyse_file_sync(&folder.image, &ScanIndex::default(), &folder.covers, &FolderCovers::default()).unwrap();

        let paths: Vec<&str> = results.iter().map(|r| r.path.as_str()).collect();
        assert_eq!(paths, [folder.track(1), folder.track(2)]);
        let size = std::fs::metadata(&folder.image).unwrap().len() as i64;
        for (n, r) in results.iter().enumerate() {
            assert_eq!((r.filename.as_str(), r.extension.as_str(), r.size), ("Disque.iso", "iso", size));
            assert_eq!(r.audio_file.path, r.path, "le cache prend le chemin de la piste");
            assert_eq!(r.audio_file.tags.title.as_deref(), Some(format!("Piste {}", n + 1).as_str()), "pas de texte sur le disque");
            assert_eq!(r.audio_file.tags.track_number, Some(n as u16 + 1));
            assert_eq!(r.audio_file.sample_rate, 2_822_400);
            assert!(r.file_modified.is_some());
        }
        // Durées propres à chaque piste : 3 trames, puis les 3 autres.
        assert!((results[0].audio_file.duration - 3.0 / 75.0).abs() < 1e-3);
        assert!((results[1].audio_file.duration - 3.0 / 75.0).abs() < 1e-3);
        // La pochette du dossier de l'image, une fois pour toutes ses pistes.
        assert!(results[0].thumbnail_url.is_some());
        assert_eq!(results[0].thumbnail_url, results[1].thumbnail_url);

        // Une piste seule, par son chemin de bibliothèque (resynchronisation, fiche).
        let one = analyse_track_sync(&folder.track(2), &folder.covers, &FolderCovers::default()).unwrap();
        assert_eq!((one.path.as_str(), one.filename.as_str()), (folder.track(2).as_str(), "Disque.iso"));
        assert_eq!(one.audio_file.tags.title.as_deref(), Some("Piste 2"));
        let scanned = AudioAnalyser::analyse_for_scan(Path::new(&folder.track(1))).unwrap();
        assert_eq!(scanned.path, folder.track(1));
        assert_eq!(scanned.tags.attached_images.len(), 1, "pochette du dossier de l'image");
    }

    #[test]
    fn an_unchanged_image_is_reused_with_all_its_tracks() {
        let folder = SacdFolder::new();
        let date = std::fs::metadata(&folder.image).ok().as_ref().and_then(modified_secs);
        let covers = FolderCovers::default();
        let index = |entries: &[(&str, &str, Option<String>)]| {
            ScanIndex::new(entries.iter().map(|(path, id, date)| (path.to_string(), (id.to_string(), date.clone()))).collect())
        };
        let (one, two) = (folder.track(1), folder.track(2));

        // Inchangée : ses deux pistes reprises, dans l'ordre du disque.
        let known = index(&[(&two, "f2", date.clone()), (&one, "f1", date.clone())]);
        assert!(matches!(analyse_or_reuse(&folder.image, &known, &folder.covers, &covers), Step::Unchanged(ids) if ids == ["f1", "f2"]));

        // Une piste à une autre date : l'image est relue entière.
        let known = index(&[(&one, "f1", date.clone()), (&two, "f2", Some("1".into()))]);
        assert!(matches!(analyse_or_reuse(&folder.image, &known, &folder.covers, &covers), Step::Analyse(Ok(tracks)) if tracks.len() == 2));

        // Seule l'image entière d'un ancien index : relue, pour ses pistes.
        let known = index(&[(folder.image(), "old", date.clone())]);
        assert!(matches!(analyse_or_reuse(&folder.image, &known, &folder.covers, &covers), Step::Analyse(Ok(_))));

        // Un fichier ordinaire garde son comportement.
        let flac = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/flac16.flac");
        let flac_date = std::fs::metadata(&flac).ok().as_ref().and_then(modified_secs);
        let known = index(&[(flac.to_str().unwrap(), "f9", flac_date)]);
        assert!(matches!(analyse_or_reuse(&flac, &known, &folder.covers, &covers), Step::Unchanged(ids) if ids == ["f9"]));
    }
}
