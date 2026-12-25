//! Événements des tâches de fond (progression d'un import, d'un lot…).
//!
//! Sur le bureau, la 0.5 les envoyait à la fenêtre. Côté serveur, le dernier
//! événement de chaque nom est gardé en mémoire : l'API le rend aux clients qui
//! suivent une tâche.

use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

use serde::Serialize;
use serde_json::Value;

/// Dernier événement publié, par nom.
static EVENTS: OnceLock<RwLock<HashMap<String, Value>>> = OnceLock::new();

fn events() -> &'static RwLock<HashMap<String, Value>> {
    EVENTS.get_or_init(Default::default)
}

/// Publie un événement (remplace le précédent du même nom).
pub fn emit<T: Serialize>(event: &str, payload: T) {
    match serde_json::to_value(payload) {
        Ok(value) => {
            if let Ok(mut map) = events().write() {
                map.insert(event.to_string(), value);
            }
        }
        Err(e) => tracing::warn!("Événement {event} non publié : {e}"),
    }
}

/// Oublie ces événements : une tâche qui commence ne montre pas l'avancement de la précédente.
pub fn clear(names: &[&str]) {
    if let Ok(mut map) = events().write() {
        map.retain(|name, _| !names.contains(&name.as_str()));
    }
}

/// Le dernier événement publié sous ce nom.
pub fn latest(event: &str) -> Option<Value> {
    events().read().ok()?.get(event).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clearing_forgets_only_the_named_events() {
        emit("test-clear-a", 1);
        emit("test-clear-b", 2);
        clear(&["test-clear-a"]);
        assert_eq!(latest("test-clear-a"), None);
        assert_eq!(latest("test-clear-b"), Some(Value::from(2)));
    }
}
