//! Le travail bloquant (lecture de fichiers, analyse) hors du runtime async.

pub use tokio::task::spawn_blocking;

/// Tâche de fond (la 0.5 passait par le runtime de l'application).
pub use tokio::spawn;
pub use tokio::task::JoinHandle;

/// Attend un futur depuis un fil bloquant (`spawn_blocking`) du runtime.
pub fn block_on<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Handle::current().block_on(future)
}
