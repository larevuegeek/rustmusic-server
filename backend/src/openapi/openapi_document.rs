//! Le document OpenAPI du serveur : toutes les routes, relevées sur les contrôleurs
//! (Karbon), enrichies de la description écrite à la main des routes des applications
//! (`rustmusic_api.json` : connexion, appairage, parcours, écoute).

use serde_json::{Map, Value, json};

use crate::controller::account::settings::ProfilSettingsController;
use crate::controller::account::{AccountController, SubsonicAccessController};
use crate::controller::admin::{
    ArtistCheckController, BackupController, DlnaController, ExplorerController, ExportController,
    MailSettingsController, OnlineSettingsController, PlaylistExportController, ServerController, TranscodeCacheController, UserAdminController,
};
use crate::controller::auth::AuthController;
use crate::controller::install::InstallController;
use crate::controller::library::{BrowseController, CoverController, LibraryController};
use crate::controller::online::{OnlineFeaturesController, PodcastController, RadioController, ScrobbleController};
use crate::controller::output::{LocalPlayerController, NetworkPlayerController};
use crate::controller::playlist::{PlaybackController, PlaylistController};
use crate::controller::server::ServerInfoController;
use crate::controller::stream::StreamController;
use crate::controller::tags::TagsController;
use crate::service::server::API_VERSION;

/// La description écrite à la main : présentation, schémas, routes des applications.
const DOCUMENTED: &str = include_str!("rustmusic_api.json");

/// Les routes de chaque contrôleur monté sous /api (à tenir à jour avec `api_routes`).
fn routes() -> Vec<(&'static str, &'static str)> {
    [
        AccountController::openapi_paths(),
        SubsonicAccessController::openapi_paths(),
        ProfilSettingsController::openapi_paths(),
        AuthController::openapi_paths(),
        InstallController::openapi_paths(),
        MailSettingsController::openapi_paths(),
        OnlineSettingsController::openapi_paths(),
        PlaylistExportController::openapi_paths(),
        BackupController::openapi_paths(),
        TranscodeCacheController::openapi_paths(),
        DlnaController::openapi_paths(),
        ExportController::openapi_paths(),
        ServerController::openapi_paths(),
        ServerInfoController::openapi_paths(),
        UserAdminController::openapi_paths(),
        ArtistCheckController::openapi_paths(),
        OnlineFeaturesController::openapi_paths(),
        ExplorerController::openapi_paths(),
        LibraryController::openapi_paths(),
        BrowseController::openapi_paths(),
        CoverController::openapi_paths(),
        StreamController::openapi_paths(),
        LocalPlayerController::openapi_paths(),
        NetworkPlayerController::openapi_paths(),
        TagsController::openapi_paths(),
        PodcastController::openapi_paths(),
        RadioController::openapi_paths(),
        ScrobbleController::openapi_paths(),
        PlaylistController::openapi_paths(),
        PlaybackController::openapi_paths(),
    ]
    .concat()
}

/// `/libraries/` → `/api/libraries` : préfixe des routes, sans barre finale.
fn api_path(path: &str) -> String {
    let full = format!("/api{path}");
    match full.trim_end_matches('/') {
        "" => "/".to_string(),
        trimmed => trimmed.to_string(),
    }
}

/// Le document complet, en JSON.
pub fn document() -> Value {
    let owned: Vec<(String, String)> = routes().into_iter().map(|(method, path)| (method.to_string(), api_path(path))).collect();
    let pairs: Vec<(&str, &str)> = owned.iter().map(|(m, p)| (m.as_str(), p.as_str())).collect();
    let mut doc = karbon::openapi::spec("RustMusic Server API", &API_VERSION.to_string(), &pairs);

    fix_path_parameters(&mut doc);

    let documented: Value = serde_json::from_str(DOCUMENTED).expect("rustmusic_api.json valide");
    merge(&mut doc, &documented);

    // Toute route demande une session, sauf celles que la description déclare publiques
    doc["security"] = json!([{ "bearer": [] }]);
    doc
}

/// Karbon type tout `*_id` en entier : ici, morceaux, albums, artistes, sessions et
/// appairages ont des UUID. Les autres identifiants (bibliothèques, playlists,
/// profils, dossiers) restent des entiers.
fn fix_path_parameters(doc: &mut Value) {
    let Some(paths) = doc.get_mut("paths").and_then(Value::as_object_mut) else { return };
    for (path, operations) in paths.iter_mut() {
        let uuid_ids = path.starts_with("/api/auth/");
        let Some(operations) = operations.as_object_mut() else { continue };
        for operation in operations.values_mut() {
            let Some(parameters) = operation.get_mut("parameters").and_then(Value::as_array_mut) else { continue };
            for parameter in parameters {
                let name = parameter["name"].as_str().unwrap_or_default();
                let uuid = matches!(name, "track_id" | "album_id" | "artist_id") || (uuid_ids && name == "id");
                if uuid {
                    parameter["schema"] = json!({ "type": "string", "format": "uuid" });
                }
            }
        }
    }
}

/// Fusionne la description dans le document généré : `info` et `components` complétés,
/// chaque opération décrite remplace les champs générés (son `operationId` est gardé).
fn merge(doc: &mut Value, documented: &Value) {
    for key in ["title", "description"] {
        if let Some(value) = documented["info"].get(key) {
            doc["info"][key] = value.clone();
        }
    }
    if let Some(components) = documented.get("components") {
        doc["components"] = components.clone();
    }

    let Some(described) = documented.get("paths").and_then(Value::as_object) else { return };
    let paths = doc["paths"].as_object_mut().expect("paths généré");
    for (path, operations) in described {
        let entry = paths.entry(path.clone()).or_insert_with(|| Value::Object(Map::new()));
        for (method, operation) in operations.as_object().into_iter().flatten() {
            let target = &mut entry[method.as_str()];
            if !target.is_object() {
                *target = Value::Object(Map::new());
            }
            for (key, value) in operation.as_object().into_iter().flatten() {
                target[key.as_str()] = value.clone();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_document_covers_every_route_and_the_described_ones() {
        let doc = document();
        let paths = doc["paths"].as_object().unwrap();

        // Toutes les routes relevées sont là
        for (method, path) in routes() {
            let path = api_path(path);
            assert!(paths[&path].get(method.to_lowercase()).is_some(), "{method} {path} absent");
        }

        // Les routes décrites à la main existent vraiment (pas de faute de chemin)
        let documented: Value = serde_json::from_str(DOCUMENTED).unwrap();
        let real: Vec<(String, String)> = routes().into_iter().map(|(m, p)| (m.to_lowercase(), api_path(p))).collect();
        for (path, operations) in documented["paths"].as_object().unwrap() {
            for method in operations.as_object().unwrap().keys() {
                assert!(real.contains(&(method.clone(), path.clone())), "décrite mais inexistante : {method} {path}");
            }
        }

        assert_eq!(paths["/api/auth/login"]["post"]["security"], json!([]));
        assert_eq!(paths["/api/stream/{track_id}"]["get"]["parameters"][0]["schema"]["type"], "string");
        assert!(doc["components"]["schemas"]["AppSession"].is_object());
    }
}
