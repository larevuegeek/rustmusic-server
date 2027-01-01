use karbon::db::DbPool;
use tracing::{debug, info, warn};

/// Réglages SQLite de chaque connexion, passés à Karbon (`App::db_init_sql`) : exécutés
/// une fois sur le pool, ils n'atteindraient qu'une de ses connexions, les autres restant
/// en `synchronous = FULL` (un fsync par écriture) avec 2 Mo de cache.
/// - WAL : lectures pendant les écritures (le scan) ; mémorisé dans le fichier de la base ;
/// - NORMAL : sûr en WAL, synchronisé aux points de contrôle seulement ;
/// - base lue par mmap (1 Gio d'adresses, pas de mémoire) : les pages viennent du cache
///   disque du système, partagé entre les connexions et rendu quand il manque de mémoire.
///   Le cache de pages est propre à chaque connexion : à 64 Mo, dix connexions gardaient
///   chacune leur copie de la base (plus de 600 Mo sur un NAS pour une base de 70 Mo) ;
/// - 8 Mo de cache par connexion, pour les écritures (le scan) ;
/// - tables temporaires en mémoire.
pub const CONNECTION_PRAGMAS: [&str; 5] = [
    "PRAGMA journal_mode = WAL",
    "PRAGMA synchronous = NORMAL",
    "PRAGMA mmap_size = 1073741824",
    "PRAGMA cache_size = -8000",
    "PRAGMA temp_store = MEMORY",
];

/// Prépare la base au démarrage : migrations, index. Les PRAGMA sont posés sur chaque
/// connexion par Karbon (`CONNECTION_PRAGMAS`).
pub async fn prepare_database(pool: &DbPool) -> anyhow::Result<()> {

    // ═══════════════════════════════════════════════════════════════
    // Migrations — Création/mise à jour du schéma
    // ═══════════════════════════════════════════════════════════════
    sqlx::migrate!("./SQL/").run(pool).await?;

    info!("✅ Migrations terminées avec succès !");

    create_indexes(pool).await;

    Ok(())
}

/// Accélère les requêtes fréquentes. Ces index n'ont pas à être dans une migration : elle
/// échouerait sur une base où ils existent déjà.
async fn create_indexes(pool: &DbPool) {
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

        // playlist_items : WHERE library_track_id = ? → retrait d'une piste (cascade), réaffectation d'un fichier déplacé
        "CREATE INDEX IF NOT EXISTS idx_pi_library_track ON playlist_items(library_track_id)",

        // recent_files : ORDER BY last_played_at → récents
        "CREATE INDEX IF NOT EXISTS idx_rf_last_played ON recent_files(last_played_at DESC)",
    ];

    for idx in &indexes {
        if let Err(e) = sqlx::query(*idx).execute(pool).await {
            warn!("Index creation warning: {}", e);
        }
    }

    debug!("Index SQLite créés/vérifiés");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une installation peut s'être arrêtée à n'importe quelle migration, ses index déjà créés.
    #[tokio::test]
    async fn a_database_of_any_earlier_version_is_upgraded() {
        let migrator = sqlx::migrate!("./SQL/");
        for migration in migrator.iter() {
            let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
            migrator.run_to(migration.version, &pool).await.unwrap();
            create_indexes(&pool).await;
            prepare_database(&pool).await.unwrap_or_else(|e| panic!("depuis la version {} : {e}", migration.version));
        }
    }
}
