mod audio;
mod controller;
mod utils;
mod repository;
mod request;
mod response;
mod security;
mod service;
mod state;
mod validator;


use axum::routing::post;
use axum::{routing::get, Router};
use simplelog::*;
use crate::audio::analyser::inspect_audio_file;
use crate::audio::analyser::audio_analyser::analyse_audio_directory;

#[cfg(feature = "compare-symphonia")]
use crate::audio::analyser::compare_audio_detection;
use crate::controller::account::account_controller::get_me;
use crate::controller::auth::login::post_login;
use crate::controller::auth::logout::post_logout;
use crate::controller::install::install_controller::{browse, validate_admin, validate_library, install, is_installed, verify_install_token};
use crate::utils::database::sqlite::get_database_url;
use crate::service::install::InstallService;
use crate::service::logger::logger_service::init_logger;

use crate::state::AppState;


#[tokio::main]
async fn main() -> anyhow::Result<()> {

    // Lecture locale : `-- --list-devices` ou `-- --play <fichier> [--device <id>] [--exclusive] [--seconds N] [--seek S]`.
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        if crate::audio::player::run_player_cli(&args)? {
            return Ok(());
        }
    }

    // Transcodage : `-- --transcode <entrée> <sortie> [--format flac|wav] [--rate N] [--bits N]`.
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        if args.first().map(String::as_str) == Some("--transcode") && args.len() >= 3 {
            use crate::audio::transcoder::{TranscodeContainer, TranscodeOptions};
            let mut options = TranscodeOptions::new(TranscodeContainer::Flac);
            if args[2].to_ascii_lowercase().ends_with(".wav") {
                options.container = TranscodeContainer::Wav;
            }
            let mut rest = args[3..].iter();
            while let Some(arg) = rest.next() {
                match arg.as_str() {
                    "--format" => {
                        options.container = match rest.next().map(String::as_str) {
                            Some("wav") => TranscodeContainer::Wav,
                            _ => TranscodeContainer::Flac,
                        }
                    }
                    "--rate" => options.sample_rate = rest.next().and_then(|value| value.parse().ok()),
                    "--bits" => options.bits = rest.next().and_then(|value| value.parse().ok()),
                    _ => {}
                }
            }
            let started = std::time::Instant::now();
            let report = crate::audio::transcoder::transcode_file(&args[1], &args[2], options)?;
            println!("{report} en {:.2?}", started.elapsed());
            return Ok(());
        }
    }

    // Comparaison du décodage : `-- --compare-decoding [dossier] [--per-group N] [--codec flac] [--raw]`.
    #[cfg(feature = "compare-symphonia")]
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        if args.first().map(String::as_str) == Some("--compare-decoding") {
            let mut options = crate::audio::analyser::DecodeComparisonOptions::default();
            let mut directory = r"S:\Musique HD".to_string();
            let mut rest = args[1..].iter();
            while let Some(arg) = rest.next() {
                match arg.as_str() {
                    "--per-group" => options.per_group = rest.next().and_then(|value| value.parse().ok()),
                    "--codec" => options.codecs.extend(rest.next().cloned()),
                    "--raw" => options.gapless = false,
                    _ => directory = arg.clone(),
                }
            }
            crate::audio::analyser::compare_audio_decoding(directory, &options)?;
            return Ok(());
        }
        // Formats hors Symphonia face à FFmpeg : `-- --compare-ffmpeg [dossier] [--ffmpeg chemin] [--codec ape] [--per-group N] [--ac3-ffmpeg-compat] [--ffmpeg-args "-core_only 1"]`.
        if args.first().map(String::as_str) == Some("--compare-ffmpeg") {
            let mut options = crate::audio::analyser::FfmpegComparisonOptions::default();
            let mut directory = r"S:\Musique HD".to_string();
            let mut rest = args[1..].iter();
            while let Some(arg) = rest.next() {
                match arg.as_str() {
                    "--ffmpeg" => options.ffmpeg = rest.next().map(std::path::PathBuf::from),
                    "--per-group" => options.per_group = rest.next().and_then(|value| value.parse().ok()),
                    "--codec" => options.codecs.extend(rest.next().cloned()),
                    "--ac3-ffmpeg-compat" => options.ac3_ffmpeg_compat = true,
                    "--ffmpeg-args" => options
                        .input_args
                        .extend(rest.next().into_iter().flat_map(|value| value.split_whitespace().map(String::from))),
                    _ => directory = arg.clone(),
                }
            }
            crate::audio::analyser::compare_with_ffmpeg(directory, &options)?;
            return Ok(());
        }
        // Décodeur AAC face à Symphonia : `-- --compare-aac [dossier] [--per-group N]`.
        if args.first().map(String::as_str) == Some("--compare-aac") {
            let mut options = crate::audio::analyser::AacComparisonOptions::default();
            let mut directory = r"S:\Musique HD".to_string();
            let mut rest = args[1..].iter();
            while let Some(arg) = rest.next() {
                match arg.as_str() {
                    "--per-group" => options.per_group = rest.next().and_then(|value| value.parse().ok()),
                    _ => directory = arg.clone(),
                }
            }
            crate::audio::analyser::compare_aac_decoding(directory, &options)?;
            return Ok(());
        }
    }

    // Diagnostic ponctuel : fournir le chemin du fichier après `cargo run --`.
    /*if let Some(path) = std::env::args_os().nth(1) {
        #[cfg(feature = "compare-symphonia")]
        if path == "--compare-optimizations" || path == "--compare-io" || path == "--compare-parallel" {
            let directory = std::env::args_os().nth(2)
                .unwrap_or_else(|| std::ffi::OsString::from(r"S:\Musique HD"));
            if path == "--compare-parallel" {
                crate::audio::analyser::compare_parallel_detection(directory)?;
            } else if path == "--compare-io" {
                crate::audio::analyser::compare_io_optimizations(directory)?;
            } else {
                crate::audio::analyser::compare_optimizations(directory)?;
            }
            return Ok(());
        }
        inspect_audio_file(path)?;
        return Ok(());
    }*/

    let directory = r"S:\Musique HD";
    #[cfg(not(feature = "compare-symphonia"))]
    analyse_audio_directory(directory)?;
    
    //#[cfg(feature = "compare-symphonia")]
    //compare_audio_detection(directory)?;

    Ok(())

    /*
    //on intialise le logger
    init_logger();

    //Database SQLlite
    let database_url: String = get_database_url("com.larevuegeek.rustmusic", "rustmusic-server.db".into());

    info!("SQLite DB = {}", database_url);
    let mut app_state: AppState = AppState::new(&database_url).await.expect("Connexion SQL Impossible");

    //Code d'installation (modèle Jenkins) : tant que le serveur n'est pas
    //installé, le wizard exige ce code — seul qui lit la console peut installer
    let installed = InstallService::is_installed(&app_state)
        .await
        .expect("Impossible de vérifier le statut d'installation");

    if !installed {
        let token = uuid::Uuid::new_v4().to_string();

        info!("──────────────────────────────────────────────────────");
        info!("🔑 Code d'installation : <b>{}</b>", token);
        info!("   Saisissez-le dans l'assistant d'installation.");
        info!("──────────────────────────────────────────────────────");

        app_state.install_token = Some(token);
    }
    /////

    //Router — tout sous /api pour ne pas entrer en collision avec les
    //routes du frontend SvelteKit (/install, /auth sont aussi des pages)
    let api = Router::new()
        .route("/account/me", get(get_me))
        .route("/auth/login", post(post_login))
        .route("/auth/logout", post(post_logout))
        .route("/install/check", get(is_installed))
        .route("/install/token/verify", get(verify_install_token))
        .route("/install/browse", get(browse))
        .route("/install/validate/admin", post(validate_admin))
        .route("/install/validate/library", post(validate_library))
        .route("/install/run", post(install)
    );

    let install_token = app_state.install_token.clone();

    let app = Router::new()
        .route("/", get(|| async { "Hello, World!" }))
        .nest("/api", api)
        .with_state(app_state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();

    //TODO prod : pointer vers l'URL servie par le backend (build SvelteKit)
    if let Some(token) = &install_token {
        let wizard_url = format!("http://localhost:5173/install?token={token}");

        if open::that_detached(&wizard_url).is_ok() {
            info!("🌐 Assistant d'installation ouvert : {}", wizard_url);
        }
    }

    axum::serve(listener, app).await.unwrap();

    Ok(())

     */
}
