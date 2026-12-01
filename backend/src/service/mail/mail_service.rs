//! L'envoi d'emails, réglé depuis l'administration.
//!
//! Karbon construit son `Mailer` à partir de sa `Config` (variables SMTP_*).
//! Ici le SMTP se règle dans l'interface : les réglages vivent dans la table
//! `settings`, et le `Mailer` est construit à la demande sur une copie de la
//! configuration où ils sont reportés.

use karbon::error::{AppError, AppResult};
use karbon::http::AppState;
use karbon::mail::Mailer;

use crate::repository::settings::SettingsRepository;

/// Port SMTP par défaut : soumission avec STARTTLS.
pub const DEFAULT_SMTP_PORT: u16 = 587;

/// Les réglages d'envoi d'emails tels qu'en base.
#[derive(Debug, Clone, Default)]
pub struct MailSettings {
    pub smtp_host: String,
    pub smtp_port: u16,
    pub smtp_user: String,
    pub smtp_password: String,
    /// Adresse d'expédition (`RustMusic <musique@exemple.com>` ou adresse seule).
    pub from: String,
    /// Adresse publique de l'interface, pour les liens envoyés par email.
    pub public_url: String,
}

impl MailSettings {
    /// Assez renseigné pour envoyer : un serveur et un expéditeur.
    pub fn is_configured(&self) -> bool {
        !self.smtp_host.is_empty() && !self.from.is_empty()
    }
}

pub struct MailService;

impl MailService {

    pub async fn settings(state: &AppState) -> AppResult<MailSettings> {
        let mut stored = SettingsRepository::find_by_prefix(state, "mail.").await?;
        let mut take = |key: &str| stored.remove(key).unwrap_or_default();

        let smtp_port = take(SettingsRepository::MAIL_SMTP_PORT).parse().unwrap_or(DEFAULT_SMTP_PORT);

        Ok(MailSettings {
            smtp_host: take(SettingsRepository::MAIL_SMTP_HOST),
            smtp_port,
            smtp_user: take(SettingsRepository::MAIL_SMTP_USER),
            smtp_password: take(SettingsRepository::MAIL_SMTP_PASSWORD),
            from: take(SettingsRepository::MAIL_FROM),
            public_url: SettingsRepository::get(state.db.pool(), SettingsRepository::PUBLIC_URL)
                .await?
                .unwrap_or_default(),
        })
    }

    /// Enregistre les réglages, ensemble ou pas du tout.
    pub async fn save(state: &AppState, settings: &MailSettings) -> AppResult<()> {
        let mut tx = state.db.pool().begin().await?;

        let port = settings.smtp_port.to_string();
        let values = [
            (SettingsRepository::MAIL_SMTP_HOST, settings.smtp_host.as_str()),
            (SettingsRepository::MAIL_SMTP_PORT, port.as_str()),
            (SettingsRepository::MAIL_SMTP_USER, settings.smtp_user.as_str()),
            (SettingsRepository::MAIL_SMTP_PASSWORD, settings.smtp_password.as_str()),
            (SettingsRepository::MAIL_FROM, settings.from.as_str()),
            (SettingsRepository::PUBLIC_URL, settings.public_url.as_str()),
        ];

        for (key, value) in values {
            SettingsRepository::set(&mut *tx, key, value).await?;
        }

        tx.commit().await?;

        Ok(())
    }

    /// Le `Mailer` Karbon de ces réglages.
    pub fn mailer(state: &AppState, settings: &MailSettings) -> AppResult<Mailer> {
        if !settings.is_configured() {
            return Err(AppError::BadRequest("L'envoi d'emails n'est pas configuré.".into()));
        }

        let mut config = state.config.clone();
        config.smtp_host = settings.smtp_host.clone();
        config.smtp_port = settings.smtp_port;
        config.smtp_user = settings.smtp_user.clone();
        config.smtp_password = settings.smtp_password.clone();
        config.mail_from = settings.from.clone();

        Mailer::new(&config)
    }

    /// L'adresse de l'interface pour les liens envoyés par email.
    ///
    /// Jamais tirée de la requête (`Host`, `Origin`) : n'importe qui peut les
    /// forger, et un lien de réinitialisation pointerait alors chez lui.
    pub fn public_url(state: &AppState, settings: &MailSettings) -> String {
        let url = if !settings.public_url.is_empty() {
            settings.public_url.clone()
        } else if state.config.is_development() {
            //Le serveur de développement de SvelteKit
            "http://localhost:5173".to_string()
        } else {
            state.config.base_url.clone()
        };

        url.trim_end_matches('/').to_string()
    }
}
