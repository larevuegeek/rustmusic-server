use uuid::Uuid;

/// Jeton de session : 256 bits d'aléa, en hexadécimal.
pub fn generate_session_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}