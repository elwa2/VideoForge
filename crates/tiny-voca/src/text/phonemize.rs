//! Text -> the token sequence the model reads: symbols, ids and the parallel
//! stress feature.
//!
//! Words are separated by `<sp>`; a run of the same mark is already one mark
//! by the time the pieces arrive.

use super::engine::{Phonemizer, Piece};
use super::phone::Phoneme;
use super::symbols;

/// One text, tokenised.
#[derive(Clone, Debug, PartialEq)]
pub struct Phonemized {
    pub symbols: Vec<&'static str>,
    pub ids: Vec<u32>,
    /// One stress level per symbol: 0 none, 1 primary, 2 secondary.
    pub stress: Vec<u8>,
}

/// What can go wrong on the way from text to tokens.
#[derive(Debug, Clone, PartialEq)]
pub enum TextError {
    /// Punctuation and pauses only.
    NothingToPronounce,
}

impl std::fmt::Display for TextError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TextError::NothingToPronounce => write!(f, "the text has nothing to pronounce"),
        }
    }
}

impl std::error::Error for TextError {}

/// Build the token sequence from the pieces of a text.
pub fn tokenize(pieces: &[Piece]) -> Result<Phonemized, TextError> {
    let mut symbols: Vec<&'static str> = vec!["<bos>"];
    let mut stress: Vec<u8> = vec![0];
    for piece in pieces {
        match piece {
            Piece::Punct(mark) => {
                let mark = mark.to_string();
                let name = symbols::SYMBOLS
                    .iter()
                    .find(|symbol| **symbol == mark)
                    .copied()
                    .unwrap_or(".");
                symbols.push(name);
                stress.push(0);
            }
            Piece::Words(words) => {
                for word in words {
                    if symbols
                        .last()
                        .is_some_and(|symbol| symbols::is_phone(id_of(symbol)))
                    {
                        symbols.push("<sp>");
                        stress.push(0);
                    }
                    for Phoneme {
                        phone,
                        stress: level,
                    } in word
                    {
                        symbols.push(phone.name());
                        stress.push(*level);
                    }
                }
            }
        }
    }
    symbols.push("<eos>");
    stress.push(0);
    if !symbols
        .iter()
        .any(|symbol| symbols::is_phone(id_of(symbol)))
    {
        return Err(TextError::NothingToPronounce);
    }
    let ids: Vec<u32> = symbols.iter().map(|symbol| id_of(symbol)).collect();
    Ok(Phonemized {
        symbols,
        ids,
        stress,
    })
}

fn id_of(symbol: &str) -> u32 {
    symbols::id_of(symbol).unwrap_or_else(|| panic!("{symbol:?} is not in the inventory"))
}

/// The front end, built once.
fn phonemizer() -> &'static std::sync::Mutex<Phonemizer> {
    static PHONEMIZER: std::sync::OnceLock<std::sync::Mutex<Phonemizer>> =
        std::sync::OnceLock::new();
    PHONEMIZER.get_or_init(|| std::sync::Mutex::new(Phonemizer::new()))
}

/// Text -> the token sequence the model reads.
pub fn phonemize(text: &str) -> Result<Phonemized, TextError> {
    let pieces = phonemizer()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .pieces(text);
    tokenize(&pieces)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn symbols_of(text: &str) -> Vec<&'static str> {
        phonemize(text).unwrap().symbols
    }

    #[test]
    fn a_word_is_between_two_spaces_and_a_mark_stays() {
        let symbols = symbols_of("Hi there, hi!");
        assert_eq!(symbols[0], "<bos>");
        assert_eq!(symbols[1], "h");
        // Two words in a row are parted by a space; a mark needs none.
        assert_eq!(symbols[3], "<sp>");
        assert!(symbols.contains(&","));
        assert_eq!(symbols[symbols.len() - 1], "<eos>");
    }

    #[test]
    fn a_run_of_one_mark_arrives_as_one_mark() {
        let symbols = symbols_of("Wait... what?!");
        let marks = symbols
            .iter()
            .filter(|symbol| **symbol == "\u{2026}")
            .count();
        assert_eq!(marks, 1);
    }

    #[test]
    fn punctuation_only_has_nothing_to_pronounce() {
        assert_eq!(phonemize("...!"), Err(TextError::NothingToPronounce));
    }

    #[test]
    fn the_word_separator_has_the_id_the_inventory_gives_it() {
        // The sequence is built from symbol strings, so this ties the position
        // the tokenizer inserts to the number the model reads.
        let tokens = phonemize("Hi there").unwrap();
        assert_eq!(tokens.symbols[3], "<sp>");
        assert_eq!(tokens.ids[3], 3);
        assert_eq!(tokens.ids[0], 1);
        assert_eq!(*tokens.ids.last().unwrap(), 2);
    }

    #[test]
    #[cfg(feature = "reference-fixtures")]
    fn matches_the_reference_token_sequences() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("dev")
            .join("fixtures-dizione");
        let corpus = std::fs::read_to_string(root.join("corpus.txt"))
            .unwrap_or_else(|error| panic!("corpus.txt: {error}"));
        let mut failures = Vec::new();
        let mut total = 0;
        for (index, line) in corpus.lines().enumerate() {
            let Ok(expected) =
                std::fs::read_to_string(root.join("final").join(format!("{index}.txt")))
            else {
                continue;
            };
            total += 1;
            let tokens = match phonemize(line) {
                Ok(tokens) => tokens,
                Err(error) => {
                    failures.push(format!("{index} {line:?}: {error}"));
                    continue;
                }
            };
            let ids: Vec<String> = tokens.ids.iter().map(u32::to_string).collect();
            let stress: Vec<String> = tokens.stress.iter().map(u8::to_string).collect();
            let got = format!(
                "SYMBOLS\t{}\nIDS\t{}\nSTRESS\t{}\nUNKNOWN\t\n",
                tokens.symbols.join(" "),
                ids.join(" "),
                stress.join(" ")
            );
            if got != expected {
                let first = got
                    .lines()
                    .zip(expected.lines())
                    .enumerate()
                    .find(|(_, (left, right))| left != right)
                    .map(|(row, (left, right))| {
                        // Report the first differing position, not the whole line.
                        let at = left
                            .chars()
                            .zip(right.chars())
                            .position(|(a, b)| a != b)
                            .unwrap_or(0);
                        let left: String =
                            left.chars().skip(at.saturating_sub(20)).take(60).collect();
                        let right: String =
                            right.chars().skip(at.saturating_sub(20)).take(60).collect();
                        format!("row {row} at {at}: {left:?} vs {right:?}")
                    });
                failures.push(format!(
                    "{index} {line:?}: {}",
                    first.unwrap_or_else(|| format!(
                        "{} lines vs {}",
                        got.lines().count(),
                        expected.lines().count()
                    ))
                ));
            }
        }
        assert!(total > 100, "only {total} cases");
        assert!(
            failures.is_empty(),
            "{} of {total} texts differ:\n  {}",
            failures.len(),
            failures.join("\n  ")
        );
    }
}
