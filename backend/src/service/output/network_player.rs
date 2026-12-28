//! Commandes du lecteur réseau : recherche, choix et restauration au lancement.
//! Deux familles d'appareils : UPnP/DLNA (l'appareil lit nos fichiers) et AirPlay (on lui envoie le son).
use sqlx::SqlitePool;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use karbon_audio::output::airplay::{Airplay2Access, AirplayFailure};
use serde::Serialize;

use crate::core::network_player::airplay::choice::{self, AirplayChoice};
use crate::core::network_player::airplay::device as airplay_device;
use crate::service::output::airplay_failure;
use crate::service::output::airplay_keys::{self, KeptKeys};
use crate::service::output::airplay_output as airplay;
use crate::service::output::airplay_pairing;
use crate::core::network_player::discovery::{self, Renderer};
use crate::core::network_player::session;
use crate::repository::settings::settings_repository::SettingsRepository;
use crate::utils::http::command_reply::CommandError;

const ID_KEY: &str = "network_player_id";
const LOCATION_KEY: &str = "network_player_location";
/// Réglages « Lecteurs UPnP/DLNA » et « AirPlay » : désactivés par défaut, rien ne part sur le réseau.
const UPNP_KEY: &str = "network_players";
const AIRPLAY_KEY: &str = "airplay";
/// AirPlay 2, à l'essai : sans effet tant qu'AirPlay est éteint.
pub const AIRPLAY2_KEY: &str = "airplay2";
/// Gardé avec l'appareil quand on lui a préféré AirPlay 1.
const AIRPLAY1_ONLY: &str = "airplay1";
const SEARCH: Duration = Duration::from_secs(3);

static UPNP_ENABLED: AtomicBool = AtomicBool::new(false);
static AIRPLAY_ENABLED: AtomicBool = AtomicBool::new(false);
static AIRPLAY2_ENABLED: AtomicBool = AtomicBool::new(false);

fn upnp_enabled() -> bool {
    UPNP_ENABLED.load(Ordering::Relaxed)
}

fn airplay_enabled() -> bool {
    AIRPLAY_ENABLED.load(Ordering::Relaxed)
}

fn airplay2_enabled() -> bool {
    airplay_enabled() && AIRPLAY2_ENABLED.load(Ordering::Relaxed)
}

#[derive(Debug, Clone)]
pub(crate) enum Device {
    Upnp(Renderer),
    Airplay(AirplayChoice),
}

/// Appareil tel que le voit l'interface.
#[derive(Debug, Clone, Serialize)]
pub struct DeviceView {
    pub id: String,
    pub name: String,
    pub manufacturer: String,
    pub model: String,
    pub icon_url: Option<String>,
    pub ip: String,
    /// « upnp » ou « airplay ».
    pub kind: &'static str,
    /// Joue en ce moment en AirPlay 2.
    pub airplay2: bool,
}

impl Device {
    /// Sa famille est-elle activée dans les réglages ?
    fn allowed(&self) -> bool {
        match self {
            Device::Upnp(_) => upnp_enabled(),
            Device::Airplay(AirplayChoice::Classic(_)) => airplay_enabled(),
            Device::Airplay(AirplayChoice::Endpoint(_)) => airplay2_enabled(),
        }
    }

    fn id(&self) -> &str {
        match self {
            Device::Upnp(r) => &r.id,
            Device::Airplay(d) => d.id(),
        }
    }

    fn view(&self) -> DeviceView {
        match self {
            Device::Upnp(r) => DeviceView {
                id: r.id.clone(),
                name: r.name.clone(),
                manufacturer: r.manufacturer.clone(),
                model: r.model.clone(),
                icon_url: r.icon_url.clone(),
                ip: r.ip.to_string(),
                kind: "upnp",
                airplay2: false,
            },
            Device::Airplay(d) => DeviceView {
                id: d.id().to_string(),
                name: d.name().to_string(),
                manufacturer: String::new(),
                model: d.model().to_string(),
                icon_url: None,
                ip: d.ip().to_string(),
                kind: "airplay",
                airplay2: false,
            },
        }
    }
}

/// Derniers appareils trouvés : le choix se fait parmi eux.
static FOUND: Mutex<Vec<Device>> = Mutex::new(Vec::new());

fn found() -> std::sync::MutexGuard<'static, Vec<Device>> {
    FOUND.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
pub(crate) fn add_found(choice: AirplayChoice) {
    found().push(Device::Airplay(choice));
}

pub(crate) fn current_device() -> Option<Device> {
    current()
}

fn current() -> Option<Device> {
    session::selected().map(Device::Upnp).or_else(|| airplay::selected().map(Device::Airplay))
}

/// Appareils AirPlay : notre recherche, ou celle des deux générations si AirPlay 2 est allumé.
async fn discover_airplay() -> Vec<AirplayChoice> {
    if airplay2_enabled() {
        return choice::discover_endpoints(SEARCH).await;
    }
    airplay_device::discover(SEARCH).await.into_iter().map(AirplayChoice::Classic).collect()
}

/// Cherche les lecteurs réseau des familles activées, en même temps (~3 s).
pub async fn network_players_discover() -> Vec<DeviceView> {
    if !upnp_enabled() && !airplay_enabled() {
        return Vec::new();
    }
    let upnp = async { if upnp_enabled() { discovery::discover(SEARCH).await } else { Vec::new() } };
    let air = async { if airplay_enabled() { discover_airplay().await } else { Vec::new() } };
    let (upnp, air) = tokio::join!(upnp, air);
    tracing::info!("📡 {} lecteur(s) UPnP et {} appareil(s) AirPlay trouvé(s)", upnp.len(), air.len());
    let mut list: Vec<Device> = upnp.into_iter().map(Device::Upnp).chain(air.into_iter().map(Device::Airplay)).collect();
    // L'appareil choisi reste proposé même s'il n'a pas répondu cette fois.
    if let Some(sel) = current() {
        if !list.iter().any(|d| d.id() == sel.id()) {
            list.push(sel);
        }
    }
    list.sort_by_key(|d| d.view().name.to_lowercase());
    let views = list.iter().map(Device::view).collect();
    *found() = list;
    views
}

/// Le lecteur réseau choisi, ou `None` pour la sortie locale.
pub fn network_player_selected() -> Option<DeviceView> {
    let device = current()?;
    let airplay2 = matches!(device, Device::Airplay(_)) && airplay::is_airplay2();
    Some(DeviceView { airplay2, ..device.view() })
}

/// L'appareil AirPlay 2 `id`, trouvé ou choisi, pour l'associer.
pub(crate) fn airplay2_device(id: &str) -> Option<AirplayChoice> {
    let found = found().iter().find(|d| d.id() == id).cloned().or_else(|| current().filter(|d| d.id() == id));
    match found? {
        Device::Airplay(choice) if airplay2_enabled() && choice.airplay2().is_some() => Some(choice),
        _ => None,
    }
}

/// Choisit un lecteur (`None` : retour à la sortie locale) et le mémorise. `airplay1` : sans
/// AirPlay 2, pour un appareil des deux générations.
pub async fn network_player_select(pool: &SqlitePool, id: Option<String>, airplay1: bool) -> Result<Option<DeviceView>, CommandError> {
    let device = match &id {
        Some(id) => Some(found().iter().find(|d| d.id() == id).cloned().ok_or("lecteur inconnu : relancez la recherche")?),
        None => None,
    };
    if device.as_ref().is_some_and(|d| !d.allowed()) {
        return Err("lecteurs réseau désactivés dans les réglages".into());
    }
    let device = match device {
        Some(Device::Airplay(choice)) if airplay1 => Some(Device::Airplay(choice.as_airplay1())),
        other => other,
    };
    let keys = kept_keys(pool, device.as_ref()).await;
    if let Some(Device::Airplay(choice)) = &device {
        admitted(choice, keys.is_some())?;
    }
    Ok(use_device(pool, device, keys).await?)
}

/// Clés gardées de l'appareil, s'il est associé en AirPlay 2.
async fn kept_keys(pool: &SqlitePool, device: Option<&Device>) -> Option<KeptKeys> {
    match device? {
        Device::Airplay(choice) => airplay_keys::load(pool, choice.airplay2()?).await,
        Device::Upnp(_) => None,
    }
}

/// Un code ou un mot de passe manquant se dit tout de suite : la sortie en cours reste.
fn admitted(choice: &AirplayChoice, paired: bool) -> Result<(), CommandError> {
    let Some(device) = choice.airplay2() else { return Ok(()) };
    let failure = match device.access() {
        Airplay2Access::Password => AirplayFailure::PasswordRequired,
        _ if !paired && airplay_keys::wants_code(device) => AirplayFailure::PairingRequired,
        _ => return Ok(()),
    };
    let (code, message) = airplay_failure::message(failure);
    Err(CommandError::conflict(code, message))
}

/// Un appareil AirPlay 2 vient d'être associé : il devient la sortie.
pub(crate) async fn use_paired(pool: &SqlitePool, choice: AirplayChoice, keys: KeptKeys) -> Result<(), String> {
    let device = Device::Airplay(choice);
    if !device.allowed() {
        return Err("lecteurs réseau désactivés dans les réglages".into());
    }
    use_device(pool, Some(device), Some(keys)).await.map(|_| ())
}

/// Le lecteur devient la sortie, mémorisée.
async fn use_device(pool: &SqlitePool, device: Option<Device>, keys: Option<KeptKeys>) -> Result<Option<DeviceView>, String> {
    // Une seule sortie joue : ce qui joue s'arrête avant le changement.
    crate::service::output::NetworkOutputService::stop().await;
    apply(device.clone(), keys).await;

    let (id, location) = match &device {
        Some(Device::Upnp(r)) => (r.id.clone(), r.location.clone()),
        Some(Device::Airplay(d)) => {
            let airplay1_only = matches!(d, AirplayChoice::Endpoint(_)) && d.airplay2().is_none();
            (d.id().to_string(), if airplay1_only { AIRPLAY1_ONLY.to_string() } else { String::new() })
        }
        None => (String::new(), String::new()),
    };
    SettingsRepository::set(pool, ID_KEY, &id).await.map_err(|e| e.to_string())?;
    SettingsRepository::set(pool, LOCATION_KEY, &location).await.map_err(|e| e.to_string())?;
    match &device {
        Some(d) => tracing::info!("📡 Sortie : {} ({}, {})", d.view().name, d.view().kind, d.view().ip),
        None => tracing::info!("📡 Sortie : retour au lecteur local"),
    }
    Ok(device.map(|d| d.view()))
}

/// Rend `device` actif, l'autre famille inactive.
async fn apply(device: Option<Device>, keys: Option<KeptKeys>) {
    let (upnp, air) = match device {
        Some(Device::Upnp(r)) => (Some(r), None),
        Some(Device::Airplay(d)) => (None, Some(d)),
        None => (None, None),
    };
    session::select(upnp).await;
    // Fermer une session AirPlay attend la fin de son fil : hors du moteur async.
    // Seule erreur possible : la panique du fil, déjà journalisée.
    let _ = tokio::task::spawn_blocking(move || airplay::select(air, keys)).await;
}

/// Active ou désactive les lecteurs UPnP/DLNA. Activer ne rebascule pas le son d'office :
/// l'utilisateur choisit l'appareil. Désactiver revient en local, le lecteur mémorisé
/// est gardé et retrouvé au prochain lancement.
pub async fn set_network_players_enabled(enabled: bool) -> Result<(), String> {
    UPNP_ENABLED.store(enabled, Ordering::Relaxed);
    drop_disallowed().await;
    Ok(())
}

/// Même chose pour AirPlay.
pub async fn set_airplay_enabled(enabled: bool) -> Result<(), String> {
    AIRPLAY_ENABLED.store(enabled, Ordering::Relaxed);
    drop_disallowed().await;
    Ok(())
}

/// AirPlay 2, à l'essai. Les appareils trouvés par l'autre recherche ne valent plus rien.
pub async fn set_airplay2_enabled(enabled: bool) {
    if AIRPLAY2_ENABLED.swap(enabled, Ordering::Relaxed) == enabled {
        return;
    }
    found().retain(|d| matches!(d, Device::Upnp(_)));
    drop_disallowed().await;
}

/// Oublie tous les appareils AirPlay 2 associés ; celui en cours redemandera un code.
pub async fn forget_paired(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    airplay_keys::forget_all(pool).await?;
    if airplay::has_keys() {
        crate::service::output::NetworkOutputService::stop().await;
        apply(current(), None).await;
    }
    Ok(())
}

/// Nombre d'appareils AirPlay 2 associés.
pub async fn paired_count(pool: &SqlitePool) -> Result<i64, sqlx::Error> {
    airplay_keys::count(pool).await
}

/// L'appareil en cours appartient à une famille désactivée : retour au lecteur local.
async fn drop_disallowed() {
    if !airplay2_enabled() {
        airplay_pairing::abandon();
    }
    found().retain(Device::allowed);
    if current().is_some_and(|d| !d.allowed()) {
        crate::service::output::NetworkOutputService::stop().await;
        apply(None, None).await;
        tracing::info!("📡 Famille de lecteurs désactivée : retour au lecteur local");
    }
}

/// Au lancement : lit le réglage, puis retrouve le lecteur mémorisé. Absent, on reste en local sans l'oublier.
pub async fn init(pool: &SqlitePool) {
    let on = |key| async move { SettingsRepository::get(pool, key).await.ok().flatten().as_deref() == Some("true") };
    UPNP_ENABLED.store(on(UPNP_KEY).await, Ordering::Relaxed);
    AIRPLAY_ENABLED.store(on(AIRPLAY_KEY).await, Ordering::Relaxed);
    AIRPLAY2_ENABLED.store(on(AIRPLAY2_KEY).await, Ordering::Relaxed);
    if upnp_enabled() || airplay_enabled() {
        restore(pool).await;
    }
}

async fn restore(pool: &SqlitePool) {
    let id = SettingsRepository::get(pool, ID_KEY).await.ok().flatten().unwrap_or_default();
    let location = SettingsRepository::get(pool, LOCATION_KEY).await.ok().flatten().unwrap_or_default();
    if id.is_empty() {
        return;
    }
    let device = if id.starts_with("airplay:") {
        if !airplay_enabled() {
            return;
        }
        let found = discover_airplay().await.into_iter().find(|d| d.id() == id);
        found.map(|d| Device::Airplay(if location == AIRPLAY1_ONLY { d.as_airplay1() } else { d }))
    } else if location.is_empty() || !upnp_enabled() {
        None
    } else {
        discovery::fetch(&location).await.filter(|r| r.id == id).map(Device::Upnp)
    };
    match device {
        Some(d) => {
            tracing::info!("📡 Lecteur réseau retrouvé : {}", d.view().name);
            found().push(d.clone());
            let keys = kept_keys(pool, Some(&d)).await;
            apply(Some(d), keys).await;
        }
        None => tracing::info!("📡 Lecteur réseau mémorisé injoignable : sortie locale"),
    }
}
