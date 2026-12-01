use std::collections::HashMap;

use serde::Deserialize;

/// Payload de PUT /api/account/settings : les préférences à poser ; `null`
/// rend sa valeur par défaut à une préférence.
#[derive(Debug, Deserialize)]
pub struct ProfilSettingsRequest {
    pub settings: HashMap<String, Option<String>>,
}
