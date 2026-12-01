use serde::Serialize;

/// Réglages d'envoi d'emails tels que l'administration les voit : le mot
/// de passe SMTP ne quitte jamais le serveur, seule sa présence est dite.
#[derive(Debug, Serialize)]
pub struct MailSettingsData {
    pub smtp_host: String,
    pub smtp_port: u16,
    pub smtp_user: String,
    pub has_password: bool,
    pub from: String,
    pub public_url: String,
}
