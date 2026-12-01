//! À quelle bibliothèque appartient un élément ? Le serveur a plusieurs
//! comptes et profils : avant de servir un album, un morceau ou un dossier,
//! on vérifie qu'il est dans une bibliothèque du profil qui le demande.

pub struct LibraryAccessRepository;

impl LibraryAccessRepository {

    /// Le profil propriétaire d'une bibliothèque.
    pub async fn profile_of_library<'e, E>(exec: E, library_id: i64) -> Result<Option<i64>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar("SELECT profil_id FROM library WHERE id = ?")
            .bind(library_id)
            .fetch_optional(exec)
            .await
    }

    pub async fn library_of_album<'e, E>(exec: E, album_id: &str) -> Result<Option<i64>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar("SELECT library_id FROM library_albums WHERE id = ?")
            .bind(album_id)
            .fetch_optional(exec)
            .await
    }

    /// L'artiste (lien de bibliothèque ou artiste global) est-il dans cette bibliothèque ?
    pub async fn artist_in_library<'e, E>(exec: E, artist_id: &str, library_id: i64) -> Result<bool, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM library_artists WHERE library_id = ?2 AND (id = ?1 OR artist_id = ?1))",
        )
        .bind(artist_id)
        .bind(library_id)
        .fetch_one(exec)
        .await
    }

    pub async fn library_of_track<'e, E>(exec: E, track_id: &str) -> Result<Option<i64>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar("SELECT library_id FROM library_tracks WHERE id = ?")
            .bind(track_id)
            .fetch_optional(exec)
            .await
    }

    pub async fn library_of_dir<'e, E>(exec: E, dir_id: &str) -> Result<Option<i64>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar("SELECT library_id FROM library_dirs WHERE id = ?")
            .bind(dir_id)
            .fetch_optional(exec)
            .await
    }

    /// Un fichier (chemin exact) est-il dans une bibliothèque de ce profil ?
    pub async fn path_in_profile<'e, E>(exec: E, path: &str, profile_id: i64) -> Result<bool, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar(
            r#"
            SELECT EXISTS(
                SELECT 1
                FROM library_files lf
                JOIN library l ON l.id = lf.library_id
                WHERE lf.path = ? AND l.profil_id = ? AND COALESCE(lf.status, '') <> 'ignored'
            )
            "#,
        )
        .bind(path)
        .bind(profile_id)
        .fetch_one(exec)
        .await
    }

    /// Le fichier d'un morceau, s'il est dans une bibliothèque d'un profil de ce
    /// compte (le lecteur audio du navigateur n'envoie pas le profil actif).
    pub async fn track_path_for_user<'e, E>(exec: E, track_id: &str, user_id: &str) -> Result<Option<String>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar(
            r#"
            SELECT lf.path
            FROM library_tracks lt
            JOIN library_files lf ON lf.id = lt.file_id
            JOIN library l ON l.id = lt.library_id
            JOIN profil p ON p.id = l.profil_id
            WHERE lt.id = ? AND p.user_id = ?
            "#,
        )
        .bind(track_id)
        .bind(user_id)
        .fetch_optional(exec)
        .await
    }

    /// Le profil propriétaire d'une playlist.
    pub async fn profile_of_playlist<'e, E>(exec: E, playlist_id: i64) -> Result<Option<i64>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar("SELECT profil_id FROM playlists WHERE id = ?")
            .bind(playlist_id)
            .fetch_optional(exec)
            .await
    }

    /// Le profil propriétaire de la playlist d'un élément de playlist.
    pub async fn profile_of_playlist_item<'e, E>(exec: E, item_id: i64) -> Result<Option<i64>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar(
            "SELECT p.profil_id FROM playlist_items pi JOIN playlists p ON p.id = pi.playlist_id WHERE pi.id = ?",
        )
        .bind(item_id)
        .fetch_optional(exec)
        .await
    }

    /// Le profil abonné à un podcast.
    pub async fn profile_of_podcast<'e, E>(exec: E, podcast_id: i64) -> Result<Option<i64>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar("SELECT profil_id FROM podcasts WHERE id = ?")
            .bind(podcast_id)
            .fetch_optional(exec)
            .await
    }

    /// Le profil abonné au podcast d'un épisode.
    pub async fn profile_of_episode<'e, E>(exec: E, episode_id: i64) -> Result<Option<i64>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar("SELECT p.profil_id FROM podcast_episodes e JOIN podcasts p ON p.id = e.podcast_id WHERE e.id = ?")
            .bind(episode_id)
            .fetch_optional(exec)
            .await
    }

    /// Le profil d'une radio favorite.
    pub async fn profile_of_radio<'e, E>(exec: E, radio_id: i64) -> Result<Option<i64>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar("SELECT profil_id FROM radio_stations WHERE id = ?")
            .bind(radio_id)
            .fetch_optional(exec)
            .await
    }
}
