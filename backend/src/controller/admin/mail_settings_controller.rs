//! Réglages d'envoi d'emails, réservés aux administrateurs.
//!
//!   GET  /api/admin/settings/mail        → réglages (sans le mot de passe SMTP)
//!   PUT  /api/admin/settings/mail        → enregistre
//!   POST /api/admin/settings/mail/test   → envoie un email de test à l'admin

use axum::Json;
use axum::extract::State;
use karbon::error::{AppError, AppResult};
use karbon::http::AppState;
use karbon::security::AuthGuard;

use crate::repository::user::UserRepository;
use crate::request::admin::mail_settings::MailSettingsRequest;
use crate::response::admin::MailSettingsData;
use crate::service::mail::{MailService, MailSettings};
use crate::utils::http::http_response::{FieldErrors, HttpResponse};
use crate::validator::{mail, string, url};

pub struct MailSettingsController;

#[karbon::controller(prefix = "/admin/settings/mail", role = "ROLE_ADMIN")]
impl MailSettingsController {

    #[karbon::get("/")]
    async fn show(
        State(state): State<AppState>,
        _auth: AuthGuard,
    ) -> AppResult<Json<HttpResponse<MailSettingsData>>> {

        let settings = MailService::settings(&state).await?;

        Ok(Json(HttpResponse::ok(to_data(&settings))))
    }

    #[karbon::put("/")]
    async fn update(
        State(state): State<AppState>,
        _auth: AuthGuard,
        Json(payload): Json<MailSettingsRequest>,
    ) -> AppResult<Json<HttpResponse<MailSettingsData>>> {

        //Les valeurs du formulaire, normalisées — jamais le mot de passe
        let smtp_host = payload.smtp_host.trim();
        let smtp_user = payload.smtp_user.trim();
        let from = payload.from.trim();
        let public_url = payload.public_url.trim().trim_end_matches('/');

        let mut errors = FieldErrors::new();

        // Serveur SMTP
        if !mail::validate_host(smtp_host) {
            errors.add("smtp_host", "smtp_host_missing", "Saisissez le nom du serveur SMTP (ex : smtp.exemple.com).");
        }

        // Port
        if payload.smtp_port == 0 || payload.smtp_port > 65535 {
            errors.add("smtp_port", "smtp_port_range", "Le port doit être compris entre 1 et 65535 (587 ou 465 le plus souvent).");
        }

        // Identifiant (facultatif)
        if !string::validate_max_length(smtp_user, 255) || !string::validate_no_control_chars(smtp_user) {
            errors.add("smtp_user", "smtp_user_too_long", "L'identifiant SMTP ne doit pas dépasser 255 caractères.");
        }

        // Expéditeur
        if !mail::validate_mailbox(from) {
            errors.add("from", "mail_from_invalid", "Adresse d'expédition invalide (ex : RustMusic <musique@exemple.com>).");
        }

        // Adresse publique (facultative)
        if !public_url.is_empty() && !url::validate_http_url(public_url) {
            errors.add("public_url", "public_url_invalid", "Adresse invalide : elle doit commencer par http:// ou https://.");
        }

        if !errors.is_empty() {
            return Ok(Json(HttpResponse::invalid(errors)));
        }

        let current = MailService::settings(&state).await?;

        let settings = MailSettings {
            smtp_host: smtp_host.to_owned(),
            smtp_port: payload.smtp_port as u16,
            smtp_user: smtp_user.to_owned(),
            //Champ laissé vide : on garde le mot de passe enregistré
            smtp_password: payload
                .smtp_password
                .filter(|p| !p.is_empty())
                .unwrap_or(current.smtp_password),
            from: from.to_owned(),
            public_url: public_url.to_owned(),
        };

        MailService::save(&state, &settings).await?;

        Ok(Json(HttpResponse::ok(to_data(&settings))))
    }

    /// Envoie un email de test à l'administrateur connecté, avec les réglages
    /// enregistrés : l'erreur SMTP éventuelle est rendue telle quelle.
    #[karbon::post("/test")]
    async fn test(
        State(state): State<AppState>,
        auth: AuthGuard,
    ) -> AppResult<Json<HttpResponse<String>>> {

        let mut errors = FieldErrors::new();

        let user_id = auth.user_uuid().ok_or_else(|| AppError::Unauthorized("Session invalide.".into()))?;
        let email = UserRepository::find_identity_by_id(&state, user_id)
            .await?
            .and_then(|user| user.email)
            .filter(|email| !email.is_empty());

        let Some(email) = email else {
            errors.add("smtp", "account_email_missing", "Votre compte n'a pas d'adresse email.");
            return Ok(Json(HttpResponse::invalid(errors)));
        };

        let settings = MailService::settings(&state).await?;

        if !settings.is_configured() {
            errors.add("smtp", "smtp_not_configured", "Enregistrez d'abord le serveur SMTP et l'adresse d'expédition.");
            return Ok(Json(HttpResponse::invalid(errors)));
        }

        let sent = match MailService::mailer(&state, &settings) {
            Ok(mailer) => {
                mailer
                    .send_text(
                        &email,
                        "RustMusic — Email de test",
                        "Cet email confirme que votre serveur RustMusic sait envoyer des emails.\n",
                    )
                    .await
            }
            Err(error) => Err(error),
        };

        if let Err(error) = sent {
            return Ok(Json(HttpResponse::invalid(FieldErrors::uncoded("smtp", format!("Échec de l'envoi : {error}")))));
        }

        Ok(Json(HttpResponse::ok(email)))
    }
}

fn to_data(settings: &MailSettings) -> MailSettingsData {
    MailSettingsData {
        smtp_host: settings.smtp_host.clone(),
        smtp_port: settings.smtp_port,
        smtp_user: settings.smtp_user.clone(),
        has_password: !settings.smtp_password.is_empty(),
        from: settings.from.clone(),
        public_url: settings.public_url.clone(),
    }
}
