//! Passage d'un album en compilation (« Various Artists ») pendant l'import.

use crate::entity::artist::artist::ArtistCreate;
use crate::entity::library::library_album::LibraryAlbum;
use crate::entity::library::library_artist::LibraryArtistCreate;
use crate::repository::artist::artist_repository::ArtistRepository;
use crate::repository::library::library_album_repository::LibraryAlbumRepository;
use crate::repository::library::library_artist_repository::LibraryArtistRepository;
use crate::utils::string::string::{normalize_name, normalize_sort_name};

/// Deux artistes sous le même toit et aucun tag « artiste de l'album » pour
/// trancher : c'est une compilation, pas l'album du premier indexé.
pub(super) async fn switch_to_compilation(
    conn: &mut sqlx::SqliteConnection,
    album: LibraryAlbum,
    wanted_owner: &str,
    tag_present: bool,
    library_id: i64,
) -> Result<LibraryAlbum, String> {
    if tag_present || album.artist_id == wanted_owner || album.album_type == "compilation" {
        return Ok(album);
    }

    let various = ArtistRepository::insert_artist(&mut *conn, ArtistCreate {
        name: "Various Artists".to_string(),
        name_normalized: normalize_name("Various Artists"),
        sort_name: normalize_sort_name("Various Artists"),
    }).await.map_err(|e| format!("Artiste « Various Artists » : {e}"))?;
    if let Err(e) = LibraryArtistRepository::insert_library_artist(&mut *conn, LibraryArtistCreate {
        library_id, artist_id: various.id.clone(),
    }).await {
        tracing::warn!("⚠️ Lien « Various Artists » ↔ bibliothèque {} refusé : {e}", library_id);
    }

    let mut placed = LibraryAlbumRepository::set_owner(&mut *conn, &album.id, &various.id, "compilation").await;
    // Une autre compilation porte déjà ce titre dans un autre dossier : seul
    // l'index de compatibilité 0.2.4 s'y oppose, il cède.
    if matches!(&placed, Err(sqlx::Error::Database(e)) if e.is_unique_violation()) {
        tracing::info!("Index de compatibilité 0.2.4 retiré : deux compilations « {} »", album.title);
        if LibraryAlbumRepository::drop_compat_index(&mut *conn).await.is_ok() {
            placed = LibraryAlbumRepository::set_owner(&mut *conn, &album.id, &various.id, "compilation").await;
        }
    }
    // Un regroupement manqué ne vaut pas un fichier perdu : la piste reste indexée.
    if let Err(e) = placed {
        tracing::warn!("⚠️ Passage en compilation refusé pour « {} » : {e}", album.title);
        return Ok(album);
    }

    Ok(LibraryAlbum { artist_id: various.id, album_type: "compilation".to_string(), ..album })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;
    use crate::entity::library::library_album::LibraryAlbumCreate;

    /// Deux compilations du même titre dans deux dossiers, sans tag « artiste
    /// de l'album » : la seconde heurtait l'index 0.2.4 et ses pistes tombaient.
    #[tokio::test]
    async fn two_compilations_with_the_same_title_stay_indexed() {
        let pool = SqlitePoolOptions::new().max_connections(1)
            .connect("sqlite::memory:").await.expect("base mémoire");
        sqlx::migrate!("./SQL/").run(&pool).await.expect("migrations");
        sqlx::query("INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'Socle')").execute(&pool).await.unwrap();
        sqlx::query("INSERT OR IGNORE INTO library (id, profil_id, name) VALUES (1, 1, 'test')").execute(&pool).await.unwrap();
        for (id, name) in [("a1", "Ricchi e Poveri"), ("a2", "Al Bano"), ("a3", "Pooh"), ("a4", "Matia Bazar")] {
            sqlx::query("INSERT INTO artists (id, name, name_normalized, sort_name) VALUES (?, ?, ?, ?)")
                .bind(id).bind(name).bind(name.to_lowercase()).bind(name).execute(&pool).await.unwrap();
        }
        sqlx::query(crate::repository::library::library_album_repository::INDEX_COMPAT_0_2_4)
            .execute(&pool).await.unwrap();

        let mut conn = pool.acquire().await.unwrap();
        let mut place = async |dir: &str, artist_name: &str| {
            let album = LibraryAlbumRepository::insert_library_album(&mut conn, LibraryAlbumCreate {
                library_id: 1, artist_id: artist_name.into(), album_dir: dir.into(),
                title: "Amore".into(), title_normalized: "amore".into(),
                year: None, genre: None, cover_url: None, album_type: None,
            }).await.expect("album");
            switch_to_compilation(&mut conn, album, artist_name, false, 1).await
        };

        place(r"E:\M\Amore 1", "a1").await.expect("1re piste");
        let un = place(r"E:\M\Amore 1", "a2").await.expect("1re compilation");
        place(r"E:\M\Amore 2", "a3").await.expect("1re piste, 2e dossier");
        let two = place(r"E:\M\Amore 2", "a4").await.expect("la 2e compilation ne doit pas faire échouer la piste");

        assert_eq!(two.album_type, "compilation");
        assert_ne!(un.id, two.id, "un dossier, un album");
    }
}
