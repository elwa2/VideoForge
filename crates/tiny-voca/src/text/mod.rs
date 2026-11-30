//! The phoneme inventory and the token sequence the model consumes.
//!
//! Text-to-phoneme conversion lives here too; this module is the boundary the
//! synthesis entry point talks to.

pub mod align;
pub mod arpa;
pub mod convert;
pub mod data;
pub mod engine;
pub mod g2p;
pub mod homographs;
pub mod morphology;
pub mod normalize;
pub mod phone;
pub mod phonemize;
pub mod sentence;
pub mod sentences;
pub mod symbols;
pub mod tables;

pub use phone::{Phone, Phoneme, Pronunciation};

/// The version of the token convention the weights were trained on. Two builds
/// that report different versions do not produce interchangeable tokens.
pub const VERSION: u32 = 4;

/// Exactly which build produces the tokens.
///
/// Record it next to anything derived from the output, so tokens from two
/// builds are never mixed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identity {
    pub version: u32,
    /// Fingerprint of the embedded text tables and the built dictionary.
    pub tables: u64,
    /// Fingerprint of the embedded model weights.
    pub weights: u64,
}

/// The fingerprint of this build's front end and weights.
pub fn identity() -> Identity {
    let mut tables = 0xcbf2_9ce4_8422_2325u64;
    for table in [
        data::ABBREVIATIONS,
        data::CHAT,
        data::ENDINGS,
        data::EXCEPTIONS,
        data::FUNCTION_WORDS,
        data::HOMOGRAPH_RULES,
        data::LETTERS,
        data::PHRASES,
        data::UNITS,
        data::LEXICON_TSV,
        data::ALIGN_TSV,
    ] {
        for byte in table.as_bytes() {
            tables ^= u64::from(*byte);
            tables = tables.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    let mut weights = 0xcbf2_9ce4_8422_2325u64;
    for value in crate::weights::samples() {
        weights ^= u64::from(value.to_bits());
        weights = weights.wrapping_mul(0x0000_0100_0000_01b3);
    }
    for value in data::g2p_values() {
        weights ^= u64::from(value.to_bits());
        weights = weights.wrapping_mul(0x0000_0100_0000_01b3);
    }
    Identity {
        version: VERSION,
        tables,
        weights,
    }
}

/// What `phonemize::tokenize` takes, for one text: a mark, or the words of a
/// run. Uses one phonemizer, built on first call.
pub fn pieces(text: &str) -> Vec<engine::Piece> {
    static PHONEMIZER: std::sync::OnceLock<std::sync::Mutex<engine::Phonemizer>> =
        std::sync::OnceLock::new();
    PHONEMIZER
        .get_or_init(|| std::sync::Mutex::new(engine::Phonemizer::new()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .pieces(text)
}
