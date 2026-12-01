//! Accès aux bibliothèques : un élément n'est servi qu'au profil dont la
//! bibliothèque le contient. 404 sinon (on ne dit pas qu'il existe ailleurs).

use karbon::error::{AppError, AppResult};
use karbon::http::AppState;

use crate::repository::library::library_access_repository::LibraryAccessRepository;
use crate::security::guard::ActiveProfil;

fn not_found() -> AppError {
    AppError::NotFound("Élément introuvable dans vos bibliothèques.".into())
}

/// La bibliothèque est-elle au profil actif ?
pub async fn ensure_library(state: &AppState, profil: &ActiveProfil, library_id: i64) -> AppResult<()> {
    let owner = LibraryAccessRepository::profile_of_library(state.db.pool(), library_id).await?;

    if owner != Some(profil.id) {
        return Err(not_found());
    }

    Ok(())
}

/// Vérifie qu'un élément rattaché à `library` est au profil, et le rend.
async fn ensure_owned(state: &AppState, profil: &ActiveProfil, library: Option<i64>) -> AppResult<i64> {
    let library_id = library.ok_or_else(not_found)?;
    ensure_library(state, profil, library_id).await?;
    Ok(library_id)
}

pub async fn ensure_album(state: &AppState, profil: &ActiveProfil, album_id: &str) -> AppResult<i64> {
    let library = LibraryAccessRepository::library_of_album(state.db.pool(), album_id).await?;
    ensure_owned(state, profil, library).await
}

/// Un artiste (lien de bibliothèque ou artiste global) de cette bibliothèque du profil.
pub async fn ensure_artist(state: &AppState, profil: &ActiveProfil, artist_id: &str, library_id: i64) -> AppResult<()> {
    ensure_library(state, profil, library_id).await?;

    if !LibraryAccessRepository::artist_in_library(state.db.pool(), artist_id, library_id).await? {
        return Err(not_found());
    }

    Ok(())
}

pub async fn ensure_track(state: &AppState, profil: &ActiveProfil, track_id: &str) -> AppResult<i64> {
    let library = LibraryAccessRepository::library_of_track(state.db.pool(), track_id).await?;
    ensure_owned(state, profil, library).await
}

pub async fn ensure_dir(state: &AppState, profil: &ActiveProfil, dir_id: &str) -> AppResult<i64> {
    let library = LibraryAccessRepository::library_of_dir(state.db.pool(), dir_id).await?;
    ensure_owned(state, profil, library).await
}

/// Un fichier de bibliothèque (chemin exact) du profil actif.
pub async fn ensure_path(state: &AppState, profil: &ActiveProfil, path: &str) -> AppResult<()> {
    if !LibraryAccessRepository::path_in_profile(state.db.pool(), path, profil.id).await? {
        return Err(not_found());
    }

    Ok(())
}

/// Une playlist du profil actif.
pub async fn ensure_playlist(state: &AppState, profil: &ActiveProfil, playlist_id: i64) -> AppResult<()> {
    if LibraryAccessRepository::profile_of_playlist(state.db.pool(), playlist_id).await? != Some(profil.id) {
        return Err(not_found());
    }
    Ok(())
}

/// Un élément d'une playlist du profil actif.
pub async fn ensure_playlist_item(state: &AppState, profil: &ActiveProfil, item_id: i64) -> AppResult<()> {
    if LibraryAccessRepository::profile_of_playlist_item(state.db.pool(), item_id).await? != Some(profil.id) {
        return Err(not_found());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestServer;

    /// Deux comptes, un profil chacun ; la bibliothèque, l'album, le morceau, le dossier
    /// et la playlist appartiennent au profil de David.
    struct World {
        server: TestServer,
        david: ActiveProfil,
        alice: ActiveProfil,
        library: i64,
        playlist: i64,
        item: i64,
    }

    async fn world() -> World {
        let server = TestServer::with_admin().await;
        server.add_user("user-2", "alice", "alice@exemple.com", None).await;
        let david = ActiveProfil { id: server.add_profil("user-1", "David").await, user_id: "user-1".into() };
        let alice = ActiveProfil { id: server.add_profil("user-2", "Alice").await, user_id: "user-2".into() };
        let pool = server.state.db.pool();

        let library: i64 = sqlx::query_scalar("INSERT INTO library (profil_id, name) VALUES (?, 'Musique') RETURNING id")
            .bind(david.id)
            .fetch_one(pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO artists (id, name, name_normalized, sort_name) VALUES ('artist-1', 'Artiste', 'artiste', 'artiste')")
            .execute(pool)
            .await
            .unwrap();
        for sql in [
            "INSERT INTO library_dirs (id, library_id, path, name) VALUES ('dir-1', ?, '/musique', 'musique')",
            "INSERT INTO library_files (id, library_id, path, filename) VALUES ('file-1', ?, '/musique/a.flac', 'a.flac')",
            "INSERT INTO library_albums (id, library_id, artist_id, title, title_normalized) VALUES ('album-1', ?, 'artist-1', 'Album', 'album')",
            "INSERT INTO library_tracks (id, library_id, file_id, title, title_normalized) VALUES ('track-1', ?, 'file-1', 'A', 'a')",
        ] {
            sqlx::query(sql).bind(library).execute(pool).await.unwrap();
        }
        let playlist: i64 = sqlx::query_scalar("INSERT INTO playlists (profil_id, name) VALUES (?, 'Favoris') RETURNING id")
            .bind(david.id)
            .fetch_one(pool)
            .await
            .unwrap();
        let item: i64 = sqlx::query_scalar("INSERT INTO playlist_items (playlist_id, library_track_id) VALUES (?, 'track-1') RETURNING id")
            .bind(playlist)
            .fetch_one(pool)
            .await
            .unwrap();

        World { server, david, alice, library, playlist, item }
    }

    fn hidden<T>(result: AppResult<T>) -> bool {
        matches!(result, Err(AppError::NotFound(_)))
    }

    #[tokio::test]
    async fn the_owner_profile_reaches_its_items() {
        let w = world().await;
        let (state, me) = (&w.server.state, &w.david);

        ensure_library(state, me, w.library).await.unwrap();
        assert_eq!(ensure_album(state, me, "album-1").await.unwrap(), w.library);
        assert_eq!(ensure_track(state, me, "track-1").await.unwrap(), w.library);
        assert_eq!(ensure_dir(state, me, "dir-1").await.unwrap(), w.library);
        ensure_path(state, me, "/musique/a.flac").await.unwrap();
        ensure_playlist(state, me, w.playlist).await.unwrap();
        ensure_playlist_item(state, me, w.item).await.unwrap();

        w.server.cleanup().await;
    }

    #[tokio::test]
    async fn another_profile_gets_404_as_if_nothing_existed() {
        let w = world().await;
        let (state, other) = (&w.server.state, &w.alice);

        assert!(hidden(ensure_library(state, other, w.library).await));
        assert!(hidden(ensure_album(state, other, "album-1").await));
        assert!(hidden(ensure_track(state, other, "track-1").await));
        assert!(hidden(ensure_dir(state, other, "dir-1").await));
        assert!(hidden(ensure_path(state, other, "/musique/a.flac").await));
        assert!(hidden(ensure_playlist(state, other, w.playlist).await));
        assert!(hidden(ensure_playlist_item(state, other, w.item).await));

        // Inexistant : la même réponse.
        assert!(hidden(ensure_track(state, &w.david, "track-inconnue").await));
        assert!(hidden(ensure_library(state, &w.david, 999).await));

        w.server.cleanup().await;
    }
}
