//! Words spelled alike and pronounced differently: which reading is meant.
//!
//! "I read it yesterday" and "to read", "a live show" and "they live here".
//! A small linear classifier looks at the neighbouring words; the weights come
//! from [`crate::text::data::homographs`]. Hand-written rules answer the cases
//! the training sentences never show ("have you read", "will you read").

use std::collections::HashMap;
use std::sync::OnceLock;

use super::data::{self, homographs};
use super::phone::{self, Pronunciation};
use super::tables;

/// The sentence window the nearby-word features look at.
const WINDOW: usize = 6;

/// Words of a closed class, and the class of each.
const CLASSES: [(&str, &str); 13] = [
    ("TO", "to"),
    (
        "DET",
        "the a an this that these those every each no some any another such what which whose",
    ),
    ("POSS", "my your his her its our their"),
    ("SUBJ", "i you he she it we they who"),
    ("OBJ", "me him us them"),
    (
        "MODAL",
        "will would shall should can could may might must 'll 'd won't can't cannot couldn't shouldn't wouldn't let's please",
    ),
    ("DO", "do does did don't doesn't didn't"),
    (
        "BE",
        "am is are was were be been being isn't aren't wasn't weren't i'm you're we're they're he's she's it's that's there's",
    ),
    (
        "HAVE",
        "have has had having haven't hasn't hadn't i've you've we've they've",
    ),
    ("NEG", "not never"),
    (
        "PREP",
        "of in on at by for from with into onto over under about after before between through during without within against among around across behind beside near upon toward towards as than like",
    ),
    (
        "CONJ",
        "and or but nor so yet if because although though while when where unless until since whether",
    ),
    (
        "ADV",
        "very too quite rather more most less least also just only even still always often sometimes usually again now then here there soon already almost",
    ),
];

fn tag_by_word() -> &'static HashMap<&'static str, &'static str> {
    static TABLE: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = HashMap::new();
        for (name, words) in CLASSES {
            for word in words.split(' ') {
                if !word.is_empty() {
                    table.insert(word, name);
                }
            }
        }
        table
    })
}

/// Coarse grammatical class of a neighbouring token, from closed lists and
/// endings.
pub fn tag(token: &str) -> &'static str {
    if token == "<s>" || token == "</s>" {
        return if token == "<s>" { "<s>" } else { "</s>" };
    }
    let first = match token.chars().next() {
        Some(character) => character,
        None => return "PUNCT",
    };
    if !first.is_alphabetic() {
        return if first.is_ascii_digit() {
            "NUM"
        } else {
            "PUNCT"
        };
    }
    let lower = token.to_lowercase();
    if let Some(name) = tag_by_word().get(lower.as_str()) {
        return name;
    }
    for (ending, name) in [("'s", "POS"), ("ly", "LY"), ("ing", "ING"), ("ed", "ED")] {
        if lower.ends_with(ending) && lower.chars().count() > ending.chars().count() + 1 {
            return name;
        }
    }
    if lower.ends_with('s') && !lower.ends_with("ss") && lower.chars().count() > 3 {
        return "S";
    }
    if first.is_uppercase() { "CAP" } else { "W" }
}

/// Split text into the tokens the classifier sees: runs of letters with their
/// apostrophes, numbers, and every other character on its own.
#[cfg(test)]
fn tokens_of(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let character = chars[index];
        if character.is_alphabetic() {
            let mut end = index;
            while end < chars.len() && chars[end].is_alphabetic() {
                end += 1;
            }
            loop {
                if end + 1 < chars.len() && chars[end] == '\'' && chars[end + 1].is_alphabetic() {
                    end += 1;
                    while end < chars.len() && chars[end].is_alphabetic() {
                        end += 1;
                    }
                } else {
                    break;
                }
            }
            out.push(chars[index..end].iter().collect());
            index = end;
        } else if character.is_ascii_digit() {
            let mut end = index;
            while end < chars.len() && chars[end].is_ascii_digit() {
                end += 1;
            }
            while end + 1 < chars.len()
                && matches!(chars[end], '.' | ',')
                && chars[end + 1].is_ascii_digit()
            {
                end += 1;
                while end < chars.len() && chars[end].is_ascii_digit() {
                    end += 1;
                }
            }
            out.push(chars[index..end].iter().collect());
            index = end;
        } else if character.is_whitespace() {
            index += 1;
        } else {
            out.push(character.to_string());
            index += 1;
        }
    }
    out
}

/// The sentence around `index`, and the index inside it.
fn sentence_of(tokens: &[String], index: usize) -> (Vec<String>, usize) {
    let mut start = index;
    while start > 0 && !matches!(tokens[start - 1].as_str(), "." | "?" | "!") {
        start -= 1;
    }
    let mut end = index;
    while end < tokens.len() && !matches!(tokens[end].as_str(), "." | "?" | "!") {
        end += 1;
    }
    let end = (end + 1).min(tokens.len());
    (tokens[start..end].to_vec(), index - start)
}

/// The names of the features that are on for `tokens[index]`.
fn features(tokens: &[String], index: usize) -> Vec<String> {
    let at = |offset: isize| -> &str {
        let position = index as isize + offset;
        if position >= 0 && (position as usize) < tokens.len() {
            &tokens[position as usize]
        } else if offset < 0 {
            "<s>"
        } else {
            "</s>"
        }
    };
    let (p2, p1, n1, n2) = (at(-2), at(-1), at(1), at(2));
    let (tp2, tp1, tn1, tn2) = (tag(p2), tag(p1), tag(n1), tag(n2));
    let mut out = vec![
        format!("tp1={tp1}"),
        format!("tp2={tp2}"),
        format!("tn1={tn1}"),
        format!("tn2={tn2}"),
        format!("tp2p1={tp2}+{tp1}"),
        format!("tp1n1={tp1}+{tn1}"),
        format!("tn1n2={tn1}+{tn2}"),
    ];
    let current = &tokens[index];
    if index == 0 {
        out.push("first".to_string());
    } else if current.chars().next().is_some_and(|c| c.is_uppercase()) {
        out.push("cap".to_string());
    }
    for (prefix, value) in [("p1=", p1), ("p2=", p2), ("n1=", n1), ("n2=", n2)] {
        out.push(format!("{prefix}{}", value.to_lowercase()));
    }
    let target = current.to_lowercase();
    let start = index.saturating_sub(WINDOW);
    let end = (index + WINDOW + 1).min(tokens.len());
    let mut nearby: Vec<String> = tokens[start..end]
        .iter()
        .filter(|token| token.chars().next().is_some_and(|c| c.is_alphabetic()))
        .map(|token| token.to_lowercase())
        .filter(|token| *token != target)
        .collect();
    nearby.sort();
    nearby.dedup();
    for word in nearby {
        out.push(format!("w={word}"));
    }
    out
}

/// The features of the noun-or-verb model that every word shares.
fn shared(name: &str) -> bool {
    name.starts_with('t') || name == "first" || name == "cap"
}

const SKIP_FOR_BEFORE: [&str; 3] = ["ADV", "NEG", "LY"];

/// The nearest token to the left that is not of a skipped class, in lower
/// case, with "'ll" and "'ve" read as "will" and "have".
///
/// At most five tokens are looked at.
fn left(tokens: &[String], index: usize, skip: &[&str]) -> String {
    let mut position = index;
    while position > 0 && position + 5 > index {
        position -= 1;
        let token = &tokens[position];
        let class = tag(token);
        if skip.contains(&class) {
            continue;
        }
        let lower = token.to_lowercase();
        if lower.ends_with("'ll") {
            return "will".to_string();
        }
        if lower.ends_with("'ve") {
            return "have".to_string();
        }
        return lower;
    }
    "<s>".to_string()
}

/// One condition of a hand-written rule.
#[derive(Clone, Debug)]
struct Condition {
    name: &'static str,
    words: Vec<&'static str>,
}

/// `word -> [(sense, conditions)]`, the readings of one spelling.
type RuleTable = HashMap<&'static str, Vec<(&'static str, Vec<Condition>)>>;

/// `word -> [(sense, conditions)]` from the hand-written table.
fn rules() -> &'static RuleTable {
    static TABLE: OnceLock<RuleTable> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table: RuleTable = HashMap::new();
        for (number, columns) in tables::rows(data::HOMOGRAPH_RULES) {
            if columns.len() != 3 {
                panic!("homograph_rules.txt line {number}: expected word, sense, conditions");
            }
            let mut conditions = Vec::new();
            for part in columns[2].split(';') {
                let part = part.trim();
                let (name, words) = match part.split_once(':') {
                    Some((name, words)) => (name, words),
                    None => (part, ""),
                };
                let name = match name {
                    "aux" => "aux",
                    "before" => "before",
                    "next" => "next",
                    "near" => "near",
                    "first" => "first",
                    "joined" => "joined",
                    _ => panic!("homograph_rules.txt line {number}: bad condition {part:?}"),
                };
                if (name == "first") == !words.trim().is_empty() {
                    panic!("homograph_rules.txt line {number}: bad condition {part:?}");
                }
                conditions.push(Condition {
                    name,
                    words: words.split_whitespace().collect(),
                });
            }
            table
                .entry(columns[0])
                .or_default()
                .push((columns[1], conditions));
        }
        table
    })
}

fn holds(condition: &Condition, tokens: &[String], index: usize, joined: bool) -> bool {
    let has = |word: &str| condition.words.contains(&word);
    match condition.name {
        "first" => index == 0,
        "joined" => joined && index > 0 && has(&tokens[index - 1].to_lowercase()),
        "aux" => {
            let skip: Vec<&str> = SKIP_FOR_BEFORE
                .iter()
                .copied()
                .chain(["SUBJ", "OBJ", "DET", "POSS"])
                .collect();
            has(&left(tokens, index, &skip))
        }
        "before" => has(&left(tokens, index, &SKIP_FOR_BEFORE)),
        "next" => {
            let next = if index + 1 < tokens.len() {
                tokens[index + 1].to_lowercase()
            } else {
                "</s>".to_string()
            };
            has(&next)
        }
        _ => {
            let start = index.saturating_sub(WINDOW);
            let end = (index + WINDOW + 1).min(tokens.len());
            tokens[start..end]
                .iter()
                .any(|token| has(&token.to_lowercase()))
        }
    }
}

/// The homograph table and its rules.
pub struct Homographs;

impl Default for Homographs {
    fn default() -> Self {
        Homographs::new()
    }
}

impl Homographs {
    pub fn new() -> Homographs {
        // Every rule must name a sense the table has.
        for (word, entry_rules) in rules() {
            let entry = homographs::lookup(word)
                .unwrap_or_else(|| panic!("homograph rule for {word:?} names an unknown word"));
            for (sense, _) in entry_rules {
                if !entry.senses.iter().any(|known| known.id == *sense) {
                    panic!("homograph rule for {word:?} names the unknown sense {sense:?}");
                }
            }
        }
        Homographs
    }

    /// True for a homograph and for the regular `-s` form of a noun-or-verb
    /// one.
    pub fn covers(&self, word: &str) -> bool {
        if homographs::lookup(word).is_some() {
            return true;
        }
        let Some(base) = word.strip_suffix('s') else {
            return false;
        };
        homographs::lookup(base).is_some() && homographs::PLURAL_BASES.binary_search(&base).is_ok()
    }

    /// The pronunciation of `tokens[index]`, and whether it needs the `-s`
    /// ending. `joined` says a hyphen joins the word to the one before it.
    pub fn pronounce(
        &self,
        word: &str,
        tokens: &[String],
        index: usize,
        joined: bool,
    ) -> (Pronunciation, bool) {
        if homographs::lookup(word).is_some() {
            let sense = self.choose(word, tokens, index, joined);
            return (
                phone::from_text(sense.phones).unwrap_or_else(|error| panic!("{word}: {error}")),
                false,
            );
        }
        let base = &word[..word.len() - 1];
        let entry =
            homographs::lookup(base).unwrap_or_else(|| panic!("no homograph entry for {base:?}"));
        // A sense marked "adj" for a noun loses to the verb reading once the
        // word carries the regular ending: "separates" can only be the verb.
        if let Some(adjective) = entry.senses.iter().find(|sense| sense.role == "n") {
            if adjective.id == "adj" {
                let verb = entry
                    .senses
                    .iter()
                    .find(|sense| sense.role == "v")
                    .unwrap_or(adjective);
                return (
                    phone::from_text(verb.phones).unwrap_or_else(|error| panic!("{base}: {error}")),
                    true,
                );
            }
        }
        let sense = self.choose(base, tokens, index, joined);
        (
            phone::from_text(sense.phones).unwrap_or_else(|error| panic!("{base}: {error}")),
            true,
        )
    }

    /// The score of every sense of `word`; higher is more likely.
    pub fn scores(&self, word: &str, tokens: &[String], index: usize) -> Vec<f64> {
        let entry =
            homographs::lookup(word).unwrap_or_else(|| panic!("no homograph entry for {word:?}"));
        let (sentence, position) = sentence_of(tokens, index);
        let names = features(&sentence, position);
        let model = entry.model;
        let sum = |table: &[(&str, f64)]| -> f64 {
            names
                .iter()
                .map(|name| {
                    table
                        .iter()
                        .find(|(key, _)| key == name)
                        .map(|(_, weight)| *weight)
                        .unwrap_or(0.0)
                })
                .sum()
        };
        if model.kind == "noun-verb" {
            let mut verb = homographs::POOLED_BIAS
                + names
                    .iter()
                    .filter(|name| shared(name))
                    .map(|name| {
                        homographs::POOLED
                            .iter()
                            .find(|(key, _)| key == name)
                            .map(|(_, weight)| *weight)
                            .unwrap_or(0.0)
                    })
                    .sum::<f64>();
            verb += model.bias[0] + sum(model.weights.first().copied().unwrap_or(&[]));
            return entry
                .senses
                .iter()
                .map(|sense| if sense.role == "v" { verb } else { -verb })
                .collect();
        }
        entry
            .senses
            .iter()
            .enumerate()
            .map(|(position, _)| {
                let bias = model.bias.get(position).copied().unwrap_or(0.0);
                let weights = model.weights.get(position).copied().unwrap_or(&[]);
                bias + sum(weights)
            })
            .collect()
    }

    /// The sense meant by `tokens[index]`: the hand rules first, then the
    /// classifier.
    pub fn choose(
        &self,
        word: &str,
        tokens: &[String],
        index: usize,
        joined: bool,
    ) -> &'static homographs::Sense {
        let entry =
            homographs::lookup(word).unwrap_or_else(|| panic!("no homograph entry for {word:?}"));
        let (sentence, position) = sentence_of(tokens, index);
        if let Some(entry_rules) = rules().get(word) {
            for (sense, conditions) in entry_rules {
                if conditions
                    .iter()
                    .all(|condition| holds(condition, &sentence, position, joined))
                {
                    return entry
                        .senses
                        .iter()
                        .find(|known| known.id == *sense)
                        .unwrap_or(&entry.senses[0]);
                }
            }
        }
        let scores = self.scores(word, tokens, index);
        let mut best = 0usize;
        for (position, score) in scores.iter().enumerate() {
            if *score > scores[best] {
                best = position;
            }
        }
        &entry.senses[best]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_comes_from_the_lists_and_the_endings() {
        assert_eq!(tag("to"), "TO");
        assert_eq!(tag("The"), "DET");
        assert_eq!(tag("running"), "ING");
        assert_eq!(tag("cars"), "S");
        // A plural-looking spelling is a plural before it is a name.
        assert_eq!(tag("Paris"), "S");
        assert_eq!(tag("42"), "NUM");
        assert_eq!(tag(",",), "PUNCT");
        assert_eq!(tag("<s>"), "<s>");
    }

    #[test]
    fn a_sentence_ends_at_its_mark() {
        let text = tokens_of("I read it. She read it too!");
        let (sentence, position) = sentence_of(&text, 5);
        assert_eq!(position, 1);
        assert_eq!(sentence[0], "She");
        assert_eq!(sentence.last().unwrap(), "!");
    }

    #[test]
    fn the_verb_reading_wins_after_to() {
        let homographs = Homographs::new();
        let tokens = tokens_of("I want to read the book.");
        let sentence = &tokens[..];
        assert_eq!(homographs.choose("read", sentence, 3, false).id, "present");
    }

    #[test]
    fn the_past_reading_wins_before_a_determiner() {
        let homographs = Homographs::new();
        let tokens = tokens_of("Yesterday I read the book.");
        assert_eq!(homographs.choose("read", &tokens, 2, false).id, "past");
    }

    #[test]
    fn a_plural_base_is_covered() {
        let homographs = Homographs::new();
        assert!(homographs.covers("read"));
        assert!(homographs.covers("uses"));
        assert!(!homographs.covers("usess"));
    }
}
