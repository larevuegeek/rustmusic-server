use std::collections::HashMap;

use serde::Serialize;

/// Enveloppe générique des réponses API : `{ valid, data, errors }`.
///
/// `errors` se sérialise en objet `champ → message`, la forme que le
/// frontend affiche directement sous les champs.
#[derive(Serialize)]
pub struct HttpResponse<T> {
    pub valid: bool,
    pub data: Option<T>,
    pub errors: HashMap<String, String>,
}

impl<T> HttpResponse<T> {
    /// Réponse valide, avec les données à renvoyer au client.
    pub fn ok(data: T) -> Self {
        Self {
            valid: true,
            data: Some(data),
            errors: HashMap::new(),
        }
    }

    /// Réponse invalide, portant les erreurs de validation.
    pub fn invalid(errors: HashMap<String, String>) -> Self {
        Self {
            valid: false,
            data: None,
            errors,
        }
    }
}
