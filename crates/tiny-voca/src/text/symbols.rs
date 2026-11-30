//! The 76-symbol phoneme inventory.
//!
//! The order is part of the checkpoint: it is append-only, and every id here is
//! an embedding row. The table is the same one `tiny_voca.text.SYMBOLS` uses,
//! including the IPA characters.

/// All symbols in id order: specials, punctuation, consonants, vowels.
pub const SYMBOLS: [&str; 76] = [
    "<pad>",
    "<bos>",
    "<eos>",
    "<sp>",
    "<unk>",
    ",",
    ".",
    "?",
    "!",
    ";",
    ":",
    "\"",
    "'",
    "(",
    ")",
    "\u{2014}",
    "\u{2026}",
    "p",
    "b",
    "t",
    "d",
    "k",
    "\u{0261}",
    "f",
    "v",
    "\u{03b8}",
    "\u{00f0}",
    "s",
    "z",
    "\u{0283}",
    "\u{0292}",
    "h",
    "m",
    "n",
    "\u{014b}",
    "l",
    "\u{0279}",
    "j",
    "w",
    "t\u{0283}",
    "d\u{0292}",
    "\u{027e}",
    "\u{0294}",
    "\u{0259}",
    "\u{0250}",
    "\u{025a}",
    "\u{1d7b}",
    "\u{026a}",
    "i",
    "i\u{02d0}",
    "\u{025b}",
    "\u{00e6}",
    "\u{028c}",
    "\u{0251}\u{02d0}",
    "\u{0254}",
    "\u{0254}\u{02d0}",
    "\u{028a}",
    "u\u{02d0}",
    "\u{025c}\u{02d0}",
    "e\u{026a}",
    "a\u{026a}",
    "\u{0254}\u{026a}",
    "o\u{028a}",
    "a\u{028a}",
    "i\u{0259}",
    "o\u{02d0}",
    "\u{0251}\u{02d0}\u{0279}",
    "\u{0254}\u{02d0}\u{0279}",
    "o\u{02d0}\u{0279}",
    "\u{026a}\u{0279}",
    "\u{025b}\u{0279}",
    "\u{028a}\u{0279}",
    "a\u{026a}\u{025a}",
    "a\u{026a}\u{0259}",
    "\u{0259}l",
    "n\u{0329}",
];

/// `<unk>` id; the inventory reserves it, and it counts as a phone token.
pub const UNK: u32 = 4;

/// First and last id of `CONSONANTS + VOWELS` (contiguous by construction).
const PHONE_FIRST: u32 = 17;
const PHONE_LAST: u32 = 75;

/// First and last id of `VOWELS`.
const VOWEL_FIRST: u32 = 43;
const VOWEL_LAST: u32 = 75;

/// Whether the token must be realised as audio (any phoneme, plus `<unk>`).
pub fn is_phone(id: u32) -> bool {
    id == UNK || (PHONE_FIRST..=PHONE_LAST).contains(&id)
}

/// Whether the token is a vowel; `synthesize` keeps vowel frames voiced.
pub fn is_vowel(id: u32) -> bool {
    (VOWEL_FIRST..=VOWEL_LAST).contains(&id)
}

/// The id of a symbol, if the inventory has it.
pub fn id_of(symbol: &str) -> Option<u32> {
    SYMBOLS
        .iter()
        .position(|candidate| *candidate == symbol)
        .map(|index| index as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weights::manifest;

    #[test]
    fn inventory_matches_the_checkpoint() {
        assert_eq!(SYMBOLS.len(), 76);
        assert_eq!(manifest::VOCAB_SIZE, SYMBOLS.len());
        assert_eq!(manifest::CHANNELS, 192);
    }

    #[test]
    fn ids_match_the_reference_table() {
        // Spot checks against tiny_voca.text.SYMBOL_TO_ID.
        assert_eq!(id_of("<pad>"), Some(0));
        assert_eq!(id_of("<sp>"), Some(3));
        assert_eq!(id_of("<unk>"), Some(UNK));
        assert_eq!(id_of(","), Some(5));
        assert_eq!(id_of("\u{2014}"), Some(15));
        assert_eq!(id_of("\u{2026}"), Some(16));
        assert_eq!(id_of("p"), Some(17));
        assert_eq!(id_of("\u{0261}"), Some(22));
        assert_eq!(id_of("t\u{0283}"), Some(39));
        assert_eq!(id_of("\u{0259}"), Some(43));
        assert_eq!(id_of("i\u{02d0}"), Some(49));
        assert_eq!(id_of("n\u{0329}"), Some(75));
        assert_eq!(id_of("not a symbol"), None);
    }

    #[test]
    fn phone_and_vowel_ranges() {
        assert!(!is_phone(0) && !is_phone(3));
        assert!(!is_phone(5));
        assert!(is_phone(UNK));
        assert!(is_phone(17) && is_phone(75));
        assert!(!is_vowel(42) && is_vowel(43) && is_vowel(75));
        assert_eq!(
            SYMBOLS
                .iter()
                .filter(|s| is_vowel(id_of(s).unwrap()))
                .count(),
            33
        );
        assert_eq!(
            SYMBOLS
                .iter()
                .filter(|s| is_phone(id_of(s).unwrap()))
                .count(),
            26 + 33 + 1
        );
    }
}
