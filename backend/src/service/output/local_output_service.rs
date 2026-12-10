//! Lecture sur la carte son du serveur (karbon-audio : WASAPI, ALSA, CoreAudio,
//! exclusif bit-perfect, DoP, gapless, ReplayGain, égaliseur).
//!
//! Un seul lecteur pour tout le serveur, créé à la première commande avec les
//! réglages enregistrés ; changer de sortie le recrée, les autres réglages
//! s'appliquent à chaud.

use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Duration;

use karbon_audio::dsp::EqualizerSettings;
use karbon_audio::output::{OutputDevice, OutputOptions, list_output_devices};
use karbon_audio::player::{AudioPlayer, PlayerOptions, QualityProfile, ReplayGainSettings};
use karbon_audio::resampler::ResamplerQuality;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::repository::settings::settings_repository::SettingsRepository;

const SETTINGS_KEY: &str = "local_output";

/// Réglages de la sortie locale (Réglages › Sortie du serveur).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LocalOutputSettings {
    /// `None` : le périphérique par défaut du système.
    pub device_id: Option<String>,
    /// Accès exclusif (bit-perfect, DoP pour le DSD) ; repli partagé si refusé.
    pub exclusive: bool,
    /// Tampon matériel souhaité (0 : celui du pilote).
    pub buffer_ms: u32,
    pub resampler_quality: ResamplerQuality,
    pub replay_gain: ReplayGainSettings,
    pub equalizer: Option<EqualizerSettings>,
    pub volume: f32,
    /// Audio décodé d'avance (s) : absorbe un partage réseau lent ou un disque en veille.
    pub buffer_seconds: f32,
    /// Morceaux suivants lus en mémoire avant leur tour (Mo ; 0 : jamais) — NAS.
    pub preload_mb: u32,
    /// Pause plus longue que ce délai (s ; 0 : jamais) : la carte est rendue au système
    /// (autres applications, veille du DAC) ; la reprise la rouvre à la position entendue.
    pub release_after_pause_s: u32,
}

impl Default for LocalOutputSettings {
    /// Rééchantillonnage et tampons de départ adaptés à la machine (NAS modeste, machine
    /// virtuelle : profil plus léger) ; ensuite, ce que l'administrateur a enregistré.
    fn default() -> Self {
        let profile = PlayerOptions::for_profile(machine_profile());
        Self {
            device_id: None,
            exclusive: true,
            buffer_ms: profile.output.buffer_ms,
            resampler_quality: profile.resampler_quality,
            replay_gain: ReplayGainSettings::default(),
            equalizer: None,
            volume: 1.0,
            buffer_seconds: profile.buffer_seconds,
            preload_mb: u32::try_from(profile.preload_bytes >> 20).unwrap_or(512),
            release_after_pause_s: RELEASE_AFTER_PAUSE_S,
        }
    }
}

/// Pause courte : reprise instantanée ; au-delà, la sortie est rendue au système.
const RELEASE_AFTER_PAUSE_S: u32 = 15;

/// Profil de la machine, détecté une fois (processeur, virtualisation sous Linux).
fn machine_profile() -> QualityProfile {
    static PROFILE: OnceLock<QualityProfile> = OnceLock::new();
    *PROFILE.get_or_init(QualityProfile::detect)
}

impl LocalOutputSettings {
    fn player_options(&self) -> PlayerOptions {
        PlayerOptions {
            output: OutputOptions { device_id: self.device_id.clone(), exclusive: self.exclusive, buffer_ms: self.buffer_ms, ..OutputOptions::default() },
            resampler_quality: self.resampler_quality,
            replay_gain: self.replay_gain,
            equalizer: self.equalizer.clone(),
            volume: self.volume.clamp(0.0, 1.0),
            buffer_seconds: self.buffer_seconds.clamp(2.0, 60.0),
            preload_bytes: u64::from(self.preload_mb.min(4096)) << 20,
            release_after_pause: (self.release_after_pause_s > 0).then(|| Duration::from_secs(u64::from(self.release_after_pause_s.min(3600)))),
            ..PlayerOptions::default()
        }
    }
}

fn player_slot() -> &'static Mutex<Option<AudioPlayer>> {
    static PLAYER: OnceLock<Mutex<Option<AudioPlayer>>> = OnceLock::new();
    PLAYER.get_or_init(|| Mutex::new(None))
}

pub struct LocalOutputService;

impl LocalOutputService {
    pub fn devices() -> Result<Vec<OutputDevice>, String> {
        list_output_devices().map_err(|e| format!("Sorties audio illisibles : {e}"))
    }

    pub async fn settings(pool: &SqlitePool) -> LocalOutputSettings {
        SettingsRepository::get(pool, SETTINGS_KEY)
            .await
            .ok()
            .flatten()
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default()
    }

    /// Enregistre les réglages et les applique au lecteur en cours.
    pub async fn save(pool: &SqlitePool, settings: LocalOutputSettings) -> Result<(), String> {
        let previous = Self::settings(pool).await;
        let json = serde_json::to_string(&settings).map_err(|e| e.to_string())?;
        SettingsRepository::set(pool, SETTINGS_KEY, &json).await.map_err(|e| e.to_string())?;

        let mut slot = player_slot().lock().unwrap_or_else(PoisonError::into_inner);
        let output_changed = previous.device_id != settings.device_id
            || previous.exclusive != settings.exclusive
            || previous.buffer_ms != settings.buffer_ms
            || previous.resampler_quality != settings.resampler_quality
            || previous.buffer_seconds != settings.buffer_seconds
            || previous.preload_mb != settings.preload_mb
            || previous.release_after_pause_s != settings.release_after_pause_s;
        if output_changed {
            // Nouvelle sortie : le lecteur est recréé à la prochaine commande
            if let Some(player) = slot.take() {
                // L'ancienne sortie est abandonnée : son arrêt ne peut plus rien empêcher.
                let _ = player.stop();
            }
        } else if let Some(player) = slot.as_ref() {
            player.set_replay_gain(settings.replay_gain).map_err(|e| e.to_string())?;
            player.set_equalizer(settings.equalizer.clone()).map_err(|e| e.to_string())?;
            player.set_volume(settings.volume.clamp(0.0, 1.0)).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Le lecteur, créé au besoin avec les réglages enregistrés.
    pub async fn player(pool: &SqlitePool) -> Result<AudioPlayer, String> {
        if let Some(player) = player_slot().lock().unwrap_or_else(PoisonError::into_inner).clone() {
            return Ok(player);
        }
        let options = Self::settings(pool).await.player_options();
        // Les radios passent par le serveur : le lecteur lui demande leur flux.
        let sources = super::local_radio::sources();
        let player = tokio::task::spawn_blocking(move || match sources {
            Some(sources) => AudioPlayer::with_sources(options, sources),
            None => AudioPlayer::with_options(options),
        })
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| format!("Sortie audio indisponible : {e}"))?;
        let mut slot = player_slot().lock().unwrap_or_else(PoisonError::into_inner);
        Ok(slot.get_or_insert(player).clone())
    }

    /// Le lecteur s'il existe déjà (état, sans ouvrir la carte son).
    pub fn current() -> Option<AudioPlayer> {
        player_slot().lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

#[cfg(test)]
#[path = "local_output_live_tests.rs"]
mod live_tests;
