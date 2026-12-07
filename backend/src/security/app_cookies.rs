//! Les applications RustMusic (Desktop, mobile) n'ont pas de cookie CSRF.
//!
//! Elles s'authentifient par jeton (`Authorization: Bearer`), que la protection CSRF de
//! Karbon laisse passer. Mais leur pile HTTP (URLSession sur iPhone…) garde les cookies
//! que le serveur pose : le `csrf_token` reçu sur un GET revient avec la connexion, sans
//! l'en-tête `X-CSRF-Token` qu'un navigateur y joint, et Karbon refuse la requête
//! (« CSRF token mismatch ») avant le contrôleur. Une application dont la session venait
//! d'expirer ne pouvait plus se connecter du tout.
//!
//! Chaque réponse à une application efface donc ce cookie (`Max-Age=0`) : sa requête
//! suivante part sans. Karbon, voyant un `csrf_token` déjà posé dans la réponse, n'en
//! émet pas d'autre. Rien n'est relâché pour un navigateur : il envoie toujours ses
//! en-têtes `Sec-Fetch-*` et n'est jamais pris pour une application (cf. [`AppClient`]),
//! et une page d'un autre site ne peut pas poser `X-RustMusic-Client` sans l'accord CORS
//! que le serveur ne donne pas.

use axum::extract::Request;
use axum::http::HeaderValue;
use axum::http::header::SET_COOKIE;
use axum::middleware::Next;
use axum::response::Response;

use crate::request::client::AppClient;

const CLEAR_CSRF_COOKIE: &str = "csrf_token=; Path=/; SameSite=Strict; Max-Age=0";

pub async fn clear_app_csrf_cookie(request: Request, next: Next) -> Response {
    let app = AppClient::from_headers(request.headers()).is_some();
    let mut response = next.run(request).await;
    if app {
        response.headers_mut().append(SET_COOKIE, HeaderValue::from_static(CLEAR_CSRF_COOKIE));
    }
    response
}

#[cfg(test)]
mod tests {
    use axum::Router;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use axum::middleware::{from_fn, Next};
    use axum::routing::{get, post};
    use karbon::http::middleware::{CsrfConfig, csrf_protection_with};
    use tower::ServiceExt;

    use super::*;

    /// Même ordre qu'en production : la protection CSRF de Karbon à l'extérieur, la nôtre dedans.
    fn app() -> Router {
        Router::new()
            .route("/api/server", get(|| async { "ok" }))
            .route("/api/auth/login", post(|| async { "ok" }))
            .layer(from_fn(clear_app_csrf_cookie))
            .layer(from_fn(|req: axum::extract::Request, next: Next| csrf_protection_with(CsrfConfig::default(), req, next)))
    }

    fn cookies(response: &Response) -> Vec<String> {
        response.headers().get_all(SET_COOKIE).iter().filter_map(|v| v.to_str().ok().map(String::from)).collect()
    }

    #[tokio::test]
    async fn an_app_gets_no_csrf_cookie_and_loses_the_one_it_kept() {
        let get = Request::get("/api/server").header("x-rustmusic-client", "mobile").header("cookie", "csrf_token=ancien").body(Body::empty()).unwrap();
        let response = app().oneshot(get).await.unwrap();
        assert_eq!(cookies(&response), [CLEAR_CSRF_COOKIE]);

        // Sans le cookie (effacé), la connexion passe.
        let login = Request::post("/api/auth/login").header("x-rustmusic-client", "mobile").body(Body::empty()).unwrap();
        assert_eq!(app().oneshot(login).await.unwrap().status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn a_browser_keeps_its_csrf_protection() {
        // Un navigateur reçoit son jeton, même s'il se déclare application.
        let get = Request::get("/api/server").header("x-rustmusic-client", "mobile").header("sec-fetch-mode", "cors").body(Body::empty()).unwrap();
        let set = cookies(&app().oneshot(get).await.unwrap());
        assert!(set.len() == 1 && set[0].starts_with("csrf_token=") && !set[0].contains("Max-Age=0"));

        // Son POST avec le cookie mais sans l'en-tête reste refusé.
        let post = Request::post("/api/auth/login").header("cookie", "csrf_token=jeton").header("sec-fetch-mode", "cors").body(Body::empty()).unwrap();
        assert_eq!(app().oneshot(post).await.unwrap().status(), StatusCode::FORBIDDEN);
    }
}
