//! Connexion, renouvellement, déconnexion et mot de passe oublié.
//!
//!   POST /api/auth/login              → cookies de session (access + refresh), jetons pour une application
//!   POST /api/auth/refresh            → nouvelle paire de cookies
//!   POST /api/auth/logout             → session révoquée, cookies effacés
//!   POST /api/auth/password/forgot    → email avec un lien de réinitialisation
//!   POST /api/auth/password/reset     → nouveau mot de passe depuis ce lien
//!   GET  /api/auth/sessions           → appareils connectés du compte
//!   DELETE /api/auth/sessions/{id}    → révoque un appareil
//!   GET  /api/auth/history            → dernières tentatives de connexion
//!   PUT  /api/auth/password           → change le mot de passe (compte connecté)
//!   POST /api/auth/2fa/verify         → code TOTP de l'étape de connexion
//!   GET  /api/auth/2fa                → état de la double authentification
//!   POST /api/auth/2fa/setup          → nouveau secret + QR code
//!   POST /api/auth/2fa/enable         → active avec un premier code (codes de secours)
//!   POST /api/auth/2fa/disable        → désactive (mot de passe)
//!   POST /api/auth/pairing            → code d'appairage d'une application (QR code)
//!   GET  /api/auth/pairing/{id}       → où en est cet appairage
//!   POST /api/auth/pairing/claim      → l'application échange le code contre une session
//!
//! Pour un navigateur, les jetons ne passent jamais dans le corps des réponses :
//! ils vivent dans des cookies HttpOnly (Karbon), `Secure` dès que le serveur
//! est servi en HTTPS.
//!
//! Une application RustMusic (Desktop, mobile) se déclare par l'en-tête
//! `X-RustMusic-Client: desktop|mobile` (et nomme son appareil par
//! `X-RustMusic-Device`) : la connexion, la double authentification et le
//! renouvellement lui rendent ses jetons dans le corps (`AppSessionData`).
//! Elle envoie ensuite l'access token en `Authorization: Bearer`, et son
//! refresh token dans le corps de /refresh et /logout (`RefreshRequest`).

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::http::header::SET_COOKIE;
use axum::response::{AppendHeaders, IntoResponse, Response};
use karbon::error::{AppError, AppResult};
use karbon::http::AppState;
use karbon::security::auth_cookie::is_https;
use karbon::security::{
    AuthGuard, clear_refresh_cookie, login_cookie, logout_cookie, refresh_cookie, refresh_token_from,
};

use crate::repository::login_history::LoginHistoryRepository;
use crate::repository::session::SessionRepository;
use crate::response::account::{AppSessionData, LoginHistoryData, PairingData, PairingStatusData, SessionData};
use crate::request::auth::pairing::{PairingClaimRequest, PairingRequest};
use crate::repository::user_token::TokenState;
use crate::service::auth::{PairingService, pairing_display};
use crate::service::server::server_id;

use crate::request::auth::forgot_password::ForgotPasswordRequest;
use crate::request::account::account::ChangePasswordRequest;
use crate::request::auth::login::{LoginRequest, RefreshRequest};
use crate::request::auth::reset_password::ResetPasswordRequest;
use crate::request::auth::two_factor::{TwoFactorCodeRequest, TwoFactorDisableRequest, TwoFactorLoginRequest};
use crate::response::account::{LoginData, TwoFactorSetupData, TwoFactorStatusData};
use crate::request::client::ClientInfo;
use crate::service::auth::{AuthService, LOCK_MINUTES, LoginOutcome, Session, TwoFactorService};
use crate::utils::http::http_response::{FieldErrors, HttpResponse};
use crate::validator::{string, url, user};

/// En-tête par lequel une application désigne sa session (`session_id` de sa connexion).
const SESSION_HEADER: &str = "x-rustmusic-session";

/// Chemin des routes qui lisent le refresh token : le navigateur ne l'envoie
/// qu'à elles, pas à chaque requête.
const REFRESH_COOKIE_PATH: &str = "/api/auth";

pub struct AuthController;

#[karbon::controller(prefix = "/auth")]
impl AuthController {

    /// Connexion par nom d'utilisateur ou email + mot de passe.
    #[karbon::post("/login")]
    async fn login(
        State(state): State<AppState>,
        headers: HeaderMap,
        client: ClientInfo,
        Json(payload): Json<LoginRequest>,
    ) -> AppResult<Response> {

        //L'identifiant est normalisé ; le mot de passe jamais (cf. validate_password)
        let login = payload.login.trim();

        let mut errors = FieldErrors::new();

        if !string::validate_not_blank(login) {
            errors.add("login", "login_required", "Saisissez votre nom d'utilisateur ou votre email.");
        }

        if payload.password.is_empty() {
            errors.add("password", "password_required", "Saisissez votre mot de passe.");
        }

        if !errors.is_empty() {
            return Ok(Json(HttpResponse::<bool>::invalid(errors)).into_response());
        }

        //Un mot de passe hors bornes ne peut pas être le bon : on évite de hacher
        //une entrée arbitrairement longue (déni de service), même message qu'un échec
        let outcome = if user::validate_password(&payload.password) {
            AuthService::login(&state, login, &payload.password, &client).await?
        } else {
            LoginOutcome::InvalidCredentials
        };

        let (code, message) = match outcome {
            LoginOutcome::Success(session) => return Ok(logged_in(&headers, &client, session)),
            LoginOutcome::TwoFactorRequired { challenge } => {
                let data = LoginData { two_factor: true, challenge: Some(challenge), session: None };
                return Ok(Json(HttpResponse::ok(data)).into_response());
            }
            LoginOutcome::InvalidCredentials => ("credentials_invalid", "Identifiant ou mot de passe incorrect.".to_string()),
            LoginOutcome::Locked => (
                "account_locked",
                format!("Trop de tentatives échouées : compte verrouillé, réessayez dans {LOCK_MINUTES} minutes."),
            ),
            LoginOutcome::Disabled => ("account_disabled", "Ce compte est désactivé. Contactez l'administrateur du serveur.".to_string()),
        };

        errors.add("credentials", code, message);

        Ok(Json(HttpResponse::<bool>::invalid(errors)).into_response())
    }

    /// Renouvelle la session à partir du refresh token (cookie, ou corps pour
    /// une application). Le client l'appelle quand une requête revient en 401
    /// (access token expiré).
    #[karbon::post("/refresh")]
    async fn refresh(
        State(state): State<AppState>,
        headers: HeaderMap,
        client: ClientInfo,
        body: Bytes,
    ) -> AppResult<Response> {

        let presented = RefreshRequest::from_body(&body);

        let renewed = match presented_refresh_token(&headers, presented.as_ref()) {
            Some(token) => AuthService::renew_session(&state, token, &client).await,
            None => Err(AppError::Unauthorized("Aucune session.".into())),
        };

        match renewed {
            Ok(session) if client.app.is_some() => Ok(Json(HttpResponse::ok(app_session(session))).into_response()),
            Ok(session) => Ok(signed_in(&headers, &session, Json(HttpResponse::ok(true)))),
            //Session finie : les cookies restants ne servent plus à rien
            Err(error) => Ok(signed_out(&headers, error)),
        }
    }

    /// Déconnexion : révoque la session et efface les cookies. Idempotent :
    /// une session déjà expirée doit pouvoir se déconnecter aussi.
    #[karbon::post("/logout")]
    async fn logout(
        State(state): State<AppState>,
        headers: HeaderMap,
        body: Bytes,
    ) -> AppResult<Response> {

        let presented = RefreshRequest::from_body(&body);

        if let Some(token) = presented_refresh_token(&headers, presented.as_ref()) {
            AuthService::logout(&state, token).await?;
        }

        Ok(signed_out(&headers, Json(HttpResponse::ok(true))))
    }

    /// Les appareils connectés du compte ; celui de la requête est marqué.
    #[karbon::get("/sessions")]
    async fn sessions(
        State(state): State<AppState>,
        auth: AuthGuard,
        headers: HeaderMap,
    ) -> AppResult<Json<HttpResponse<Vec<SessionData>>>> {

        let user_id = user_id(&auth)?;
        let current = refresh_token_from(&headers).map(|token| AuthService::hash_token(&state, token));
        // Une application n'a pas de cookie : elle désigne sa session par son identifiant.
        let current_id = headers.get(SESSION_HEADER).and_then(|value| value.to_str().ok());

        let mut sessions = SessionRepository::find_for_user(&state, user_id).await?;

        for session in &mut sessions {
            session.current = current.as_deref() == Some(session.token_hash.as_str()) || current_id == Some(session.id.as_str());
        }

        Ok(Json(HttpResponse::ok(sessions)))
    }

    /// Révoque un appareil. Révoquer le sien revient à se déconnecter.
    #[karbon::delete("/sessions/{id}")]
    async fn revoke_session(
        State(state): State<AppState>,
        auth: AuthGuard,
        headers: HeaderMap,
        Path(id): Path<String>,
    ) -> AppResult<Response> {

        let user_id = user_id(&auth)?;

        let current = match refresh_token_from(&headers) {
            Some(token) => SessionRepository::find_active(&state, &AuthService::hash_token(&state, token))
                .await?
                .is_some_and(|session| session.id == id),
            None => false,
        };

        if !SessionRepository::revoke_for_user(&state, &id, user_id).await? {
            return Err(AppError::NotFound("Cette session n'existe pas.".into()));
        }

        if current {
            return Ok(signed_out(&headers, Json(HttpResponse::ok(true))));
        }

        Ok(Json(HttpResponse::ok(true)).into_response())
    }

    /// Change le mot de passe. Les autres appareils sont déconnectés, celui-ci
    /// reste connecté. Lève aussi l'obligation de changer un mot de passe provisoire.
    #[karbon::put("/password")]
    async fn change_password(
        State(state): State<AppState>,
        auth: AuthGuard,
        headers: HeaderMap,
        Json(payload): Json<ChangePasswordRequest>,
    ) -> AppResult<Json<HttpResponse<bool>>> {

        let mut errors = FieldErrors::new();

        if !user::validate_password(&payload.password) {
            errors.add("password", "password_length", "Le mot de passe doit contenir entre 8 et 128 caractères.");

            return Ok(Json(HttpResponse::invalid(errors)));
        }

        let changed = AuthService::change_password(
            &state,
            user_id(&auth)?,
            &payload.current_password,
            &payload.password,
            refresh_token_from(&headers),
        )
        .await?;

        if !changed {
            errors.add("current_password", "current_password_incorrect", "Mot de passe actuel incorrect.");
            return Ok(Json(HttpResponse::invalid(errors)));
        }

        Ok(Json(HttpResponse::ok(true)))
    }

    /// Étape « code » d'une connexion à double authentification.
    #[karbon::post("/2fa/verify")]
    async fn verify_two_factor(
        State(state): State<AppState>,
        headers: HeaderMap,
        client: ClientInfo,
        Json(payload): Json<TwoFactorLoginRequest>,
    ) -> AppResult<Response> {

        match AuthService::complete_two_factor(&state, &payload.challenge, &payload.code, &client).await? {
            Some(session) => Ok(logged_in(&headers, &client, session)),
            None => {
                let mut errors = FieldErrors::new();
                errors.add("code", "two_factor_code_invalid", "Code incorrect ou expiré. Reconnectez-vous si le problème persiste.");
                Ok(Json(HttpResponse::<bool>::invalid(errors)).into_response())
            }
        }
    }

    /// Ouvre un code d'appairage pour une application RustMusic : en clair (Desktop)
    /// et en QR code (mobile), avec l'adresse du serveur vue par le navigateur.
    #[karbon::post("/pairing")]
    async fn open_pairing(
        State(state): State<AppState>,
        auth: AuthGuard,
        Json(payload): Json<PairingRequest>,
    ) -> AppResult<Response> {

        let url = payload.server_url.trim().trim_end_matches('/');
        if !url::validate_http_url(url) || !string::validate_max_length(url, 255) {
            let errors = FieldErrors::one("server_url", "server_url_invalid", "Adresse du serveur invalide.");
            return Ok(Json(HttpResponse::<bool>::invalid(errors)).into_response());
        }

        let pairing = PairingService::open(&state, user_id(&auth)?).await?;
        let id = server_id(state.db.pool()).await.map_err(|e| AppError::internal(e, "Identifiant du serveur illisible"))?;
        let uri = format!("rustmusic://pair?url={}&id={}&code={}", urlencoding::encode(url), id, pairing.code);
        let qr_svg = crate::security::totp::qr_svg(&uri).unwrap_or_default();

        Ok(Json(HttpResponse::ok(PairingData {
            id: pairing.id,
            code: pairing_display(&pairing.code),
            expires_in: pairing.expires_in,
            uri,
            qr_svg,
        }))
        .into_response())
    }

    /// Où en est un appairage : l'interface attend `paired` pour se refermer.
    #[karbon::get("/pairing/{id}")]
    async fn pairing_status(
        State(state): State<AppState>,
        auth: AuthGuard,
        Path(id): Path<String>,
    ) -> AppResult<Json<HttpResponse<PairingStatusData>>> {

        let status = match PairingService::status(&state, &id, user_id(&auth)?).await? {
            Some(TokenState::Pending) => "pending",
            Some(TokenState::Used) => "paired",
            Some(TokenState::Expired) => "expired",
            None => return Err(AppError::NotFound("Cet appairage n'existe pas.".into())),
        };

        Ok(Json(HttpResponse::ok(PairingStatusData { status })))
    }

    /// L'application échange le code (scanné ou saisi) contre sa session, rendue comme
    /// une connexion (`data.session`). Réservé aux applications (`X-RustMusic-Client`).
    #[karbon::post("/pairing/claim")]
    async fn claim_pairing(
        State(state): State<AppState>,
        headers: HeaderMap,
        client: ClientInfo,
        Json(payload): Json<PairingClaimRequest>,
    ) -> AppResult<Response> {

        let mut errors = FieldErrors::new();

        if client.app.is_none() {
            errors.add("code", "pairing_apps_only", "L'appairage est réservé aux applications RustMusic.");
            return Ok(Json(HttpResponse::<bool>::invalid(errors)).into_response());
        }

        match PairingService::claim(&state, &payload.code, &client).await? {
            Some(session) => Ok(logged_in(&headers, &client, session)),
            None => {
                errors.add("code", "pairing_code_unknown", "Code inconnu ou expiré : générez-en un nouveau.");
                Ok(Json(HttpResponse::<bool>::invalid(errors)).into_response())
            }
        }
    }

    #[karbon::get("/2fa")]
    async fn two_factor_status(
        State(state): State<AppState>,
        auth: AuthGuard,
    ) -> AppResult<Json<HttpResponse<TwoFactorStatusData>>> {

        Ok(Json(HttpResponse::ok(TwoFactorService::status(&state, user_id(&auth)?).await?)))
    }

    #[karbon::post("/2fa/setup")]
    async fn two_factor_setup(
        State(state): State<AppState>,
        auth: AuthGuard,
    ) -> AppResult<Json<HttpResponse<TwoFactorSetupData>>> {

        let setup = TwoFactorService::setup(&state, user_id(&auth)?, auth.username()).await?;

        Ok(Json(HttpResponse::ok(setup)))
    }

    /// Active avec un premier code ; rend les codes de secours, montrés une fois.
    #[karbon::post("/2fa/enable")]
    async fn two_factor_enable(
        State(state): State<AppState>,
        auth: AuthGuard,
        Json(payload): Json<TwoFactorCodeRequest>,
    ) -> AppResult<Json<HttpResponse<Vec<String>>>> {

        match TwoFactorService::enable(&state, user_id(&auth)?, &payload.code).await? {
            Some(codes) => Ok(Json(HttpResponse::ok(codes))),
            None => {
                let mut errors = FieldErrors::new();
                errors.add("code", "totp_code_incorrect", "Code incorrect : vérifiez l'heure de votre téléphone.");
                Ok(Json(HttpResponse::invalid(errors)))
            }
        }
    }

    #[karbon::post("/2fa/disable")]
    async fn two_factor_disable(
        State(state): State<AppState>,
        auth: AuthGuard,
        Json(payload): Json<TwoFactorDisableRequest>,
    ) -> AppResult<Json<HttpResponse<bool>>> {

        if !TwoFactorService::disable(&state, user_id(&auth)?, &payload.password).await? {
            let mut errors = FieldErrors::new();
            errors.add("password", "password_incorrect", "Mot de passe incorrect.");
            return Ok(Json(HttpResponse::invalid(errors)));
        }

        Ok(Json(HttpResponse::ok(true)))
    }

    /// Les 50 dernières tentatives de connexion du compte.
    #[karbon::get("/history")]
    async fn history(
        State(state): State<AppState>,
        auth: AuthGuard,
    ) -> AppResult<Json<HttpResponse<Vec<LoginHistoryData>>>> {

        let history = LoginHistoryRepository::find_for_user(&state, user_id(&auth)?, 50).await?;

        Ok(Json(HttpResponse::ok(history)))
    }

    /// Mot de passe oublié. Toujours la même réponse : elle ne doit pas dire
    /// si l'email a un compte.
    #[karbon::post("/password/forgot")]
    async fn forgot_password(
        State(state): State<AppState>,
        Json(payload): Json<ForgotPasswordRequest>,
    ) -> AppResult<Json<HttpResponse<bool>>> {

        let email = payload.email.trim();

        if !user::validate_email(email) {
            let mut errors = FieldErrors::new();
            errors.add("email", "account_email_required", "Saisissez l'adresse email de votre compte.");

            return Ok(Json(HttpResponse::invalid(errors)));
        }

        AuthService::request_password_reset(&state, email).await?;

        Ok(Json(HttpResponse::ok(true)))
    }

    /// Nouveau mot de passe depuis le lien reçu par email.
    #[karbon::post("/password/reset")]
    async fn reset_password(
        State(state): State<AppState>,
        Json(payload): Json<ResetPasswordRequest>,
    ) -> AppResult<Json<HttpResponse<bool>>> {

        let mut errors = FieldErrors::new();

        if !user::validate_password(&payload.password) {
            errors.add("password", "password_length", "Le mot de passe doit contenir entre 8 et 128 caractères.");

            return Ok(Json(HttpResponse::invalid(errors)));
        }

        if !AuthService::reset_password(&state, payload.token.trim(), &payload.password).await? {
            errors.add("token", "reset_link_invalid", "Ce lien est invalide ou a expiré. Demandez-en un nouveau.");

            return Ok(Json(HttpResponse::invalid(errors)));
        }

        Ok(Json(HttpResponse::ok(true)))
    }
}

/// L'UUID du compte porté par le JWT.
pub fn user_id(auth: &AuthGuard) -> AppResult<&str> {
    auth.user_uuid().ok_or_else(|| AppError::Unauthorized("Session invalide.".into()))
}

/// `response`, avec les deux cookies d'une session : l'access token pour
/// toutes les requêtes, le refresh token pour les seules routes d'auth.
pub fn signed_in(headers: &HeaderMap, session: &Session, response: impl IntoResponse) -> Response {
    let secure = is_https(headers);

    (
        AppendHeaders([
            (SET_COOKIE, login_cookie(&session.access_token, session.expires_in, secure)),
            (
                SET_COOKIE,
                refresh_cookie(&session.refresh_token, session.refresh_expires_in, REFRESH_COOKIE_PATH, secure),
            ),
        ]),
        response,
    )
        .into_response()
}

/// Connexion réussie : le navigateur reçoit ses cookies, une application ses
/// jetons dans le corps de la réponse.
fn logged_in(headers: &HeaderMap, client: &ClientInfo, session: Session) -> Response {
    if client.app.is_some() {
        let data = LoginData { two_factor: false, challenge: None, session: Some(app_session(session)) };
        return Json(HttpResponse::ok(data)).into_response();
    }

    let data = LoginData { two_factor: false, challenge: None, session: None };
    signed_in(headers, &session, Json(HttpResponse::ok(data)))
}

/// Les jetons d'une session, tels qu'une application les garde.
fn app_session(session: Session) -> AppSessionData {
    AppSessionData {
        session_id: session.id,
        token_type: "Bearer",
        access_token: session.access_token,
        expires_in: session.expires_in,
        refresh_token: session.refresh_token,
        refresh_expires_in: session.refresh_expires_in,
    }
}

/// Le refresh token présenté : celui du corps (application), sinon le cookie
/// (navigateur).
fn presented_refresh_token<'a>(headers: &'a HeaderMap, body: Option<&'a RefreshRequest>) -> Option<&'a str> {
    body.map(|request| request.refresh_token.as_str()).or_else(|| refresh_token_from(headers))
}

/// `response`, avec les deux cookies de session effacés.
fn signed_out(headers: &HeaderMap, response: impl IntoResponse) -> Response {
    let secure = is_https(headers);

    (
        AppendHeaders([
            (SET_COOKIE, logout_cookie(secure)),
            (SET_COOKIE, clear_refresh_cookie(REFRESH_COOKIE_PATH, secure)),
        ]),
        response,
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use std::net::SocketAddr;

    use axum::body::{Body, to_bytes};
    use axum::extract::ConnectInfo;
    use axum::http::{Request, StatusCode};
    use serde_json::{Value, json};
    use tower::ServiceExt;

    use super::*;
    use crate::test_support::{PASSWORD, TestServer};

    /// Envoie une requête JSON au contrôleur ; rend le statut, les en-têtes et le corps.
    async fn call(state: &AppState, path: &str, headers: &[(&str, &str)], body: Value) -> (StatusCode, HeaderMap, Value) {
        let mut request = Request::post(format!("/auth{path}")).header("content-type", "application/json");
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let mut request = request.body(Body::from(body.to_string())).unwrap();
        request.extensions_mut().insert(ConnectInfo("192.0.2.30:4000".parse::<SocketAddr>().unwrap()));

        let router = axum::Router::new().nest(AuthController::prefix(), AuthController::router()).with_state(state.clone());
        let response = router.oneshot(request).await.unwrap();
        let (status, headers) = (response.status(), response.headers().clone());
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (status, headers, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    const APP: [(&str, &str); 2] = [("x-rustmusic-client", "desktop"), ("x-rustmusic-device", "PC du salon")];

    #[tokio::test]
    async fn a_browser_gets_cookies_and_no_token_in_the_body() {
        let server = TestServer::with_admin().await;
        let (status, headers, body) = call(&server.state, "/login", &[], json!({ "login": "david", "password": PASSWORD })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["valid"], true);
        assert!(body["data"]["session"].is_null(), "aucun jeton lisible par le script de la page");
        assert!(headers.get_all(SET_COOKIE).iter().count() >= 2, "access et refresh en cookies");

        server.cleanup().await;
    }

    #[tokio::test]
    async fn an_app_gets_bearer_tokens_then_renews_and_logs_out() {
        let server = TestServer::with_admin().await;
        let state = &server.state;

        let (_, headers, body) = call(state, "/login", &APP, json!({ "login": "david", "password": PASSWORD })).await;
        assert!(headers.get(SET_COOKIE).is_none(), "une application n'a pas de cookies");
        let session = &body["data"]["session"];
        assert_eq!(session["token_type"], "Bearer");
        let refresh = session["refresh_token"].as_str().unwrap().to_string();
        let session_id = session["session_id"].as_str().unwrap().to_string();

        // Renouvellement : même appareil, nouveau refresh token.
        let (status, _, body) = call(state, "/refresh", &APP, json!({ "refresh_token": refresh })).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["data"]["session_id"], session_id.as_str());
        let renewed = body["data"]["refresh_token"].as_str().unwrap().to_string();
        assert_ne!(renewed, refresh);

        // Déconnexion : le refresh token ne renouvelle plus rien.
        let (status, _, _) = call(state, "/logout", &APP, json!({ "refresh_token": renewed })).await;
        assert_eq!(status, StatusCode::OK);
        let (status, _, _) = call(state, "/refresh", &APP, json!({ "refresh_token": renewed })).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);

        server.cleanup().await;
    }

    #[tokio::test]
    async fn a_page_cannot_pass_itself_off_as_an_app() {
        let server = TestServer::with_admin().await;
        let headers = [APP[0], APP[1], ("sec-fetch-mode", "cors")];
        let (_, response_headers, body) = call(&server.state, "/login", &headers, json!({ "login": "david", "password": PASSWORD })).await;

        assert!(body["data"]["session"].is_null());
        assert!(response_headers.get(SET_COOKIE).is_some());

        server.cleanup().await;
    }

    #[tokio::test]
    async fn wrong_credentials_are_a_form_error_not_a_crash() {
        let server = TestServer::with_admin().await;
        let (status, _, body) = call(&server.state, "/login", &APP, json!({ "login": "david", "password": "Mauvais-Passe1!" })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["valid"], false);
        assert_eq!(body["errors"]["credentials"], "Identifiant ou mot de passe incorrect.");

        server.cleanup().await;
    }
}
