//! One spelling -> its pronunciation, and which step produced it.
//!
//! Order of authority: the built-in exception list, the dictionary, regular
//! endings and prefixes, words built from their parts, and finally the
//! unknown-word model.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock, RwLock};

use super::align::Aligner;
use super::arpa::Arpabet;
use super::convert::{self, settle_stress};
use super::data;
use super::homographs::Homographs;
use super::morphology;
use super::normalize::{Normalizer, Token, Word};
use super::phone::{Phoneme, Pronunciation};
use super::sentence::{Source, Unit, promote};
use super::tables::{self, Entry};

/// The tables the lookup needs, parsed once.
struct Tables {
    exceptions: HashMap<String, Entry>,
    aligner: Aligner,
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| Tables {
        exceptions: tables::pronunciations(data::EXCEPTIONS),
        aligner: Aligner::new(),
    })
}

/// Turn a table entry into phones, applying the conversion rules to CMUdict
/// notation.
fn resolve(word: &str, entry: &Entry) -> Pronunciation {
    match entry {
        Entry::Phones(phones) => phones.clone(),
        Entry::Arpabet(symbols) => {
            let aligner = tables().aligner;
            let runs = aligner.align(word, symbols).map(|runs| {
                runs.into_iter()
                    .map(|run| run.chars().collect())
                    .collect::<Vec<Vec<char>>>()
            });
            match convert::convert(word, symbols, runs.as_deref()) {
                Ok(phones) => phones,
                Err(error) => panic!("{word}: {error}"),
            }
        }
    }
}

/// Pronunciation from the exceptions or the dictionary.
pub fn known(word: &str) -> Option<Pronunciation> {
    if let Some(entry) = tables().exceptions.get(word) {
        return Some(resolve(word, entry));
    }
    data::lexicon_lookup(word).map(|text| {
        super::phone::from_text(text).unwrap_or_else(|error| panic!("lexicon.tsv {word}: {error}"))
    })
}

/// True for a spelling the tables or the dictionary know.
pub fn is_word(word: &str) -> bool {
    data::lexicon_lookup(word).is_some()
        || tables::function_words().contains_key(word)
        || tables().exceptions.contains_key(word)
}

/// Spell a word out: the last letter carries the main stress.
pub fn spell(letters: &str) -> Pronunciation {
    let lower = letters.to_lowercase();
    let possessive = lower.ends_with("'s");
    let body = if possessive {
        &lower[..lower.len() - 2]
    } else {
        &lower[..]
    };
    let names = tables::letter_names();
    let mut buffer = [0u8; 4];
    let spelled: Vec<&Pronunciation> = body
        .chars()
        .filter_map(|character| {
            let key = character.encode_utf8(&mut buffer);
            names.get(key)
        })
        .collect();
    let mut out: Pronunciation = Vec::new();
    for (index, name) in spelled.iter().enumerate() {
        for phoneme in name.iter() {
            // Every letter but the last is secondary.
            let stress = if phoneme.stress != 0 && index + 1 < spelled.len() {
                2
            } else {
                phoneme.stress
            };
            out.push(Phoneme::new(phoneme.phone, stress));
        }
    }
    if possessive && !out.is_empty() {
        morphology::plural(&out)
    } else {
        out
    }
}

/// `(phones, source)` for a word built from parts, or `None`.
fn from_parts(word: &str) -> Option<(Pronunciation, Source)> {
    let chars: Vec<char> = word.chars().collect();
    let length = chars.len();
    if word.ends_with("'s") && length > 3 {
        let (phones, source) = from_parts(&chars[..length - 2].iter().collect::<String>())?;
        return Some((morphology::plural(&phones), source));
    }
    if let Some(replaced) = leigh(word) {
        let (phones, source) = word_lookup(&replaced);
        return Some((phones, source));
    }
    for tail in ["viruses", "virus"] {
        if word.ends_with(tail) && length - tail.chars().count() > 2 {
            if let Some(second) = known(tail) {
                let (first, source) = word_lookup(
                    &chars[..length - tail.chars().count()]
                        .iter()
                        .collect::<String>(),
                );
                let phones = promote(&settle_stress(&morphology::compound(&first, &second)));
                return Some((
                    phones,
                    if source == Source::Model {
                        Source::Model
                    } else {
                        Source::Ending
                    },
                ));
            }
        }
    }
    None
}

/// `(?<=[a-z]{2})leigh(?=s?$)` rewritten for the `-ley` name it sounds like.
fn leigh(word: &str) -> Option<String> {
    let chars: Vec<char> = word.chars().collect();
    let mut suffix_start = chars.len();
    if suffix_start > 0 && chars[suffix_start - 1] == 's' {
        suffix_start -= 1;
    }
    const LEIGH: [char; 5] = ['l', 'e', 'i', 'g', 'h'];
    if suffix_start < 5 || chars[suffix_start - 5..suffix_start] != LEIGH {
        return None;
    }
    if suffix_start < 5 + 2 {
        return None;
    }
    // The two letters before must be lower-case letters.
    let before = &chars[suffix_start - 7..suffix_start - 5];
    if !before.iter().all(|c| c.is_ascii_lowercase()) {
        return None;
    }
    let mut out: String = chars[..suffix_start - 5].iter().collect();
    out.push_str("ley");
    out.extend(chars[suffix_start..].iter());
    Some(out)
}

/// `(phones, source)` for one spelling in lower case.
pub fn word_lookup(word: &str) -> (Pronunciation, Source) {
    if let Some(phones) = known(word) {
        return (phones, Source::Dictionary);
    }
    let part = |spelling: &str| morphology::ordinary(spelling, &known);
    if let Some(phones) = morphology::derive(word, &known, Some(&part), 0) {
        return (settle_stress(&phones), Source::Ending);
    }
    if let Some(found) = from_parts(word) {
        return found;
    }
    if word.ends_with("'s") && word.chars().count() > 3 {
        let stem = &word[..word.len() - 2];
        let phones = guess(stem);
        if !phones.is_empty() {
            return (morphology::plural(&phones), Source::Model);
        }
    }
    (guess(word), Source::Model)
}

/// The unknown-word path: what the model reads, or the letter names when it
/// marks no stress at all.
pub fn guess(word: &str) -> Pronunciation {
    let spelling = super::g2p::spellable(word);
    let mut symbols: Vec<String> = super::g2p::predict(word)
        .into_iter()
        .map(str::to_string)
        .collect();
    // The model emits each phoneme on its own, and between two possible vowels
    // before an r it sometimes emits neither ("okafor" -> ... F R). An r with
    // no stress mark beside it is a syllable: write it as one.
    for index in 0..symbols.len() {
        if symbols[index] != "R" {
            continue;
        }
        let before = index
            .checked_sub(1)
            .map(|at| symbols[at].ends_with(['0', '1', '2']))
            .unwrap_or(false);
        let after = symbols
            .get(index + 1)
            .map(|symbol| symbol.ends_with(['0', '1', '2']))
            .unwrap_or(false);
        if !before && !after {
            symbols[index] = "ER0".to_string();
        }
    }
    if !symbols
        .iter()
        .any(|symbol| symbol.ends_with(['0', '1', '2']))
    {
        return spell(word);
    }
    let arpabet: Vec<Arpabet> = symbols
        .iter()
        .map(|symbol| {
            Arpabet::parse(symbol).unwrap_or_else(|| panic!("the model emitted {symbol:?}"))
        })
        .collect();
    let runs = Aligner::new().align(&spelling, &arpabet).map(|runs| {
        runs.into_iter()
            .map(|run| run.chars().collect())
            .collect::<Vec<Vec<char>>>()
    });
    match convert::convert(&spelling, &arpabet, runs.as_deref()) {
        Ok(phones) => promote(&phones),
        Err(_) => spell(word),
    }
}

/// A unit for one spelling, with the stress class "as written".
pub fn unit(word: &str) -> Unit {
    let (phones, source) = word_lookup(word);
    let mut unit = Unit::new(word, phones, super::tables::StressClass::Written);
    unit.source = source;
    unit
}

/// One clause, or one punctuation mark, of a text.
#[derive(Clone, Debug)]
pub enum Item {
    Punct(char),
    Clause(Vec<Unit>),
}

/// What `phonemize::tokenize` takes: a mark, or the words of a run.
#[derive(Clone, Debug)]
pub enum Piece {
    Punct(char),
    Words(Vec<Pronunciation>),
}

/// Text to the units of each clause, with the tables of the front end.
pub struct Phonemizer {
    pub normalizer: Normalizer,
    homographs: Homographs,
    names: HashMap<Vec<String>, Vec<Entry>>,
    name_starts: std::collections::HashSet<String>,
    name_length: usize,
    phrases: HashMap<Vec<String>, tables::Phrase>,
    phrase_length: usize,
    /// Pronunciations that win over everything else, by spelling. Shared with
    /// the normalizer, which asks whether a spelling is a word at all.
    overrides: Arc<RwLock<HashMap<String, Entry>>>,
    /// Whether a row of `phrases.txt` joins its words into one unit.
    join_phrases: bool,
}

impl Default for Phonemizer {
    fn default() -> Self {
        Phonemizer::new()
    }
}

impl Phonemizer {
    pub fn new() -> Phonemizer {
        Phonemizer::with_join_phrases(true)
    }

    /// `join_phrases`: whether a row of `phrases.txt` ("for the", "of a") is
    /// spoken as one unit. With it off, every word keeps its own boundary.
    pub fn with_join_phrases(join_phrases: bool) -> Phonemizer {
        let names = tables::names(data::EXCEPTIONS);
        let name_starts: std::collections::HashSet<String> = names
            .keys()
            .filter_map(|key| key.first().cloned())
            .collect();
        let name_length = names.keys().map(Vec::len).max().unwrap_or(1);
        let phrases: HashMap<Vec<String>, tables::Phrase> = tables::phrases()
            .iter()
            .map(|(key, phrase)| {
                (
                    key.iter()
                        .map(|word| word.to_string())
                        .collect::<Vec<String>>(),
                    phrase.clone(),
                )
            })
            .collect();
        let phrase_length = phrases.keys().map(Vec::len).max().unwrap_or(1);
        let overrides = Arc::new(RwLock::new(HashMap::new()));
        let shared = Arc::clone(&overrides);
        let known = Box::new(move |word: &str| {
            shared
                .read()
                .map(|table| table.contains_key(word))
                .unwrap_or(false)
                || is_word(word)
        });
        Phonemizer {
            normalizer: Normalizer::with_known(known),
            homographs: Homographs::new(),
            names,
            name_starts,
            name_length,
            phrases,
            phrase_length,
            overrides,
            join_phrases,
        }
    }

    /// Teach pronunciations that win over everything else.
    ///
    /// `table` is the text of a table: one spelling and its pronunciation per
    /// line, separated by a tab or two or more spaces, `#` starting a comment.
    /// A pronunciation is CMUdict notation (`T UW1 NG`) or phones with stress
    /// marks (`t \u{028a}\u{014b}`). A spelling of several words takes one
    /// pronunciation per word, separated by `|`.
    pub fn add_overrides(&mut self, table: &str) {
        for (line, fields) in tables::parse_rows(table) {
            if fields.len() != 2 {
                panic!("overrides line {line}: expected a spelling and its pronunciation");
            }
            let words: Vec<String> = fields[0]
                .to_lowercase()
                .split_whitespace()
                .map(str::to_string)
                .collect();
            if words.is_empty() {
                panic!("overrides line {line}: the first column is empty");
            }
            let parts: Vec<Entry> = fields[1]
                .split('|')
                .map(|part| {
                    tables::entry(part.trim())
                        .unwrap_or_else(|error| panic!("overrides line {line}: {error}"))
                })
                .collect();
            if words.len() == 1 {
                self.overrides
                    .write()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .insert(words[0].clone(), parts[0].clone());
                continue;
            }
            if parts.len() != words.len() {
                panic!(
                    "overrides line {line}: {:?} has {} words and {} pronunciations",
                    fields[0],
                    words.len(),
                    parts.len()
                );
            }
            self.names.insert(words, parts);
            self.refresh_names();
        }
    }

    /// One pronunciation that wins over everything else.
    pub fn add_override(&mut self, spelling: &str, pronunciation: &str) {
        self.add_overrides(&format!("{spelling}\t{pronunciation}"));
    }

    /// Whether a row of `phrases.txt` joins its words.
    pub fn set_join_phrases(&mut self, join: bool) {
        self.join_phrases = join;
    }

    fn refresh_names(&mut self) {
        self.name_starts = self
            .names
            .keys()
            .filter_map(|key| key.first().cloned())
            .collect();
        self.name_length = self.names.keys().map(Vec::len).max().unwrap_or(1);
    }

    /// `(phones, source)` for one spelling, overrides first.
    pub fn word(&self, spelling: &str) -> (Pronunciation, Source) {
        if let Some(entry) = self
            .overrides
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(spelling)
            .cloned()
        {
            return (resolve(spelling, &entry), Source::Override);
        }
        word_lookup(spelling)
    }

    fn unit_for(&self, spelling: &str) -> Unit {
        let (phones, source) = self.word(spelling);
        let mut unit = Unit::new(spelling, phones, tables::StressClass::Written);
        unit.source = source;
        unit
    }

    /// Clauses and marks of a text, in order.
    pub fn analyse(&mut self, text: &str) -> Vec<Item> {
        let stream = self.normalizer.tokens(text);
        // The text as the homograph rules see it: a word given only as phones
        // stands as "x".
        let written: Vec<String> = stream
            .iter()
            .map(|token| match token {
                Token::Punct(mark) => mark.0.to_string(),
                Token::Word(word) => {
                    if word.raw.is_empty() {
                        if word.text.is_empty() {
                            "x".to_string()
                        } else {
                            word.text.clone()
                        }
                    } else {
                        word.raw.clone()
                    }
                }
            })
            .collect();
        let mut out: Vec<Item> = Vec::new();
        let mut words: Vec<Word> = Vec::new();
        let mut places: Vec<usize> = Vec::new();
        for (place, token) in stream.iter().enumerate() {
            match token {
                Token::Punct(mark) => {
                    if !words.is_empty() {
                        out.push(Item::Clause(self.clause(&words, &places, &written)));
                        words.clear();
                        places.clear();
                    }
                    out.push(Item::Punct(mark.0));
                }
                Token::Word(word) => {
                    words.push(word.clone());
                    places.push(place);
                }
            }
        }
        if !words.is_empty() {
            out.push(Item::Clause(self.clause(&words, &places, &written)));
        }
        out
    }

    /// The structure the token pass takes.
    pub fn pieces(&mut self, text: &str) -> Vec<Piece> {
        self.analyse(text)
            .into_iter()
            .map(|item| match item {
                Item::Punct(mark) => Piece::Punct(mark),
                Item::Clause(units) => Piece::Words(super::sentence::groups(&units)),
            })
            .collect()
    }

    fn clause(&self, words: &[Word], places: &[usize], written: &[String]) -> Vec<Unit> {
        let mut units = self.units(words, places, written);
        super::sentence::stress_clause(&mut units);
        super::sentence::join_clause(&mut units);
        units
    }

    fn units(&self, words: &[Word], places: &[usize], written: &[String]) -> Vec<Unit> {
        let functions = tables::function_words();
        let mut units: Vec<Unit> = Vec::new();
        let mut index = 0;
        while index < words.len() {
            let token = &words[index];
            if let Some(phones) = &token.phones {
                let mut unit = Unit::new(&token.text, phones.clone(), tables::StressClass::Written);
                unit.kind = "p";
                unit.attach = token.attach;
                unit.source = Source::Inline;
                units.push(unit);
                index += 1;
                continue;
            }
            if token.spell {
                let mut unit = Unit::new(
                    &token.text,
                    spell(&token.text),
                    tables::StressClass::Written,
                );
                unit.kind = "p";
                unit.attach = token.attach;
                unit.source = Source::Letters;
                units.push(unit);
                index += 1;
                continue;
            }
            // A taught pronunciation wins over the tables, the homographs and
            // the dictionary.
            if self
                .overrides
                .read()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .contains_key(token.text.as_str())
            {
                let mut unit = self.unit_for(&token.text);
                unit.attach = token.attach;
                units.push(unit);
                index += 1;
                continue;
            }
            if self.name_starts.contains(&token.text) {
                let size = self.name(words, index);
                if size > 0 {
                    let key: Vec<String> = words[index..index + size]
                        .iter()
                        .map(|word| word.text.clone())
                        .collect();
                    let entries = &self.names[&key];
                    for (position, (text, entry)) in key.iter().zip(entries).enumerate() {
                        let mut unit =
                            Unit::new(text, self.entry(text, entry), tables::StressClass::Written);
                        unit.kind = "p";
                        unit.attach = token.attach && position == 0;
                        unit.source = Source::Name;
                        units.push(unit);
                    }
                    index += size;
                    continue;
                }
            }
            let size = self.phrase(words, index);
            if size > 0 {
                let key: Vec<String> = words[index..index + size]
                    .iter()
                    .map(|word| word.text.clone())
                    .collect();
                let phrase = &self.phrases[&key];
                if phrase.forms.len() == 1 {
                    let mut unit = Unit::new(key.join(" "), phrase.forms[0].clone(), phrase.class);
                    unit.kind = phrase.kind;
                    unit.final_form = phrase.final_form.clone();
                    unit.attach = token.attach;
                    unit.source = Source::Phrase;
                    units.push(unit);
                } else {
                    for (position, (text, form)) in key.iter().zip(&phrase.forms).enumerate() {
                        let mut unit = Unit::new(text, form.clone(), phrase.class);
                        unit.kind = phrase.kind;
                        unit.attach = token.attach && position == 0;
                        unit.source = Source::Phrase;
                        units.push(unit);
                    }
                }
                index += size;
                continue;
            }
            if self.homographs.covers(&token.text)
                && !tables().exceptions.contains_key(token.text.as_str())
            {
                let (phones, ending) =
                    self.homographs
                        .pronounce(&token.text, written, places[index], token.attach);
                let phones = if ending {
                    morphology::plural(&phones)
                } else {
                    phones
                };
                let mut unit = Unit::new(&token.text, phones, tables::StressClass::Written);
                unit.attach = token.attach;
                unit.source = Source::Homograph;
                units.push(unit);
                index += 1;
                continue;
            }
            if let Some(function) = functions.get(token.text.as_str()) {
                let mut unit = Unit::new(&token.text, function.form.clone(), function.class);
                unit.kind = function.kind;
                unit.final_form = function.final_form.clone();
                unit.attach = token.attach;
                unit.source = Source::Function;
                units.push(unit);
                index += 1;
                continue;
            }
            let mut unit = self.unit_for(&token.text);
            unit.attach = token.attach;
            units.push(unit);
            index += 1;
        }
        units
    }

    /// A taught name of several words, by its length.
    fn name(&self, words: &[Word], index: usize) -> usize {
        let most = self.name_length.min(words.len() - index);
        let mut size = most;
        while size > 1 {
            let key: Vec<String> = words[index..index + size]
                .iter()
                .map(|word| word.text.clone())
                .collect();
            let plain = words[index..index + size]
                .iter()
                .all(|word| word.phones.is_none() && !word.spell);
            let unattached = words[index + 1..index + size]
                .iter()
                .all(|word| !word.attach);
            if self.names.contains_key(&key) && plain && unattached {
                return size;
            }
            size -= 1;
        }
        0
    }

    /// A phrase of the table, by its length.
    fn phrase(&self, words: &[Word], index: usize) -> usize {
        if !self.join_phrases {
            return 0;
        }
        let most = self.phrase_length.min(words.len() - index);
        let mut size = most;
        while size > 1 {
            let span = &words[index..index + size];
            let plain = span.iter().all(|word| word.phones.is_none() && !word.spell);
            let unattached = span[1..].iter().all(|word| !word.attach);
            let key: Vec<String> = span.iter().map(|word| word.text.clone()).collect();
            if plain && unattached && self.phrases.contains_key(&key) {
                return size;
            }
            size -= 1;
        }
        0
    }

    fn entry(&self, word: &str, entry: &Entry) -> Pronunciation {
        resolve(word, entry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::phone::to_text;

    #[test]
    fn a_taught_pronunciation_wins_over_the_tables() {
        // "blorp" is not a word anywhere, so the model answers it.
        assert_eq!(word_lookup("blorp").1, Source::Model);
        let mut phonemizer = Phonemizer::new();
        phonemizer.add_override("blorp", "b l \u{0254}\u{02d0} \u{0279} p");
        let (phones, source) = phonemizer.word("blorp");
        assert_eq!(source, Source::Override);
        assert_eq!(to_text(&phones), "b l \u{0254}\u{02d0} \u{0279} p");
        // The clause pass takes the same phones, not the model's.
        let clause: Vec<String> = phonemizer
            .analyse("blorp")
            .into_iter()
            .filter_map(|item| match item {
                Item::Clause(units) => Some(
                    units
                        .iter()
                        .map(|unit| to_text(&unit.phones))
                        .collect::<Vec<_>>()
                        .join(" | "),
                ),
                Item::Punct(_) => None,
            })
            .collect();
        assert_eq!(
            clause,
            vec!["b l \u{02c8}\u{0254}\u{02d0} \u{0279} p".to_string()]
        );
        // CMUdict notation is read the same way the tables are.
        phonemizer.add_override("hello", "HH AH1 L OW0");
        let (phones, source) = phonemizer.word("hello");
        assert_eq!(source, Source::Override);
        assert_eq!(to_text(&phones), "h \u{02c8}\u{028c} l o\u{028a}");
        // The table form, and a name of several words, through `add_overrides`.
        phonemizer.add_overrides("# a comment\nzorp\tz \u{0254}\u{02d0} \u{0279} p\ntung tung tung sahur\tT UW1 NG | T UW2 NG | T UW2 NG | S AA0 HH UH1 R\n");
        assert_eq!(phonemizer.word("zorp").1, Source::Override);
        let units: Vec<String> = phonemizer
            .analyse("tung tung tung sahur")
            .into_iter()
            .filter_map(|item| match item {
                Item::Clause(units) => Some(
                    units
                        .iter()
                        .map(|unit| to_text(&unit.phones))
                        .collect::<Vec<_>>()
                        .join(" | "),
                ),
                Item::Punct(_) => None,
            })
            .collect();
        assert_eq!(units, vec!["t \u{02c8}u\u{02d0} \u{014b} | t \u{02cc}u\u{02d0} \u{014b} | t \u{02cc}u\u{02d0} \u{014b} | s \u{0251}\u{02d0} h \u{02c8}\u{028a}\u{0279}".to_string()]);
    }

    #[test]
    fn a_taught_word_is_a_word_to_the_normalizer() {
        // An all-capitals spelling nothing knows is read letter by letter; a
        // taught one is a word.
        let mut plain = Phonemizer::new();
        let spelled = plain.pieces("ZORP");
        let mut taught = Phonemizer::new();
        taught.add_override("zorp", "z \u{0254}\u{02d0} \u{0279} p");
        let known = taught.pieces("ZORP");
        assert_ne!(format!("{spelled:?}"), format!("{known:?}"));
    }

    #[test]
    fn phrases_can_be_left_unjoined() {
        fn units(phonemizer: &mut Phonemizer) -> usize {
            phonemizer
                .analyse("for the win")
                .into_iter()
                .map(|item| match item {
                    Item::Clause(units) => units.len(),
                    Item::Punct(_) => 0,
                })
                .sum()
        }
        assert_eq!(units(&mut Phonemizer::new()), 2, "for the | win");
        assert_eq!(units(&mut Phonemizer::with_join_phrases(false)), 3);
    }

    #[test]
    fn the_dictionary_answers_first() {
        let (phones, source) = word_lookup("hello");
        assert_eq!(source, Source::Dictionary);
        assert_eq!(phones.len(), 4);
        assert_eq!(phones[0].phone, crate::text::phone::Phone::H);
    }

    #[test]
    fn regular_forms_come_from_their_stem() {
        // "cats" is a dictionary entry itself, so the dictionary answers it.
        assert!(known("cats").is_some());
        let (phones, source) = word_lookup("cats");
        assert_eq!(source, Source::Dictionary);
        assert_eq!(phones.last().unwrap().phone, crate::text::phone::Phone::S);
        // "gladness" is not in the dictionary; the "-ness" ending answers it.
        assert!(known("gladness").is_none());
        let (_, source) = word_lookup("gladness");
        assert_eq!(source, Source::Ending);
        // "blorping" has no dictionary stem, so nothing local answers it.
        let (_, source) = word_lookup("blorping");
        assert_eq!(source, Source::Model);
    }

    #[test]
    fn unknown_words_are_spelled_out() {
        let phones = spell("ab");
        assert_eq!(to_text(&phones), "\u{02cc}e\u{026a} b \u{02c8}i\u{02d0}");
        let phones = spell("abc's");
        assert_eq!(phones.last().unwrap().phone, crate::text::phone::Phone::Z);
    }

    #[test]
    fn leigh_names_sound_like_ley() {
        assert_eq!(leigh("kayleigh"), Some("kayley".to_string()));
        assert_eq!(leigh("kayleighs"), Some("kayleys".to_string()));
        assert_eq!(leigh("leigh"), None, "no two letters before");
        assert_eq!(leigh("ableigh"), Some("abley".to_string()));
        assert_eq!(leigh("cat"), None);
    }

    /// Compares against the reference's word table: word, pronunciation, source,
    /// known, derived, from_parts, parts_source. Rows the model answers are
    /// counted apart: their phones come from the model, not from a table.
    #[test]
    #[cfg(feature = "reference-fixtures")]
    fn matches_the_reference_word_table() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("dev")
            .join("fixtures-dizione")
            .join("words.tsv");
        let table = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let mut compared = 0;
        let mut model_rows = 0;
        let mut failures = Vec::new();
        let part = |spelling: &str| morphology::ordinary(spelling, &known);
        for line in table.lines().skip(1) {
            if line.is_empty() {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            assert_eq!(fields.len(), 7, "{line:?}");
            let word = fields[0];
            let (expected, source, known_text, derived_text, parts_text, parts_source) = (
                fields[1], fields[2], fields[3], fields[4], fields[5], fields[6],
            );
            if source == "model" {
                model_rows += 1;
                continue;
            }
            // The lookup steps, one at a time.
            if let Some(phones) = known(word) {
                if to_text(&phones) != known_text {
                    failures.push(format!(
                        "{word}: known {:?} vs {known_text:?}",
                        to_text(&phones)
                    ));
                }
            } else if known_text != "-" {
                failures.push(format!(
                    "{word}: known missing, reference has {known_text:?}"
                ));
            }
            let derived = morphology::derive(word, &known, Some(&part), 0);
            let derived_text_ours = derived
                .as_ref()
                .map(|p| to_text(p))
                .unwrap_or_else(|| "-".to_string());
            if derived_text_ours != derived_text {
                failures.push(format!(
                    "{word}: derived {derived_text_ours:?} vs {derived_text:?}"
                ));
            }
            let parts = from_parts(word);
            let parts_text_ours = parts
                .as_ref()
                .map(|(phones, _)| to_text(phones))
                .unwrap_or_else(|| "-".to_string());
            if parts_text_ours != parts_text {
                failures.push(format!(
                    "{word}: from_parts {parts_text_ours:?} vs {parts_text:?}"
                ));
            }
            let parts_source_ours = parts
                .as_ref()
                .map(|(_, source)| source.as_str())
                .unwrap_or("-");
            if parts_source_ours != parts_source {
                failures.push(format!(
                    "{word}: parts_source {parts_source_ours:?} vs {parts_source:?}"
                ));
            }
            let (phones, ours_source) = word_lookup(word);
            if to_text(&phones) != expected {
                failures.push(format!(
                    "{word}: {source} -> {:?} vs {expected:?}",
                    to_text(&phones)
                ));
            } else if ours_source.as_str() != source {
                failures.push(format!(
                    "{word}: source {} vs {source}",
                    ours_source.as_str()
                ));
            }
            compared += 1;
        }
        assert!(compared > 4000, "only {compared} rows were compared");
        assert!(
            failures.is_empty(),
            "{} of {compared} rows differ ({model_rows} model rows skipped):\n  {}",
            failures.len(),
            failures.join("\n  ")
        );
    }

    #[cfg(feature = "reference-fixtures")]
    fn render_analyse(items: &[Item]) -> String {
        let mut out = String::new();
        for item in items {
            match item {
                Item::Punct(mark) => out.push_str(&format!("P\t{mark}\n")),
                Item::Clause(units) => {
                    out.push_str("C\n");
                    for unit in units {
                        let final_form = match &unit.final_form {
                            Some(phones) => to_text(phones),
                            None => "-".to_string(),
                        };
                        out.push_str(&format!(
                            "U\t{}\t{}\t{}\t{final_form}\t{}\t{}\n",
                            unit.word,
                            to_text(&unit.phones),
                            unit.kind,
                            if unit.attach { 1 } else { 0 },
                            unit.source.as_str()
                        ));
                    }
                }
            }
        }
        out
    }

    #[cfg(feature = "reference-fixtures")]
    fn render_pieces(pieces: &[Piece]) -> String {
        let mut out = String::new();
        for piece in pieces {
            match piece {
                Piece::Punct(mark) => out.push_str(&format!("P\t{mark}\n")),
                Piece::Words(groups) => {
                    let written: Vec<String> = groups.iter().map(|group| to_text(group)).collect();
                    out.push_str(&format!("W\t{}\n", written.join(" | ")));
                }
            }
        }
        out
    }

    #[test]
    #[cfg(feature = "reference-fixtures")]
    fn matches_the_reference_clauses() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("dev")
            .join("fixtures-dizione");
        let corpus = std::fs::read_to_string(root.join("corpus.txt"))
            .unwrap_or_else(|error| panic!("corpus.txt: {error}"));
        let mut phonemizer = Phonemizer::new();
        let mut failures = Vec::new();
        let mut detail = String::new();
        let mut total = 0;
        for (index, line) in corpus.lines().enumerate() {
            let Ok(expected) =
                std::fs::read_to_string(root.join("analyse").join(format!("{index}.txt")))
            else {
                continue;
            };
            total += 1;
            let got = render_analyse(&phonemizer.analyse(line));
            if got != expected {
                let first = got
                    .lines()
                    .zip(expected.lines())
                    .enumerate()
                    .find(|(_, (left, right))| left != right)
                    .map(|(row, (left, right))| format!("row {row}: {left:?} vs {right:?}"));
                failures.push(format!(
                    "{index} {line:?}: {}",
                    first.unwrap_or_else(|| format!(
                        "{} lines vs {}",
                        got.lines().count(),
                        expected.lines().count()
                    ))
                ));
                if failures.len() <= 3 {
                    detail.push_str(&format!("\n--- {index} ---\n{got}"));
                }
            }
        }
        assert!(total > 100, "only {total} cases");
        assert!(
            failures.is_empty(),
            "{} of {total} clauses differ:\n  {}{detail}",
            failures.len(),
            failures.join("\n  ")
        );
    }

    #[test]
    #[cfg(feature = "reference-fixtures")]
    fn matches_the_reference_pieces() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("dev")
            .join("fixtures-dizione");
        let corpus = std::fs::read_to_string(root.join("corpus.txt"))
            .unwrap_or_else(|error| panic!("corpus.txt: {error}"));
        let mut phonemizer = Phonemizer::new();
        let mut failures = Vec::new();
        let mut total = 0;
        for (index, line) in corpus.lines().enumerate() {
            let Ok(expected) =
                std::fs::read_to_string(root.join("pieces").join(format!("{index}.txt")))
            else {
                continue;
            };
            total += 1;
            let got = render_pieces(&phonemizer.pieces(line));
            if got != expected {
                let first = got
                    .lines()
                    .zip(expected.lines())
                    .enumerate()
                    .find(|(_, (left, right))| left != right)
                    .map(|(row, (left, right))| format!("row {row}: {left:?} vs {right:?}"));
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
            "{} of {total} pieces differ:\n  {}",
            failures.len(),
            failures.join("\n  ")
        );
    }
}
