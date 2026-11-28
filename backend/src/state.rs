use simplelog::{debug, info, warn};
use sqlx::SqlitePool;

#[derive(Clone)]
pub struct AppState {
    pub pool: SqlitePool,

    /// Code d'installation (modèle Jenkins) : généré au démarrage tant que
    /// le serveur n'est pas installé, affiché dans la console. Exigé par
    /// tous les endpoints du wizard — seul qui a accès à la machine ou à
    /// ses logs peut installer. `None` une fois le serveur installé.
    pub install_token: Option<String>,
}


impl AppState {
    pub async fn new(database_url: &str) -> Result<Self, sqlx::Error> {
        
        let pool: sqlx::Pool<sqlx::Sqlite> = SqlitePool::connect(database_url).await?;

        sqlx::query("PRAGMA journal_mode = WAL").execute(&pool).await?;
        sqlx::query("PRAGMA synchronous = NORMAL").execute(&pool).await?;
        sqlx::query("PRAGMA cache_size = -64000").execute(&pool).await?;
        sqlx::query("PRAGMA temp_store = MEMORY").execute(&pool).await?;

        debug!("PRAGMAs SQLite configurés (WAL + NORMAL + 64MB cache)");

        // ═══════════════════════════════════════════════════════════════
        // Migrations — Création/mise à jour du schéma
        // ═══════════════════════════════════════════════════════════════
        sqlx::migrate!("./SQL/")
                .run(&pool)
                .await
                .expect("Erreur fatale lors de l'exécution des migrations SQLX !");

        info!("✅ Migrations terminées avec succès !");

        // ═══════════════════════════════════════════════════════════════
        // INDEX — Accélérer les requêtes fréquentes
        // ═══════════════════════════════════════════════════════════════

       let indexes = [
            // library_tracks : la table la plus requêtée
            // WHERE library_id = ? → utilisé dans TOUTES les pages
            "CREATE INDEX IF NOT EXISTS idx_lt_library_id ON library_tracks(library_id)",
            // WHERE file_id = ? → utilisé pour le skip unchanged à l'import
            "CREATE INDEX IF NOT EXISTS idx_lt_file_id ON library_tracks(file_id)",
            // WHERE cache_id = ? → JOIN avec library_cache
            "CREATE INDEX IF NOT EXISTS idx_lt_cache_id ON library_tracks(cache_id)",
            // WHERE library_id + ORDER BY play_count → page stats top écoutés
            "CREATE INDEX IF NOT EXISTS idx_lt_play_count ON library_tracks(library_id, play_count DESC)",

            // library_albums : WHERE library_id = ?
            "CREATE INDEX IF NOT EXISTS idx_la_library_id ON library_albums(library_id)",
            // library_albums : WHERE artist_id = ? → page artiste (albums de l'artiste)
            "CREATE INDEX IF NOT EXISTS idx_la_artist_id ON library_albums(artist_id)",
            // library_albums : genre lookup → artistes similaires
            "CREATE INDEX IF NOT EXISTS idx_la_genre ON library_albums(library_id, genre)",

            // library_tracks : WHERE artist_id = ? → page artiste (tracks)
            "CREATE INDEX IF NOT EXISTS idx_lt_artist_id ON library_tracks(artist_id)",
            // library_tracks : WHERE library_album_id = ? → page album
            "CREATE INDEX IF NOT EXISTS idx_lt_album_id ON library_tracks(library_album_id)",

            // library_artists : WHERE library_id = ?
            "CREATE INDEX IF NOT EXISTS idx_lart_library_id ON library_artists(library_id)",
            // library_artists : WHERE artist_id = ? → recherche, page artiste
            "CREATE INDEX IF NOT EXISTS idx_lart_artist_id ON library_artists(artist_id)",

            // library_track_artists : la table de liaison artiste ↔ track
            // C'est une table N:N, les JOINs dessus sont fréquents
            "CREATE INDEX IF NOT EXISTS idx_lta_library_track ON library_track_artists(library_track_id)",
            "CREATE INDEX IF NOT EXISTS idx_lta_artist ON library_track_artists(artist_id)",
            "CREATE INDEX IF NOT EXISTS idx_lta_library ON library_track_artists(library_id)",

            // library_files : WHERE path = ? → vérification d'existence à l'import
            "CREATE INDEX IF NOT EXISTS idx_lf_path ON library_files(path)",

            // library_cache : WHERE genre → page genres
            "CREATE INDEX IF NOT EXISTS idx_lc_genre ON library_cache(genre)",

            // recent_files : ORDER BY last_played_at → récents
            "CREATE INDEX IF NOT EXISTS idx_rf_last_played ON recent_files(last_played_at DESC)",
        ];

        for idx in &indexes {
            if let Err(e) = sqlx::query(*idx).execute(&pool).await {
                warn!("Index creation warning: {}", e);
            }
        }

        debug!("Index SQLite créés/vérifiés");

        Ok(Self {
            pool,
            install_token: None,
            //dlna_server: Arc::new(Mutex::new(None)),
            //batch: Arc::new(BatchRegistry::default()),
        })
    }
}