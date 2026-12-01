//! Drapeaux partagés entre l'émetteur AirPlay et le rendu d'une piste.
//!
//! La 0.5 les prenait à son lecteur local ; le serveur rend lui-même la piste
//! (décodeur karbon-audio, voir `service/output/airplay_render.rs`) et ne garde
//! que ce dont l'émetteur se sert : pause, arrêt, position, déplacement.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize};

/// Commandes et position de la piste en cours.
#[derive(Clone, Default)]
pub struct PlaybackAtomics {
    pub is_paused: Arc<AtomicBool>,
    pub is_stopped: Arc<AtomicBool>,
    /// Volume 0..=100.
    pub volume: Arc<AtomicU8>,
    /// Trames rendues depuis le début du morceau.
    pub current_position_frames: Arc<AtomicUsize>,
}

/// Déplacement demandé dans la piste (le rendu le traite au bloc suivant).
#[derive(Clone)]
pub struct SymphoniaSharedState {
    pub full_buffer_cursor: Arc<AtomicUsize>,
    /// 1 : la piste sait se déplacer (l'émetteur peut reculer d'où l'oreille s'est arrêtée).
    pub current_source: Arc<AtomicU8>,
    pub seek_flush: Arc<AtomicBool>,
    /// Trame visée ; `usize::MAX` : aucun déplacement en attente.
    pub pending_seek_frames: Arc<AtomicUsize>,
}

impl Default for SymphoniaSharedState {
    fn default() -> Self {
        Self {
            full_buffer_cursor: Arc::default(),
            current_source: Arc::new(AtomicU8::new(1)),
            seek_flush: Arc::default(),
            pending_seek_frames: Arc::new(AtomicUsize::new(usize::MAX)),
        }
    }
}
