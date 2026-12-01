//! Nouvelle version publiée ? La dernière release GitHub du serveur, comparée
//! à la version qui tourne. L'installation reste celle du déploiement (image
//! Docker, binaire du service) : le serveur ne se remplace pas lui-même.

use serde::Serialize;
use serde_json::Value;

use crate::core::podcast::fetch::client;

const RELEASES: &str = "https://api.github.com/repos/larevuegeek/rustmusic-server/releases/latest";

#[derive(Debug, Serialize)]
pub struct UpdateInfo {
    pub current: String,
    pub latest: Option<String>,
    pub available: bool,
    /// Notes de version (Markdown) : le « Quoi de neuf ».
    pub notes: Option<String>,
    pub url: Option<String>,
    pub published_at: Option<String>,
}

pub struct UpdateService;

impl UpdateService {
    pub async fn check() -> Result<UpdateInfo, String> {
        let current = env!("CARGO_PKG_VERSION").to_string();
        let response = client()
            .get(RELEASES)
            .header("Accept", "application/vnd.github+json")
            .send()
            .await
            .map_err(|e| format!("GitHub injoignable : {e}"))?;

        // Aucune release publiée : rien de plus récent
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(UpdateInfo { current, latest: None, available: false, notes: None, url: None, published_at: None });
        }
        let release: Value = response.error_for_status().map_err(|e| e.to_string())?.json().await.map_err(|e| e.to_string())?;

        let text = |key: &str| release.get(key).and_then(Value::as_str).map(str::to_string);
        let latest = text("tag_name").map(|t| t.trim_start_matches('v').to_string());
        let available = latest.as_deref().is_some_and(|l| is_newer(l, &current));

        Ok(UpdateInfo { current, latest, available, notes: text("body"), url: text("html_url"), published_at: text("published_at") })
    }
}

/// `1.10.0` > `1.9.3` ; une préversion (`-beta`) compte comme sa version.
fn is_newer(candidate: &str, current: &str) -> bool {
    let parts = |v: &str| -> Vec<u64> { v.split(['-', '+']).next().unwrap_or(v).split('.').map(|n| n.parse().unwrap_or(0)).collect() };
    parts(candidate) > parts(current)
}

#[cfg(test)]
mod tests {
    use super::is_newer;

    #[test]
    fn versions_compare_numerically() {
        assert!(is_newer("1.10.0", "1.9.3"));
        assert!(is_newer("0.6.0", "0.5.9"));
        assert!(!is_newer("0.5.0", "0.5.0"));
        assert!(!is_newer("0.4.12", "0.5.0"));
        assert!(!is_newer("0.5.0-beta", "0.5.0"));
    }
}
