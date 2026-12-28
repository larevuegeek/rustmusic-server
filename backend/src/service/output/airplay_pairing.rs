//! Association avec un appareil AirPlay 2 : il affiche un code, l'administrateur le saisit, les
//! clés sont gardées et l'appareil devient la sortie. Une association à la fois ; la connexion
//! reste ouverte ici, abandonnée à l'annulation ou après deux minutes.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use karbon_audio::output::airplay::{AirplayCredentials, AirplayFailure, AirplayPairing};
use serde::Serialize;
use sqlx::SqlitePool;

use super::airplay_output::SENDER_NAME;
use super::{airplay_failure, airplay_keys, network_player};
use crate::core::network_player::airplay::choice::AirplayChoice;
use crate::utils::http::command_reply::CommandError;

const LIFETIME: Duration = Duration::from_secs(120);

/// L'association en cours ; un numéro périmé ne peut plus rien.
struct Slot<P> {
    attempt: u64,
    waiting: Option<P>,
}

impl<P> Slot<P> {
    /// Nouvelle association : la précédente est abandonnée.
    fn begin(&mut self) -> u64 {
        self.attempt += 1;
        self.waiting = None;
        self.attempt
    }

    /// Le code est affiché. Faux si l'association a été abandonnée entre-temps.
    fn wait_code(&mut self, attempt: u64, pairing: P) -> bool {
        let current = self.attempt == attempt;
        if current {
            self.waiting = Some(pairing);
        }
        current
    }

    fn take(&mut self, attempt: u64) -> Option<P> {
        if self.attempt == attempt { self.waiting.take() } else { None }
    }

    fn cancel(&mut self, attempt: u64) {
        if self.attempt == attempt {
            self.begin();
        }
    }
}

type Waiting = (AirplayPairing, AirplayChoice);

static SLOT: Mutex<Slot<Waiting>> = Mutex::new(Slot { attempt: 0, waiting: None });

fn slot() -> MutexGuard<'static, Slot<Waiting>> {
    SLOT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Un code est affiché par l'appareil.
#[derive(Debug, Serialize)]
pub struct PairingStarted {
    /// À rendre avec le code, ou pour annuler.
    pub attempt: u64,
    pub name: String,
    /// L'appareil accepte aussi AirPlay 1, sans code.
    pub airplay1: bool,
}

fn expired() -> CommandError {
    CommandError::conflict("airplay_pairing_expired", "Ce code a expiré.")
}

/// Refus de l'appareil ; le détail, sans clé ni code, va au journal.
fn refused(error: &std::io::Error) -> CommandError {
    tracing::warn!("📡 Association AirPlay 2 : {error}");
    let (code, message) = airplay_failure::pairing_message(AirplayFailure::of_opening(error));
    CommandError::conflict(code, message)
}

/// Fait afficher un code par l'appareil `id`.
pub async fn start(id: &str) -> Result<PairingStarted, CommandError> {
    let choice = network_player::airplay2_device(id).ok_or_else(|| CommandError::not_found("airplay_device_unknown", "Appareil introuvable : relancez la recherche."))?;
    begin(choice).await
}

async fn begin(choice: AirplayChoice) -> Result<PairingStarted, CommandError> {
    let device = choice.airplay2().cloned().ok_or("appareil sans AirPlay 2")?;
    let attempt = slot().begin();
    let pairing = tokio::task::spawn_blocking(move || AirplayPairing::start(&device)).await.map_err(|e| e.to_string())?.map_err(|e| refused(&e))?;
    let started = PairingStarted { attempt, name: choice.name().to_string(), airplay1: choice.has_airplay1() };
    if !slot().wait_code(attempt, (pairing, choice)) {
        return Err(expired());
    }
    tokio::spawn(async move {
        tokio::time::sleep(LIFETIME).await;
        // Le numéro reste bon : un code en cours de vérification va au bout.
        drop(slot().take(attempt));
    });
    Ok(started)
}

/// Vérifie le code ; bon, les clés sont gardées et l'appareil devient la sortie. Faux, il faut
/// repartir de [`start`] : l'appareil affiche un nouveau code.
pub async fn finish(pool: &SqlitePool, attempt: u64, code: String) -> Result<(), CommandError> {
    let (pairing, choice) = slot().take(attempt).ok_or_else(expired)?;
    let paired = tokio::task::spawn_blocking(move || pairing.finish(&code, SENDER_NAME)).await.map_err(|e| e.to_string())?;
    let credentials = paired.map_err(|e| refused(&e))?;
    complete(pool, attempt, choice, credentials).await
}

/// Les clés sont gardées même après une annulation : l'appareil, lui, nous a associés.
async fn complete(pool: &SqlitePool, attempt: u64, choice: AirplayChoice, credentials: AirplayCredentials) -> Result<(), CommandError> {
    let device = choice.airplay2().ok_or("appareil sans AirPlay 2")?;
    let keys = airplay_keys::save(pool, device, credentials).await?;
    tracing::info!("📡 Appareil AirPlay 2 associé : {}", choice.name());
    if slot().attempt != attempt {
        return Err(expired());
    }
    Ok(network_player::use_paired(pool, choice, keys).await?)
}

/// Annulée par l'utilisateur, ou fenêtre fermée.
pub fn cancel(attempt: u64) {
    slot().cancel(attempt);
}

/// Abandonne l'association en cours, quelle qu'elle soit.
pub fn abandon() {
    slot().begin();
}

#[cfg(test)]
#[path = "airplay2_tests.rs"]
mod tests;
