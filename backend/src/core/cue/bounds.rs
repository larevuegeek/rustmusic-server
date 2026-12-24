//! Bornes d'une piste dans son fichier, en trames de 1/75 s, gardées dans `library_cache.extra_tags`.

use karbon_audio::decoder::TrackRange;
use serde::{Deserialize, Serialize};

use super::model::{CueTrack, FRAMES_PER_SECOND};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CueBounds {
    pub start: u64,
    /// Absente : jusqu'à la fin du fichier.
    pub end: Option<u64>,
}

impl From<CueBounds> for TrackRange {
    fn from(bounds: CueBounds) -> Self {
        Self { start: bounds.start, end: bounds.end }
    }
}

#[derive(Serialize, Deserialize)]
struct ExtraTags {
    cue: CueBounds,
}

impl CueBounds {
    pub fn of(track: &CueTrack) -> Self {
        Self { start: track.start, end: track.end }
    }

    /// `{"cue":{"start":150,"end":375}}`.
    pub fn to_extra_tags(self) -> String {
        serde_json::json!(ExtraTags { cue: self }).to_string()
    }

    pub fn from_extra_tags(json: &str) -> Option<Self> {
        let cue = serde_json::from_str::<ExtraTags>(json).ok()?.cue;
        cue.end.is_none_or(|end| end > cue.start).then_some(cue)
    }

    /// Début et longueur en échantillons : la fin d'une piste est le début de la suivante, à l'échantillon.
    pub fn samples(self, sample_rate: u32) -> (u64, Option<u64>) {
        let at = |frames: u64| frames * u64::from(sample_rate) / FRAMES_PER_SECOND;
        (at(self.start), self.end.map(|end| at(end) - at(self.start)))
    }
}
