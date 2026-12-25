use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use sqlx::sqlite::SqlitePoolOptions;
use sqlx::SqlitePool;

use super::library_service::{Listing, list_files, save_files_to_library};
use super::missing_files::{relink_renamed, remove_missing_files};
use crate::core::cue::virtual_path;
use crate::query::track::track_list_row::TrackListRow;
use crate::repository::library::library_files_repository::LibraryFilesRepository;
use crate::repository::library::library_track_repository::LibraryTrackRepository;
use crate::utils::task::Task;

const THREE: &str = "REM GENRE Ambient\nREM DATE 2019\nPERFORMER \"Orbite\"\nTITLE \"Longue face\"\nFILE \"Album.wav\" WAVE\n  TRACK 01 AUDIO\n    TITLE \"Départ\"\n    INDEX 01 00:00:00\n  TRACK 02 AUDIO\n    TITLE \"Dérive\"\n    PERFORMER \"Nadir\"\n    INDEX 00 00:01:50\n    INDEX 01 00:02:00\n  TRACK 03 AUDIO\n    TITLE \"Retour\"\n    INDEX 01 00:05:00\n";

/// Une bibliothèque vide en mémoire, et son dossier sur le disque.
struct Bench {
    pool: SqlitePool,
    root: PathBuf,
    unreadable: Vec<PathBuf>,
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.root.parent().unwrap());
    }
}

impl Bench {
    async fn new(name: &str) -> Self {
        let base = std::env::temp_dir().join(format!("rustmusic-cue-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("musique");
        std::fs::create_dir_all(&root).unwrap();
        let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
        for sql in [
            "INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'T')",
            "INSERT OR IGNORE INTO library (id, profil_id, name) VALUES (1, 1, 'L')",
            "INSERT INTO playlists (id, profil_id, name, color, icon) VALUES (9, 1, 'P', '#000', 'x')",
        ] {
            sqlx::query(sql).execute(&pool).await.unwrap();
        }
        sqlx::query("INSERT INTO library_dirs (id, library_id, path, name) VALUES ('d1', 1, ?, 'musique')").bind(root.to_str().unwrap()).execute(&pool).await.unwrap();
        Self { pool, root, unreadable: Vec::new() }
    }

    /// Écrit un fichier daté : deux écritures d'un même test ne tombent pas dans la même seconde.
    fn write(&self, name: &str, content: &[u8], day: u64) -> PathBuf {
        let path = self.root.join(name.replace('/', std::path::MAIN_SEPARATOR_STR));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, content).unwrap();
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + day * 86_400)).unwrap();
        path
    }

    async fn list(&self) -> Listing {
        let mut listing = list_files(1, self.root.to_str().unwrap(), 0).await.unwrap();
        listing.unreadable.extend(self.unreadable.iter().cloned());
        listing.files.retain(|f| !self.unreadable.iter().any(|u| f.starts_with(u)));
        listing.sheets.retain(|f| !self.unreadable.iter().any(|u| f.starts_with(u)));
        listing
    }

    async fn save(&self, listing: &Listing) {
        let task: &'static Task = Box::leak(Box::new(Task::new()));
        save_files_to_library(&self.pool, 1, self.root.to_str().unwrap().to_string(), listing, None, &task.start().unwrap()).await.unwrap();
    }

    /// Un rescan complet, dans l'ordre du serveur : listage, renommages, scan, retraits.
    async fn scan(&self) {
        let dir = self.root.to_str().unwrap().to_string();
        let listing = self.list().await;
        relink_renamed(&self.pool, 1, std::slice::from_ref(&dir), &listing.files, &listing.unreadable).await.unwrap();
        self.save(&listing).await;
        remove_missing_files(&self.pool, 1, &dir, &listing.files, &listing.unreadable).await.unwrap();
    }

    async fn rows(&self) -> Vec<TrackListRow> {
        let ids: Vec<String> = sqlx::query_scalar("SELECT file_id FROM library_tracks lt JOIN library_files lf ON lf.id = lt.file_id ORDER BY COALESCE(lt.track_number, 0), lf.path")
            .fetch_all(&self.pool).await.unwrap();
        let mut rows = Vec::new();
        for id in ids {
            rows.push(LibraryTrackRepository::find_track_view_by_file_id(&self.pool, &id).await.unwrap().unwrap());
        }
        rows
    }

    /// (numéro, titre, id), par numéro.
    async fn tracks(&self) -> Vec<(i64, String, String)> {
        self.rows().await.into_iter().map(|t| (t.track_number.map_or(0, i64::from), t.title, t.id)).collect()
    }

    async fn titles(&self) -> Vec<String> {
        self.tracks().await.into_iter().map(|(_, title, _)| title).collect()
    }

    async fn count(&self, sql: &str) -> i64 {
        sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string())).fetch_one(&self.pool).await.unwrap()
    }

    async fn playlist(&self) -> Vec<String> {
        sqlx::query_scalar("SELECT lt.title FROM playlist_items pi JOIN library_tracks lt ON lt.id = pi.library_track_id WHERE pi.playlist_id = 9 ORDER BY pi.sort_index")
            .fetch_all(&self.pool).await.unwrap()
    }

    async fn add_to_playlist(&self, track: &str, index: i64) {
        sqlx::query("INSERT INTO playlist_items (playlist_id, library_track_id, sort_index) VALUES (9, ?, ?)").bind(track).bind(index).execute(&self.pool).await.unwrap();
    }
}

/// WAV mono 16 bits à 8 kHz.
fn wav(seconds: u32) -> Vec<u8> {
    let data = seconds * 16_000;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend(b"RIFF");
    out.extend((36 + data).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(8_000u32.to_le_bytes());
    out.extend(16_000u32.to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(data.to_le_bytes());
    out.resize(44 + data as usize, 0);
    out
}

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)).unwrap()
}

#[tokio::test]
async fn an_album_in_one_file_shows_its_tracks() {
    let b = Bench::new("first").await;
    let audio = b.write("Orbite/Album.wav", &wav(10), 1);
    b.write("Orbite/Album.cue", THREE.as_bytes(), 1);
    b.scan().await;

    let rows = b.rows().await;
    let seen: Vec<_> = rows.iter().map(|t| (t.title.as_str(), t.artist.as_deref().unwrap_or_default(), t.duration.unwrap_or_default().round() as i64, t.path.clone())).collect();
    let path = |n| format!("{}#cue/{n}", audio.display());
    assert_eq!(seen, [("Départ", "Orbite", 2, path(1)), ("Dérive", "Nadir", 3, path(2)), ("Retour", "Orbite", 5, path(3))]);
    assert!(rows.iter().all(|t| t.filename == "Album.wav" && t.extension == "wav"));
    assert_eq!(rows.iter().map(|t| t.size).sum::<i64>(), std::fs::metadata(&audio).unwrap().len() as i64, "la taille du fichier, une seule fois");
    assert_eq!(rows[1].extra_tags.as_deref(), Some(r#"{"cue":{"end":375,"start":150}}"#));

    let album: (String, String, i64) = sqlx::query_as("SELECT la.title, a.name, la.year FROM library_albums la JOIN artists a ON a.id = la.artist_id").fetch_one(&b.pool).await.unwrap();
    assert_eq!(album, ("Longue face".into(), "Orbite".into(), 2019), "un seul album, à l'artiste de la feuille");
    assert_eq!(b.count("SELECT total_tracks FROM library WHERE id = 1").await, 3);
}

#[tokio::test]
async fn a_rescan_keeps_the_same_tracks() {
    let b = Bench::new("ids").await;
    b.write("Album.wav", &wav(10), 1);
    b.write("Album.cue", THREE.as_bytes(), 1);
    b.scan().await;
    let before = b.tracks().await;
    sqlx::query("UPDATE library_tracks SET play_count = 7, rating = 4 WHERE title = 'Dérive'").execute(&b.pool).await.unwrap();
    b.add_to_playlist(&before[1].2, 0).await;
    let updated = "SELECT COUNT(*) FROM library_tracks WHERE updated_at = '2001-01-01 00:00:00'";
    sqlx::query("UPDATE library_tracks SET updated_at = '2001-01-01 00:00:00'").execute(&b.pool).await.unwrap();

    b.scan().await;
    assert_eq!(b.tracks().await, before);
    assert_eq!(b.count(updated).await, 3, "rien n'a changé : rien n'est réécrit");

    // L'audio relu (nouvelle date) : mêmes pistes encore.
    b.write("Album.wav", &wav(11), 2);
    b.scan().await;
    assert_eq!(b.tracks().await, before);
    assert_eq!(b.count(updated).await, 0);
    assert_eq!(b.count("SELECT play_count FROM library_tracks WHERE title = 'Dérive'").await, 7);
    assert_eq!(b.playlist().await, ["Dérive"]);
}

#[tokio::test]
async fn a_sheet_added_later_replaces_the_whole_file_in_playlists() {
    let b = Bench::new("added").await;
    let audio = b.write("Album.wav", &wav(10), 1);
    b.write("autre.wav", &wav(1), 1);
    b.write("zut.wav", &wav(1), 1);
    b.scan().await;
    let whole = b.tracks().await;
    assert_eq!(whole.len(), 3);
    for (index, (_, _, id)) in [&whole[1], &whole[0], &whole[2]].into_iter().enumerate() {
        b.add_to_playlist(id, index as i64).await;
    }
    sqlx::query("INSERT INTO track_liked (path, profil_id) VALUES (?, 1)").bind(audio.to_str().unwrap()).execute(&b.pool).await.unwrap();
    let names = b.playlist().await;

    b.write("Album.cue", THREE.as_bytes(), 2);
    b.scan().await;
    assert_eq!(b.titles().await.len(), 5);
    assert_eq!(b.playlist().await, [names[0].as_str(), "Départ", "Dérive", "Retour", names[2].as_str()], "à la place du fichier, dans l'ordre");
    assert_eq!(b.count("SELECT COUNT(*) FROM track_liked").await, 4, "chaque piste, et le fichier entier s'il revient");
    assert_eq!(b.count("SELECT COUNT(*) FROM library_files WHERE path NOT LIKE '%#cue/%'").await, 2);

    // Feuille retirée : le fichier entier revient, à sa place.
    std::fs::remove_file(b.root.join("Album.cue")).unwrap();
    b.scan().await;
    assert_eq!(b.playlist().await, names);
    assert_eq!(b.count("SELECT total_tracks FROM library WHERE id = 1").await, 3);
    assert_eq!(b.count("SELECT COUNT(*) FROM library_albums WHERE title = 'Longue face'").await, 0, "l'album de la feuille est parti");
}

#[tokio::test]
async fn tracks_take_the_rating_and_likes_of_the_whole_file() {
    let b = Bench::new("inherit").await;
    let audio = b.write("Album.wav", &wav(10), 1);
    b.write("autre.wav", &wav(1), 1);
    b.scan().await;
    let audio = audio.to_str().unwrap();
    for sql in [
        "INSERT INTO profil (id, name) VALUES (2, 'U')",
        "UPDATE library_tracks SET rating = 4, play_count = 12, last_played_at = '2020-01-01' WHERE file_id = (SELECT id FROM library_files WHERE filename = 'Album.wav')",
    ] {
        sqlx::query(sql).execute(&b.pool).await.unwrap();
    }
    // Profil 1 : l'album et, déjà, la piste 2 ; profil 2 : l'album ; l'autre morceau n'est à personne.
    for (path, profile, at) in [(audio.to_string(), 1, "2020-01-01"), (format!("{audio}#cue/2"), 1, "2021-01-01"), (audio.to_string(), 2, "2022-01-01")] {
        sqlx::query("INSERT INTO track_liked (path, profil_id, created_at) VALUES (?, ?, ?)").bind(path).bind(profile).bind(at).execute(&b.pool).await.unwrap();
    }

    b.write("Album.cue", THREE.as_bytes(), 2);
    b.scan().await;
    let on_cue = "JOIN library_files lf ON lf.id = lt.file_id WHERE lf.path LIKE '%#cue/%'";
    assert_eq!(b.count(&format!("SELECT COUNT(*) FROM library_tracks lt {on_cue} AND lt.rating = 4")).await, 3);
    assert_eq!(b.count(&format!("SELECT COUNT(*) FROM library_tracks lt {on_cue} AND (COALESCE(lt.play_count, 0) > 0 OR lt.last_played_at IS NOT NULL)")).await, 0, "les écoutes ne se partagent pas");
    for profile in [1, 2] {
        assert_eq!(b.count(&format!("SELECT COUNT(*) FROM track_liked tl JOIN library_cache lc ON lc.id = tl.library_cache_id WHERE tl.profil_id = {profile} AND tl.path LIKE '%#cue/%'")).await, if profile == 1 { 2 } else { 3 });
        assert_eq!(b.count(&format!("SELECT COUNT(*) FROM track_liked WHERE profil_id = {profile} AND path LIKE '%#cue/%'")).await, 3);
    }
    assert_eq!(b.count("SELECT COUNT(*) FROM track_liked WHERE created_at = '2021-01-01'").await, 1, "un J'aime déjà là garde sa date");
    assert_eq!(b.count("SELECT COUNT(*) FROM library_tracks lt JOIN library_files lf ON lf.id = lt.file_id WHERE lf.filename = 'autre.wav' AND lt.rating IS NULL").await, 1);

    // Les choix faits ensuite, piste par piste, tiennent aux scans suivants.
    sqlx::query("UPDATE library_tracks SET rating = 2 WHERE title = 'Dérive'").execute(&b.pool).await.unwrap();
    sqlx::query("DELETE FROM track_liked WHERE profil_id = 2 AND path LIKE '%#cue/3'").execute(&b.pool).await.unwrap();
    b.write("Album.cue", THREE.replace("Retour", "Retour (fin)").as_bytes(), 3);
    b.scan().await;
    assert_eq!(b.titles().await.last().unwrap(), "Retour (fin)");
    assert_eq!(b.count("SELECT CAST(rating AS INTEGER) FROM library_tracks WHERE title = 'Dérive'").await, 2);
    assert_eq!(b.count("SELECT COUNT(*) FROM track_liked WHERE profil_id = 2 AND path LIKE '%#cue/%'").await, 2);
}

#[tokio::test]
async fn a_rating_already_there_is_kept() {
    let b = Bench::new("rated").await;
    b.write("a.wav", &wav(1), 1);
    b.write("b.wav", &wav(1), 1);
    b.scan().await;
    let ids: Vec<String> = b.tracks().await.into_iter().map(|t| t.2).collect();
    LibraryTrackRepository::update_rating(&b.pool, &ids[0], Some(5.0)).await.unwrap();
    LibraryTrackRepository::copy_rating(&b.pool, &ids[0], &ids[1]).await.unwrap();
    LibraryTrackRepository::update_rating(&b.pool, &ids[0], Some(1.0)).await.unwrap();
    LibraryTrackRepository::copy_rating(&b.pool, &ids[0], &ids[1]).await.unwrap();
    assert_eq!(b.count("SELECT CAST(MAX(rating) AS INTEGER) FROM library_tracks").await, 5);
}

/// Un album importé avant les feuilles CUE, son dossier injoignable au premier scan d'après.
#[tokio::test]
async fn an_album_out_of_reach_is_split_at_a_later_scan() {
    let mut b = Bench::new("later").await;
    b.write("Orbite/Album.flac", &fixture("flac16.flac"), 1);
    b.write("autre.wav", &wav(1), 1);
    b.scan().await;
    b.write("Orbite/Album.flac", &fixture("flac_cuesheet.flac"), 1);
    sqlx::query("UPDATE library_tracks SET duration = 2400, updated_at = '2001-01-01 00:00:00'").execute(&b.pool).await.unwrap();
    sqlx::query("UPDATE library_tracks SET duration = 1 WHERE file_id = (SELECT id FROM library_files WHERE filename = 'autre.wav')").execute(&b.pool).await.unwrap();
    sqlx::query("DELETE FROM settings WHERE key = 'cue_embedded_checked:d1'").execute(&b.pool).await.unwrap();
    let checked = "SELECT COUNT(*) FROM settings WHERE key = 'cue_embedded_checked:d1'";

    b.unreadable = vec![b.root.join("Orbite")];
    b.scan().await;
    assert_eq!((b.titles().await.len(), b.count(checked).await), (2, 0), "rien de retiré, à revoir");

    b.unreadable.clear();
    b.scan().await;
    assert_eq!((b.titles().await.len(), b.count(checked).await), (4, 1));
    assert_eq!(b.count("SELECT COUNT(*) FROM library_tracks WHERE updated_at = '2001-01-01 00:00:00'").await, 1, "le fichier court n'est pas relu");
}

#[tokio::test]
async fn an_edited_sheet_is_picked_up_without_touching_the_audio() {
    let b = Bench::new("edited").await;
    b.write("Album.wav", &wav(10), 1);
    b.write("Album.cue", THREE.as_bytes(), 1);
    b.scan().await;
    let before = b.tracks().await;

    b.write("Album.cue", THREE.replace("Dérive", "Dérive (live)").as_bytes(), 2);
    b.scan().await;
    let after = b.tracks().await;
    assert_eq!(after[1].1, "Dérive (live)");
    assert_eq!(after.iter().map(|t| &t.2).collect::<Vec<_>>(), before.iter().map(|t| &t.2).collect::<Vec<_>>());

    // Une piste de moins : elle seule part, la précédente va au bout.
    for (index, track) in after.iter().enumerate() {
        b.add_to_playlist(&track.2, index as i64).await;
    }
    let two = THREE.split("  TRACK 03").next().unwrap();
    b.write("Album.cue", two.as_bytes(), 3);
    b.scan().await;
    assert_eq!(b.tracks().await.iter().map(|t| &t.2).collect::<Vec<_>>(), [&before[0].2, &before[1].2]);
    assert_eq!(b.playlist().await, ["Départ", "Dérive"]);

    // Feuille cassée : le fichier redevient un morceau, une seule fois relu.
    b.write("Album.cue", b"FILE \"Album.wav\" WAVE\nTRACK 01 AUDIO\nINDEX 01 00:00:00\n", 4);
    b.scan().await;
    let whole = b.tracks().await;
    assert_eq!(whole.len(), 1);
    sqlx::query("UPDATE library_tracks SET updated_at = '2001-01-01 00:00:00'").execute(&b.pool).await.unwrap();
    b.scan().await;
    assert_eq!(b.tracks().await, whole);
    assert_eq!(b.count("SELECT COUNT(*) FROM library_tracks WHERE updated_at = '2001-01-01 00:00:00'").await, 1);
}

#[tokio::test]
async fn tracks_stay_while_the_audio_is_there_and_go_with_it() {
    let mut b = Bench::new("missing").await;
    let audio = b.write("Orbite/Album.wav", &wav(10), 1);
    b.write("Orbite/Album.cue", THREE.as_bytes(), 1);
    b.write("autre.wav", &wav(1), 1);
    b.scan().await;
    b.scan().await;
    assert_eq!(b.titles().await.len(), 4);

    // Dossier illisible pendant un scan : ses pistes restent.
    b.unreadable = vec![b.root.join("Orbite")];
    b.scan().await;
    assert_eq!(b.titles().await.len(), 4);
    b.unreadable.clear();

    std::fs::remove_file(audio).unwrap();
    b.scan().await;
    assert_eq!(b.titles().await.len(), 1);
    assert_eq!(b.count("SELECT COUNT(*) FROM library_files").await, 1);
    assert_eq!(b.count("SELECT COUNT(*) FROM library_albums WHERE title = 'Longue face'").await, 0);
}

#[tokio::test]
async fn an_unreadable_sheet_changes_nothing() {
    let b = Bench::new("unread").await;
    b.write("Album.wav", &wav(10), 1);
    let cue = b.write("Album.cue", THREE.as_bytes(), 1);
    b.scan().await;
    let before = b.tracks().await;

    // Listée, mais disparue à la lecture : comme un partage qui décroche.
    let listing = b.list().await;
    std::fs::remove_file(cue).unwrap();
    b.save(&listing).await;
    assert_eq!(b.tracks().await, before);
}

#[tokio::test]
async fn an_embedded_sheet_cuts_opus_and_flac() {
    for (name, file) in [("embedded-opus", "opus_cuesheet.opus"), ("embedded-flac", "flac_cuesheet.flac")] {
        let b = Bench::new(name).await;
        let ext = file.rsplit('.').next().unwrap();
        b.write(&format!("Album.{ext}"), &fixture(file), 1);
        b.scan().await;
        let rows = b.rows().await;
        assert_eq!(rows.iter().map(|t| (t.title.as_str(), t.artist.as_deref().unwrap_or_default())).collect::<Vec<_>>(), [("Départ", "Orbite"), ("Dérive", "Nadir"), ("Retour", "Orbite")], "{file}");
        assert_eq!(b.count("SELECT year FROM library_albums").await, 2019, "ce que la feuille tait vient des tags du fichier");
        let before = b.tracks().await;
        b.scan().await;
        assert_eq!(b.tracks().await, before);

        // Une feuille à côté passe avant celle du fichier ; retirée, l'intégrée reprend.
        b.write("Album.cue", THREE.replace("Départ", "Décollage").as_bytes(), 2);
        b.scan().await;
        assert_eq!(b.titles().await[0], "Décollage");
        std::fs::remove_file(b.root.join("Album.cue")).unwrap();
        b.scan().await;
        assert_eq!(b.tracks().await, before);
    }
}

/// Bibliothèque d'avant les feuilles intégrées : un long fichier, daté pareil, est relu une fois.
#[tokio::test]
async fn a_long_file_indexed_before_is_checked_once() {
    let b = Bench::new("recheck").await;
    b.write("Album.flac", &fixture("flac16.flac"), 1);
    b.scan().await;
    b.write("Album.flac", &fixture("flac_cuesheet.flac"), 1);
    b.scan().await;
    assert_eq!(b.titles().await.len(), 1, "même date : pas relu");

    sqlx::query("UPDATE library_tracks SET duration = 2400").execute(&b.pool).await.unwrap();
    b.scan().await;
    assert_eq!(b.titles().await.len(), 1, "déjà vérifié");
    sqlx::query("DELETE FROM settings WHERE key = 'cue_embedded_checked:d1'").execute(&b.pool).await.unwrap();
    b.scan().await;
    assert_eq!(b.titles().await, ["Départ", "Dérive", "Retour"]);
}

#[tokio::test]
async fn one_file_per_track_changes_nothing() {
    let b = Bench::new("separate").await;
    b.write("01.wav", &wav(3), 1);
    b.write("02.wav", &wav(3), 1);
    b.write("Album.cue", b"FILE \"01.wav\" WAVE\nTRACK 01 AUDIO\nTITLE \"A\"\nINDEX 01 00:00:00\nTRACK 02 AUDIO\nTITLE \"B\"\nINDEX 00 00:02:50\nFILE \"02.wav\" WAVE\nINDEX 01 00:00:00\n", 1);
    b.scan().await;
    assert_eq!(b.count("SELECT COUNT(*) FROM library_files WHERE path LIKE '%#cue/%'").await, 0);
    assert_eq!(b.tracks().await.len(), 2);
}

#[tokio::test]
async fn a_moved_album_keeps_its_tracks() {
    let b = Bench::new("moved").await;
    b.write("avant/Album.wav", &wav(10), 1);
    b.write("avant/Album.cue", THREE.as_bytes(), 1);
    b.write("autre.wav", &wav(1), 1);
    b.scan().await;
    let before = b.tracks().await;
    let ids = |t: &[(i64, String, String)]| { let mut v: Vec<String> = t.iter().map(|x| x.2.clone()).collect(); v.sort(); v };

    std::fs::rename(b.root.join("avant"), b.root.join("après")).unwrap();
    b.scan().await;
    assert_eq!(ids(&b.tracks().await), ids(&before));
    assert_eq!(b.count("SELECT COUNT(*) FROM library_files WHERE path LIKE '%avant%'").await, 0);
}

#[tokio::test]
async fn ten_tracks_and_more_stay_in_order() {
    let b = Bench::new("order").await;
    b.write("Album.wav", &wav(13), 1);
    let sheet: String = (1..=12).map(|n| format!("TRACK {n:02} AUDIO\nTITLE \"T{n}\"\nINDEX 01 00:{:02}:00\n", n - 1)).collect();
    b.write("Album.cue", format!("FILE \"Album.wav\" WAVE\n{sheet}").as_bytes(), 1);
    b.scan().await;
    assert_eq!(b.tracks().await.iter().map(|t| t.0).collect::<Vec<_>>(), (1..=12).collect::<Vec<_>>());
    let audio = b.root.join("Album.wav").to_str().unwrap().to_string();
    let paths = LibraryFilesRepository::cue_track_paths(&b.pool, 1, &audio).await.unwrap();
    assert_eq!(paths, (1..=12).map(|n| virtual_path::build(&audio, n)).collect::<Vec<_>>());

    // La page Dossiers montre les pistes à la place du fichier.
    let folder = super::folder_browse::list_directory(&b.pool, 1, b.root.to_str().unwrap().to_string()).await.unwrap();
    assert_eq!(folder.iter().map(|e| e.path.clone()).collect::<Vec<_>>(), paths);
    assert_eq!((folder[2].name.as_str(), folder[2].title.as_deref()), ("Album.wav [03]", Some("T3")));
    // Un seul fichier compté sur le disque, quel que soit le nombre de pistes.
    assert_eq!(folder.iter().map(|e| e.size).max(), Some(std::fs::metadata(&audio).unwrap().len()));
}

/// Aucune écriture ne doit remonter au fichier de l'album.
#[tokio::test]
async fn a_cue_track_is_never_written_nor_moved() {
    use crate::core::audio_metadata::injector::{edit::{FieldEdit, TagEdit}, injector};
    use crate::service::tags::tag_editor::{TagEditPayload, write_track_tags};
    use crate::service::tags::{rename_service, tag_batch};
    let b = Bench::new("readonly").await;
    let audio = b.write("Album.flac", &fixture("flac_cuesheet.flac"), 1);
    let sheet = b.write("Album.cue", THREE.replace("Album.wav", "Album.flac").as_bytes(), 1);
    b.scan().await;
    let before = std::fs::read(&audio).unwrap();
    let track = format!("{}#cue/2", audio.display());

    assert!(!injector::is_writable(Path::new(&track)));
    assert!(injector::is_writable(&audio), "le fichier entier, lui, l'est");
    assert!(injector::read_pictures(Path::new(&track)).unwrap().is_empty());
    let edit = TagEdit { title: FieldEdit::Set("Autre".into()), ..Default::default() };
    assert!(matches!(injector::apply(Path::new(&track), &edit), Err(injector::InjectError::CueTrack)));

    // Les routes : un refus au code traduisible, avant de toucher à quoi que ce soit.
    let payload = || serde_json::from_value::<TagEditPayload>(serde_json::json!({ "title": "Autre" })).unwrap();
    let error = write_track_tags(&b.pool, track.clone(), payload()).await.err().unwrap();
    assert_eq!(error.code(), Some("cue_track_read_only"));
    let error = tag_batch::write_tags_batch(&b.pool, vec![audio.to_str().unwrap().into(), track.clone()], payload()).await.err().unwrap();
    assert_eq!(error.code(), Some("cue_track_read_only"), "un lot qui en contient une n'écrit rien");

    let target = b.root.join("Autre.flac").to_str().unwrap().to_string();
    let moves = vec![(track.clone(), target.clone()), (audio.to_str().unwrap().to_string(), format!("{target}#cue/1"))];
    let outcome = super::move_service::apply_moves(&b.pool, Some(1), "rename", "", moves, super::move_service::MoveOptions::default()).await.unwrap();
    assert_eq!((outcome.succeeded, outcome.failed.len()), (0, 2));

    let input: rename_service::RenameInput = serde_json::from_value(serde_json::json!({ "path": track, "tags": { "title": "Dérive" } })).unwrap();
    let preview = rename_service::preview_rename(&b.pool, vec![input], "{title}".into(), false, None).await.unwrap();
    assert_eq!((preview.ready, preview.moves[0].issues.as_slice()), (0, ["cue_track".to_string()].as_slice()));

    assert_eq!(std::fs::read(&audio).unwrap(), before);
    assert!(sheet.exists() && !Path::new(&target).exists());
}

/// Le fichier entier déplacé (annulation d'un vieux lot) emmène ses pistes.
#[tokio::test]
async fn tracks_follow_their_moved_file() {
    let b = Bench::new("follow").await;
    let audio = b.write("Album.wav", &wav(10), 1);
    b.write("Album.cue", THREE.as_bytes(), 1);
    b.scan().await;
    let before = b.tracks().await;
    let target = b.root.join("Ailleurs.wav").to_str().unwrap().to_string();
    let moves = vec![(audio.to_str().unwrap().to_string(), target.clone())];
    let outcome = super::move_service::apply_moves(&b.pool, Some(1), "rename", "", moves, super::move_service::MoveOptions::default()).await.unwrap();
    assert_eq!(outcome.succeeded, 1);
    assert_eq!(b.tracks().await, before);
    assert!(b.rows().await.iter().all(|t| virtual_path::real_path(&t.path) == target));
}

/// Un lecteur du réseau voit les pistes, sans taille de fichier ni promesse du fichier entier.
#[tokio::test]
async fn the_dlna_server_lists_each_track() {
    use crate::core::dlna_server::library::provider::LibraryProvider;
    let b = Bench::new("dlna").await;
    sqlx::query("INSERT INTO settings (key, value) VALUES ('dlna_library_ids', '1')").execute(&b.pool).await.unwrap();
    b.write("Album.wav", &wav(10), 1);
    b.write("Album.cue", THREE.as_bytes(), 1);
    b.scan().await;
    let provider = crate::core::dlna_server::library::sqlite_provider::SqliteLibraryProvider::new(std::sync::Arc::new(b.pool.clone()));
    let listed = provider.list_folder_entries(1, b.root.to_str().unwrap()).await.unwrap().tracks;
    assert_eq!(listed.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["Départ", "Dérive", "Retour"]);
    assert!(listed.iter().all(|t| t.image_track));
}

/// Subsonic annonce ce qu'il enverra : un FLAC au nom de la piste, sans la taille du fichier.
#[tokio::test]
async fn subsonic_describes_the_track_it_will_send() {
    use crate::repository::library::library_dirs_repository::LibraryDirRepository;
    let b = Bench::new("subsonic").await;
    b.write("Artiste/Album/Album.opus", &fixture("opus_cuesheet.opus"), 1);
    b.scan().await;
    let rows = b.rows().await;
    let roots = LibraryDirRepository::paths_of_profile(&b.pool, 1).await.unwrap();
    let song = crate::controller::subsonic::song(&rows[1], &roots);
    assert_eq!((song["suffix"].as_str(), song["contentType"].as_str(), song["path"].as_str()), (Some("flac"), Some("audio/flac"), Some("Artiste/Album/Album - 02.flac")));
    // Hors des dossiers connus : le nom seul, jamais le chemin du serveur.
    assert_eq!(crate::controller::subsonic::song(&rows[1], &[])["path"].as_str(), Some("Album - 02.flac"));
    assert!(song.get("size").is_none() && song.get("transcodedSuffix").is_none());
    assert_eq!(song["duration"].as_i64(), rows[1].duration.map(|d| d.round() as i64));
}

/// Subsonic donne le chemin sous le dossier de la bibliothèque : de quoi refaire l'arborescence.
#[tokio::test]
async fn subsonic_gives_the_path_under_the_library_folder() {
    use crate::repository::library::library_dirs_repository::LibraryDirRepository;
    let b = Bench::new("subsonic-path").await;
    b.write("Donald Fagen/Morph the Cat/09 Reprise.wav", &wav(10), 1);
    b.scan().await;
    let roots = LibraryDirRepository::paths_of_profile(&b.pool, 1).await.unwrap();
    let song = crate::controller::subsonic::song(&b.rows().await[0], &roots);
    assert_eq!(song["path"].as_str(), Some("Donald Fagen/Morph the Cat/09 Reprise.wav"));
    assert!(LibraryDirRepository::paths_of_profile(&b.pool, 2).await.unwrap().is_empty());
}

/// Les bornes lues à l'écoute sont celles que le scan a notées.
#[tokio::test]
async fn the_scan_notes_the_bounds_playback_needs() {
    use crate::core::cue::bounds::CueBounds;
    use crate::repository::library::library_cache_repository::LibraryCacheRepository;
    let b = Bench::new("bounds").await;
    let audio = b.write("Album.wav", &wav(10), 1);
    b.write("Album.cue", THREE.as_bytes(), 1);
    b.scan().await;
    for (n, bounds) in [(1, CueBounds { start: 0, end: Some(150) }), (2, CueBounds { start: 150, end: Some(375) }), (3, CueBounds { start: 375, end: None })] {
        let tags = LibraryCacheRepository::find_extra_tags(&b.pool, &virtual_path::build(audio.to_str().unwrap(), n)).await.unwrap();
        assert_eq!(tags.as_deref().and_then(CueBounds::from_extra_tags), Some(bounds));
    }
    assert!(LibraryCacheRepository::find_extra_tags(&b.pool, &virtual_path::build(audio.to_str().unwrap(), 9)).await.unwrap().is_none());
}
