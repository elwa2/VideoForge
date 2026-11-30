//! The words and punctuation marks of normalised text.
//!
//! A word carries what the later passes need: the spelling it is said from
//! (`text`), whether it continues the previous one, how it was written, whether
//! it is read letter by letter, and a pronunciation given inline.

use crate::text::phone::Pronunciation;

use super::consts;
use super::normalizer::Normalizer;

/// One word to say.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    /// Spelling to pronounce, lower case.
    pub text: String,
    /// Continues the previous word (hyphenated compound, parts of one token).
    pub attach: bool,
    /// As written.
    pub raw: String,
    /// Read letter by letter.
    pub spell: bool,
    /// Pronunciation given inline by the user.
    pub phones: Option<Pronunciation>,
}

impl Word {
    pub fn plain(text: impl Into<String>) -> Word {
        let text = text.into();
        Word {
            raw: text.clone(),
            text,
            attach: false,
            spell: false,
            phones: None,
        }
    }

    pub fn spelled(text: impl Into<String>, raw: impl Into<String>) -> Word {
        Word {
            spell: true,
            ..Word::plain(text).with_raw(raw)
        }
    }

    pub fn with_raw(mut self, raw: impl Into<String>) -> Word {
        self.raw = raw.into();
        self
    }

    pub fn with_phones(mut self, phones: Pronunciation) -> Word {
        self.phones = Some(phones);
        self
    }
}

/// A punctuation mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Punct(pub char);

/// One token of the normalised text.
#[derive(Clone, Debug, PartialEq)]
pub enum Token {
    Word(Word),
    Punct(Punct),
}

/// The marks the model knows; anything else is not punctuation.
pub const PUNCTUATION: [char; 12] = [
    ',', '.', '?', '!', ';', ':', '"', '\'', '(', ')', '\u{2014}', '\u{2026}',
];

pub(super) fn is_punctuation(character: char) -> bool {
    PUNCTUATION.contains(&character)
}

/// Whether a character ends a sentence.
pub fn ends_sentence(character: char) -> bool {
    matches!(character, '.' | '!' | '?' | ';' | '\u{2026}')
}

/// The characters the private-use markers stand for.
pub const SPELL: char = '\u{e000}';
pub const END: char = '\u{e001}';
pub const INLINE: char = '\u{e003}';
pub const INLINE_BASE: u32 = 0xe100;

/// Spell something out: the marker that tells the token pass to name letters.
pub fn spelled(letters: &str) -> String {
    format!("{SPELL}{letters}{END}")
}

/// Tokens for one row of the chat table: words, letters to name, or nothing.
pub(super) fn chat_words(chat: &str, raw: &str) -> Vec<Word> {
    if chat == "-" {
        return Vec::new();
    }
    chat.split(' ')
        .filter(|part| !part.is_empty())
        .map(|part| match part.strip_prefix('*') {
            Some(letters) => Word::spelled(letters.to_lowercase(), raw),
            None => Word::plain(part.to_lowercase()).with_raw(part),
        })
        .collect()
}

/// Cut a run of a repeated letter to one or two: "soooo" -> "so", "goood" ->
/// "good". The spellings a stretched word may stand for, most likely first.
fn unstretched(word: &str) -> Vec<String> {
    let chars: Vec<char> = word.chars().collect();
    let mut stretched = false;
    let mut index = 0;
    while index + 2 < chars.len() {
        if chars[index] == chars[index + 1] && chars[index] == chars[index + 2] {
            stretched = true;
            break;
        }
        index += 1;
    }
    if !stretched {
        return Vec::new();
    }

    let cut = |double_inside: bool, double_final: bool| -> String {
        let mut out = String::new();
        let mut index = 0;
        while index < chars.len() {
            let character = chars[index];
            let mut end = index + 1;
            while end < chars.len() && chars[end] == character {
                end += 1;
            }
            let run = end - index;
            if run >= 3 {
                let final_run = end == chars.len();
                let doubled = if final_run {
                    double_final
                } else {
                    double_inside
                };
                for _ in 0..if doubled { 2 } else { 1 } {
                    out.push(character);
                }
            } else {
                for _ in 0..run {
                    out.push(character);
                }
            }
            index = end;
        }
        out
    };

    // One letter is the usual spelling at the end unless it is a letter that
    // doubles there ("alll", "offf"); "mmm" is the hum.
    let ends_doubled = {
        let last = chars[chars.len() - 1];
        let mut run = 0;
        for character in chars.iter().rev() {
            if *character != last {
                break;
            }
            run += 1;
        }
        run >= 3 && matches!(last, 'l' | 'f' | 's' | 'z')
    };
    let all_m = chars.iter().all(|character| *character == 'm');
    let collapsed_last = {
        let mut text = String::new();
        let mut index = 0;
        while index < chars.len() {
            let character = chars[index];
            let mut end = index + 1;
            while end < chars.len() && chars[end] == character {
                end += 1;
            }
            let run = end - index;
            if run >= 3 && end == chars.len() {
                text.push(character);
            } else {
                for _ in 0..run {
                    text.push(character);
                }
            }
            index = end;
        }
        text
    };
    let liked = ends_doubled || all_m || collapsed_last == "to";

    let ordered = [
        cut(true, liked),
        cut(true, !liked),
        cut(false, liked),
        cut(false, !liked),
    ];
    let mut out: Vec<String> = Vec::new();
    for candidate in ordered {
        if !out.contains(&candidate) {
            out.push(candidate);
        }
    }
    out
}

/// Split capitals and small letters: "JavaScript" -> "Java", "Script".
pub(super) fn camel_parts(raw: &str) -> Vec<String> {
    let chars: Vec<char> = raw.chars().collect();
    let mut out = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let start = index;
        if chars[index].is_ascii_uppercase() {
            if index + 1 < chars.len() && chars[index + 1].is_ascii_lowercase() {
                index += 1;
                while index < chars.len()
                    && (chars[index].is_ascii_lowercase() || chars[index] == '\'')
                {
                    index += 1;
                }
            } else {
                while index < chars.len() && chars[index].is_ascii_uppercase() {
                    index += 1;
                }
                // An uppercase run followed by small letters gives the last
                // capital back: "XMLHttp" is "XML" and "Http".
                if index < chars.len() && chars[index].is_ascii_lowercase() && index > start + 1 {
                    index -= 1;
                }
            }
        } else {
            while index < chars.len() && (chars[index].is_ascii_lowercase() || chars[index] == '\'')
            {
                index += 1;
            }
        }
        out.push(chars[start..index].iter().collect());
    }
    out
}

impl Normalizer {
    /// Whether the spelling is a word the dictionary knows.
    pub fn is_word(&self, word: &str) -> bool {
        (self.known)(word)
    }

    /// Tokens for one run of letters and apostrophes as written.
    ///
    /// `previous` is the word before it, `following` whether a word follows
    /// after spaces, `fresh` whether a new sentence starts here.
    pub fn word_tokens(
        &self,
        raw: &str,
        all_caps: bool,
        previous: &str,
        following: bool,
        fresh: bool,
    ) -> Vec<Word> {
        let lower = raw.to_lowercase();
        if let Some(chat) = self.chat.get(lower.as_str()) {
            let lone =
                raw.chars().count() > 1 || raw.chars().all(|character| character.is_lowercase());
            if lone && !self.replies.contains(lower.as_str()) {
                return chat_words(chat, raw);
            }
        }
        if let Some(number) = consts::roman(raw) {
            if !previous.is_empty() && previous.chars().next().is_some_and(|c| c.is_uppercase()) {
                let words = if consts::has(consts::CARDINAL_AFTER, &previous.to_lowercase()) {
                    super::numbers::cardinal(number)
                } else {
                    format!("the {}", super::numbers::ordinal(number))
                };
                return words
                    .split(' ')
                    .map(|word| Word::plain(word).with_raw(raw))
                    .collect();
            }
        }
        let letters: String = raw.chars().filter(|character| *character != '\'').collect();
        let possessive = lower.ends_with("'s");
        let stem: String = if possessive {
            let count = raw.chars().count();
            raw.chars().take(count - 2).collect()
        } else {
            raw.to_string()
        };
        let stem_chars: Vec<char> = stem.chars().collect();
        if stem_chars.len() == 1 && stem_chars[0].is_alphabetic() {
            // "A" is the article unless it labels something: "Plan A."
            let label = stem == "A"
                && !previous.is_empty()
                && (!following
                    || (!fresh && consts::has(consts::LABELLED, &previous.to_lowercase())));
            if matches!(stem.as_str(), "a" | "A" | "I" | "i") && !possessive && !label {
                return vec![Word::plain(stem.to_lowercase()).with_raw(raw)];
            }
            return vec![Word::spelled(lower, raw)];
        }
        let same_letter = {
            let mut chars = lower.chars();
            match chars.next() {
                Some(first) => chars.all(|character| character == first),
                None => false,
            }
        };
        if stem_chars.len() > 2
            && matches!(stem_chars[0], 'S' | 's' | 'Z' | 'z')
            && same_letter
            && (all_caps || !stem.chars().all(|character| character.is_uppercase()))
        {
            // "Sss", "Zzzz": a hiss, a snore.
            let name = stem_chars[0].to_lowercase().to_string();
            let phone =
                crate::text::phone::Phone::from_name(&name).unwrap_or(crate::text::phone::Phone::S);
            return vec![
                Word::plain(lower)
                    .with_raw(raw)
                    .with_phones(vec![crate::text::phone::Phoneme::plain(phone)]),
            ];
        }
        let stem_upper = stem.chars().all(|character| character.is_uppercase());
        let stem_letters = stem.chars().all(|character| character.is_alphabetic());
        if stem_upper
            && stem_letters
            && (2..=5).contains(&stem_chars.len())
            && (!all_caps || !self.is_word(&stem.to_lowercase()))
            && (consts::has(consts::INITIALISMS, &stem.to_lowercase())
                || !self.is_word(&stem.to_lowercase()))
        {
            return vec![Word::spelled(lower, raw)];
        }
        if !letters.chars().all(|character| character.is_alphabetic()) {
            return Vec::new();
        }
        // iOS, macOS, eSIM: small letters, then capitals that are named.
        let capitals = is_capitals_form(raw);
        if capitals || !self.is_word(&lower) {
            if !capitals {
                for candidate in unstretched(&lower) {
                    if self.is_word(&candidate) {
                        return vec![Word::plain(candidate).with_raw(raw)];
                    }
                }
            }
            let parts = camel_parts(raw);
            let joined: String = parts.concat();
            if parts.len() > 1 && joined == raw {
                let mut out: Vec<Word> = Vec::new();
                for part in parts {
                    let part_lower = part.to_lowercase();
                    let named = capitals
                        && part.chars().all(|character| character.is_uppercase())
                        && consts::has(consts::INITIALISMS, &part_lower);
                    let spelled = part.chars().count() == 1
                        || named
                        || (part.chars().all(|character| character.is_uppercase())
                            && !self.is_word(&part_lower));
                    if capitals
                        && out.last().is_some_and(|last| last.spell)
                        && (spelled || part == "'s")
                    {
                        let last = out.last_mut().unwrap();
                        last.text.push_str(&part_lower);
                        last.raw.push_str(&part);
                    } else {
                        out.push(Word {
                            text: part_lower,
                            attach: !out.is_empty(),
                            raw: part.clone(),
                            spell: spelled,
                            phones: None,
                        });
                    }
                }
                return out;
            }
        }
        vec![Word::plain(lower).with_raw(raw)]
    }
}

/// `[a-z]+(?:[A-Z][a-z]+)*[A-Z]{2,}(?:'s)?` on the whole string.
fn is_capitals_form(raw: &str) -> bool {
    let chars: Vec<char> = raw.chars().collect();
    let mut index = 0;
    if index >= chars.len() || !chars[index].is_ascii_lowercase() {
        return false;
    }
    while index < chars.len() && chars[index].is_ascii_lowercase() {
        index += 1;
    }
    while index + 1 < chars.len()
        && chars[index].is_ascii_uppercase()
        && chars[index + 1].is_ascii_lowercase()
    {
        index += 1;
        while index < chars.len() && chars[index].is_ascii_lowercase() {
            index += 1;
        }
    }
    let start = index;
    while index < chars.len() && chars[index].is_ascii_uppercase() {
        index += 1;
    }
    if index - start < 2 {
        return false;
    }
    if index < chars.len() && chars[index] == '\'' {
        if index + 1 < chars.len() && chars[index + 1] == 's' && index + 2 == chars.len() {
            return true;
        }
        return false;
    }
    index == chars.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_capital_word_is_split_into_its_parts() {
        assert_eq!(camel_parts("JavaScript"), vec!["Java", "Script"]);
        assert_eq!(camel_parts("iPhone"), vec!["i", "Phone"]);
        assert_eq!(camel_parts("XMLHttp"), vec!["XML", "Http"]);
    }

    #[test]
    fn a_stretched_word_offers_shorter_spellings() {
        assert_eq!(unstretched("soooo"), vec!["so", "soo"]);
        assert_eq!(unstretched("so"), Vec::<String>::new());
        assert!(unstretched("alll").contains(&"all".to_string()));
    }
}
