//! Évènements de progression d'un import ou d'un rescan, envoyés à l'interface.

use std::time::Instant;

use serde::Serialize;

// ============================================================================
// EVENTS DE PROGRESSION
// ============================================================================

#[derive(Clone, Serialize)]
pub struct ImportStart {
    pub library_id: i64,
    pub directory: String,
}

#[derive(Clone, Serialize)]
pub struct ImportListing {
    pub library_id: i64,
    pub directory: String,
    pub found: usize,
}

#[derive(Clone, Serialize)]
pub struct ImportProgress {
    pub library_id: i64,
    pub directory: String,
    pub current: usize,
    pub total: usize,
    pub percent: usize,
    pub file_name: String,
    /// Nouveaux morceaux, pas encore validés en base.
    pub added: usize,
}

#[derive(Clone, Serialize)]
pub struct ImportComplete {
    pub library_id: i64,
    pub directory: String,
    pub total: usize,
    pub cancelled: bool,
    pub duration_ms: u128,
    /// Number of files skipped because of an analysis or DB error.
    pub skipped: usize,
}

#[derive(Clone, Serialize)]
pub struct RescanProgressPayload {
    pub library_id: i64,
    pub current: usize,
    pub total: usize,
}

/// Progression d'un rescan, cumulée sur tous les dossiers de la bibliothèque.
pub struct RescanProgress {
    library_id: i64,
    current: usize,
    total: usize,
    last_emit: Option<Instant>,
}

impl RescanProgress {
    pub fn new(library_id: i64, total: usize) -> Self {
        Self { library_id, current: 0, total, last_emit: None }
    }

    /// Au plus un évènement toutes les 100 ms ; le premier et le dernier passent toujours.
    pub fn emit_progress(&mut self) {
        let due = self.last_emit
            .is_none_or(|t| t.elapsed() >= std::time::Duration::from_millis(100));
        if !due && self.current < self.total {
            return;
        }
        self.last_emit = Some(Instant::now());
        crate::app::events::emit("rescan-progress", RescanProgressPayload {
            library_id: self.library_id,
            current: self.current,
            total: self.total,
        });
    }

    pub(super) fn advance(&mut self) {
        self.current += 1;
        self.emit_progress();
    }
}
