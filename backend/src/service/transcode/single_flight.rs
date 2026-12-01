//! Un seul travail par clé à la fois : la première demande le lance (en tâche de fond,
//! il va au bout même si son client s'en va), les suivantes attendent le même résultat.
//! Deux téléchargements du même morceau ne le convertissent pas deux fois.

use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex};

use tokio::sync::watch;

type Flights<T> = Arc<Mutex<HashMap<String, watch::Receiver<Option<T>>>>>;

pub struct SingleFlight<T> {
    flights: Flights<T>,
}

impl<T> Default for SingleFlight<T> {
    fn default() -> Self {
        Self { flights: Arc::default() }
    }
}

/// Retire la clé à la fin du travail, même s'il panique : la suivante repart de zéro.
struct Landing<T> {
    flights: Flights<T>,
    key: String,
}

impl<T> Drop for Landing<T> {
    fn drop(&mut self) {
        self.flights.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).remove(&self.key);
    }
}

impl<T: Clone + Send + Sync + 'static> SingleFlight<T> {
    /// Le résultat du travail de `key` : celui en cours, sinon celui que lance `start`.
    /// `None` si le travail a paniqué.
    pub async fn run<F, Fut>(&self, key: &str, start: F) -> Option<T>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = T> + Send + 'static,
    {
        let mut receiver = {
            let mut flights = self.flights.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            match flights.get(key) {
                Some(receiver) => receiver.clone(),
                None => {
                    let (sender, receiver) = watch::channel(None);
                    flights.insert(key.to_string(), receiver.clone());
                    let work = start();
                    let landing = Landing { flights: self.flights.clone(), key: key.to_string() };
                    tokio::spawn(async move {
                        let result = work.await;
                        drop(landing);
                        let _ = sender.send(Some(result));
                    });
                    receiver
                }
            }
        };

        receiver.wait_for(Option::is_some).await.ok().and_then(|value| value.clone())
    }

    /// Travaux en cours.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.flights.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    #[tokio::test]
    async fn concurrent_callers_share_one_run() {
        let flights: Arc<SingleFlight<usize>> = Arc::default();
        let runs = Arc::new(AtomicUsize::new(0));

        let calls: Vec<_> = (0..8)
            .map(|_| {
                let flights = flights.clone();
                let runs = runs.clone();
                tokio::spawn(async move {
                    flights
                        .run("k", move || async move {
                            tokio::time::sleep(Duration::from_millis(50)).await;
                            runs.fetch_add(1, Ordering::SeqCst) + 100
                        })
                        .await
                })
            })
            .collect();

        for call in calls {
            assert_eq!(call.await.unwrap(), Some(100));
        }
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        assert_eq!(flights.len(), 0);
    }

    #[tokio::test]
    async fn other_keys_and_later_calls_run_again() {
        let flights: SingleFlight<&'static str> = SingleFlight::default();
        assert_eq!(flights.run("a", || async { "un" }).await, Some("un"));
        assert_eq!(flights.run("b", || async { "deux" }).await, Some("deux"));
        assert_eq!(flights.run("a", || async { "trois" }).await, Some("trois"));
    }

    #[tokio::test]
    async fn a_panicking_run_frees_its_key() {
        let flights: SingleFlight<u8> = SingleFlight::default();
        assert_eq!(flights.run("k", || async { panic!("échec voulu") }).await, None);
        assert_eq!(flights.len(), 0);
        assert_eq!(flights.run("k", || async { 7 }).await, Some(7));
    }

    #[tokio::test]
    async fn the_work_survives_a_caller_that_leaves() {
        let flights: Arc<SingleFlight<u8>> = Arc::default();
        let done = Arc::new(AtomicUsize::new(0));
        let marker = done.clone();
        let call = {
            let flights = flights.clone();
            tokio::spawn(async move {
                flights
                    .run("k", move || async move {
                        tokio::time::sleep(Duration::from_millis(40)).await;
                        marker.fetch_add(1, Ordering::SeqCst);
                        1
                    })
                    .await
            })
        };
        tokio::time::sleep(Duration::from_millis(5)).await;
        call.abort();
        tokio::time::sleep(Duration::from_millis(80)).await;
        assert_eq!(done.load(Ordering::SeqCst), 1);
    }
}
