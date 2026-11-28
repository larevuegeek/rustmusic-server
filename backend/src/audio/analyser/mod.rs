//! Coordination de la détection, parcours des dossiers et diagnostics.
pub(crate) mod audio_analyser;
mod diagnostics;
mod parallel_audio_scan;
pub use audio_analyser::{AudioAnalysis, analyse_audio_file, read_audio_file};
pub(in crate::audio) use audio_analyser::{read_audio_analysis_from, read_audio_format_from};
pub use diagnostics::inspect_audio_file;

// Conserver les chemins publics existants pendant le rangement.
pub use crate::audio::source::codec::{AudioCodec, detect_audio_codec};
pub use crate::audio::source::format::{
    AudioFileFormat, AudioFormatResult, detect_audio_format, expect_audio_format,
};

#[cfg(test)]
#[path = "tests/additional_format_tests.rs"]
mod additional_format_tests;
#[cfg(test)]
#[path = "tests/public_corpus_tests.rs"]
mod public_corpus_tests;

#[cfg(feature = "compare-symphonia")]
mod comparison;
#[cfg(feature = "compare-symphonia")]
pub(in crate::audio) use comparison::compare_dsd_with_ffmpeg;
// Les outils de comparaison importent encore le parcours depuis l'analyseur.
#[cfg(feature = "compare-symphonia")]
pub(crate) use crate::utils::file::collect_audio::collect_audio_files_with_progress;
#[cfg(feature = "compare-symphonia")]
pub use comparison::{
    AacComparisonOptions, DecodeComparisonOptions, FfmpegComparisonOptions, compare_with_ffmpeg, compare_aac_decoding, compare_audio_decoding, compare_audio_detection, compare_io_optimizations, compare_optimizations,
    compare_parallel_detection,
};
