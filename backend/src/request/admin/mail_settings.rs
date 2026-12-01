use serde::Deserialize;

/// Payload de PUT /api/admin/settings/mail.
#[derive(Debug, Deserialize)]
pub struct MailSettingsRequest {
    pub smtp_host: String,
    pub smtp_port: u32,
    pub smtp_user: String,
    /// Absent ou vide : le mot de passe enregistré est conservé (il n'est
    /// jamais renvoyé au navigateur, le formulaire ne peut pas le réafficher).
    #[serde(default)]
    pub smtp_password: Option<String>,
    pub from: String,
    pub public_url: String,
}
