//! Images à intégrer aux tags : dossier de transit, image envoyée par le navigateur ou
//! téléchargée depuis une source en ligne, préparée pour aperçu avant validation.

use base64::engine::general_purpose;
use base64::Engine;
use serde::Serialize;

use crate::core::audio_metadata::injector::image_prep;
use crate::utils::http::command_reply::CommandError;

/// Le dossier de transit des images à intégrer (envoyées ou téléchargées).
pub fn staging_dir() -> std::path::PathBuf {
    let dir = crate::app::platform::paths::app_data_dir().join("tag-images");
    // Un échec ressort à l'écriture de l'image, avec son chemin.
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Le chemin d'une image du dossier de transit, et d'aucun autre.
pub(crate) fn staged_image(path: &str) -> Result<std::path::PathBuf, String> {
    let refused = || "Image inconnue : envoyez-la ou téléchargez-la d'abord.".to_string();
    let root = staging_dir().canonicalize().map_err(|_| refused())?;
    let file = std::path::Path::new(path).canonicalize().map_err(|_| refused())?;
    if file.parent() != Some(root.as_path()) {
        return Err(refused());
    }
    Ok(file)
}

/// Une image envoyée par le navigateur : posée dans le dossier de transit,
/// puis préparée comme une image téléchargée.
pub async fn prepare_image_upload(bytes: Vec<u8>) -> Result<DownloadedImageView, CommandError> {
    if bytes.is_empty() {
        return Err(CommandError::invalid("image_empty", "L'image est vide."));
    }
    if bytes.len() > MAX_DOWNLOAD_BYTES {
        return Err(CommandError::invalid("image_too_large", format!("Image trop lourde ({} Mo).", bytes.len() / (1024 * 1024))));
    }
    let prepared = tokio::task::spawn_blocking({
        let bytes = bytes.clone();
        move || image_prep::prepare(&bytes).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("Préparation de l'image : {e}"))??;

    // Nom tiré du contenu : renvoyer la même image réécrit le même fichier
    let name = format!("upload-{}.{}", image_prep::image_id(&bytes), image_extension(&bytes));
    let path = staging_dir().join(name);
    std::fs::write(&path, &bytes).map_err(|e| format!("Écriture du fichier temporaire : {e}"))?;

    let encoded = general_purpose::STANDARD.encode(&prepared.data);
    Ok(DownloadedImageView {
        path: path.to_string_lossy().to_string(),
        src: format!("data:{};base64,{}", prepared.mime_type, encoded),
        mime_type: prepared.mime_type,
        width: prepared.width,
        height: prepared.height,
        bytes: prepared.data.len(),
        original_bytes: prepared.original_bytes,
        recompressed: prepared.recompressed,
    })
}

/// Une image téléchargée, prête à rejoindre la liste des médias.
#[derive(Debug, Serialize)]
pub struct DownloadedImageView {
    /// Chemin du fichier temporaire contenant les octets **d'origine**.
    ///
    /// C'est lui qu'on renverra dans `ImageSlotPayload.path` : l'écriture
    /// relit et prépare elle-même, exactement comme pour une image du disque.
    /// Faire transiter les octets par le pont IPC dans les deux sens n'aurait
    /// aucun intérêt.
    pub path: String,
    pub src: String,
    pub mime_type: String,
    pub width: u32,
    pub height: u32,
    pub bytes: usize,
    pub original_bytes: usize,
    pub recompressed: bool,
}

/// Poids maximal accepté pour une image téléchargée.
///
/// Une pochette dépasse rarement 2 Mo. La borne est là pour qu'une URL
/// inattendue ne remplisse pas le disque temporaire.
const MAX_DOWNLOAD_BYTES: usize = 20 * 1024 * 1024;

/// Devine l'extension d'une image à ses premiers octets.
///
/// Le nom du fichier temporaire n'a aucune valeur fonctionnelle — la
/// préparation lit les octets, jamais l'extension — mais un `.jpg` qui
/// contient du PNG est le genre de détail qui fait perdre une heure plus tard.
fn image_extension(bytes: &[u8]) -> &'static str {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => "png",
        [0xFF, 0xD8, ..] => "jpg",
        [b'G', b'I', b'F', ..] => "gif",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "webp",
        _ => "img",
    }
}

/// Télécharge une image et l'apprête, pour aperçu avant validation.
///
/// Le pendant distant de `prepare_image`, pour la pochette que propose une
/// source en ligne. Comme lui, il montre le résultat réel : on ne valide pas à
/// l'aveugle une image qu'on n'a pas vue à côté de celle qu'elle remplace.
pub async fn prepare_image_from_url(url: String) -> Result<DownloadedImageView, CommandError> {
    // Les redirections restent chez les sources de confiance (CAA → archive.org)
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() < 5 && crate::validator::url::validate_image_source_url(attempt.url().as_str()) {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .map_err(|e| format!("Client HTTP : {e}"))?;

    let response = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Téléchargement de l'image : {e}"))?;

    if !response.status().is_success() {
        return Err(CommandError::unavailable("image_download_failed", format!("Téléchargement de l'image impossible ({}).", response.status())));
    }

    let bytes = response
        .bytes()
        .await
        .map_err(|e| format!("Lecture de l'image : {e}"))?
        .to_vec();

    if bytes.is_empty() {
        return Err(CommandError::invalid("image_empty", "L'image est vide."));
    }
    if bytes.len() > MAX_DOWNLOAD_BYTES {
        return Err(CommandError::invalid("image_too_large", format!(
            "Image trop lourde ({} Mo).",
            bytes.len() / (1024 * 1024)
        )));
    }

    // Redimensionner et réencoder est du calcul pur : sur la boucle asynchrone,
    // une pochette de 1000 px bloquerait tout le reste le temps du traitement.
    let prepared = tokio::task::spawn_blocking({
        let bytes = bytes.clone();
        move || image_prep::prepare(&bytes).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("Préparation de l'image : {e}"))??;

    // Nom déterministe : redemander deux fois la même pochette réécrit le même
    // fichier au lieu d'en semer un nouveau à chaque clic.
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(&url, &mut hasher);
    let name = format!(
        "rustmusic-cover-{:016x}.{}",
        std::hash::Hasher::finish(&hasher),
        image_extension(&bytes)
    );
    let path = staging_dir().join(name);
    std::fs::write(&path, &bytes)
        .map_err(|e| format!("Écriture du fichier temporaire : {e}"))?;

    let encoded = general_purpose::STANDARD.encode(&prepared.data);
    Ok(DownloadedImageView {
        path: path.to_string_lossy().to_string(),
        src: format!("data:{};base64,{}", prepared.mime_type, encoded),
        mime_type: prepared.mime_type,
        width: prepared.width,
        height: prepared.height,
        bytes: prepared.data.len(),
        original_bytes: prepared.original_bytes,
        recompressed: prepared.recompressed,
    })
}
