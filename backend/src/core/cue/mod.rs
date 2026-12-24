//! Feuilles CUE : un album en un seul fichier audio, découpé en pistes virtuelles
//! (`album.flac#cue/3`). Même module, même format d'adresse que RustMusic pour ordinateur.

pub mod bounds;
pub mod decoder;
pub mod model;
pub mod resolve;
pub mod sheet;
pub mod sheets;
pub mod split;
pub mod stream;
pub mod text;
pub mod virtual_path;

#[cfg(test)]
mod decoder_tests;
#[cfg(test)]
mod tests;
