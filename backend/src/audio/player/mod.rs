//! Lecteur local : thread de lecture qui consomme les décodeurs et alimente la carte son.
mod audio_player;
mod player_cli;
mod player_thread;

pub use audio_player::{AudioPlayer, PlaybackState, PlayerEvent, PlayerStatus};
pub use player_cli::run_player_cli;
