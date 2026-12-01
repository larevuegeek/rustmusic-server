//! Cache des conversions : un morceau converti pour le téléchargement (DSD → FLAC, piste
//! d'image SACD, AAC…) est écrit une fois en entier dans le dossier du cache, puis servi
//! comme un fichier ordinaire (`Content-Length`, reprise par `Range`). La lecture en
//! streaming garde la conversion au fil de l'eau, mais prend le fichier du cache s'il existe.
//!
//! - Une entrée = un fichier `<clé>.<flac|wav|aac>` + une ligne de `transcode_cache` ; au
//!   démarrage, l'index et le dossier sont remis d'accord (fichiers et lignes orphelins,
//!   conversions interrompues `.part`).
//! - Taille maximale (10 Gio par défaut, 0 = cache coupé) : après chaque ajout et au
//!   démarrage, les moins récemment servis partent. Un fichier plus gros que la limite est
//!   servi puis effacé.
//! - Deux demandes de la même conversion la partagent (une seule conversion).

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, RwLock};

use karbon_audio::library::TrackRef;
use sqlx::SqlitePool;

use super::cache_key::{CacheFileName, CacheVariant, OutputFormat, file_name, parse_file_name, part_name};
use super::conversion_limit::{WAIT, default_limit, limiter};
use super::converter::convert_to_file;
use super::single_flight::SingleFlight;
use crate::app::platform::paths::app_data_dir;
use crate::entity::transcode::transcode_cache_entry::{TranscodeCacheEntry, TranscodeCacheFile};
use crate::repository::settings::SettingsRepository;
use crate::repository::transcode::TranscodeCacheRepository;
use crate::repository::transcode::transcode_cache_repository::NewCacheRow;

/// Réglage : dossier du cache (vide = celui par défaut).
pub const DIR_KEY: &str = "transcode_cache.dir";
/// Réglage : taille maximale en octets (0 = cache coupé).
pub const MAX_BYTES_KEY: &str = "transcode_cache.max_bytes";
/// Réglage : conversions simultanées au plus (flux et cache).
pub const MAX_PARALLEL_KEY: &str = "transcode.max_parallel";

/// Taille maximale par défaut : 10 Gio.
pub const DEFAULT_MAX_BYTES: u64 = 10 * 1024 * 1024 * 1024;

/// Dossier par défaut, dans le dossier de données du serveur.
pub fn default_dir() -> PathBuf {
    app_data_dir().join("transcode-cache")
}

/// Réglages du cache et des conversions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheSettings {
    /// Dossier choisi par l'administrateur ; `None` : [`default_dir`].
    pub dir: Option<PathBuf>,
    pub max_bytes: u64,
    pub max_parallel: usize,
}

impl Default for CacheSettings {
    fn default() -> Self {
        Self { dir: None, max_bytes: DEFAULT_MAX_BYTES, max_parallel: default_limit() }
    }
}

impl CacheSettings {
    pub fn effective_dir(&self) -> PathBuf {
        self.dir.clone().unwrap_or_else(default_dir)
    }
}

/// Les réglages enregistrés (valeurs par défaut pour ce qui manque ou ne se lit pas).
pub async fn load_settings(pool: &SqlitePool) -> CacheSettings {
    let read = |key: &'static str| async move { SettingsRepository::get(pool, key).await.ok().flatten().filter(|v| !v.trim().is_empty()) };
    let defaults = CacheSettings::default();
    CacheSettings {
        dir: read(DIR_KEY).await.map(|dir| PathBuf::from(dir.trim())),
        max_bytes: read(MAX_BYTES_KEY).await.and_then(|v| v.trim().parse().ok()).unwrap_or(defaults.max_bytes),
        max_parallel: read(MAX_PARALLEL_KEY).await.and_then(|v| v.trim().parse().ok()).filter(|n| *n >= 1).unwrap_or(defaults.max_parallel),
    }
}

/// Enregistre les réglages (déjà validés).
pub async fn save_settings(pool: &SqlitePool, settings: &CacheSettings) -> Result<(), sqlx::Error> {
    let dir = settings.dir.as_ref().map(|d| d.display().to_string()).unwrap_or_default();
    SettingsRepository::set(pool, DIR_KEY, &dir).await?;
    SettingsRepository::set(pool, MAX_BYTES_KEY, &settings.max_bytes.to_string()).await?;
    SettingsRepository::set(pool, MAX_PARALLEL_KEY, &settings.max_parallel.to_string()).await?;
    Ok(())
}

/// D'où vient un fichier servi (en-tête `X-Transcode-Cache`, pour le diagnostic).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheOrigin {
    /// Déjà dans le cache.
    Hit,
    /// Converti à l'instant et gardé.
    Stored,
    /// Converti à l'instant, trop gros (ou cache plein d'autres choses) : effacé après envoi.
    Temporary,
}

impl CacheOrigin {
    pub fn header(self) -> &'static str {
        match self {
            Self::Hit => "hit",
            Self::Stored => "stored",
            Self::Temporary => "temporary",
        }
    }
}

/// Fichier converti hors du cache : effacé quand plus personne ne le sert.
#[derive(Debug)]
pub struct TemporaryFile(PathBuf);

impl Drop for TemporaryFile {
    fn drop(&mut self) {
        if let Err(e) = std::fs::remove_file(&self.0)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!("Fichier converti temporaire non effacé ({}) : {e}", self.0.display());
        }
    }
}

/// Un fichier converti prêt à servir.
#[derive(Debug, Clone)]
pub struct CachedFile {
    pub path: PathBuf,
    pub format: OutputFormat,
    pub origin: CacheOrigin,
    /// Tenu par la réponse tant qu'elle envoie un fichier temporaire.
    pub keep: Option<Arc<TemporaryFile>>,
}

/// Échec d'une conversion vers le cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FillError {
    /// Plus de place pour convertir (limite des conversions simultanées).
    Busy,
    /// Lecture, conversion ou écriture impossible (détail dans les logs).
    Failed,
}

/// Ce que la remise en ordre a retiré.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ReconcilePlan {
    /// Fichiers du dossier à effacer (noms).
    pub files: Vec<String>,
    /// Lignes d'index sans fichier (clés).
    pub rows: Vec<String>,
}

/// Remise en ordre de l'index et du dossier : un fichier n'est gardé que si une ligne
/// lui correspond (même clé, même format, même taille), une ligne que si son fichier
/// est là. Les `.part` (conversions interrompues) partent ; les fichiers qui ne sont
/// pas du cache ne sont jamais touchés.
pub fn reconcile_plan(rows: &[TranscodeCacheFile], files: &[(String, u64)]) -> ReconcilePlan {
    let mut plan = ReconcilePlan::default();
    let mut matched: std::collections::HashSet<&str> = std::collections::HashSet::new();

    for (name, size) in files {
        match parse_file_name(name) {
            Some(CacheFileName::Part) => plan.files.push(name.clone()),
            Some(CacheFileName::Entry { key, format }) => {
                let row = rows.iter().find(|row| row.key == key);
                match row {
                    Some(row) if row.format == format.extension() && row.size == *size as i64 => {
                        matched.insert(row.key.as_str());
                    }
                    _ => plan.files.push(name.clone()),
                }
            }
            None => {}
        }
    }

    plan.rows = rows.iter().filter(|row| !matched.contains(row.key.as_str())).map(|row| row.key.clone()).collect();
    plan
}

/// Les entrées à évincer, prises dans l'ordre donné (le moins récemment servi d'abord),
/// jusqu'à repasser sous `max_bytes`.
pub fn evictions(lru: &[TranscodeCacheFile], total: u64, max_bytes: u64) -> Vec<&TranscodeCacheFile> {
    let mut total = total;
    let mut evicted = Vec::new();
    for entry in lru {
        if total <= max_bytes {
            break;
        }
        total = total.saturating_sub(entry.size.max(0) as u64);
        evicted.push(entry);
    }
    evicted
}

struct Location {
    dir: PathBuf,
    max_bytes: u64,
}

pub struct TranscodeCache {
    pool: SqlitePool,
    location: RwLock<Location>,
    flights: SingleFlight<Result<CachedFile, FillError>>,
    /// Une opération d'ensemble à la fois (purge, ménage, changement de dossier, ajout).
    maintenance: tokio::sync::Mutex<()>,
}

static CACHE: OnceLock<Arc<TranscodeCache>> = OnceLock::new();

/// Le cache du serveur, une fois démarré.
pub fn global() -> Option<Arc<TranscodeCache>> {
    CACHE.get().cloned()
}

/// Démarrage : réglages, limite des conversions, dossier, remise en ordre et purge.
pub async fn init(pool: SqlitePool) {
    let settings = load_settings(&pool).await;
    limiter().set_limit(settings.max_parallel);
    let cache = Arc::new(TranscodeCache::new(pool, settings.effective_dir(), settings.max_bytes));
    match cache.prepare().await {
        Ok(plan) if !plan.files.is_empty() || !plan.rows.is_empty() => {
            tracing::info!("Cache des conversions remis en ordre : {} fichier(s) et {} ligne(s) orphelins retirés", plan.files.len(), plan.rows.len());
        }
        Ok(_) => {}
        Err(e) => tracing::warn!("Cache des conversions ({}) : {e}", cache.dir().display()),
    }
    // Initialisé une fois au lancement : un second appel est ignoré.
    let _ = CACHE.set(cache);
}

/// Taille d'un fichier, `None` s'il n'existe pas.
fn file_size(path: &Path) -> Option<u64> {
    std::fs::metadata(path).ok().filter(|m| m.is_file()).map(|m| m.len())
}

/// Efface un fichier ; absent, c'est déjà fait.
fn remove_file(path: &Path) {
    if let Err(e) = std::fs::remove_file(path)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!("Fichier du cache non effacé ({}) : {e}", path.display());
    }
}

/// Les fichiers d'un dossier (nom, taille).
fn list_files(dir: &Path) -> std::io::Result<Vec<(String, u64)>> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_file() {
            files.push((entry.file_name().to_string_lossy().into_owned(), meta.len()));
        }
    }
    Ok(files)
}

impl TranscodeCache {
    pub fn new(pool: SqlitePool, dir: PathBuf, max_bytes: u64) -> Self {
        Self {
            pool,
            location: RwLock::new(Location { dir, max_bytes }),
            flights: SingleFlight::default(),
            maintenance: tokio::sync::Mutex::new(()),
        }
    }

    fn read(&self) -> std::sync::RwLockReadGuard<'_, Location> {
        self.location.read().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn write(&self) -> std::sync::RwLockWriteGuard<'_, Location> {
        self.location.write().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn dir(&self) -> PathBuf {
        self.read().dir.clone()
    }

    pub fn max_bytes(&self) -> u64 {
        self.read().max_bytes
    }

    /// Cache coupé (taille maximale nulle) : les téléchargements convertis repartent au fil de l'eau.
    pub fn enabled(&self) -> bool {
        self.max_bytes() > 0
    }

    /// Dossier créé, index et fichiers remis d'accord, taille ramenée sous la limite.
    pub async fn prepare(&self) -> Result<ReconcilePlan, String> {
        let _guard = self.maintenance.lock().await;
        let dir = self.dir();
        std::fs::create_dir_all(&dir).map_err(|e| format!("dossier impossible à créer : {e}"))?;
        let plan = self.reconcile_locked(&dir).await?;
        self.purge_locked().await.map_err(|e| e.to_string())?;
        Ok(plan)
    }

    async fn reconcile_locked(&self, dir: &Path) -> Result<ReconcilePlan, String> {
        let rows = TranscodeCacheRepository::least_recently_used(&self.pool).await.map_err(|e| e.to_string())?;
        let listed = {
            let dir = dir.to_path_buf();
            tokio::task::spawn_blocking(move || list_files(&dir)).await.map_err(|e| e.to_string())?
        };
        // Dossier illisible (disque débranché) : on ne vide pas l'index pour autant.
        let files = listed.map_err(|e| format!("dossier illisible : {e}"))?;
        let plan = reconcile_plan(&rows, &files);

        for name in &plan.files {
            remove_file(&dir.join(name));
        }
        for key in &plan.rows {
            TranscodeCacheRepository::delete(&self.pool, key).await.map_err(|e| e.to_string())?;
        }
        Ok(plan)
    }

    /// Ramène le cache sous sa taille maximale.
    #[cfg(test)]
    pub async fn purge(&self) -> Result<usize, sqlx::Error> {
        let _guard = self.maintenance.lock().await;
        self.purge_locked().await
    }

    async fn purge_locked(&self) -> Result<usize, sqlx::Error> {
        let (dir, max_bytes) = {
            let location = self.read();
            (location.dir.clone(), location.max_bytes)
        };
        let (total, _) = TranscodeCacheRepository::usage(&self.pool).await?;
        if total <= max_bytes {
            return Ok(0);
        }
        let lru = TranscodeCacheRepository::least_recently_used(&self.pool).await?;
        let evicted = evictions(&lru, total, max_bytes);
        for entry in &evicted {
            if let Some(format) = OutputFormat::from_extension(&entry.format) {
                remove_file(&dir.join(file_name(&entry.key, format)));
            }
            TranscodeCacheRepository::delete(&self.pool, &entry.key).await?;
        }
        Ok(evicted.len())
    }

    /// Le fichier d'une conversion, s'il est dans le cache (compté comme servi). Une ligne
    /// dont le fichier a disparu ou changé de taille est retirée.
    pub async fn lookup(&self, variant: &CacheVariant) -> Option<CachedFile> {
        if !self.enabled() {
            return None;
        }
        let key = variant.key();
        let row = match TranscodeCacheRepository::find(&self.pool, &key).await {
            Ok(row) => row?,
            Err(e) => {
                tracing::warn!("Index du cache des conversions illisible : {e}");
                return None;
            }
        };
        if row.format != variant.format.extension() {
            return None;
        }
        let path = self.dir().join(file_name(&key, variant.format));
        let on_disk = {
            let path = path.clone();
            tokio::task::spawn_blocking(move || file_size(&path)).await.ok().flatten()
        };
        if on_disk != Some(row.size.max(0) as u64) {
            remove_file(&path);
            if let Err(e) = TranscodeCacheRepository::delete(&self.pool, &key).await {
                tracing::warn!("Cache de conversion : entrée {key} sans fichier non retirée de l'index : {e}");
            }
            return None;
        }
        if let Err(e) = TranscodeCacheRepository::touch(&self.pool, &key).await {
            tracing::warn!("Cache des conversions : usage non noté ({e})");
        }
        Some(CachedFile { path, format: variant.format, origin: CacheOrigin::Hit, keep: None })
    }

    /// Le fichier converti : celui du cache, sinon converti maintenant (une seule fois pour
    /// toutes les demandes simultanées), gardé si la place le permet.
    pub async fn fetch(self: &Arc<Self>, variant: CacheVariant, track: TrackRef, track_id: Option<String>) -> Result<CachedFile, FillError> {
        if let Some(hit) = self.lookup(&variant).await {
            return Ok(hit);
        }
        let cache = self.clone();
        let key = variant.key();
        self.flights
            .run(&key, move || async move { cache.fill(variant, track, track_id).await })
            .await
            .unwrap_or(Err(FillError::Failed))
    }

    async fn fill(&self, variant: CacheVariant, track: TrackRef, track_id: Option<String>) -> Result<CachedFile, FillError> {
        // Une conversion vient peut-être de finir juste avant celle-ci.
        if let Some(hit) = self.lookup(&variant).await {
            return Ok(hit);
        }
        let permit = limiter().acquire(WAIT).await.ok_or(FillError::Busy)?;

        let dir = self.dir();
        let key = variant.key();
        let part = dir.join(part_name(&key, variant.format));
        let converted = {
            let (dir, part, variant) = (dir.clone(), part.clone(), variant.clone());
            tokio::task::spawn_blocking(move || {
                let _permit = permit;
                std::fs::create_dir_all(&dir)?;
                convert_to_file(&track, &variant, &part)
            })
            .await
        };
        let size = match converted {
            Ok(Ok(size)) => size,
            Ok(Err(e)) => {
                tracing::error!("Conversion de {} impossible : {e}", variant.library_path);
                remove_file(&part);
                return Err(FillError::Failed);
            }
            Err(e) => {
                tracing::error!("Conversion de {} interrompue : {e}", variant.library_path);
                remove_file(&part);
                return Err(FillError::Failed);
            }
        };

        Ok(self.store(&variant, track_id.as_deref(), &dir, part, size).await)
    }

    /// Range un fichier tout juste converti, ou le sert en fichier temporaire s'il n'a pas
    /// sa place (cache coupé, plus gros que la limite, dossier changé entre-temps).
    async fn store(&self, variant: &CacheVariant, track_id: Option<&str>, dir: &Path, part: PathBuf, size: u64) -> CachedFile {
        let temporary = |part: PathBuf| CachedFile {
            path: part.clone(),
            format: variant.format,
            origin: CacheOrigin::Temporary,
            keep: Some(Arc::new(TemporaryFile(part))),
        };

        let _guard = self.maintenance.lock().await;
        let (current_dir, max_bytes) = {
            let location = self.read();
            (location.dir.clone(), location.max_bytes)
        };
        if max_bytes == 0 || size > max_bytes || current_dir != dir {
            return temporary(part);
        }

        let key = variant.key();
        let target = dir.join(file_name(&key, variant.format));
        if let Err(e) = std::fs::rename(&part, &target) {
            tracing::warn!("Fichier converti non rangé dans le cache ({}) : {e}", target.display());
            return temporary(part);
        }
        let row = NewCacheRow {
            key: &key,
            track_id,
            source_path: &variant.library_path,
            format: variant.format.extension(),
            bitrate: variant.bitrate,
            size,
        };
        if let Err(e) = TranscodeCacheRepository::insert(&self.pool, &row).await {
            tracing::warn!("Fichier converti non indexé : {e}");
            return match std::fs::rename(&target, &part) {
                Ok(()) => temporary(part),
                Err(_) => temporary(target),
            };
        }
        if let Err(e) = self.purge_locked().await {
            tracing::warn!("Purge du cache des conversions impossible : {e}");
        }
        CachedFile { path: target, format: variant.format, origin: CacheOrigin::Stored, keep: None }
    }

    /// Retire une entrée ; `false` si elle n'existait pas.
    pub async fn remove(&self, key: &str) -> Result<bool, sqlx::Error> {
        let _guard = self.maintenance.lock().await;
        let Some(row) = TranscodeCacheRepository::find(&self.pool, key).await? else {
            return Ok(false);
        };
        if let Some(format) = OutputFormat::from_extension(&row.format) {
            remove_file(&self.dir().join(file_name(key, format)));
        }
        TranscodeCacheRepository::delete(&self.pool, key).await
    }

    /// Vide le cache : toutes les entrées, et les fichiers du cache restés sans ligne.
    /// Les conversions en cours (`.part`) vont au bout.
    pub async fn clear(&self) -> Result<(), String> {
        let _guard = self.maintenance.lock().await;
        let dir = self.dir();
        Self::remove_entry_files(&dir).await;
        TranscodeCacheRepository::delete_all(&self.pool).await.map_err(|e| e.to_string())
    }

    /// Efface les fichiers d'entrées d'un dossier (jamais les autres).
    async fn remove_entry_files(dir: &Path) {
        let dir = dir.to_path_buf();
        // Effacement de confort : seule la panique du fil est perdue ici.
        let _ = tokio::task::spawn_blocking(move || {
            for (name, _) in list_files(&dir).unwrap_or_default() {
                if matches!(parse_file_name(&name), Some(CacheFileName::Entry { .. })) {
                    remove_file(&dir.join(name));
                }
            }
        })
        .await;
    }

    /// Applique de nouveaux réglages. Un autre dossier : l'index repart de zéro (les
    /// fichiers de l'ancien y restent, sauf si `delete_old`), le nouveau est remis en ordre.
    pub async fn apply(&self, settings: &CacheSettings, delete_old: bool) -> Result<(), String> {
        limiter().set_limit(settings.max_parallel);

        let _guard = self.maintenance.lock().await;
        let new_dir = settings.effective_dir();
        let old_dir = self.dir();
        if new_dir != old_dir {
            if delete_old {
                Self::remove_entry_files(&old_dir).await;
            }
            TranscodeCacheRepository::delete_all(&self.pool).await.map_err(|e| e.to_string())?;
            self.write().dir = new_dir.clone();
            std::fs::create_dir_all(&new_dir).map_err(|e| format!("dossier impossible à créer : {e}"))?;
            self.reconcile_locked(&new_dir).await?;
        }
        self.write().max_bytes = settings.max_bytes;
        self.purge_locked().await.map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Taille totale et nombre de fichiers.
    pub async fn usage(&self) -> Result<(u64, u64), sqlx::Error> {
        TranscodeCacheRepository::usage(&self.pool).await
    }

    /// Une page de la liste des fichiers, le plus récemment servi d'abord.
    pub async fn entries(&self, limit: u32, offset: u32) -> Result<Vec<TranscodeCacheEntry>, sqlx::Error> {
        TranscodeCacheRepository::page(&self.pool, limit, offset).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::transcode::cache_key::SourceStamp;
    use crate::service::transcode::converter::tests::write_test_wav;
    use crate::test_support::TestServer;

    fn row(key: &str, format: &str, size: i64) -> TranscodeCacheFile {
        TranscodeCacheFile { key: key.into(), format: format.into(), size }
    }

    fn key(n: u8) -> String {
        format!("{:032x}", n)
    }

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rustmusic-cache-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn lru_purge_takes_the_oldest_first() {
        let lru = vec![row(&key(1), "flac", 40), row(&key(2), "flac", 30), row(&key(3), "aac", 20)];
        let evicted: Vec<&str> = evictions(&lru, 90, 50).iter().map(|e| e.key.as_str()).collect();
        assert_eq!(evicted, [key(1).as_str()]);
        let evicted: Vec<&str> = evictions(&lru, 90, 15).iter().map(|e| e.key.as_str()).collect();
        assert_eq!(evicted.len(), 3);
        assert!(evictions(&lru, 90, 90).is_empty());
        assert_eq!(evictions(&lru, 90, 0).len(), 3);
    }

    #[test]
    fn reconciliation_keeps_only_matching_pairs() {
        let rows = vec![row(&key(1), "flac", 10), row(&key(2), "flac", 10), row(&key(3), "wav", 10), row(&key(4), "aac", 7)];
        let files = vec![
            (format!("{}.flac", key(1)), 10),       // en ordre
            (format!("{}.flac", key(2)), 9),        // tronqué
            (format!("{}.flac", key(3)), 10),       // mauvais format
            (format!("{}.aac", key(5)), 3),         // sans ligne
            (format!("{}.flac.abc123.part", key(6)), 1), // interrompu
            ("notes.txt".to_string(), 1),           // pas au cache
        ];
        let plan = reconcile_plan(&rows, &files);
        let mut deleted_files = plan.files.clone();
        deleted_files.sort();
        let mut expected = vec![format!("{}.flac", key(2)), format!("{}.flac", key(3)), format!("{}.aac", key(5)), format!("{}.flac.abc123.part", key(6))];
        expected.sort();
        assert_eq!(deleted_files, expected);
        assert_eq!(plan.rows, [key(2), key(3), key(4)]);
    }

    async fn insert(cache: &TranscodeCache, key: &str, size: u64) {
        let row = NewCacheRow { key, track_id: None, source_path: "/m/a.dsf", format: "flac", bitrate: None, size };
        TranscodeCacheRepository::insert(&cache.pool, &row).await.unwrap();
        std::fs::write(cache.dir().join(format!("{key}.flac")), vec![0u8; size as usize]).unwrap();
        // Des dates d'usage distinctes, dans l'ordre d'insertion.
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }

    #[tokio::test]
    async fn startup_reconciliation_cleans_the_folder_and_the_index() {
        let server = TestServer::empty().await;
        let dir = temp_dir();
        let cache = TranscodeCache::new(server.state.db.pool().clone(), dir.clone(), DEFAULT_MAX_BYTES);
        insert(&cache, &key(1), 10).await;
        insert(&cache, &key(2), 10).await;
        std::fs::remove_file(dir.join(format!("{}.flac", key(2)))).unwrap();
        std::fs::write(dir.join(format!("{}.wav", key(3))), b"orphelin").unwrap();
        std::fs::write(dir.join(format!("{}.flac.0a1b2c.part", key(4))), b"interrompu").unwrap();
        std::fs::write(dir.join("a-moi.txt"), b"pas au cache").unwrap();

        let plan = cache.prepare().await.unwrap();
        assert_eq!(plan.rows, [key(2)]);
        assert_eq!(plan.files.len(), 2);
        let mut left: Vec<String> = list_files(&dir).unwrap().into_iter().map(|(name, _)| name).collect();
        left.sort();
        assert_eq!(left, [format!("{}.flac", key(1)), "a-moi.txt".to_string()]);
        assert_eq!(cache.usage().await.unwrap(), (10, 1));

        std::fs::remove_dir_all(&dir).unwrap();
        server.cleanup().await;
    }

    #[tokio::test]
    async fn the_least_recently_used_entries_leave_first() {
        let server = TestServer::empty().await;
        let dir = temp_dir();
        let cache = TranscodeCache::new(server.state.db.pool().clone(), dir.clone(), 25);
        insert(&cache, &key(1), 10).await;
        insert(&cache, &key(2), 10).await;
        insert(&cache, &key(3), 10).await;
        // La première resservie : la deuxième devient la plus ancienne.
        TranscodeCacheRepository::touch(&cache.pool, &key(1)).await.unwrap();

        assert_eq!(cache.purge().await.unwrap(), 1);
        assert!(TranscodeCacheRepository::find(&cache.pool, &key(2)).await.unwrap().is_none());
        assert!(!dir.join(format!("{}.flac", key(2))).exists());
        assert_eq!(cache.usage().await.unwrap(), (20, 2));

        std::fs::remove_dir_all(&dir).unwrap();
        server.cleanup().await;
    }

    #[tokio::test]
    async fn concurrent_downloads_convert_once_then_hit_the_cache() {
        let server = TestServer::empty().await;
        let dir = temp_dir();
        let source = dir.join("source.wav");
        write_test_wav(&source, 44_100, 22_050);
        let cache = Arc::new(TranscodeCache::new(server.state.db.pool().clone(), dir.join("cache"), DEFAULT_MAX_BYTES));
        let variant = CacheVariant {
            library_path: source.display().to_string(),
            source: SourceStamp::read(&source).unwrap(),
            format: OutputFormat::Flac,
            bitrate: None,
            sample_rate: 44_100,
            channels: 2,
            bits: Some(16),
        };

        let calls: Vec<_> = (0..4)
            .map(|_| {
                let (cache, variant, source) = (cache.clone(), variant.clone(), source.clone());
                tokio::spawn(async move { cache.fetch(variant, TrackRef::from(source), Some("t1".into())).await })
            })
            .collect();
        for call in calls {
            let file = call.await.unwrap().unwrap();
            assert!(matches!(file.origin, CacheOrigin::Stored | CacheOrigin::Hit), "{:?}", file.origin);
            assert!(file.path.is_file());
        }
        // Une seule conversion : un seul fichier, une seule ligne.
        let (bytes, count) = cache.usage().await.unwrap();
        assert_eq!(count, 1);
        assert_eq!(list_files(&dir.join("cache")).unwrap().len(), 1);
        assert!(bytes > 0);

        let again = cache.fetch(variant.clone(), TrackRef::from(source.clone()), None).await.unwrap();
        assert_eq!(again.origin, CacheOrigin::Hit);
        let entries = cache.entries(10, 0).await.unwrap();
        assert!(entries[0].hits >= 2);
        assert_eq!(entries[0].track_id.as_deref(), Some("t1"));

        // Trop gros pour la limite : servi, puis effacé.
        cache.clear().await.unwrap();
        cache.write().max_bytes = 10;
        let big = cache.fetch(variant, TrackRef::from(source), None).await.unwrap();
        assert_eq!(big.origin, CacheOrigin::Temporary);
        let path = big.path.clone();
        assert!(path.is_file());
        drop(big);
        assert!(!path.exists());
        assert_eq!(cache.usage().await.unwrap(), (0, 0));

        std::fs::remove_dir_all(&dir).unwrap();
        server.cleanup().await;
    }

    #[tokio::test]
    async fn a_new_folder_starts_empty_and_can_drop_the_old_files() {
        let server = TestServer::empty().await;
        let old = temp_dir();
        let new = temp_dir();
        let cache = TranscodeCache::new(server.state.db.pool().clone(), old.clone(), DEFAULT_MAX_BYTES);
        insert(&cache, &key(1), 10).await;
        std::fs::write(old.join("a-moi.txt"), b"pas au cache").unwrap();

        let settings = CacheSettings { dir: Some(new.clone()), max_bytes: DEFAULT_MAX_BYTES, max_parallel: 2 };
        cache.apply(&settings, true).await.unwrap();
        assert_eq!(cache.dir(), new);
        assert_eq!(cache.usage().await.unwrap(), (0, 0));
        assert!(!old.join(format!("{}.flac", key(1))).exists());
        assert!(old.join("a-moi.txt").exists());

        std::fs::remove_dir_all(&old).unwrap();
        std::fs::remove_dir_all(&new).unwrap();
        server.cleanup().await;
    }
}
