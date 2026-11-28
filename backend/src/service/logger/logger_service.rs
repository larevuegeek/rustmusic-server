use std::fs;

use simplelog::{ColorChoice, CombinedLogger, Config, ConfigBuilder, LevelFilter, TermLogger, TerminalMode, WriteLogger};


pub fn init_logger() {
    let mut log_dir = dirs::data_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    
    log_dir.push("com.larevuegeek.rustmusic");
    log_dir.push("logs");
    fs::create_dir_all(&log_dir).ok();

    let log_file = log_dir.join("rustmusic_server.log");

    if let Ok(file) = fs::OpenOptions::new()        
        .create(true)
        .append(true)
        .open(&log_file)
    {

        let log_config = ConfigBuilder::new()
            //.add_filter_ignore_str("zbus")
            //.add_filter_ignore_str("zvariant")
            //.add_filter_ignore_str("tracing")
            //.add_filter_ignore_str("hyper")
            //.add_filter_ignore_str("reqwest")
            //.add_filter_ignore_str("h2")
            //.add_filter_ignore_str("rustls")
            .build();

        CombinedLogger::init(
            vec![
                TermLogger::new(LevelFilter::Info, Config::default(), TerminalMode::Mixed, ColorChoice::Auto),
                WriteLogger::new(LevelFilter::Warn, log_config, file),
            ]
        ).unwrap();
    
    }else {
        eprintln!("⚠️ Impossible d'initialiser le logger dans {}", log_file.display());
    };
}