//! The data files the text front end embeds, and their one-time parsing.

use std::sync::OnceLock;

use super::arpa::Arpa;

/// The built dictionary: `word<TAB>pronunciation`, sorted by word.
pub static LEXICON_TSV: &str = include_str!("data/lexicon.tsv");
/// How likely each (phone, letter run) pair is: `PHONE<TAB>run<TAB>log p`.
pub static ALIGN_TSV: &str = include_str!("data/align.tsv");
/// The unknown-word model and its weights.
pub mod g2p;
/// The homograph classifier and its senses.
pub mod homographs;

/// The model weights, four bytes per value, as `g2p::TENSORS` says.
static G2P_BYTES: crate::weights::Aligned<1_834_728> =
    crate::weights::Aligned(*include_bytes!("data/g2p.bin"));

/// The weights of the unknown-word model as floats.
pub fn g2p_values() -> &'static [f32] {
    let bytes = &G2P_BYTES.0;
    // The blob is a whole number of `f32`s, so the length divides evenly and
    // the alignment of `Aligned` is enough for a slice of floats.
    debug_assert_eq!(bytes.len() % 4, 0);
    unsafe { std::slice::from_raw_parts(bytes.as_ptr() as *const f32, bytes.len() / 4) }
}

pub static ABBREVIATIONS: &str = include_str!("data/abbreviations.txt");
pub static CHAT: &str = include_str!("data/chat.txt");
pub static ENDINGS: &str = include_str!("data/endings.txt");
pub static EXCEPTIONS: &str = include_str!("data/exceptions.txt");
pub static FUNCTION_WORDS: &str = include_str!("data/function_words.txt");
pub static HOMOGRAPH_RULES: &str = include_str!("data/homograph_rules.txt");
pub static LETTERS: &str = include_str!("data/letters.txt");
pub static PHRASES: &str = include_str!("data/phrases.txt");
pub static UNITS: &str = include_str!("data/units.txt");

/// The alignment table: `(phone, letters)` -> log probability.
pub fn align_table() -> &'static std::collections::HashMap<(Arpa, &'static str), f64> {
    static TABLE: OnceLock<std::collections::HashMap<(Arpa, &'static str), f64>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = std::collections::HashMap::with_capacity(2048);
        for line in ALIGN_TSV.lines() {
            if line.is_empty() {
                continue;
            }
            let mut fields = line.split('\t');
            let (Some(phone), Some(run), Some(value)) =
                (fields.next(), fields.next(), fields.next())
            else {
                panic!("align.tsv: malformed line {line:?}");
            };
            let Some(symbol) = Arpa::from_name(phone) else {
                panic!("align.tsv: unknown phone {phone:?}");
            };
            let parsed = value
                .parse::<f64>()
                .unwrap_or_else(|error| panic!("align.tsv: {value:?}: {error}"));
            table.insert((symbol, run), parsed);
        }
        table
    })
}

/// The dictionary, split into words once.
///
/// The file is sorted, so word lookup is a binary search over this slice and no
/// hash map is needed.
pub fn lexicon_lines() -> &'static [&'static str] {
    static LINES: OnceLock<Vec<&'static str>> = OnceLock::new();
    LINES.get_or_init(|| {
        LEXICON_TSV
            .lines()
            .filter(|line| !line.is_empty())
            .collect()
    })
}

/// Pronunciation of a dictionary word, in inventory phones.
pub fn lexicon_lookup(word: &str) -> Option<&'static str> {
    let lines = lexicon_lines();
    let mut low = 0usize;
    let mut high = lines.len();
    while low < high {
        let middle = (low + high) / 2;
        let line = lines[middle];
        let entry = match line.split_once('\t') {
            Some((key, _)) => key,
            None => line,
        };
        match entry.cmp(word) {
            std::cmp::Ordering::Less => low = middle + 1,
            std::cmp::Ordering::Greater => high = middle,
            std::cmp::Ordering::Equal => return line.split_once('\t').map(|(_, value)| value),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dictionary_is_sorted_and_reads_back() {
        let lines = lexicon_lines();
        assert_eq!(lines.len(), 124_926);
        for pair in lines.windows(2) {
            let pair = (pair[0], pair[1]);
            assert!(pair.0 < pair.1, "{:?} is out of order", pair);
        }
        assert_eq!(
            lexicon_lookup("hello"),
            Some("h \u{0259} l \u{02c8}o\u{028a}")
        );
        assert_eq!(lexicon_lookup("not a word at all"), None);
        assert_eq!(lexicon_lookup(""), None);
    }

    #[test]
    fn the_alignment_table_covers_every_phone() {
        let table = align_table();
        assert!(table.len() >= 1990);
        for symbol in Arpa::ALL {
            assert!(
                table.keys().any(|(phone, _)| *phone == symbol),
                "{} has no letter runs",
                symbol.name()
            );
        }
        assert!(table.contains_key(&(Arpa::AH, "a")));
        assert!(!table.contains_key(&(Arpa::AH, "zzzz")));
    }
}
