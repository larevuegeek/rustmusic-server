//! Prédicats de validation des adresses web.

/// Adresse web absolue en `http://` ou `https://`, avec un hôte, sans espace.
pub fn validate_http_url(value: &str) -> bool {
    let rest = value
        .strip_prefix("https://")
        .or_else(|| value.strip_prefix("http://"));

    let Some(rest) = rest else {
        return false;
    };

    let host = rest.split(['/', '?', '#']).next().unwrap_or("");

    !host.is_empty() && !value.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Hôtes d'où le serveur accepte de télécharger une image : les CDN des
/// sources de métadonnées (Deezer, Cover Art Archive). Une adresse libre
/// ferait du serveur un relais vers son réseau local.
const IMAGE_HOSTS: [&str; 4] = ["dzcdn.net", "deezer.com", "coverartarchive.org", "archive.org"];

/// Adresse `https://` d'une image hébergée par une source de métadonnées.
pub fn validate_image_source_url(value: &str) -> bool {
    let Some(rest) = value.strip_prefix("https://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    // Pas d'identifiants ni de port : « https://deezer.com@10.0.0.1 » est refusé
    if authority.contains(['@', ':']) {
        return false;
    }
    let host = authority.to_ascii_lowercase();

    validate_http_url(value)
        && IMAGE_HOSTS.iter().any(|allowed| host == *allowed || host.ends_with(&format!(".{allowed}")))
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn http_url_needs_scheme_and_host() {
        assert!(validate_http_url("https://musique.exemple.com"));
        assert!(validate_http_url("http://192.168.1.10:3000/"));
        assert!(!validate_http_url("musique.exemple.com"));
        assert!(!validate_http_url("https://"));
        assert!(!validate_http_url("javascript:alert(1)"));
        assert!(!validate_http_url("https://a b.com"));
    }

    #[test]
    fn image_source_url_only_trusts_metadata_cdns() {
        assert!(validate_image_source_url("https://e-cdns-images.dzcdn.net/images/cover/x/1000x1000.jpg"));
        assert!(validate_image_source_url("https://coverartarchive.org/release/abc/front"));
        assert!(!validate_image_source_url("http://e-cdns-images.dzcdn.net/x.jpg"));
        assert!(!validate_image_source_url("https://dzcdn.net.evil.com/x.jpg"));
        assert!(!validate_image_source_url("https://deezer.com@192.168.1.1/x.jpg"));
        assert!(!validate_image_source_url("https://127.0.0.1/x.jpg"));
    }
}
