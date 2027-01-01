use crate::service::library::cue_tests::Bench;
use crate::service::library::rating_check;

/// Le FLAC de test, avec ces seuls commentaires Vorbis.
fn flac(comments: &[&str]) -> Vec<u8> {
    let source = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/flac16.flac")).unwrap();
    let mut block = 0u32.to_le_bytes().to_vec();
    block.extend((comments.len() as u32).to_le_bytes());
    for comment in comments {
        block.extend((comment.len() as u32).to_le_bytes());
        block.extend(comment.as_bytes());
    }
    // STREAMINFO d'origine, nos commentaires en dernier bloc, puis l'audio.
    let (mut at, mut last) = (4, false);
    while !last {
        last = source[at] & 0x80 != 0;
        at += 4 + u32::from_be_bytes([0, source[at + 1], source[at + 2], source[at + 3]]) as usize;
    }
    let mut out = source[..42].to_vec();
    out[4] &= 0x7F;
    out.push(0x84);
    out.extend(&(block.len() as u32).to_be_bytes()[1..]);
    out.extend(block);
    out.extend(&source[at..]);
    out
}

/// (titre, note) de chaque morceau.
async fn ratings(b: &Bench) -> Vec<(String, Option<f64>)> {
    sqlx::query_as("SELECT title, rating FROM library_tracks ORDER BY title").fetch_all(&b.pool).await.unwrap()
}

fn seen(list: &[(String, Option<f64>)]) -> Vec<(&str, Option<f64>)> {
    list.iter().map(|(title, rating)| (title.as_str(), *rating)).collect()
}

/// dBpoweramp et Mp3tag écrivent RATING de 1 à 5 ; d'autres logiciels sur 100.
#[tokio::test]
async fn a_flac_rating_is_read_on_its_own_scale() {
    let b = Bench::new("rating-scale").await;
    for (name, value) in [("a1", "1"), ("a2", "2"), ("a3", "3"), ("a4", "4"), ("a5", "5"), ("b45", "4.5"), ("c60", "60"), ("d100", "100"), ("e0", "0")] {
        b.write(&format!("{name}.flac"), &flac(&[&format!("TITLE={name}"), &format!("RATING={value}")]), 1);
    }
    b.write("f.flac", &flac(&["TITLE=f"]), 1);
    b.scan().await;
    assert_eq!(
        seen(&ratings(&b).await),
        [
            ("a1", Some(1.0)),
            ("a2", Some(2.0)),
            ("a3", Some(3.0)),
            ("a4", Some(4.0)),
            ("a5", Some(5.0)),
            ("b45", Some(4.5)),
            ("c60", Some(3.0)),
            ("d100", Some(5.0)),
            ("e0", None),
            ("f", None),
        ]
    );
}

/// Une note changée dans le fichier est reprise ; celle donnée dans RustMusic reste.
#[tokio::test]
async fn a_rescan_follows_the_file_unless_rated_here() {
    let b = Bench::new("rating-follow").await;
    let write = |name: &str, rating: Option<&str>, day| {
        let (title, rating) = (format!("TITLE={name}"), rating.map(|r| format!("RATING={r}")));
        let tags: Vec<&str> = std::iter::once(title.as_str()).chain(rating.as_deref()).collect();
        b.write(&format!("{name}.flac"), &flac(&tags), day);
    };
    for name in ["changed", "cleared here", "rated here", "removed"] {
        write(name, Some("2"), 1);
    }
    write("added", None, 1);
    b.scan().await;
    sqlx::query("UPDATE library_tracks SET rating = 3.5 WHERE title = 'rated here'").execute(&b.pool).await.unwrap();
    sqlx::query("UPDATE library_tracks SET rating = NULL WHERE title = 'cleared here'").execute(&b.pool).await.unwrap();

    for name in ["added", "changed", "cleared here", "rated here"] {
        write(name, Some("5"), 2);
    }
    write("removed", None, 2);
    b.scan().await;
    assert_eq!(seen(&ratings(&b).await), [("added", Some(5.0)), ("changed", Some(5.0)), ("cleared here", None), ("rated here", Some(3.5)), ("removed", None)]);
}

/// Une bibliothèque importée par une version d'avant : les notes des fichiers arrivent une fois.
#[tokio::test]
async fn ratings_left_in_the_stored_tags_are_taken_once() {
    let b = Bench::new("rating-once").await;
    for (name, tag) in [("cleared", "RATING=0"), ("fmps", "FMPS_RATING=0.7"), ("mine", "RATING=5"), ("nothing", "MOOD=rating"), ("three", "RATING=3")] {
        b.write(&format!("{name}.flac"), &flac(&[&format!("TITLE={name}"), tag]), 1);
    }
    b.scan().await;
    sqlx::query("UPDATE library_tracks SET rating = NULL, tags = json_remove(tags, '$.rating')").execute(&b.pool).await.unwrap();
    sqlx::query("UPDATE library_tracks SET rating = 1.5 WHERE title = 'mine'").execute(&b.pool).await.unwrap();

    assert_eq!(rating_check::run(&b.pool).await.unwrap(), 2);
    let expected = [("cleared", None), ("fmps", Some(3.5)), ("mine", Some(1.5)), ("nothing", None), ("three", Some(3.0))];
    assert_eq!(seen(&ratings(&b).await), expected);

    // Une note retirée ensuite ne revient pas.
    sqlx::query("UPDATE library_tracks SET rating = NULL WHERE title = 'three'").execute(&b.pool).await.unwrap();
    assert_eq!(rating_check::run(&b.pool).await.unwrap(), 0);
    b.write("three.flac", &flac(&["TITLE=three", "RATING=4"]), 2);
    b.scan().await;
    assert_eq!(b.count("SELECT COUNT(*) FROM library_tracks WHERE title = 'three' AND rating IS NULL").await, 1);
}

/// Les notes POPM des MP3 sont gardées en base sous « POPM:adresse ».
#[test]
fn stored_mp3_ratings_are_understood() {
    let read = rating_check::rating_of;
    assert_eq!(read(r#"[["POPM:Windows Media Player 9 Series","196"]]"#), Some(4.0));
    assert_eq!(read(r#"[["RATING","5"],["MOOD","Calm"]]"#), Some(5.0));
    assert_eq!(read(r#"[["RATING","80"]]"#), Some(4.0));
    assert_eq!(read(r#"[["RATING","0"]]"#), None);
    assert_eq!(read("[]"), None);
    assert_eq!(read("abîmé"), None);
}
