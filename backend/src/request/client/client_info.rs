//! Le client derrière une requête : IP, navigateur, système, type d'appareil.
//!
//! Sert à décrire les sessions (l'utilisateur doit reconnaître une session
//! qu'il n'a pas ouverte) et l'historique des connexions.

use std::net::SocketAddr;

use axum::extract::{ConnectInfo, FromRequestParts};
use axum::http::request::Parts;
use karbon::http::AppState;
use karbon::util::HttpHelper;

/// Déclarer `client: ClientInfo` dans un handler suffit : l'extracteur ne
/// rejette jamais, un champ inconnu reste vide.
#[derive(Debug, Clone, Default)]
pub struct ClientInfo {
    /// IP réelle du client : celle d'`X-Forwarded-For` n'est crue que si la
    /// connexion vient d'un proxy de confiance (`TRUSTED_PROXIES`).
    pub ip: Option<String>,
    pub user_agent: String,
    pub browser: Option<String>,
    pub os: Option<String>,
    /// `desktop` | `mobile` | `bot`
    pub device_type: String,
    /// Une application RustMusic (Desktop, mobile), pas un navigateur.
    pub app: Option<AppClient>,
}

/// En-tête par lequel une application RustMusic se déclare : `desktop` ou `mobile`.
pub const APP_CLIENT_HEADER: &str = "x-rustmusic-client";

/// En-tête du nom de l'appareil choisi dans l'application (« iPhone de David »).
pub const APP_DEVICE_HEADER: &str = "x-rustmusic-device";

/// Une application RustMusic. Elle garde ses jetons elle-même : la connexion
/// et le renouvellement les lui donnent dans le corps des réponses, pas en
/// cookies.
#[derive(Debug, Clone, PartialEq)]
pub struct AppClient {
    /// `desktop` | `mobile`
    pub kind: &'static str,
    /// Nom de l'appareil, borné à la colonne `client_name` (100).
    pub device: Option<String>,
}

impl AppClient {
    /// L'application déclarée par la requête. Un navigateur n'en est jamais
    /// une : il envoie toujours les en-têtes `Sec-Fetch-*`, qu'un script ne
    /// peut ni poser ni retirer. Une faille XSS ne peut donc pas se faire
    /// passer pour une application et lire les jetons qu'elle recevrait.
    pub fn from_headers(headers: &axum::http::HeaderMap) -> Option<Self> {
        if headers.keys().any(|name| name.as_str().starts_with("sec-fetch-")) {
            return None;
        }

        let kind = match headers.get(APP_CLIENT_HEADER)?.to_str().ok()?.trim().to_ascii_lowercase().as_str() {
            "desktop" => "desktop",
            "mobile" => "mobile",
            _ => return None,
        };

        let device = headers
            .get(APP_DEVICE_HEADER)
            .and_then(|value| value.to_str().ok())
            .map(|name| name.chars().filter(|c| !c.is_control()).take(100).collect::<String>())
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty());

        Some(Self { kind, device })
    }
}

impl ClientInfo {
    /// Type de session rangé dans `user_device_sessions.client_type`.
    pub fn client_type(&self) -> &str {
        self.app.as_ref().map_or("web", |app| app.kind)
    }

    /// Nom lisible de la session : « Firefox sur Windows », ou le nom que
    /// l'application donne à son appareil.
    pub fn session_name(&self) -> String {
        if let Some(app) = &self.app {
            return app.device.clone().unwrap_or_else(|| match app.kind {
                "mobile" => "RustMusic Mobile".to_string(),
                _ => "RustMusic Desktop".to_string(),
            });
        }

        match (&self.browser, &self.os) {
            (Some(browser), Some(os)) => format!("{browser} sur {os}"),
            (Some(browser), None) => browser.clone(),
            (None, Some(os)) => format!("Navigateur sur {os}"),
            (None, None) => "Navigateur web".to_string(),
        }
    }

    fn from_parts_with(parts: &Parts, trusted_proxies: &[String]) -> Self {
        let user_agent = HttpHelper::parse_user_agent_from_headers(&parts.headers);

        let ip = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|ConnectInfo(peer)| HttpHelper::client_ip_trusted(&parts.headers, peer.ip(), trusted_proxies).to_string());

        let app = AppClient::from_headers(&parts.headers);

        let device_type = if let Some(app) = &app {
            app.kind
        } else if user_agent.is_bot {
            "bot"
        } else if user_agent.is_mobile {
            "mobile"
        } else {
            "desktop"
        };

        Self {
            ip,
            //Bornée à la taille des colonnes `user_agent` (500)
            user_agent: user_agent.raw.chars().take(500).collect(),
            //« Other » = navigateur non reconnu par Karbon : autant ne rien dire
            browser: user_agent.browser.filter(|browser| browser != "Other"),
            os: user_agent.os.filter(|os| os != "Other"),
            device_type: device_type.to_string(),
            app,
        }
    }
}

impl FromRequestParts<AppState> for ClientInfo {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        Ok(Self::from_parts_with(parts, &state.config.trusted_proxies))
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::Request;

    fn parts(headers: &[(&str, &str)], peer: &str) -> Parts {
        let mut request = Request::builder();
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let mut request = request.body(()).unwrap();
        request.extensions_mut().insert(ConnectInfo(peer.parse::<SocketAddr>().unwrap()));
        request.into_parts().0
    }

    #[test]
    fn forwarded_ip_is_only_believed_from_a_trusted_proxy() {
        let headers = [("x-forwarded-for", "203.0.113.7")];

        let direct = ClientInfo::from_parts_with(&parts(&headers, "198.51.100.1:5000"), &[]);
        assert_eq!(direct.ip.as_deref(), Some("198.51.100.1"));

        let proxied = ClientInfo::from_parts_with(&parts(&headers, "127.0.0.1:5000"), &["127.0.0.1".into()]);
        assert_eq!(proxied.ip.as_deref(), Some("203.0.113.7"));
    }

    #[test]
    fn describes_the_browser() {
        let ua = "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:133.0) Gecko/20100101 Firefox/133.0";
        let client = ClientInfo::from_parts_with(&parts(&[("user-agent", ua)], "127.0.0.1:1"), &[]);

        assert_eq!(client.device_type, "desktop");
        assert!(client.session_name().starts_with("Firefox"), "{}", client.session_name());
        assert_eq!(client.client_type(), "web");
    }

    #[test]
    fn an_app_declares_itself_and_names_its_device() {
        let headers = [("x-rustmusic-client", "Mobile"), ("x-rustmusic-device", "  iPhone de David\t ")];
        let client = ClientInfo::from_parts_with(&parts(&headers, "127.0.0.1:1"), &[]);

        assert_eq!(client.client_type(), "mobile");
        assert_eq!(client.device_type, "mobile");
        assert_eq!(client.session_name(), "iPhone de David");

        let unnamed = ClientInfo::from_parts_with(&parts(&[("x-rustmusic-client", "desktop")], "127.0.0.1:1"), &[]);
        assert_eq!(unnamed.session_name(), "RustMusic Desktop");
    }

    #[test]
    fn a_browser_is_never_an_app() {
        let headers = [("x-rustmusic-client", "desktop"), ("sec-fetch-mode", "cors")];
        let client = ClientInfo::from_parts_with(&parts(&headers, "127.0.0.1:1"), &[]);
        assert!(client.app.is_none());

        let unknown = ClientInfo::from_parts_with(&parts(&[("x-rustmusic-client", "tv")], "127.0.0.1:1"), &[]);
        assert!(unknown.app.is_none());
    }
}
