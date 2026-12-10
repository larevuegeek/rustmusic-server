mod app;
mod bootstrap;
mod core;
mod controller;
mod entity;
mod mapper;
mod openapi;
mod query;
mod repository;
mod request;
mod response;
mod security;
mod service;
#[cfg(test)]
mod test_support;
mod utils;
mod validator;

use axum::Router;
use karbon::http::{App, AppState};

use crate::bootstrap::{ServerBundle, build_config, configure_logs, web_interface};
use crate::controller::account::{AccountController, SubsonicAccessController};
use crate::controller::account::settings::ProfilSettingsController;
use crate::controller::admin::{ArtistCheckController, BackupController, DlnaController, ExplorerController, ExportController, MailSettingsController, OnlineSettingsController, PlaylistExportController, ServerController, TranscodeCacheController, UserAdminController};
use crate::controller::server::{ApiDocsController, ServerInfoController};
use crate::controller::subsonic::SubsonicController;
use crate::controller::auth::AuthController;
use crate::controller::install::InstallController;
use crate::controller::library::{BrowseController, CoverController, LibraryController};
use crate::controller::online::{OnlineFeaturesController, PodcastController, RadioController, ScrobbleController};
use crate::controller::output::{LocalPlayerController, NetworkPlayerController};
use crate::controller::playlist::{PlaybackController, PlaylistController};
use crate::controller::stream::StreamController;
use crate::controller::tags::TagsController;
use crate::security::guard::InstallToken;

fn main() -> anyhow::Result<()> {
    //Réglage de l'allocateur avant le premier thread (cf. app::platform::memory)
    crate::app::platform::memory::limit_allocator_arenas();
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;

    //`rustmusic-server reset-password [compte]` : la seule commande ; tout autre
    //argument est ignoré, comme avant, et le serveur démarre
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some(crate::bootstrap::reset_password::COMMAND) {
        return runtime.block_on(crate::bootstrap::reset_password::run(args.get(1).map(String::as_str)));
    }

    runtime.block_on(serve())
}

async fn serve() -> anyhow::Result<()> {

    //Le code d'installation : posé par le bundle au démarrage, lu par les
    //handlers du wizard (même valeur partagée, cf. InstallToken)
    let install_token = InstallToken::default();

    //Karbon : config (base et secret dans le dossier de données), base SQLite,
    //CSRF, en-têtes de sécurité… puis le démarrage propre au serveur
    //(migrations, code d'installation) via le bundle. Les logs vont dans la
    //console, et les avertissements et erreurs aussi dans un fichier : un
    //démon sur un NAS n'a personne devant sa console
    configure_logs(App::with_config(build_config()?))
        //Réglages SQLite sur chaque connexion du pool, pas sur une seule
        .db_init_sql(crate::bootstrap::CONNECTION_PRAGMAS)
        .extension(install_token.clone())
        .bundle(ServerBundle { install_token })
        //Les applications compatibles Subsonic appellent /rest/* (hors /api)
        //Les applications RustMusic ne gardent pas de cookie CSRF (cf. security::app_cookies)
        .router(
            Router::new()
                .nest("/api", api_routes())
                .nest(SubsonicController::prefix(), SubsonicController::router())
                .fallback(web_interface)
                .layer(axum::middleware::from_fn(crate::security::app_cookies::clear_app_csrf_cookie)),
        )
        .serve()
        .await
}

/// Tout sous /api pour ne pas entrer en collision avec les routes du
/// frontend SvelteKit (/install, /auth sont aussi des pages).
fn api_routes() -> Router<AppState> {
    Router::new()
        .nest(AccountController::prefix(), AccountController::router())
        .nest(SubsonicAccessController::prefix(), SubsonicAccessController::router())
        .nest(ProfilSettingsController::prefix(), ProfilSettingsController::router())
        .nest(AuthController::prefix(), AuthController::router())
        .nest(InstallController::prefix(), InstallController::router())
        .nest(MailSettingsController::prefix(), MailSettingsController::router())
        .nest(OnlineSettingsController::prefix(), OnlineSettingsController::router())
        .nest(PlaylistExportController::prefix(), PlaylistExportController::router())
        .nest(BackupController::prefix(), BackupController::router())
        //Cache des conversions (téléchargements convertis), limite des conversions
        .nest(TranscodeCacheController::prefix(), TranscodeCacheController::router())
        .nest(DlnaController::prefix(), DlnaController::router())
        .nest(ExportController::prefix(), ExportController::router())
        .nest(ServerController::prefix(), ServerController::router())
        .nest(ServerInfoController::prefix(), ServerInfoController::router())
        //Documentation de l'API (OpenAPI, Swagger UI)
        .nest(ApiDocsController::prefix(), ApiDocsController::router())
        .nest(UserAdminController::prefix(), UserAdminController::router())
        .nest(ArtistCheckController::prefix(), ArtistCheckController::router())
        .nest(OnlineFeaturesController::prefix(), OnlineFeaturesController::router())
        .nest(ExplorerController::prefix(), ExplorerController::router())
        //Deux contrôleurs sous /libraries : gestion et navigation
        .nest(LibraryController::prefix(), LibraryController::router().merge(BrowseController::router()))
        .nest(CoverController::prefix(), CoverController::router())
        .nest(StreamController::prefix(), StreamController::router())
        .nest(LocalPlayerController::prefix(), LocalPlayerController::router())
        .nest(NetworkPlayerController::prefix(), NetworkPlayerController::router())
        .nest(TagsController::prefix(), TagsController::router())
        .nest(PodcastController::prefix(), PodcastController::router())
        .nest(RadioController::prefix(), RadioController::router())
        .nest(ScrobbleController::prefix(), ScrobbleController::router())
        .nest(PlaylistController::prefix(), PlaylistController::router())
        .nest(PlaybackController::prefix(), PlaybackController::router())
}
