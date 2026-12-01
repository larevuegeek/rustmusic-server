use axum::body::Bytes;
use axum::extract::Multipart;
use karbon::error::{AppError, AppResult};

/// Le fichier d'un envoi `multipart/form-data`.
pub enum Upload {
    /// Aucun fichier dans l'envoi.
    Missing,
    /// Plus lourd que la limite de la route.
    TooLarge,
    File(Bytes),
}

/// Lit le premier fichier de l'envoi, refusé au-delà de `max_bytes`.
pub async fn uploaded_file(mut multipart: Multipart, max_bytes: usize) -> AppResult<Upload> {
    while let Some(field) = multipart.next_field().await.map_err(|e| AppError::BadRequest(e.to_string()))? {
        if field.file_name().is_some() {
            let bytes = field.bytes().await.map_err(|e| AppError::BadRequest(e.to_string()))?;
            return Ok(if bytes.len() > max_bytes { Upload::TooLarge } else { Upload::File(bytes) });
        }
    }
    Ok(Upload::Missing)
}
