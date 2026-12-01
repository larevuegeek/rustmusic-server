use std::collections::HashMap;

use serde::Serialize;

/// Enveloppe générique des réponses API : `{ valid, data, errors, codes }`.
///
/// `errors` se sérialise en objet `champ → message`, la forme que le
/// frontend affiche directement sous les champs ; `codes` (absent s'il est
/// vide) donne pour ces champs un code stable que les interfaces traduisent,
/// le message français servant de repli.
#[derive(Serialize)]
pub struct HttpResponse<T> {
    pub valid: bool,
    pub data: Option<T>,
    pub errors: HashMap<String, String>,
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    pub codes: HashMap<String, String>,
}

impl<T> HttpResponse<T> {
    /// Réponse valide, avec les données à renvoyer au client.
    pub fn ok(data: T) -> Self {
        Self {
            valid: true,
            data: Some(data),
            errors: HashMap::new(),
            codes: HashMap::new(),
        }
    }

    /// Réponse invalide, portant les erreurs de validation.
    pub fn invalid(errors: impl Into<FieldErrors>) -> Self {
        let FieldErrors { messages, codes } = errors.into();
        Self {
            valid: false,
            data: None,
            errors: messages,
            codes,
        }
    }
}

/// Erreurs de validation d'un formulaire : par champ, un message et son code.
#[derive(Debug, Default)]
pub struct FieldErrors {
    messages: HashMap<String, String>,
    codes: HashMap<String, String>,
}

impl FieldErrors {
    pub fn new() -> Self {
        Self::default()
    }

    /// Une seule erreur, sous le champ nommé.
    pub fn one(field: &str, code: &str, message: impl Into<String>) -> Self {
        let mut errors = Self::new();
        errors.add(field, code, message);
        errors
    }

    /// Une seule erreur sans code : un message composé ailleurs, montré tel quel.
    pub fn uncoded(field: &str, message: impl Into<String>) -> Self {
        Self::from(HashMap::from([(field.to_string(), message.into())]))
    }

    /// Ajoute (ou remplace) l'erreur d'un champ.
    pub fn add(&mut self, field: impl Into<String>, code: &str, message: impl Into<String>) {
        let field = field.into();
        self.codes.insert(field.clone(), code.to_string());
        self.messages.insert(field, message.into());
    }

    pub fn is_empty(&self) -> bool {
        self.messages.is_empty()
    }
}

/// Erreurs sans code : le message s'affiche tel quel.
impl From<HashMap<String, String>> for FieldErrors {
    fn from(messages: HashMap<String, String>) -> Self {
        Self { messages, codes: HashMap::new() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_left_out_when_there_are_none() {
        let response = HttpResponse::ok(1);
        assert_eq!(serde_json::to_value(&response).unwrap(), serde_json::json!({"valid": true, "data": 1, "errors": {}}));

        let response = HttpResponse::<bool>::invalid(HashMap::from([("name".to_string(), "Nom refusé".to_string())]));
        assert_eq!(serde_json::to_value(&response).unwrap()["codes"], serde_json::Value::Null);
    }

    #[test]
    fn each_field_carries_its_code() {
        let mut errors = FieldErrors::new();
        errors.add("name", "name_length", "Le nom doit faire entre 2 et 64 caractères.");
        errors.add("color", "color_missing", "Choisissez une couleur.");
        let body = serde_json::to_value(HttpResponse::<bool>::invalid(errors)).unwrap();
        assert_eq!(body["errors"]["color"], "Choisissez une couleur.");
        assert_eq!(body["codes"], serde_json::json!({"name": "name_length", "color": "color_missing"}));
    }
}
