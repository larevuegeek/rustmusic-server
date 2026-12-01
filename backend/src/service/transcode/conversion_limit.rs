//! Limite des conversions simultanées (flux transcodés au fil de l'eau et remplissages du
//! cache) : chacune occupe un cœur, le serveur reste réactif. Une conversion de plus attend
//! qu'une place se libère, au plus [`WAIT`] ; au-delà, la requête est refusée (503).
//!
//! La limite se règle à chaud (administration) : un jeton rendu réveille les attentes.

use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use tokio::sync::Notify;

/// Attente d'une place avant de refuser.
pub const WAIT: Duration = Duration::from_secs(10);

/// Message du refus.
pub const BUSY_MESSAGE: &str = "Trop de conversions en cours, réessayez dans un instant.";

/// Limite par défaut : la moitié des cœurs, au moins un.
pub fn default_limit() -> usize {
    std::thread::available_parallelism().map(|n| n.get() / 2).unwrap_or(1).max(1)
}

struct Slots {
    active: usize,
    limit: usize,
}

pub struct ConversionLimiter {
    slots: Mutex<Slots>,
    freed: Notify,
}

/// Une place occupée : rendue quand le jeton est lâché (fin du flux, client parti).
pub struct ConversionPermit<'a> {
    limiter: &'a ConversionLimiter,
}

impl Drop for ConversionPermit<'_> {
    fn drop(&mut self) {
        {
            let mut slots = self.limiter.lock();
            slots.active = slots.active.saturating_sub(1);
        }
        self.limiter.freed.notify_waiters();
    }
}

impl ConversionLimiter {
    pub fn new(limit: usize) -> Self {
        Self { slots: Mutex::new(Slots { active: 0, limit: limit.max(1) }), freed: Notify::new() }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Slots> {
        self.slots.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn limit(&self) -> usize {
        self.lock().limit
    }

    /// Conversions en cours.
    pub fn active(&self) -> usize {
        self.lock().active
    }

    /// Nouvelle limite ; les conversions en cours continuent, les suivantes attendent
    /// qu'on repasse dessous.
    pub fn set_limit(&self, limit: usize) {
        self.lock().limit = limit.max(1);
        self.freed.notify_waiters();
    }

    pub fn try_acquire(&self) -> Option<ConversionPermit<'_>> {
        let mut slots = self.lock();
        if slots.active >= slots.limit {
            return None;
        }
        slots.active += 1;
        Some(ConversionPermit { limiter: self })
    }

    /// Une place, en attendant au plus `wait` ; `None` si tout reste occupé.
    pub async fn acquire(&self, wait: Duration) -> Option<ConversionPermit<'_>> {
        let deadline = tokio::time::Instant::now() + wait;
        loop {
            // Inscrit avant de regarder : une place rendue entre-temps n'est pas manquée.
            let freed = self.freed.notified();
            tokio::pin!(freed);
            freed.as_mut().enable();

            if let Some(permit) = self.try_acquire() {
                return Some(permit);
            }
            if tokio::time::timeout_at(deadline, freed).await.is_err() {
                return self.try_acquire();
            }
        }
    }
}

static LIMITER: LazyLock<ConversionLimiter> = LazyLock::new(|| ConversionLimiter::new(default_limit()));

/// La limite du serveur.
pub fn limiter() -> &'static ConversionLimiter {
    &LIMITER
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_keeps_at_least_one_slot() {
        assert!(default_limit() >= 1);
        assert_eq!(ConversionLimiter::new(0).limit(), 1);
    }

    #[test]
    fn permits_are_counted_and_given_back() {
        let limiter = ConversionLimiter::new(2);
        let one = limiter.try_acquire().unwrap();
        let _two = limiter.try_acquire().unwrap();
        assert!(limiter.try_acquire().is_none());
        assert_eq!(limiter.active(), 2);
        drop(one);
        assert_eq!(limiter.active(), 1);
        assert!(limiter.try_acquire().is_some());
    }

    #[tokio::test]
    async fn a_waiting_conversion_gets_the_freed_slot() {
        let limiter: &'static ConversionLimiter = Box::leak(Box::new(ConversionLimiter::new(1)));
        let held = limiter.try_acquire().unwrap();
        let waiter = tokio::spawn(async move { limiter.acquire(Duration::from_secs(5)).await.is_some() });
        tokio::time::sleep(Duration::from_millis(30)).await;
        drop(held);
        assert!(waiter.await.unwrap());
    }

    #[tokio::test]
    async fn a_full_limiter_gives_up_after_the_wait() {
        let limiter = ConversionLimiter::new(1);
        let _held = limiter.try_acquire().unwrap();
        assert!(limiter.acquire(Duration::from_millis(30)).await.is_none());
    }

    #[tokio::test]
    async fn raising_the_limit_wakes_the_waiters() {
        let limiter: &'static ConversionLimiter = Box::leak(Box::new(ConversionLimiter::new(1)));
        let _held = limiter.try_acquire().unwrap();
        let waiter = tokio::spawn(async move { limiter.acquire(Duration::from_secs(5)).await.is_some() });
        tokio::time::sleep(Duration::from_millis(30)).await;
        limiter.set_limit(2);
        assert!(waiter.await.unwrap());
    }
}
