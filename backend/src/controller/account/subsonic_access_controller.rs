//! Accès des applications mobiles (API compatible Subsonic) pour le profil
//! actif : un identifiant et un mot de passe d'application, montré une seule
//! fois, régénérable et révocable. Jamais le mot de passe du compte.

use axum::Json;
use axum::extract::State;
use karbon::error::AppError;
use karbon::http::AppState;
use karbon::security::Crypto;
use serde_json::json;

use crate::repository::profil::ProfilRepository;
use crate::repository::subsonic::SubsonicRepository;
use crate::repository::user::UserRepository;
use crate::security::guard::ActiveProfil;
use crate::utils::http::http_response::HttpResponse;
use crate::utils::http::command_reply::Reply;

/// `Jean Dupont` → `jean-dupont` : lettres, chiffres et tirets.
fn slug(text: &str) -> String {
    let mut slug = String::new();
    for c in text.to_lowercase().chars() {
        // Accents courants ramenés à leur lettre
        let c = match c {
            'à' | 'â' | 'ä' | 'á' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            other => other,
        };
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    slug.trim_end_matches('-').to_string()
}

pub struct SubsonicAccessController;

#[karbon::controller(prefix = "/account/subsonic")]
impl SubsonicAccessController {

    #[karbon::get("/")]
    async fn show(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        let access = SubsonicRepository::find_by_profile(state.db.pool(), profil.id).await?;
        Ok(Json(HttpResponse::ok(json!(access))))
    }

    /// Nouveau mot de passe d'application (l'ancien cesse de fonctionner).
    #[karbon::post("/")]
    async fn generate(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        let pool = state.db.pool();
        let login = match SubsonicRepository::find_by_profile(pool, profil.id).await? {
            Some(existing) => existing.login,
            None => {
                let user = UserRepository::find_by_id(&state, &profil.user_id).await?.ok_or_else(|| AppError::NotFound("Compte introuvable.".into()))?;
                let name = ProfilRepository::find_owned(&state, profil.id, &profil.user_id).await?.map(|p| p.name).unwrap_or_default();
                // Le compte, puis le profil s'il porte un autre nom (un identifiant par profil)
                let base = match slug(&name) {
                    profile if profile.is_empty() || profile == slug(&user.username) => slug(&user.username),
                    profile => format!("{}.{profile}", slug(&user.username)),
                };
                let mut login = base.clone();
                let mut n = 2;
                while SubsonicRepository::login_taken(pool, &login, profil.id).await? {
                    login = format!("{base}{n}");
                    n += 1;
                }
                login
            }
        };

        let password = Crypto::random_token(24);
        SubsonicRepository::upsert(pool, profil.id, &login, &password).await?;
        Ok(Json(HttpResponse::ok(json!({ "login": login, "password": password }))))
    }

    #[karbon::delete("/")]
    async fn revoke(State(state): State<AppState>, profil: ActiveProfil) -> Reply {
        SubsonicRepository::delete(state.db.pool(), profil.id).await?;
        Ok(Json(HttpResponse::ok(json!(null))))
    }
}

#[cfg(test)]
mod tests {
    use super::slug;

    #[test]
    fn logins_are_plain_ascii() {
        assert_eq!(slug("Jean Dupont"), "jean-dupont");
        assert_eq!(slug("  Salon / Hi-Fi  "), "salon-hi-fi");
        assert_eq!(slug("Éva"), "eva");
    }
}
