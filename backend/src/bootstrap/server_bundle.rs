use std::future::Future;
use std::pin::Pin;

use karbon::error::{AppError, AppResult};
use karbon::http::{AppState, Bundle};
use tracing::info;

use crate::bootstrap::prepare_database;
use crate::security::guard::InstallToken;
use crate::service::install::InstallService;

/// Le démarrage propre à RustMusic, branché sur le cycle de vie de Karbon :
/// `boot` s'exécute une fois la base connectée, avant d'ouvrir le port.
///
/// `install_token` est le même code que celui partagé avec les handlers par
/// `App::extension` : le bundle le pose, le wizard le lit.
pub struct ServerBundle {
    pub install_token: InstallToken,
}

/// Fichier du code d'installation, à côté de la base.
const INSTALL_TOKEN_FILE: &str = "install.token";

/// Le code d'installation : celui du fichier s'il existe, sinon un nouveau, écrit
/// pour la suite. Il survit ainsi aux redémarrages (`karbon dev` en relance un à
/// chaque enregistrement) : l'onglet déjà ouvert reste valable. Sans fichier
/// inscriptible, le code ne vaut que pour ce démarrage. Le booléen dit s'il vient
/// d'être créé.
fn install_token(path: &std::path::Path) -> (String, bool) {
    if let Ok(saved) = std::fs::read_to_string(path) {
        let saved = saved.trim();
        if !saved.is_empty() {
            return (saved.to_string(), false);
        }
    }

    let token = uuid::Uuid::new_v4().to_string();
    if let Err(e) = std::fs::write(path, &token) {
        tracing::warn!("Code d'installation non enregistré ({}) : {e}", path.display());
    }
    (token, true)
}

impl Bundle for ServerBundle {
    fn name(&self) -> &str {
        "rustmusic-server"
    }

    fn boot<'a>(&'a self, state: &'a AppState) -> Pin<Box<dyn Future<Output = AppResult<()>> + Send + 'a>> {
        Box::pin(async move {
            //Dossier de données (pochettes, avatars…) : celui de la base
            if let Some(dir) = std::path::Path::new(&state.config.db_name).parent() {
                crate::app::platform::paths::set_data_dir(dir.to_path_buf());
            }

            prepare_database(state.db.pool())
                .await
                .map_err(|e| AppError::internal(e, "Préparation de la base impossible"))?;

            //Règles des artistes multiples (« A feat. B »), lues par le scan
            crate::service::library::artist_split::init(state.db.pool()).await;

            //Fonctions en ligne (coupées par défaut) : réglages, vérification des
            //flux de podcasts ; les écoutes en attente partent en tâche de fond
            crate::service::podcast::podcast_service::init(state.db.pool()).await;
            crate::service::radio::radio_service::reload_enabled(state.db.pool()).await;
            //Pistes CUE : leurs bornes, lues à l'ouverture du son
            crate::service::library::cue_bounds::init(state.db.pool());
            //Radios lues par le serveur lui-même (carte son, AirPlay)
            crate::service::output::local_radio::init(state.db.pool());
            let pool = state.db.pool().clone();
            tokio::spawn(async move { crate::service::scrobble::scrobble_accounts::init(&pool).await });

            //Cache des conversions : réglages, limite des conversions simultanées,
            //dossier remis d'accord avec l'index, purge sous la taille maximale
            tokio::spawn(crate::service::transcode::transcode_cache::init(state.db.pool().clone()));

            //Notes écrites dans les fichiers, reprises une fois pour les morceaux déjà importés
            tokio::spawn(crate::service::library::rating_check::init(state.db.pool().clone()));

            //Vieilles traces de connexion et sessions terminées
            crate::service::auth::history_purge::start(state.db.pool().clone());

            //Rescan automatique : dossiers surveillés, et rescan périodique (partages réseau)
            crate::service::library::folder_watch::start(state.db.pool().clone());

            //Lecteurs réseau et ampli mémorisés (familles activées seulement)
            let pool = state.db.pool().clone();
            tokio::spawn(async move {
                crate::service::output::network_player::init(&pool).await;
                crate::service::output::amp_remote::init(&pool).await;
            });

            //Serveur DLNA, s'il était allumé
            let pool = state.db.pool().clone();
            tokio::spawn(async move { crate::service::dlna::dlna_service::auto_start_if_enabled(&pool).await });

            //Annonce sur le réseau local (mDNS) : les applications RustMusic
            //trouvent le serveur sans qu'on tape son adresse
            let server_id = crate::service::server::server_id(state.db.pool())
                .await
                .map_err(|e| AppError::internal(e, "Identifiant du serveur illisible"))?;
            crate::core::server_discovery::start(crate::core::server_discovery::Advert {
                id: server_id,
                name: crate::controller::admin::server_name(state).await,
                port: state.config.port,
                api: crate::service::server::API_VERSION,
            })
            .await;

            //Code d'installation (modèle Jenkins) : tant que le serveur n'est pas
            //installé, le wizard exige ce code — seul qui lit la console peut installer
            let token_file = std::path::Path::new(&state.config.db_name).with_file_name(INSTALL_TOKEN_FILE);

            if InstallService::is_installed(state).await? {
                //Installé : le code ne sert plus
                let _ = std::fs::remove_file(&token_file);
            } else {
                let (token, created) = install_token(&token_file);

                info!("──────────────────────────────────────────────────────");
                info!("🔑 Code d'installation : {}", token);
                info!("   Saisissez-le dans l'assistant d'installation.");
                info!("──────────────────────────────────────────────────────");

                //En release, l'interface embarquée est servie par le serveur. En debug
                //(karbon dev), c'est Vite : un vieux frontend/build ne doit pas masquer
                //l'interface en cours de développement
                let wizard_url = if !cfg!(debug_assertions) && super::web_assets::is_embedded() {
                    format!("http://localhost:{}/install?token={token}", state.config.port)
                } else {
                    format!("http://localhost:5173/install?token={token}")
                };

                //Le navigateur ne s'ouvre qu'une fois, avec le nouveau code : un
                //redémarrage garde le code, et l'onglet déjà ouvert
                if created && open::that_detached(&wizard_url).is_ok() {
                    info!("🌐 Assistant d'installation ouvert : {}", wizard_url);
                } else {
                    info!("🌐 Assistant d'installation : {}", wizard_url);
                }

                self.install_token.set(token);
            }

            Ok(())
        })
    }
}
