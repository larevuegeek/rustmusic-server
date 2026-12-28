//! Clés des appareils AirPlay 2 associés : une entrée par appareil dans les réglages.
//! Elles valent un mot de passe : ni journal, ni réponse, ni export (`export_service`).

use std::collections::HashSet;
use std::sync::{Mutex, PoisonError};

use karbon_audio::output::airplay::{Airplay2Access, Airplay2Device, AirplayCredentials};
use sqlx::SqlitePool;

use crate::repository::settings::settings_repository::SettingsRepository;

const PREFIX: &str = "airplay2_keys:";

/// Appareils qui ont demandé un code sans l'annoncer, depuis le démarrage.
static ASKED_CODE: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// Clés gardées d'un appareil, et de quoi les oublier s'il ne les reconnaît plus.
#[derive(Clone)]
pub struct KeptKeys {
    pub credentials: AirplayCredentials,
    entry: String,
    pool: SqlitePool,
}

impl KeptKeys {
    pub async fn forget(self) -> Result<(), sqlx::Error> {
        SettingsRepository::delete(&self.pool, &self.entry).await
    }
}

/// L'adresse MAC de `airplay:<MAC>@<nom>` : elle survit à un changement de nom.
fn entry(device: &Airplay2Device) -> String {
    let id = device.id.strip_prefix("airplay:").unwrap_or(&device.id);
    let mac = id.split_once('@').map(|(mac, _)| mac).filter(|mac| !mac.is_empty());
    format!("{PREFIX}{}", mac.unwrap_or(id).to_uppercase())
}

pub async fn load(pool: &SqlitePool, device: &Airplay2Device) -> Option<KeptKeys> {
    let entry = entry(device);
    let kept = SettingsRepository::get(pool, &entry).await.ok().flatten()?;
    // Texte abîmé : comme absent, le code sera redemandé.
    let credentials = AirplayCredentials::import(&kept)?;
    Some(KeptKeys { credentials, entry, pool: pool.clone() })
}

pub async fn save(pool: &SqlitePool, device: &Airplay2Device, credentials: AirplayCredentials) -> Result<KeptKeys, sqlx::Error> {
    let entry = entry(device);
    SettingsRepository::set(pool, &entry, &credentials.export()).await?;
    Ok(KeptKeys { credentials, entry, pool: pool.clone() })
}

/// Nombre d'appareils associés.
pub async fn count(pool: &SqlitePool) -> Result<i64, sqlx::Error> {
    SettingsRepository::count_by_prefix(pool, PREFIX).await
}

pub async fn forget_all(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    SettingsRepository::delete_by_prefix(pool, PREFIX).await
}

/// L'appareil veut un code, quoi qu'il annonce.
pub fn note_code_asked(device: &Airplay2Device) {
    ASKED_CODE.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert_default().insert(entry(device));
}

/// Faut-il un code pour cet appareil, tant qu'il n'est pas associé ?
pub fn wants_code(device: &Airplay2Device) -> bool {
    device.access() == Airplay2Access::Code || ASKED_CODE.lock().unwrap_or_else(PoisonError::into_inner).as_ref().is_some_and(|asked| asked.contains(&entry(device)))
}
