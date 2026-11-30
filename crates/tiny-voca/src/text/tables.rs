//! The hand-written tables that ship with the phonemizer.
//!
//! Plain text, one entry per line, columns separated by tabs or by two or more
//! spaces, `#` starts a comment. A pronunciation is either inventory phones
//! with stress marks (`h ə l ˈoʊ`) or CMUdict notation (`HH AH0 L OW1`); the
//! reader tells them apart.

use std::collections::HashMap;
use std::sync::OnceLock;

use super::arpa::Arpabet;
use super::data;
use super::phone::{Pronunciation, from_text};

/// A pronunciation as written in a table.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    /// CMUdict symbols; the conversion rules still apply.
    Arpabet(Vec<Arpabet>),
    /// Inventory phones, ready to use.
    Phones(Pronunciation),
}

/// How a word takes sentence stress.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StressClass {
    /// Unstressed.
    Unstressed,
    /// Unstressed, except when it closes the clause.
    UnstressedFinal,
    /// Unstressed when a primary stress follows.
    UnstressedUnlessPrimary,
    /// The table's secondary stress when a primary stress follows; the primary
    /// form when none does.
    StressedAfterPrimary,
    /// Stressed, or unstressed when a primary follows and it is not first.
    StressedInterior,
    /// Stressed as written, or the final form when it closes the clause.
    StressedFinal,
    /// Stressed; phrases keep their written stress.
    Phrase,
    /// As written.
    Written,
}

impl StressClass {
    fn parse(name: &str) -> Option<StressClass> {
        Some(match name {
            "u" => StressClass::Unstressed,
            "uf" => StressClass::UnstressedFinal,
            "ur" => StressClass::UnstressedUnlessPrimary,
            "s" => StressClass::StressedAfterPrimary,
            // A word the table leaves as written, stress and all.
            "ss" => StressClass::Written,
            "si" => StressClass::StressedInterior,
            "pf" => StressClass::StressedFinal,
            "p" => StressClass::Phrase,
            _ => return None,
        })
    }
}

/// One entry of `function_words.txt`.
#[derive(Clone, Debug)]
pub struct FunctionWord {
    /// The class as the table writes it, for reports.
    pub kind: &'static str,
    pub class: StressClass,
    pub form: Pronunciation,
    pub final_form: Option<Pronunciation>,
}

/// One entry of `phrases.txt`.
#[derive(Clone, Debug)]
pub struct Phrase {
    /// The class as the table writes it, for reports.
    pub kind: &'static str,
    pub class: StressClass,
    /// One form per spoken word of the group.
    pub forms: Vec<Pronunciation>,
    pub final_form: Option<Pronunciation>,
}

/// Split a table line into columns.
///
/// A separator is a run of tabs or a run of two or more spaces.
fn columns(line: &str) -> Vec<&str> {
    let positions: Vec<(usize, char)> = line.char_indices().collect();
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut index = 0usize;
    while index < positions.len() {
        let character = positions[index].1;
        let mut width = 0usize;
        if character == '\t' {
            while index + width < positions.len() && positions[index + width].1 == '\t' {
                width += 1;
            }
        } else if character == ' ' {
            while index + width < positions.len() && positions[index + width].1 == ' ' {
                width += 1;
            }
            if width < 2 {
                index += 1;
                continue;
            }
        } else {
            index += 1;
            continue;
        }
        let separator_start = positions[index].0;
        out.push(line[start..separator_start].trim());
        let last = positions[index + width - 1];
        start = last.0 + last.1.len_utf8();
        index += width;
    }
    out.push(line[start..].trim());
    out
}

/// The rows of a table: `(line number, columns)`.
pub fn rows(text: &'static str) -> Vec<(usize, Vec<&'static str>)> {
    parse_rows(text)
}

/// The rows of a table read at run time, such as a user's override file.
pub fn parse_rows(text: &str) -> Vec<(usize, Vec<&str>)> {
    text.lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                return None;
            }
            Some((index + 1, columns(trimmed)))
        })
        .collect()
}

pub fn is_arpabet(symbols: &[&str]) -> bool {
    !symbols.is_empty()
        && symbols
            .iter()
            .all(|symbol| Arpabet::parse(symbol).is_some())
}

/// Read a pronunciation cell: CMUdict notation or phones with stress marks.
pub fn entry(text: &str) -> Result<Entry, String> {
    pronunciation(text)
}

/// Read a pronunciation cell.
fn pronunciation(text: &str) -> Result<Entry, String> {
    let symbols: Vec<&str> = text.split_whitespace().collect();
    if is_arpabet(&symbols) {
        Ok(Entry::Arpabet(
            symbols
                .iter()
                .map(|symbol| Arpabet::parse(symbol).unwrap())
                .collect(),
        ))
    } else {
        from_text(text).map(Entry::Phones)
    }
}

/// `function_words.txt`.
pub fn function_words() -> &'static HashMap<&'static str, FunctionWord> {
    static TABLE: OnceLock<HashMap<&'static str, FunctionWord>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = HashMap::new();
        for (line, fields) in rows(data::FUNCTION_WORDS) {
            if !(fields.len() == 3 || fields.len() == 4) {
                panic!("function_words.txt line {line}: expected 3 or 4 columns");
            }
            let class = StressClass::parse(fields[1]).unwrap_or_else(|| {
                panic!("function_words.txt line {line}: bad class {:?}", fields[1])
            });
            let kind: &'static str = fields[1];
            let form = match pronunciation(fields[2]) {
                Ok(Entry::Phones(phones)) => phones,
                Ok(Entry::Arpabet(_)) => {
                    panic!("function_words.txt line {line}: ARPABET is not supported here")
                }
                Err(error) => panic!("function_words.txt line {line}: {error}"),
            };
            let final_form = fields.get(3).map(|text| match pronunciation(text) {
                Ok(Entry::Phones(phones)) => phones,
                _ => panic!("function_words.txt line {line}: bad final form"),
            });
            table.insert(
                fields[0],
                FunctionWord {
                    kind,
                    class,
                    form,
                    final_form,
                },
            );
        }
        table
    })
}

/// `phrases.txt`.
pub fn phrases() -> &'static HashMap<Vec<&'static str>, Phrase> {
    static TABLE: OnceLock<HashMap<Vec<&'static str>, Phrase>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = HashMap::new();
        for (line, fields) in rows(data::PHRASES) {
            if !(fields.len() == 3 || fields.len() == 4) {
                panic!("phrases.txt line {line}: expected 3 or 4 columns");
            }
            let class = StressClass::parse(fields[1])
                .unwrap_or_else(|| panic!("phrases.txt line {line}: bad class {:?}", fields[1]));
            let kind: &'static str = fields[1];
            let words: Vec<&'static str> = fields[0].split_whitespace().collect();
            let forms: Vec<Pronunciation> = fields[2]
                .split('|')
                .map(|part| match pronunciation(part) {
                    Ok(Entry::Arpabet(_)) => {
                        panic!("phrases.txt line {line}: ARPABET is not supported here")
                    }
                    Ok(Entry::Phones(phones)) => phones,
                    Err(error) => panic!("phrases.txt line {line}: {error}"),
                })
                .collect();
            if forms.len() > 1 && (class != StressClass::Phrase || forms.len() != words.len()) {
                panic!("phrases.txt line {line}: a form with boundaries needs class p and one part per word");
            }
            let final_form = fields.get(3).map(|text| match pronunciation(text) {
                Ok(Entry::Phones(phones)) => phones,
                _ => panic!("phrases.txt line {line}: bad final form"),
            });
            table.insert(
                words,
                Phrase {
                    kind,
                    class,
                    forms,
                    final_form,
                },
            );
        }
        table
    })
}

/// `word -> pronunciation` for the single-word rows of a table.
pub fn pronunciations(text: &'static str) -> HashMap<String, Entry> {
    let mut table = HashMap::new();
    for (line, fields) in rows(text) {
        if fields.len() != 2 {
            panic!("line {line}: expected a word and its pronunciation");
        }
        if fields[0].split_whitespace().count() != 1 {
            continue; // a name: see `names`
        }
        table.insert(
            fields[0].to_lowercase(),
            pronunciation(fields[1]).unwrap_or_else(|error| panic!("line {line}: {error}")),
        );
    }
    table
}

/// `(word, word, ...) -> one pronunciation per word`, for names whose rhythm
/// matters.
pub fn names(text: &'static str) -> HashMap<Vec<String>, Vec<Entry>> {
    let mut table = HashMap::new();
    for (line, fields) in rows(text) {
        let words: Vec<String> = fields[0]
            .to_lowercase()
            .split_whitespace()
            .map(str::to_string)
            .collect();
        if fields.len() != 2 || words.len() < 2 {
            continue;
        }
        let parts: Vec<Entry> = fields[1]
            .split('|')
            .map(|part| pronunciation(part).unwrap_or_else(|error| panic!("line {line}: {error}")))
            .collect();
        if parts.len() != words.len() {
            panic!(
                "line {line}: {:?} has {} words and {} pronunciations",
                fields[0],
                words.len(),
                parts.len()
            );
        }
        table.insert(words, parts);
    }
    table
}

/// A two-column table as a map (the second column may be empty).
pub fn mapping(text: &'static str) -> HashMap<&'static str, &'static str> {
    rows(text)
        .into_iter()
        .map(|(_, fields)| (fields[0], fields.get(1).copied().unwrap_or("")))
        .collect()
}

/// The letter names of `letters.txt`.
pub fn letter_names() -> &'static HashMap<&'static str, Pronunciation> {
    static TABLE: OnceLock<HashMap<&'static str, Pronunciation>> = OnceLock::new();
    TABLE.get_or_init(|| {
        mapping(data::LETTERS)
            .into_iter()
            .map(|(letter, text)| {
                (
                    letter,
                    from_text(text)
                        .unwrap_or_else(|error| panic!("letters.txt: {letter}: {error}")),
                )
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::phone::Phoneme;

    #[test]
    fn columns_split_on_tabs_and_wide_spaces() {
        assert_eq!(columns("a\tb\tc"), vec!["a", "b", "c"]);
        assert_eq!(columns("a  b   c"), vec!["a", "b", "c"]);
        // The pronunciation column keeps its single spaces.
        assert_eq!(
            columns("hello   h \u{0259} l \u{02c8}o\u{028a}"),
            vec!["hello", "h \u{0259} l \u{02c8}o\u{028a}"]
        );
        assert_eq!(columns("single"), vec!["single"]);
        // A single space is part of a column.
        assert_eq!(
            columns("new  york   n u\u{02d0}"),
            vec!["new", "york", "n u\u{02d0}"]
        );
    }

    #[test]
    fn function_words_load() {
        let table = function_words();
        assert!(table.len() > 20);
        let the_word = table.get("the").expect("the");
        assert!(matches!(the_word.class, StressClass::Unstressed));
        assert!(!the_word.form.is_empty());
    }

    #[test]
    fn phrases_load_with_one_form_per_word() {
        let table = phrases();
        assert!(!table.is_empty());
        for (words, phrase) in table {
            if phrase.forms.len() > 1 {
                assert_eq!(phrase.forms.len(), words.len());
                assert_eq!(phrase.class, StressClass::Phrase);
            }
        }
        assert!(
            phrases().keys().map(|key| key.len()).max().unwrap_or(1) >= 2,
            "no phrase of more than one word"
        );
    }

    #[test]
    fn exceptions_hold_both_notations() {
        let table = pronunciations(data::EXCEPTIONS);
        assert!(table.len() > 150);
        let arpabet = table
            .values()
            .filter(|e| matches!(e, Entry::Arpabet(_)))
            .count();
        let phones = table
            .values()
            .filter(|e| matches!(e, Entry::Phones(_)))
            .count();
        assert!(arpabet > 100, "{arpabet} ARPABET entries");
        assert!(phones > 5, "{phones} phone entries");
    }

    #[test]
    fn letter_names_cover_the_alphabet() {
        let names = letter_names();
        for letter in "abcdefghijklmnopqrstuvwxyz".chars() {
            assert!(
                names.contains_key(letter.to_string().as_str()),
                "{letter} has no name"
            );
        }
        assert_eq!(
            names["a"],
            vec![Phoneme::new(super::super::phone::Phone::EY, 1)]
        );
    }
}
