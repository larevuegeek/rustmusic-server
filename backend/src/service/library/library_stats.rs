//! Recensements d'une bibliothèque : statistiques générales et tags réellement présents.

use sqlx::SqlitePool;
use serde::Serialize;

use crate::entity::library::library_stats::*;
use crate::repository::library::library_stats_repository::LibraryStatsRepository;
use crate::repository::library::library_track_repository::LibraryTrackRepository;

// ============================================================================
// STATS
// ============================================================================

pub async fn get_library_stats(
    pool: &SqlitePool,
    library_id: i64,
) -> Result<LibraryStats, String> {
    let (total_tracks, total_duration_sec, total_size_bytes, avg_bitrate, total_play_count) =
        LibraryStatsRepository::get_main_counters(pool, library_id)
            .await
            .map_err(|e| format!("stats: {}", e))?;

    let total_albums = LibraryStatsRepository::count_albums(pool, library_id).await;
    let total_artists = LibraryStatsRepository::count_artists(pool, library_id).await;
    let total_genres = LibraryStatsRepository::count_genres(pool, library_id).await;

    let formats = LibraryStatsRepository::get_format_stats(pool, library_id).await;
    let quality_hires = LibraryStatsRepository::count_quality_hires(pool, library_id).await;
    let quality_lossless = LibraryStatsRepository::count_quality_lossless(pool, library_id).await;
    let quality_lossy = total_tracks - quality_hires - quality_lossless;

    let top_genres = LibraryStatsRepository::get_top_genres(pool, library_id).await;
    let top_artists = LibraryStatsRepository::get_top_artists(pool, library_id).await;
    let top_played_rows = LibraryStatsRepository::get_top_played(pool, library_id).await;

    Ok(LibraryStats {
        total_tracks, total_albums, total_artists, total_genres,
        total_duration_sec, total_size_bytes, avg_bitrate, total_play_count,
        formats: formats.into_iter().map(|(name, count)| FormatStat { name, count }).collect(),
        top_genres: top_genres.into_iter().map(|(name, count)| GenreStat { name, count }).collect(),
        top_artists: top_artists.into_iter().map(|(name, count)| ArtistStat { name, count }).collect(),
        top_played: top_played_rows.into_iter().map(|(title, artist, play_count, thumbnail_path)| {
            TrackPlayStat { title, artist, play_count, thumbnail_path }
        }).collect(),
        quality_hires, quality_lossless, quality_lossy,
    })
}

/// Un tag proposable en colonne, avec le nombre de pistes qui le renseignent.
#[derive(Debug, Serialize)]
pub struct TagColumnCandidate {
    /// Clé stable : soit un champ nommé (`composer`), soit un tag libre
    /// préfixé (`custom:Label`). Le préfixe évite qu'un tag nommé « genre »
    /// écrit à la main dans un fichier n'entre en collision avec le champ.
    pub key: String,
    /// Nombre de pistes où ce tag porte une valeur non vide.
    pub filled: i64,
}

/// Recense les tags réellement présents dans une bibliothèque.
///
/// # Pourquoi compter plutôt que lister
/// La structure des tags compte une quarantaine de champs nommés, dont la
/// plupart ne sont jamais renseignés — sur une discothèque réelle, `conductor`,
/// `mood` ou `isrc` sont vides partout. Proposer la liste théorique noierait
/// les cinq tags utiles sous trente-cinq inutiles.
///
/// On rend donc ce qui existe, avec son effectif, et l'interface range les plus
/// répandus en tête.
///
/// # Le coût
/// Une lecture de la colonne `tags` de toute la bibliothèque, et autant
/// d'analyses JSON. Sur quatorze mille pistes, l'ordre de grandeur est la
/// fraction de seconde — acceptable pour une liste ouverte à la demande, et
/// c'est pourquoi elle n'est pas calculée au démarrage.
pub async fn get_library_tag_keys(
    pool: &SqlitePool,
    library_id: i64,
) -> Result<Vec<TagColumnCandidate>, String> {
    let lines = LibraryTrackRepository::find_tags_json(pool, library_id)
        .await
        .map_err(|e| format!("Lecture des tags impossible : {e}"))?;

    let mut effective: std::collections::HashMap<String, i64> = std::collections::HashMap::new();

    for raw in lines {
        let Some(json) = raw else { continue };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&json) else {
            continue;
        };
        let Some(object) = value.as_object() else { continue };

        for (key, val) in object {
            match key.as_str() {
                // Les images n'ont rien à faire dans une colonne de texte, et
                // les tags libres sont dépouillés juste en dessous.
                "attached_images" => continue,
                "custom_tags" => {
                    if let Some(pairs) = val.as_array() {
                        for pair in pairs {
                            let Some(pair) = pair.as_array() else { continue };
                            let (Some(k), Some(v)) = (pair.first(), pair.get(1)) else {
                                continue;
                            };
                            if let (Some(k), Some(v)) = (k.as_str(), v.as_str()) {
                                if !v.trim().is_empty() {
                                    *effective.entry(format!("custom:{k}")).or_insert(0) += 1;
                                }
                            }
                        }
                    }
                }
                _ => {
                    if is_filled(val) {
                        *effective.entry(key.clone()).or_insert(0) += 1;
                    }
                }
            }
        }
    }

    let mut output: Vec<TagColumnCandidate> = effective
        .into_iter()
        .map(|(key, filled)| TagColumnCandidate { key, filled })
        .collect();

    // Les plus répandus d'abord ; à effectif égal, l'ordre alphabétique, pour
    // que deux appels successifs rendent la même liste.
    output.sort_by(|a, b| b.filled.cmp(&a.filled).then_with(|| a.key.cmp(&b.key)));

    Ok(output)
}

/// Un tag vaut d'être proposé s'il porte autre chose que du vide.
fn is_filled(val: &serde_json::Value) -> bool {
    match val {
        serde_json::Value::Null => false,
        serde_json::Value::String(s) => !s.trim().is_empty(),
        serde_json::Value::Array(a) => !a.is_empty(),
        serde_json::Value::Object(o) => !o.is_empty(),
        _ => true,
    }
}
