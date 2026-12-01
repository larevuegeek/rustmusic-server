//! L'identité du serveur pour ses clients (applications RustMusic, annonce
//! mDNS) : un identifiant stable, tiré une fois, et la version de l'API.

use sqlx::SqlitePool;
use uuid::Uuid;

use crate::repository::settings::settings_repository::SettingsRepository;

/// Version de l'API des applications RustMusic. Elle ne change que lorsqu'un
/// changement casse les clients existants : une application qui ne la connaît
/// pas demande à mettre à jour l'un ou l'autre.
pub const API_VERSION: u32 = 1;

/// Clé de l'identifiant du serveur dans `settings`.
const SERVER_ID_KEY: &str = "server_id";

/// L'identifiant du serveur, tiré au premier appel puis gardé. Une
/// application s'en sert pour reconnaître un serveur déjà connu, même quand
/// son adresse change (DHCP, accès depuis l'extérieur).
pub async fn server_id(pool: &SqlitePool) -> Result<String, sqlx::Error> {
    if let Some(id) = SettingsRepository::get(pool, SERVER_ID_KEY).await? {
        return Ok(id);
    }

    //INSERT OR IGNORE : deux premiers appels concurrents gardent le même identifiant
    sqlx::query("INSERT OR IGNORE INTO settings (key, value) VALUES (?, ?)")
        .bind(SERVER_ID_KEY)
        .bind(Uuid::new_v4().to_string())
        .execute(pool)
        .await?;

    Ok(SettingsRepository::get(pool, SERVER_ID_KEY).await?.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_id_is_drawn_once_then_kept() {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::query("CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT)").execute(&pool).await.unwrap();

        let first = server_id(&pool).await.unwrap();
        assert_eq!(first.len(), 36);
        assert_eq!(server_id(&pool).await.unwrap(), first);
    }
}
