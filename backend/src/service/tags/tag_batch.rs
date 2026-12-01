//! Pilotage des traitements par lot.
//!
//! Générique à tous les lots — écriture de tags aujourd'hui, renommage et
//! déplacement demain. La commande qui lance un lot rend la main tout de suite ;
//! c'est par ici qu'on l'interrompt.

use sqlx::SqlitePool;

use serde::Deserialize;

use crate::core::batch::runner as batch_runner;

use crate::core::audio_metadata::injector::edit::TagEdit;
use crate::core::audio_metadata::injector::injector;
use crate::repository::library::library_files_repository::LibraryFilesRepository;
use crate::service::library::library_service::{create_context, save_track_to_library};
use crate::service::library::move_service;
use crate::service::tags::tag_editor::{read_track_tags, TagEditPayload};

/// Demande l'annulation d'un lot en cours.
///
/// Renvoie `false` si le lot est inconnu ou déjà terminé — l'interface peut
/// alors retirer son bouton sans rien signaler d'anormal.
///
/// L'annulation n'est pas immédiate : elle est constatée entre deux fichiers,
/// jamais pendant une écriture. Le compte rendu final arrive normalement, avec
/// le décompte de ce qui n'a pas été traité.
pub fn cancel_batch(job_id: String) -> bool {
    let cancelled = crate::core::batch::runner::registry().cancel(&job_id);
    if cancelled {
        tracing::info!("🛑 Annulation demandée pour le lot {job_id}");
    }
    cancelled
}

/// Photographie les tags d'un lot avant de le réécrire.
///
/// Rendue à part parce que les deux commandes de lot en ont besoin, et parce
/// que la lecture est bloquante : cinq cents fichiers sur un partage réseau
/// n'ont rien à faire sur la boucle asynchrone.
async fn snapshot_tags(
    pool: &sqlx::SqlitePool,
    library_id: Option<i64>,
    paths: &[String],
) -> Option<String> {
    let list = paths.to_vec();
    let snapshots = tokio::task::spawn_blocking(move || {
        use rayon::prelude::*;
        list.par_iter()
            .map(|path| {
                let blob = read_track_tags(path.clone())
                    .ok()
                    .and_then(|tags| serde_json::to_string(&tags).ok());
                (path.clone(), blob)
            })
            .collect::<Vec<_>>()
    })
    .await
    .ok()?;

    let map: std::collections::HashMap<String, Option<String>> = snapshots.into_iter().collect();
    move_service::journal_tags(pool, library_id, paths, |path| {
        map.get(path).cloned().flatten()
    })
    .await
    .ok()
}

/// Applique le **même** jeu de modifications à plusieurs fichiers.
///
/// Rend la main tout de suite avec l'identifiant du lot : le traitement se
/// poursuit en fond et rend compte par les événements `batch-progress` puis
/// `batch-done`. Attendre la fin bloquerait l'interface pendant des minutes
/// sur une bibliothèque réseau.
///
/// L'annulation passe par `cancel_batch` avec cet identifiant.
pub async fn write_tags_batch(
    pool: &SqlitePool,
    paths: Vec<String>,
    edit: TagEditPayload,
) -> Result<String, String> {
    // La préparation a lieu **une seule fois** pour tout le lot. La refaire par
    // fichier redécoderait et réencoderait la même image cinq cents fois.
    let tag_edit = prepare_shared_edit(edit).await?;

    // L'instantané est pris **avant** que rien ne soit écrit : c'est lui qui
    // rend le lot annulable, et le prendre après n'aurait aucun sens.
    if snapshot_tags(pool, None, &paths).await.is_none() {
        tracing::warn!("🏷️ Instantané des tags non enregistré : ce lot ne pourra pas être annulé");
    }

    let job_id = uuid::Uuid::new_v4().to_string();
    let cancel = batch_runner::registry().start(&job_id);
    let pool = pool.clone();

    let id = job_id.clone();
    crate::app::platform::runtime::spawn(async move {
        let total = paths.len();

        let report = batch_runner::run(
            id.clone(),
            cancel,
            paths,
            batch_runner::DEFAULT_CONCURRENCY,
            move |path| {
                let edit = tag_edit.clone();
                let pool = pool.clone();
                async move { write_and_resync(pool, path, edit).await }
            },
            |progress| {
                crate::app::events::emit("batch-progress", progress);
            },
        )
        .await;

        tracing::info!(
            "🏷  Lot terminé : {}/{} réussis, {} échecs{}",
            report.succeeded,
            total,
            report.failures.len(),
            if report.cancelled { ", annulé" } else { "" }
        );

        crate::app::events::emit("batch-done", &report);
        batch_runner::registry().finish(&id);
    });

    Ok(job_id)
}

/// Un fichier et les modifications qui lui sont propres.
#[derive(Debug, Deserialize)]
pub struct TagEditItem {
    pub path: String,
    pub edit: TagEditPayload,
}

/// Applique à chaque fichier des modifications **différentes**.
///
/// Complète `write_tags_batch`, qui applique le même jeu à tous. Certaines
/// corrections ne peuvent pas être communes : numéroter les pistes d'un album
/// de 1 à N donne par définition une valeur par fichier.
///
/// Le coût à connaître : chaque élément prépare ses propres images. C'est sans
/// conséquence pour une numérotation, qui n'en comporte pas, et acceptable pour
/// un album d'une douzaine de titres — mais ce n'est pas la commande à choisir
/// pour poser une pochette sur cinq cents fichiers. `write_tags_batch` la
/// prépare une seule fois.
pub async fn write_tags_each(
    pool: &SqlitePool,
    items: Vec<TagEditItem>,
) -> Result<String, String> {
    let paths: Vec<String> = items.iter().map(|item| item.path.clone()).collect();

    let prepared: std::collections::HashMap<String, TagEdit> =
        tokio::task::spawn_blocking(move || {
            items
                .into_iter()
                .map(|item| TagEdit::try_from(item.edit).map(|edit| (item.path, edit)))
                .collect::<Result<std::collections::HashMap<_, _>, String>>()
        })
        .await
        .map_err(|e| format!("Préparation du lot interrompue : {e}"))??;

    if snapshot_tags(pool, None, &paths).await.is_none() {
        tracing::warn!("🏷️ Instantané des tags non enregistré : ce lot ne pourra pas être annulé");
    }

    let job_id = uuid::Uuid::new_v4().to_string();
    let cancel = batch_runner::registry().start(&job_id);
    let pool = pool.clone();
    let prepared = std::sync::Arc::new(prepared);

    let id = job_id.clone();
    crate::app::platform::runtime::spawn(async move {
        let total = paths.len();

        let report = batch_runner::run(
            id.clone(),
            cancel,
            paths,
            batch_runner::DEFAULT_CONCURRENCY,
            move |path| {
                let prepared = prepared.clone();
                let pool = pool.clone();
                async move {
                    // Un chemin sans modification associée ne peut venir que
                    // d'une incohérence de l'appelant : on le signale plutôt
                    // que de le passer sous silence.
                    let edit = prepared
                        .get(&path)
                        .cloned()
                        .ok_or_else(|| "Aucune modification pour ce fichier".to_string())?;
                    write_and_resync(pool, path, edit).await
                }
            },
            |progress| {
                crate::app::events::emit("batch-progress", progress);
            },
        )
        .await;

        tracing::info!(
            "🏷  Lot individualisé terminé : {}/{} réussis, {} échecs{}",
            report.succeeded,
            total,
            report.failures.len(),
            if report.cancelled { ", annulé" } else { "" }
        );

        crate::app::events::emit("batch-done", &report);
        batch_runner::registry().finish(&id);
    });

    Ok(job_id)
}

/// Convertit la charge utile une fois pour tout le lot.
///
/// Refuse une image « déjà présente » : cette référence désigne le contenu
/// d'**un** fichier précis et n'a aucun sens appliquée à cinquante autres.
/// Mieux vaut refuser que d'écrire un résultat imprévisible.
async fn prepare_shared_edit(edit: TagEditPayload) -> Result<TagEdit, String> {
    tokio::task::spawn_blocking(move || {
        // Une image « déjà présente » est désignée par son contenu dans UN
        // fichier : la référence ne veut rien dire appliquée aux quarante-neuf
        // autres. Vrai pour la liste comme pour la pochette commune.
        let references_existing = edit
            .images
            .iter()
            .flatten()
            .chain(edit.cover.iter())
            .any(|slot| slot.id.is_some());

        if references_existing {
            return Err(
                "Sur plusieurs fichiers, seules de nouvelles images peuvent être \
                 appliquées : une image déjà présente appartient à un seul fichier."
                    .to_string(),
            );
        }

        TagEdit::try_from(edit)
    })
    .await
    .map_err(|e| format!("Préparation du lot interrompue : {e}"))?
}

/// Écrit un fichier puis remet la base en accord avec lui.
///
/// Les deux vont ensemble : une écriture réussie dont la resynchronisation
/// échoue laisse la bibliothèque en désaccord avec le disque, ce qui compte
/// comme un échec pour l'utilisateur.
async fn write_and_resync(
    pool: sqlx::SqlitePool,
    path: String,
    edit: TagEdit,
) -> Result<(), String> {
    let target = path.clone();
    tokio::task::spawn_blocking(move || {
        injector::apply(std::path::Path::new(&target), &edit).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("Tâche d'écriture interrompue : {e}"))??;

    let library_file = LibraryFilesRepository::find_by_path_any(&pool, &path)
        .await
        .map_err(|e| format!("Lecture du fichier en base : {e}"))?
        .ok_or_else(|| format!("Fichier absent de la bibliothèque : {path}"))?;

    let ctx = create_context(&pool);
    save_track_to_library(&ctx, library_file.library_id, None, path)
        .await
        .map_err(|e| format!("Resynchronisation de la bibliothèque : {e}"))?;

    Ok(())
}
