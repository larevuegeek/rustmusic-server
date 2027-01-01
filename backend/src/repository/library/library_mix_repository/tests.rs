use super::*;
use sqlx::sqlite::SqlitePoolOptions;

/// Trente artistes de dix titres : stoner (0-9), rock (10-19, l'un des genres du stoner aussi),
/// jazz (20-29) ; un album chacun, de 1970 à 1999.
async fn library() -> SqlitePool {
    let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
    sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
    // Le serveur le crée à son démarrage, après les migrations (`database_setup.rs`).
    sqlx::query("CREATE INDEX IF NOT EXISTS idx_lc_genre ON library_cache(genre)").execute(&pool).await.unwrap();
    for sql in ["INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'T')", "INSERT OR IGNORE INTO library (id, profil_id, name) VALUES (1, 1, 'L')"] {
        sqlx::query(sql).execute(&pool).await.unwrap();
    }
    let mut tx = pool.begin().await.unwrap();
    for artist in 0..30_i64 {
        let genre = ["Rock; Stoner", "Rock", "Jazz"][artist as usize / 10];
        let genre = if artist == 29 { None } else { Some(genre) };
        sqlx::query("INSERT INTO artists (id, name, name_normalized, sort_name) VALUES ('a' || ?1, 'A' || ?1, 'a' || ?1, 'A')").bind(artist).execute(&mut *tx).await.unwrap();
        sqlx::query("INSERT INTO library_albums (id, library_id, artist_id, title, title_normalized, album_dir, year) VALUES ('d' || ?1, 1, 'a' || ?1, 'D', 'd', '/d' || ?1, 1970 + ?1)").bind(artist).execute(&mut *tx).await.unwrap();
        for n in 0..10_i64 {
            let id = artist * 100 + n;
            sqlx::query("INSERT INTO library_cache (id, path, genre) VALUES (?1, '/' || ?1, ?2)").bind(id).bind(genre).execute(&mut *tx).await.unwrap();
            sqlx::query("INSERT INTO library_files (id, library_id, cache_id, path, filename, extension, size, status) VALUES ('f' || ?1, 1, ?1, '/' || ?1, 'x', 'flac', 1, 'ok')").bind(id).execute(&mut *tx).await.unwrap();
            sqlx::query("INSERT INTO library_tracks (id, library_id, file_id, cache_id, artist_id, library_album_id, title, title_normalized) VALUES ('t' || ?1, 1, 'f' || ?1, ?1, 'a' || ?2, 'd' || ?2, 'T', 'titre ' || ?3)")
                .bind(id).bind(artist).bind(n).execute(&mut *tx).await.unwrap();
        }
    }
    tx.commit().await.unwrap();
    pool
}

async fn mix(pool: &SqlitePool, seed: MixSeed) -> Vec<TrackListRow> {
    LibraryMixRepository::find_related_mix(pool, 1, &seed, 30).await.unwrap()
}

fn artist(row: &TrackListRow) -> i64 {
    row.artist_id.as_deref().unwrap()[1..].parse().unwrap()
}

#[tokio::test]
async fn a_mix_starts_on_its_track_and_stays_close() {
    let pool = library().await;
    let list = mix(&pool, MixSeed::Track("t3".into())).await;
    assert_eq!((list.len(), list[0].id.as_str()), (30, "t3"));
    assert!(list.iter().all(|r| artist(r) < 20), "pas de jazz");
    let stoner = list.iter().filter(|r| artist(r) < 10).count();
    assert!(stoner > 20, "le genre rare d'abord : {stoner}");
    let other = (1..30).map(|a| list.iter().filter(|r| artist(r) == a).count()).max().unwrap();
    assert!(other <= 3, "aucun autre artiste n'envahit le mix : {other}");
    let mut ids: Vec<_> = list.iter().map(|r| r.id.as_str()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 30);
}

#[tokio::test]
async fn an_album_and_an_artist_give_one_too() {
    let pool = library().await;
    for seed in [MixSeed::Album(vec!["d22".into()]), MixSeed::Artist("a22".into())] {
        let list = mix(&pool, seed).await;
        assert_eq!((list.len(), artist(&list[0])), (30, 22));
        assert!(list.iter().all(|r| (20..29).contains(&artist(r))), "que du jazz");
    }
}

#[tokio::test]
async fn a_guest_appearance_is_enough_for_an_artist() {
    let pool = library().await;
    sqlx::query("INSERT INTO artists (id, name, name_normalized, sort_name) VALUES ('invite', 'I', 'i', 'I')").execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO library_track_artists (library_id, library_track_id, artist_id) VALUES (1, 't2105', 'invite')").execute(&pool).await.unwrap();
    let list = mix(&pool, MixSeed::Artist("invite".into())).await;
    assert_eq!(list[0].id, "t2105");
    assert!(list.len() > 20 && list.iter().all(|r| artist(r) >= 20));
}

/// Sans genre, l'époque ; sans rien, aucun mix.
#[tokio::test]
async fn a_track_without_genre_follows_its_era() {
    let pool = library().await;
    let list = mix(&pool, MixSeed::Track("t2900".into())).await;
    assert_eq!(list[0].id, "t2900");
    assert!(list.len() > 20 && list.iter().all(|r| artist(r) >= 19), "1989 à 1999");
    assert!(mix(&pool, MixSeed::Track("inconnu".into())).await.is_empty());
}

async fn more(pool: &SqlitePool, queue: &[String]) -> Vec<TrackListRow> {
    LibraryMixRepository::find_more_like(pool, 1, Some(1), queue, 20).await.unwrap()
}

/// Les chemins des titres de ces artistes.
fn paths(artists: std::ops::Range<i64>) -> Vec<String> {
    artists.flat_map(|a| (0..10).map(move |n| format!("/{}", a * 100 + n))).collect()
}

#[tokio::test]
async fn the_queue_goes_on_with_close_tracks_it_does_not_have() {
    let pool = library().await;
    // Du rock d'abord, puis tout un album de jazz : la suite est du jazz.
    let mut queue = [paths(12..14), paths(22..23)].concat();
    for _ in 0..3 {
        let list = more(&pool, &queue).await;
        assert_eq!(list.len(), 20);
        assert!(list.iter().all(|r| artist(r) >= 20), "{:?}", list.iter().map(artist).collect::<Vec<_>>());
        assert!(list.iter().all(|r| !queue.contains(&r.path)), "déjà dans la file");
        queue.extend(list.into_iter().map(|r| r.path));
    }
}

/// Plus rien de proche, puis plus rien de neuf : la musique continue quand même.
#[tokio::test]
async fn the_queue_never_runs_dry() {
    let pool = library().await;
    let mut queue = [paths(0..10), paths(20..30)].concat();
    queue.rotate_right(10);
    let list = more(&pool, &queue).await;
    assert!(!list.is_empty() && list.iter().all(|r| [18, 19].contains(&artist(r))), "plus de jazz : la même époque");
    let all = paths(0..30);
    let list = more(&pool, &all).await;
    assert_eq!(list.len(), 20);
    assert!(list.iter().all(|r| !all[290..].contains(&r.path)), "pas les derniers joués");
}

#[tokio::test]
async fn a_queue_from_outside_the_library_ends() {
    let pool = library().await;
    assert!(more(&pool, &["/ailleurs.flac".into()]).await.is_empty());
    assert!(more(&pool, &[]).await.is_empty());
    let other = LibraryMixRepository::find_more_like(&pool, 2, None, &["/3".into()], 20).await.unwrap();
    assert!(other.is_empty(), "la bibliothèque d'un autre profil");
}

/// Un titre écouté cette semaine passe après les autres.
#[tokio::test]
async fn tracks_not_heard_lately_come_first() {
    let pool = library().await;
    sqlx::query("UPDATE library_tracks SET last_played_at = CURRENT_TIMESTAMP WHERE CAST(SUBSTR(artist_id, 2) AS INTEGER) BETWEEN 20 AND 24").execute(&pool).await.unwrap();
    let list = more(&pool, &["/2500".into()]).await;
    let heard = list.iter().filter(|r| artist(r) < 25).count();
    assert!(heard <= 6, "{heard} titres déjà entendus");
}

/// Sans quoi un mix relit toute la bibliothèque pour chaque fichier du genre : des secondes sur
/// 60 000 morceaux.
#[tokio::test]
async fn the_draw_reads_each_genre_file_once() {
    let pool = library().await;
    let plan: Vec<(i64, i64, i64, String)> = sqlx::query_as(sqlx::AssertSqlSafe(format!("EXPLAIN QUERY PLAN {BY_GENRE}"))).bind(1).bind("[]").fetch_all(&pool).await.unwrap();
    let reads = |index: &str| plan.iter().any(|step| step.3.contains(index));
    assert!(reads("idx_lc_genre (genre=?)") && reads("idx_lt_cache_id (cache_id=?)"), "{plan:?}");
}
