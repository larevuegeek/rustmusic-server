//! Le protocole Subsonic (1.16.1, extensions OpenSubsonic) : paramètres,
//! authentification, enveloppe des réponses en JSON (`f=json`) ou en XML.
//!
//! Chaque requête porte `u` (identifiant d'application du profil) et soit
//! `t` = md5(mot de passe + `s`), soit `p` (en clair ou `enc:` hexadécimal).

use std::collections::HashMap;

use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};
use serde_json::{Map, Value, json};
use sqlx::SqlitePool;

use crate::repository::subsonic::{SubsonicCredential, SubsonicRepository};

pub const API_VERSION: &str = "1.16.1";

/// Erreur au sens Subsonic (code numérique du protocole).
#[derive(Debug, Clone, PartialEq)]
pub struct SubsonicError {
    pub code: u32,
    pub message: String,
}

impl SubsonicError {
    pub fn missing(param: &str) -> Self {
        Self { code: 10, message: format!("Paramètre requis manquant : {param}") }
    }
    pub fn credentials() -> Self {
        Self { code: 40, message: "Identifiant ou mot de passe incorrect.".into() }
    }
    pub fn not_found(what: &str) -> Self {
        Self { code: 70, message: format!("{what} introuvable.") }
    }
    pub fn generic(message: impl Into<String>) -> Self {
        Self { code: 0, message: message.into() }
    }
}

/// Paramètres de l'adresse et du formulaire ; une clé peut se répéter (`id=1&id=2`).
#[derive(Debug, Default)]
pub struct Params(HashMap<String, Vec<String>>);

impl Params {
    pub fn parse(parts: &[&str]) -> Self {
        let mut map: HashMap<String, Vec<String>> = HashMap::new();
        for part in parts {
            for pair in part.split('&').filter(|p| !p.is_empty()) {
                let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
                let decode = |v: &str| urlencoding::decode(&v.replace('+', " ")).map(|c| c.into_owned()).unwrap_or_default();
                map.entry(decode(key)).or_default().push(decode(value));
            }
        }
        Self(map)
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).and_then(|values| values.first()).map(String::as_str).filter(|v| !v.is_empty())
    }

    pub fn all(&self, key: &str) -> Vec<String> {
        self.0.get(key).cloned().unwrap_or_default()
    }

    pub fn require(&self, key: &str) -> Result<&str, SubsonicError> {
        self.get(key).ok_or_else(|| SubsonicError::missing(key))
    }

    pub fn number(&self, key: &str, default: i64) -> i64 {
        self.get(key).and_then(|v| v.parse().ok()).unwrap_or(default)
    }

    pub fn json(&self) -> bool {
        matches!(self.get("f"), Some("json" | "jsonp"))
    }
}

/// Vérifie `u` et `t`+`s` (ou `p`) ; rend l'accès du profil.
pub async fn authenticate(pool: &SqlitePool, params: &Params) -> Result<SubsonicCredential, SubsonicError> {
    let login = params.require("u")?;
    let credential = SubsonicRepository::find_by_login(pool, login)
        .await
        .map_err(|e| SubsonicError::generic(e.to_string()))?
        .ok_or_else(SubsonicError::credentials)?;

    let valid = match (params.get("t"), params.get("s"), params.get("p")) {
        (Some(token), Some(salt), _) => token.eq_ignore_ascii_case(&format!("{:x}", md5::compute(format!("{}{salt}", credential.password)))),
        (_, _, Some(password)) => decode_password(password).is_some_and(|plain| constant_eq(&plain, &credential.password)),
        _ => return Err(SubsonicError::missing("t")),
    };
    if !valid {
        return Err(SubsonicError::credentials());
    }
    if let Err(e) = SubsonicRepository::touch(pool, credential.profil_id).await {
        tracing::warn!("Subsonic : dernière connexion de « {login} » non notée : {e}");
    }
    Ok(credential)
}

/// `p` en clair, ou `enc:` suivi de l'hexadécimal du mot de passe.
fn decode_password(value: &str) -> Option<String> {
    match value.strip_prefix("enc:") {
        Some(hex) if hex.len() % 2 == 0 => {
            let bytes: Option<Vec<u8>> = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok()).collect();
            bytes.and_then(|b| String::from_utf8(b).ok())
        }
        Some(_) => None,
        None => Some(value.to_string()),
    }
}

fn constant_eq(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// La réponse Subsonic : `body` (objet) fusionné dans l'enveloppe, ou l'erreur.
pub fn respond(json_format: bool, result: Result<Value, SubsonicError>) -> Response {
    let mut envelope = Map::new();
    envelope.insert("status".into(), json!(if result.is_ok() { "ok" } else { "failed" }));
    envelope.insert("version".into(), json!(API_VERSION));
    envelope.insert("type".into(), json!("rustmusic"));
    envelope.insert("serverVersion".into(), json!(env!("CARGO_PKG_VERSION")));
    envelope.insert("openSubsonic".into(), json!(true));
    match result {
        Ok(Value::Object(body)) => envelope.extend(body),
        Ok(_) => {}
        Err(error) => {
            envelope.insert("error".into(), json!({ "code": error.code, "message": error.message }));
        }
    }

    if json_format {
        let body = json!({ "subsonic-response": Value::Object(envelope) });
        ([(CONTENT_TYPE, "application/json")], body.to_string()).into_response()
    } else {
        let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>");
        let mut root = envelope;
        root.insert("xmlns".into(), json!("http://subsonic.org/restapi"));
        write_xml(&mut xml, "subsonic-response", &Value::Object(root));
        ([(CONTENT_TYPE, "text/xml; charset=utf-8")], xml).into_response()
    }
}

/// JSON → XML à la manière de Subsonic : les valeurs simples deviennent des
/// attributs, les objets des éléments, les tableaux des éléments répétés.
fn write_xml(out: &mut String, name: &str, value: &Value) {
    match value {
        Value::Array(items) => items.iter().for_each(|item| write_xml(out, name, item)),
        Value::Object(map) => {
            out.push('<');
            out.push_str(name);
            for (key, field) in map {
                let text = match field {
                    Value::String(s) => Some(s.clone()),
                    Value::Number(n) => Some(n.to_string()),
                    Value::Bool(b) => Some(b.to_string()),
                    _ => None,
                };
                if let Some(text) = text {
                    out.push_str(&format!(" {key}=\"{}\"", escape(&text)));
                }
            }
            let children: Vec<(&String, &Value)> = map.iter().filter(|(_, v)| v.is_object() || v.is_array()).collect();
            if children.is_empty() {
                out.push_str("/>");
            } else {
                out.push('>');
                for (key, child) in children {
                    write_xml(out, key, child);
                }
                out.push_str(&format!("</{name}>"));
            }
        }
        Value::Null => {}
        scalar => out.push_str(&format!("<{name}>{}</{name}>", escape(&scalar.to_string()))),
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn params_decode_and_repeat() {
        let params = Params::parse(&["u=alice&id=1&id=2&query=daft+punk%20live", "f=json"]);
        assert_eq!(params.get("u"), Some("alice"));
        assert_eq!(params.all("id"), vec!["1", "2"]);
        assert_eq!(params.get("query"), Some("daft punk live"));
        assert!(params.json());
    }

    #[test]
    fn hex_passwords_are_decoded() {
        assert_eq!(decode_password("enc:736563726574").as_deref(), Some("secret"));
        assert_eq!(decode_password("secret").as_deref(), Some("secret"));
        assert_eq!(decode_password("enc:7"), None);
    }

    #[test]
    fn xml_uses_attributes_and_repeated_elements() {
        let mut xml = String::new();
        write_xml(&mut xml, "artists", &json!({ "ignoredArticles": "The", "index": [{ "name": "A", "artist": [{ "id": "ar-1", "name": "Abba & co" }] }] }));
        assert_eq!(xml, r#"<artists ignoredArticles="The"><index name="A"><artist id="ar-1" name="Abba &amp; co"/></index></artists>"#);
    }

    use crate::test_support::TestServer;

    /// Un profil de David avec l'accès Subsonic `david` / `s3cret`.
    async fn server_with_access() -> TestServer {
        let server = TestServer::with_admin().await;
        let profil = server.add_profil("user-1", "David").await;
        sqlx::query("INSERT INTO subsonic_credentials (profil_id, login, password) VALUES (?, 'david', 's3cret')")
            .bind(profil)
            .execute(server.state.db.pool())
            .await
            .unwrap();
        server
    }

    async fn code(pool: &SqlitePool, query: &str) -> Result<i64, u32> {
        authenticate(pool, &Params::parse(&[query])).await.map(|c| c.profil_id).map_err(|e| e.code)
    }

    #[tokio::test]
    async fn token_and_password_forms_are_accepted() {
        let server = server_with_access().await;
        let pool = server.state.db.pool();

        // Jeton : md5(mot de passe + sel), en minuscules ou majuscules.
        let token = format!("{:x}", md5::compute("s3cretabc123"));
        assert!(code(pool, &format!("u=david&t={token}&s=abc123")).await.is_ok());
        assert!(code(pool, &format!("u=david&t={}&s=abc123", token.to_uppercase())).await.is_ok());
        // Mot de passe en clair ou en hexadécimal.
        assert!(code(pool, "u=david&p=s3cret").await.is_ok());
        assert!(code(pool, "u=david&p=enc:733363726574").await.is_ok());

        let used: Option<String> = sqlx::query_scalar("SELECT last_used_at FROM subsonic_credentials WHERE login = 'david'")
            .fetch_one(pool)
            .await
            .unwrap();
        assert!(used.is_some(), "l'usage de l'accès est noté");

        server.cleanup().await;
    }

    #[tokio::test]
    async fn wrong_or_missing_credentials_are_refused_with_subsonic_codes() {
        let server = server_with_access().await;
        let pool = server.state.db.pool();

        let wrong_token = format!("{:x}", md5::compute("autreabc123"));
        assert_eq!(code(pool, &format!("u=david&t={wrong_token}&s=abc123")).await, Err(40));
        assert_eq!(code(pool, "u=david&p=mauvais").await, Err(40));
        assert_eq!(code(pool, "u=david&p=enc:zz").await, Err(40));
        assert_eq!(code(pool, "u=inconnu&p=s3cret").await, Err(40));
        // Paramètres manquants : code 10.
        assert_eq!(code(pool, "p=s3cret").await, Err(10));
        assert_eq!(code(pool, "u=david").await, Err(10));

        server.cleanup().await;
    }

}
