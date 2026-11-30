//! Text -> the words to say and the punctuation marks between them.
//!
//! Everything that is not a plain word is turned into words here, by rule:
//! numbers, ordinals, money, dates, times, telephone numbers, units,
//! abbreviations, initialisms, symbols, chat spellings, version numbers, codes
//! and reference numbers, web addresses and file names. Emoticons and emoji are
//! dropped: they are neither read nor a pause. A pronunciation can be given
//! inline, `{HH AH0 L OW1}` or `{h ə l ˈoʊ}`, alone or right after the word it
//! replaces. Braces that hold anything else are read as text.

use std::collections::{HashMap, HashSet};

use crate::text::data;
use crate::text::phone::{self, Pronunciation};
use crate::text::tables;

use super::consts;
use super::letters;
use super::numbers;
use super::scan;
use super::tokens::{self, END, INLINE, INLINE_BASE, Punct, SPELL, Token, Word};

/// The private-use mark that says "the figure after the comparison sign is
/// not an amount".
pub const IS: char = '\u{e006}';

/// Text into the words to say and the marks between them.
pub struct Normalizer {
    pub(super) known: Box<dyn Fn(&str) -> bool + Send + Sync>,
    pub(super) abbreviations: HashMap<&'static str, (&'static str, &'static str)>,
    pub(super) units: HashMap<&'static str, (&'static str, &'static str)>,
    pub(super) exact_units: HashMap<&'static str, (&'static str, &'static str)>,
    /// Unit spellings, longest first, for the pattern that finds them.
    pub(super) unit_names: Vec<&'static str>,
    pub(super) chat: HashMap<&'static str, &'static str>,
    pub(super) replies: HashSet<&'static str>,
    pub(super) endings: HashMap<&'static str, &'static str>,
    /// Pronunciations given inline, by marker number.
    inline: Vec<(String, Pronunciation)>,
    pub(super) day_first: bool,
    pub(super) dated: bool,
}

fn always(_word: &str) -> bool {
    true
}

impl Normalizer {
    /// A normalizer whose notion of "a word" is a plain function.
    pub fn new(is_word: Option<fn(&str) -> bool>) -> Normalizer {
        Normalizer::with_known(Box::new(is_word.unwrap_or(always)))
    }

    /// A normalizer whose notion of "a word" can carry state, such as a table
    /// of user pronunciations added after this call.
    pub fn with_known(known: Box<dyn Fn(&str) -> bool + Send + Sync>) -> Normalizer {
        let abbreviations = tables::rows(data::ABBREVIATIONS)
            .into_iter()
            .map(|(_, columns)| (columns[0], (columns[1], columns[2])))
            .collect();
        let mut units: HashMap<&'static str, (&'static str, &'static str)> = HashMap::new();
        let mut exact_units: HashMap<&'static str, (&'static str, &'static str)> = HashMap::new();
        for (_, columns) in tables::rows(data::UNITS) {
            // A unit marked "exact" is written in one letter case only: "m" is
            // a meter, "M" is not.
            if columns.len() > 3 && columns[3] == "exact" {
                exact_units.insert(columns[0], (columns[1], columns[2]));
            } else {
                let key = leaked_lower(columns[0]);
                units.insert(key, (columns[1], columns[2]));
            }
        }
        let mut unit_names: Vec<&'static str> =
            units.keys().chain(exact_units.keys()).copied().collect();
        unit_names.sort_by(|left, right| {
            right
                .chars()
                .count()
                .cmp(&left.chars().count())
                .then_with(|| left.cmp(right))
        });
        unit_names.dedup();

        let mut chat: HashMap<&'static str, &'static str> = HashMap::new();
        let mut replies: HashSet<&'static str> = HashSet::new();
        for (number, columns) in tables::rows(data::CHAT) {
            if columns.len() > 2 && columns[2..] != ["alone"] {
                panic!(
                    "chat.txt line {number}: after the words to say there can only be \"alone\""
                );
            }
            chat.insert(columns[0], columns.get(1).copied().unwrap_or("-"));
            if columns.len() > 2 {
                replies.insert(columns[0]);
            }
        }

        Normalizer {
            known,
            abbreviations,
            units,
            exact_units,
            unit_names,
            chat,
            replies,
            endings: tables::mapping(data::ENDINGS),
            inline: Vec::new(),
            day_first: false,
            dated: false,
        }
    }

    /// Words and punctuation marks of a text.
    pub fn tokens(&mut self, text: &str) -> Vec<Token> {
        let text = self.rewrite(text);
        let chars = scan::chars(&text);
        let all_caps = {
            let mut runs = 0;
            let mut upper = 0;
            let mut index = 0;
            while index < chars.len() {
                let width = scan::letter_run(&chars, index);
                if width >= 2 {
                    runs += 1;
                    if chars[index..index + width]
                        .iter()
                        .all(|character| character.is_uppercase())
                    {
                        upper += 1;
                    }
                }
                index += width.max(1);
            }
            runs >= 3 && (upper as f64) >= 0.6 * runs as f64
        };
        let mut out: Vec<Token> = Vec::new();
        let mut attach = false;
        let mut previous = String::new();
        let mut fresh = true;
        let mut short: Vec<usize> = Vec::new();
        let mut replies: Vec<usize> = Vec::new();
        let mut index = 0;
        while index < chars.len() {
            let start = index;
            let before = if start == 0 { ' ' } else { chars[start - 1] };
            // A spelling to name letter by letter.
            if chars[start] == SPELL {
                let mut end = start + 1;
                while end < chars.len()
                    && (chars[end].is_ascii_alphabetic() || chars[end] == ' ')
                    && chars[end] != END
                {
                    end += 1;
                }
                if end < chars.len() && chars[end] == END {
                    let letters: String = chars[start + 1..end]
                        .iter()
                        .filter(|character| **character != ' ')
                        .collect();
                    out.push(Token::Word(Word::spelled(letters.to_lowercase(), letters)));
                    index = end + 1;
                    attach = false;
                    fresh = false;
                    continue;
                }
            }
            // A pronunciation given inline.
            if chars[start] == INLINE && start + 2 < chars.len() && chars[start + 2] == INLINE {
                let number = (chars[start + 1] as u32).wrapping_sub(INLINE_BASE) as usize;
                if let Some((written, phones)) = self.inline.get(number).cloned() {
                    out.push(Token::Word(
                        Word::plain(written.to_lowercase())
                            .with_raw(written)
                            .with_phones(phones),
                    ));
                    index = start + 3;
                    attach = false;
                    fresh = false;
                    continue;
                }
            }
            let is_word_start = chars[start].is_ascii_alphabetic()
                || (chars[start] == '\''
                    && start + 1 < chars.len()
                    && chars[start + 1].is_ascii_alphabetic());
            if is_word_start {
                let mut end = start;
                if chars[end] == '\'' {
                    end += 1;
                }
                while end < chars.len() && chars[end].is_ascii_alphabetic() {
                    end += 1;
                }
                loop {
                    if end + 1 < chars.len()
                        && chars[end] == '\''
                        && chars[end + 1].is_ascii_alphabetic()
                    {
                        end += 1;
                        while end < chars.len() && chars[end].is_ascii_alphabetic() {
                            end += 1;
                        }
                    } else {
                        break;
                    }
                }
                let word: String = chars[start..end].iter().collect();
                let mut word = word;
                if word.starts_with('\'') {
                    let lower = word.to_lowercase();
                    if !consts::has(consts::LEADING_APOSTROPHE, &lower) {
                        out.push(Token::Punct(Punct('\'')));
                        word.remove(0);
                    } else if !self.is_word(&lower) {
                        // "'em": the apostrophe is part of the spelling only
                        // when the dictionary has it.
                        word.remove(0);
                    }
                }
                let following = {
                    let mut position = end;
                    while position < chars.len() && chars[position].is_whitespace() {
                        position += 1;
                    }
                    position < chars.len() && chars[position].is_ascii_alphabetic()
                };
                let new = self.word_tokens(&word, all_caps, &previous, following, fresh);
                previous = word.clone();
                if matches!(word.as_str(), "Ss" | "ss" | "Zz" | "zz")
                    && new.len() == 1
                    && (before.is_whitespace() || matches!(before, '"' | '\'' | '('))
                    && ends_clause(&chars, end)
                {
                    short.push(out.len());
                }
                let lower = word.to_lowercase();
                if self.replies.contains(lower.as_str())
                    && (word.chars().count() > 1 || word.chars().all(|c| c.is_lowercase()))
                    && new.len() == 1
                    && (before.is_whitespace() || matches!(before, '"' | '\''))
                    && is_reply_place(&chars, end)
                {
                    replies.push(out.len());
                }
                let pushed = self.push_words(&mut out, new, attach);
                if pushed {
                    fresh = false;
                }
                attach = false;
                index = end;
                continue;
            }
            if chars[start].is_ascii_digit() {
                let mut end = start;
                while end < chars.len() && chars[end].is_ascii_digit() {
                    end += 1;
                }
                let number: String = chars[start..end].iter().collect();
                let words: Vec<Word> = numbers::number_words(&number)
                    .split(' ')
                    .map(|word| Word::plain(word).with_raw(number.clone()))
                    .collect();
                let pushed = self.push_words(&mut out, words, attach);
                if pushed {
                    fresh = false;
                }
                attach = false;
                index = end;
                continue;
            }
            if chars[start] == '-' {
                let next_alnum = start + 1 < chars.len() && chars[start + 1].is_alphanumeric();
                attach = !out.is_empty()
                    && matches!(out.last(), Some(Token::Word(_)))
                    && !before.is_whitespace()
                    && next_alnum;
                index = start + 1;
                continue;
            }
            if !chars[start].is_whitespace() && tokens::is_punctuation(chars[start]) {
                let quote_between_letters = chars[start] == '\''
                    && before.is_alphanumeric()
                    && start + 1 < chars.len()
                    && chars[start + 1].is_alphanumeric();
                if !quote_between_letters {
                    out.push(Token::Punct(Punct(chars[start])));
                }
                if tokens::ends_sentence(chars[start]) {
                    fresh = true;
                }
                attach = false;
                index = start + 1;
                continue;
            }
            index = start + 1;
        }
        // "Ss!" and "Sh, ss, tsk" are a hiss. Beside an ordinary word the two
        // letters stay letters, as in "the ss" and a variable named ss.
        for place in short {
            let mut first = place;
            let mut last = place + 1;
            while first > 0
                && (matches!(out[first - 1], Token::Word(_))
                    || matches!(
                        out[first - 1],
                        Token::Punct(Punct('"'))
                            | Token::Punct(Punct('\''))
                            | Token::Punct(Punct('('))
                            | Token::Punct(Punct(')'))
                    ))
            {
                first -= 1;
            }
            while last < out.len()
                && (matches!(out[last], Token::Word(_))
                    || matches!(
                        out[last],
                        Token::Punct(Punct('"'))
                            | Token::Punct(Punct('\''))
                            | Token::Punct(Punct('('))
                            | Token::Punct(Punct(')'))
                    ))
            {
                last += 1;
            }
            let all_sounds = out[first..last].iter().all(|token| match token {
                Token::Punct(_) => true,
                Token::Word(word) => {
                    consts::has(consts::SOUNDS, &word.text)
                        || (word.phones.is_some() && all_same(&word.text))
                }
            });
            if all_sounds {
                if let Token::Word(word) = &mut out[place] {
                    let name = word
                        .text
                        .chars()
                        .next()
                        .unwrap_or('s')
                        .to_lowercase()
                        .to_string();
                    let phone = phone::Phone::from_name(&name).unwrap_or(phone::Phone::S);
                    word.phones = Some(vec![phone::Phoneme::plain(phone)]);
                }
            }
        }
        // "k" is "okay" as a reply by itself; beside a word or a figure it is
        // the letter.
        replies.sort_unstable();
        for place in replies.into_iter().rev() {
            if self.reply(&out, place) {
                let raw = match &out[place] {
                    Token::Word(word) => word.raw.clone(),
                    Token::Punct(_) => continue,
                };
                let said = self
                    .chat
                    .get(raw.to_lowercase().as_str())
                    .copied()
                    .unwrap_or("-");
                let words = tokens::chat_words(said, &raw);
                out.splice(place..place + 1, words.into_iter().map(Token::Word));
            }
        }
        out
    }

    /// Whether the word at `place` is a clause by itself and can be a reply.
    fn reply(&self, out: &[Token], place: usize) -> bool {
        let mut marks: Vec<char> = Vec::new();
        for step in [-1isize, 1] {
            let mut index = place as isize + step;
            while index >= 0
                && (index as usize) < out.len()
                && matches!(
                    out[index as usize],
                    Token::Punct(Punct('"'))
                        | Token::Punct(Punct('\''))
                        | Token::Punct(Punct('('))
                        | Token::Punct(Punct(')'))
                )
            {
                index += step;
            }
            if index < 0 || index as usize >= out.len() {
                marks.push(' ');
            } else if matches!(out[index as usize], Token::Word(_)) {
                return false;
            } else {
                let mark = match out[index as usize] {
                    Token::Punct(mark) => mark.0,
                    Token::Word(_) => unreachable!(),
                };
                marks.push(mark);
                let beyond = index + step;
                if mark == ','
                    && beyond >= 0
                    && (beyond as usize) < out.len()
                    && let Token::Word(word) = &out[beyond as usize]
                    && word.text.chars().count() == 1
                    && word.text != "i"
                {
                    return false;
                }
            }
        }
        marks != [',', ',']
    }

    fn push_words(&self, out: &mut Vec<Token>, new: Vec<Word>, attach: bool) -> bool {
        if new.is_empty() {
            return false;
        }
        for (index, mut word) in new.into_iter().enumerate() {
            if index == 0 && attach {
                word.attach = true;
            }
            out.push(Token::Word(word));
        }
        true
    }

    /// The text with every non-word written out, markers included.
    pub fn rewrite(&mut self, text: &str) -> String {
        // Before anything normalises the characters, which would part "1½"
        // into "11/2" and "m²" into "m2": the vulgar fractions and the
        // superscript measures.
        let text = self.vulgar(text);
        let text = self.area_marks(&text);
        let text = text
            .replace('\u{00b2}', " squared ")
            .replace('\u{00b3}', " cubed ");
        let text = self.compatibility(&text);
        let text = text.replace('\u{2044}', "/").replace('\u{2212}', " minus ");
        let mut text = if text.is_ascii() {
            text
        } else {
            let text = self.accents(&text);
            plain_letters(&text)
        };
        // 10–15 is a range, not a pause.
        text = scan::substitute(&scan::chars(&text), |chars, index| {
            if chars[index] == '\u{2013}'
                && index > 0
                && index + 1 < chars.len()
                && scan::is_digit(chars[index - 1])
                && scan::is_digit(chars[index + 1])
            {
                Some((1, "-".to_string()))
            } else {
                None
            }
        });
        // "Mon-Fri" and "Jan-Mar" run from one day or month to another.
        text = self.day_range(&text);
        // The quotes and brackets the model knows.
        let mut folded = String::with_capacity(text.len());
        for character in text.chars() {
            folded.push_str(match character {
                '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{201b}' | '`' | '\u{00b4}' => "'",
                '\u{201c}' | '\u{201d}' | '\u{201e}' | '\u{201f}' | '\u{00ab}' | '\u{00bb}' => "\"",
                '\u{2013}' | '\u{2015}' => "\u{2014}",
                '[' => "(",
                ']' => ")",
                _ => {
                    folded.push(character);
                    continue;
                }
            });
        }
        let mut text = self.inline_braces(&folded);
        text = text.replace('{', "(").replace('}', ")");
        text = self.address(&text);
        text = text.replace('\u{2192}', " to ");
        text = drop_emoji(&text);
        text = drop_emoticons(&text);
        text = collapse_dots(&text);
        text = minus_signs(&text);
        text = text.replace("'n'", " 'n ");
        text = replace_word_forms(&text, "w/o", " without ");
        text = replace_word_forms(&text, "n/a", " not applicable ");
        text = with_forms(&text);
        let text = if text
            .chars()
            .any(|c| matches!(c, '<' | '>' | '\u{2265}' | '\u{2264}' | '\u{2260}'))
            || text.contains("!=")
        {
            super::signs::mark_comparisons(&text)
        } else {
            text
        };
        let text = self.figures(&text);
        self.signs(&text)
    }

    /// The compatibility forms of a text, as `NFKC` would produce them, minus
    /// the quotes and dashes the rewriting pass places itself.
    ///
    /// The private-use range is dropped: it holds the markers this module
    /// inserts, so a text cannot forge one.
    fn compatibility(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for character in text.chars() {
            let code = character as u32;
            if (0xe000..=0xe1ff).contains(&code) {
                continue;
            }
            if let Some(fullwidth) = letters::fullwidth(character) {
                out.push(fullwidth);
            } else if let Some(mark) = letters::fullwidth_mark(character) {
                out.push(mark);
            } else if let Some(form) = letters::compatible(character) {
                out.push_str(form);
            } else {
                out.push(character);
            }
        }
        out
    }

    /// Words whose accent is the only sign of how they are read, given as an
    /// inline pronunciation.
    fn accents(&self, text: &str) -> String {
        let chars = scan::chars(text);
        let mut out = String::new();
        let mut index = 0;
        while index < chars.len() {
            let width = scan::letter_run(&chars, index);
            if width == 0 {
                out.push(chars[index]);
                index += 1;
                continue;
            }
            let word: String = chars[index..index + width].iter().collect();
            let lower = word.to_lowercase();
            // The run already holds a trailing "s", so the plural is looked up
            // as a whole first and then as the plural of a singular.
            let (arpabet, plural) = match consts::accent_decides(&lower) {
                Some(arpabet) => (Some(arpabet), false),
                None => match lower.strip_suffix('s').and_then(consts::accent_decides) {
                    Some(arpabet) => (Some(arpabet), true),
                    None => (None, false),
                },
            };
            if let Some(arpabet) = arpabet {
                out.push('{');
                out.push_str(arpabet);
                if plural {
                    out.push_str(" Z");
                }
                out.push('}');
                index += width;
                continue;
            }
            out.push_str(&word);
            index += width;
        }
        out
    }

    /// `{...}`: a pronunciation written by the user. Braces that hold anything
    /// else are no error: they stay and are read like brackets.
    ///
    /// A word written right before the braces is the word they replace, so
    /// `hello{HH AH0 L OW1}` says `hello` once.
    fn inline_braces(&mut self, text: &str) -> String {
        let chars = scan::chars(text);
        self.inline.clear();
        scan::substitute(&chars, |chars, index| {
            let mut written = String::new();
            let mut start = index;
            if chars[index].is_ascii_alphabetic() || chars[index] == '\'' {
                let mut end = index;
                while end < chars.len() && (chars[end].is_ascii_alphabetic() || chars[end] == '\'')
                {
                    end += 1;
                }
                if end < chars.len() && chars[end] == '{' {
                    written = text_of(chars, index, end);
                    start = end;
                } else {
                    return None;
                }
            }
            if chars[start] != '{' {
                return None;
            }
            let mut end = start + 1;
            while end < chars.len() && chars[end] != '{' && chars[end] != '}' {
                end += 1;
            }
            if end >= chars.len() || chars[end] != '}' {
                return None;
            }
            let content: String = chars[start + 1..end].iter().collect();
            let symbols: Vec<&str> = content.split_whitespace().collect();
            if symbols.is_empty()
                || symbols
                    .iter()
                    .all(|symbol| symbol.chars().count() == 1 && symbol.is_ascii())
            {
                return None;
            }
            let phones = if tables::is_arpabet(&symbols) {
                let arpabet: Vec<crate::text::arpa::Arpabet> = symbols
                    .iter()
                    .map(|symbol| crate::text::arpa::Arpabet::parse(symbol).unwrap())
                    .collect();
                match crate::text::convert::convert("", &arpabet, None) {
                    Ok(phones) => phones,
                    Err(_) => return None,
                }
            } else {
                match phone::from_text(&symbols.join(" ")) {
                    Ok(phones) => phones,
                    Err(_) => return None,
                }
            };
            self.inline.push((written, phones));
            let marker = char::from_u32(INLINE_BASE + self.inline.len() as u32 - 1).unwrap();
            Some((end + 1 - index, format!(" {INLINE}{marker}{INLINE} ")))
        })
    }

    /// `½` and `1½`: the fractions the character set carries.
    ///
    /// A bare `½` becomes the `1/2` the fraction pass reads; a whole number in
    /// front of it becomes "one and a half". The match starts at the whole
    /// number, because a replacer cannot take back what it has already written.
    fn vulgar(&self, text: &str) -> String {
        let chars = scan::chars(text);
        scan::substitute(&chars, |chars, index| {
            if let Some((top, bottom)) = vulgar_fraction(chars[index]) {
                if index > 0 && matches!(chars[index - 1], '.' | ',' | '/' | ':') {
                    return None;
                }
                return Some((1, format!(" {top}/{bottom} ")));
            }
            if !scan::is_digit(chars[index]) {
                return None;
            }
            // Only the first digit of a run may start the match.
            if index > 0
                && (scan::is_digit(chars[index - 1])
                    || matches!(chars[index - 1], '.' | ',' | '/' | ':'))
            {
                return None;
            }
            let mut end = index;
            while end < chars.len() && scan::is_digit(chars[end]) {
                end += 1;
            }
            let mut at = end;
            if at < chars.len() && scan::is_space(chars[at]) {
                at += 1;
            }
            let (top, bottom) = vulgar_fraction(*chars.get(at)?)?;
            let whole: u128 = text_of(chars, index, end).parse().unwrap_or(0);
            Some((
                at + 1 - index,
                format!(
                    " {} and {} ",
                    numbers::cardinal(whole),
                    numbers::fraction_words(top, bottom, true)
                ),
            ))
        })
    }

    /// `120 m²`: the superscript belongs to the measure, so it is read before
    /// the character is replaced by the word "squared".
    fn area_marks(&self, text: &str) -> String {
        let chars = scan::chars(text);
        scan::substitute(&chars, |chars, index| self.area(chars, index, true))
    }

    /// `Mon-Fri`, `Jan-Mar`: from one day or month to another.
    fn day_range(&self, text: &str) -> String {
        let chars = scan::chars(text);
        scan::substitute(&chars, |chars, index| {
            if index > 0 && scan::is_word_char(chars[index - 1]) {
                return None;
            }
            let (first_width, first) = self.day_or_month(chars, index)?;
            let mut position = index + first_width;
            if position < chars.len() && chars[position] == '.' {
                position += 1;
            }
            if position < chars.len() && scan::is_space(chars[position]) {
                position += 1;
            }
            if position >= chars.len() || !matches!(chars[position], '-' | '\u{2013}') {
                return None;
            }
            position += 1;
            if position < chars.len() && scan::is_space(chars[position]) {
                position += 1;
            }
            let (second_width, second) = self.day_or_month(chars, position)?;
            position += second_width;
            // A stop after the second name ends a sentence when one follows.
            let mut stop = false;
            if position < chars.len() && chars[position] == '.' {
                stop = true;
                position += 1;
            }
            if position < chars.len() && scan::is_word_char(chars[position]) {
                return None;
            }
            let following: String = chars[position..].iter().collect();
            let following = following.trim_start();
            let first_word: String = following
                .chars()
                .take_while(|c| c.is_ascii_alphabetic() || *c == '\'')
                .collect();
            let ends = stop
                && (following.is_empty()
                    || (following.chars().next().is_some_and(|c| c.is_uppercase())
                        && consts::has(consts::SENTENCE_STARTERS, &first_word.to_lowercase())));
            Some((
                position - index,
                format!("{first} to {second}{}", if ends { " ." } else { "" }),
            ))
        })
    }

    /// The day or month named at `index`, as the words to say.
    fn day_or_month(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        let mut best: Option<(usize, &'static str)> = None;
        for name in consts::DAY_RANGE_NAMES
            .iter()
            .chain(consts::MONTH_NAMES.iter())
        {
            if !scan::starts_with(chars, index, name) {
                continue;
            }
            let after = index + name.chars().count();
            if after < chars.len() && scan::is_word_char(chars[after]) {
                continue;
            }
            if best
                .map(|(width, _)| name.chars().count() > width)
                .unwrap_or(true)
            {
                best = Some((name.chars().count(), name));
            }
        }
        let (width, name) = best?;
        let key = name.to_lowercase();
        let words = match self.abbreviations.get(key.as_str()) {
            Some((_, words)) => *words,
            None => consts::DAY_NAMES
                .iter()
                .find(|(short, _)| *short == key)
                .map(|(_, long)| *long)
                .unwrap_or(name),
        };
        Some((width, words.to_string()))
    }
}

/// The lower-case form of a table key, kept for the lifetime of the program.
fn leaked_lower(text: &'static str) -> &'static str {
    let lower = text.to_lowercase();
    if lower == text {
        text
    } else {
        Box::leak(lower.into_boxed_str())
    }
}

fn all_same(text: &str) -> bool {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => chars.all(|character| character == first),
        None => false,
    }
}

fn text_of(chars: &[char], start: usize, end: usize) -> String {
    chars[start..end].iter().collect()
}

/// The two numbers a vulgar-fraction character stands for.
fn vulgar_fraction(character: char) -> Option<(u128, u128)> {
    Some(match character {
        '\u{00bd}' => (1, 2),
        '\u{2153}' => (1, 3),
        '\u{2154}' => (2, 3),
        '\u{00bc}' => (1, 4),
        '\u{00be}' => (3, 4),
        '\u{2155}' => (1, 5),
        '\u{2156}' => (2, 5),
        '\u{2157}' => (3, 5),
        '\u{2158}' => (4, 5),
        '\u{2159}' => (1, 6),
        '\u{215a}' => (5, 6),
        '\u{2150}' => (1, 7),
        '\u{215b}' => (1, 8),
        '\u{215c}' => (3, 8),
        '\u{215d}' => (5, 8),
        '\u{215e}' => (7, 8),
        '\u{2151}' => (1, 9),
        '\u{2152}' => (1, 10),
        _ => return None,
    })
}

/// Punctuation, then nothing but spaces or the end of the text.
fn ends_clause(chars: &[char], index: usize) -> bool {
    let mut position = index;
    while position < chars.len()
        && matches!(
            chars[position],
            '.' | '!' | '?' | '\u{2026}' | ',' | ';' | ':' | '\u{2014}' | '"' | '\'' | ')'
        )
    {
        position += 1;
    }
    position == chars.len() || scan::is_space(chars[position])
}

/// Where a word may stand if it is a reply: before punctuation and then the
/// end, or before a run of exclamation marks.
fn is_reply_place(chars: &[char], index: usize) -> bool {
    let mut position = index;
    while position < chars.len()
        && matches!(
            chars[position],
            '.' | '?' | '\u{2026}' | ',' | ';' | '\u{2014}'
        )
    {
        position += 1;
    }
    if position < chars.len() && chars[position] == '"' {
        position += 1;
    }
    if position == chars.len() || scan::is_space(chars[position]) {
        return true;
    }
    let mut marks = position;
    while marks < chars.len() && chars[marks] == '!' {
        marks += 1;
    }
    if marks == position {
        return false;
    }
    if marks < chars.len() && chars[marks] == '"' {
        marks += 1;
    }
    // Nothing may follow the exclamation but the end of the text.
    chars[marks..]
        .iter()
        .all(|character| scan::is_space(*character))
}

/// The text without an accented letter.
fn plain_letters(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match letters::plain_letter(character) {
            Some(plain) => out.push_str(plain),
            None => out.push(character),
        }
    }
    out
}

/// Emoji and pictographs: neither read nor a pause. A run becomes one space, so
/// the words on either side stay two words.
fn drop_emoji(text: &str) -> String {
    let chars = scan::chars(text);
    scan::substitute(&chars, |chars, index| {
        if !is_emoji(chars[index]) {
            return None;
        }
        let mut end = index;
        while end < chars.len() && is_emoji(chars[end]) {
            end += 1;
        }
        Some((end - index, " ".to_string()))
    })
}

fn is_emoji(character: char) -> bool {
    let code = character as u32;
    matches!(code, 0x1f000..=0x1faff)
        || matches!(code, 0x2600..=0x27bf)
        || matches!(code, 0x1f1e6..=0x1f1ff)
        || matches!(code, 0x2190..=0x21ff)
        || matches!(code, 0x2b00..=0x2bff)
        || matches!(code, 0xfe0f | 0x200d | 0x20e3)
}

/// Faces and hearts typed as punctuation: neither read nor a pause.
fn drop_emoticons(text: &str) -> String {
    let chars = scan::chars(text);
    scan::substitute(&chars, |chars, index| {
        let width = emoticon_at(chars, index)?;
        Some((width, " ".to_string()))
    })
}

/// The width of the emoticon that starts at `index`, if one does.
///
/// The alternatives, in the order the reference tries them: a face of eyes and
/// a mouth, a face written the other way round, a heart, a kaomoji, and the
/// short forms that need no boundary.
fn emoticon_at(chars: &[char], index: usize) -> Option<usize> {
    let len = chars.len();
    let alnum = |character: char| character.is_ascii_alphanumeric();
    let closed = |end: usize| end >= len || !alnum(chars[end]);
    let opened = index == 0 || !alnum(chars[index - 1]);

    // Mouths that follow eyes: "D P p O o 3 | / \ * ] [ } { > <".
    let mouth = |character: char| {
        matches!(
            character,
            'D' | 'P'
                | 'p'
                | 'O'
                | 'o'
                | '3'
                | '|'
                | '/'
                | '\\'
                | '*'
                | ']'
                | '['
                | '}'
                | '{'
                | '>'
                | '<'
        )
    };
    let eye = |character: char| matches!(character, ':' | ';');

    // ":)'), ":))", "8)" and the like: eyes, an optional nose, closing marks.
    if eye(chars[index]) {
        let mut end = index + 1;
        if end < len && matches!(chars[end], '\'' | '^' | '-') {
            end += 1;
        }
        let marks_start = end;
        while end < len && matches!(chars[end], ')' | '(') {
            end += 1;
        }
        if end > marks_start {
            return Some(end - index);
        }
    }

    if !opened {
        // A heart joined to a word ("you<3") still closes it.
        if index >= 2
            && chars[index - 1].is_ascii_alphabetic()
            && chars[index - 2].is_ascii_alphabetic()
            && chars[index] == '<'
        {
            let mut end = index + 1;
            while end < len && chars[end] == '3' {
                end += 1;
            }
            if end > index + 1 && !heart_before_digit(chars, end) {
                return Some(end - index);
            }
        }
        return None;
    }

    // Eyes, an optional nose, then a run of mouths.
    if matches!(chars[index], ':' | ';' | '=') {
        let mut end = index + 1;
        if end < len && matches!(chars[end], '\'' | '^' | '-') {
            end += 1;
        }
        // ":')" and ":'(" are faces of their own.
        if end < len && chars[end] == '\'' {
            end += 1;
        }
        let mouths_start = end;
        while end < len && mouth(chars[end]) {
            end += 1;
        }
        if end > mouths_start && closed(end) {
            return Some(end - index);
        }
        if chars[index] == '=' {
            // "=(" is a face; in "y=(a+b)" it is a bracket.
            let mut end = index + 1;
            if end < len && matches!(chars[end], '\'' | '^' | '-') {
                end += 1;
            }
            let marks_start = end;
            while end < len && matches!(chars[end], ')' | '(') {
                end += 1;
            }
            if end > marks_start
                && !matches!(chars.get(end).copied(), Some('.') | Some('$') | Some('-'))
            {
                return Some(end - index);
            }
        }
    }

    // A face written the other way round: "(:", ")=".
    if matches!(chars[index], ')' | '(' | ']' | '[') {
        let mut end = index + 1;
        if end < len && matches!(chars[end], '-' | '^' | '\'') {
            end += 1;
        }
        if end < len && matches!(chars[end], ':' | ';' | '=') {
            return Some(end + 1 - index);
        }
    }

    // Hearts: "<3", "</3".
    if chars[index] == '<' {
        if index + 1 < len && chars[index + 1] == '/' {
            if index + 2 < len && chars[index + 2] == '3' {
                return Some(3);
            }
            return None;
        }
        let mut end = index + 1;
        while end < len && chars[end] == '3' {
            end += 1;
        }
        if end > index + 1 && !heart_before_digit(chars, end) {
            return Some(end - index);
        }
    }

    // Kaomoji.
    const KAOMOJI: [&str; 8] = ["^.^", "^_^", "-_-", ">_<", "T_T", "\\o/", "o_o", "O_O"];
    for face in KAOMOJI {
        if scan::starts_with(chars, index, face) {
            return Some(face.chars().count());
        }
    }
    None
}

/// A heart is not a heart when a figure follows it: `1<3` is a comparison.
fn heart_before_digit(chars: &[char], end: usize) -> bool {
    let mut at = end;
    if at < chars.len() && chars[at] == '.' {
        at += 1;
    }
    at < chars.len() && scan::is_digit(chars[at])
}

/// Three dots or more are one ellipsis.
fn collapse_dots(text: &str) -> String {
    let chars = scan::chars(text);
    scan::substitute(&chars, |chars, index| {
        if chars[index] != '.' {
            return None;
        }
        let mut end = index;
        while end < chars.len() && chars[end] == '.' {
            end += 1;
        }
        if end - index >= 3 {
            Some((end - index, "\u{2026}".to_string()))
        } else {
            None
        }
    })
}

/// `10-3=7` is a subtraction, `10-15` is a range, and ` - ` and `--` are a
/// pause.
fn minus_signs(text: &str) -> String {
    let chars = scan::chars(text);
    let text = scan::substitute(&chars, |chars, index| {
        if chars[index] != '-' {
            return None;
        }
        // "1 - 3 =" or "10-3=": the sign between two figures.
        let spaced = index > 1
            && index + 2 < chars.len()
            && scan::is_space(chars[index - 1])
            && scan::is_space(chars[index + 1])
            && scan::is_digit(chars[index - 2])
            && scan::is_digit(chars[index + 2]);
        if spaced {
            if has_equals_after(chars, index + 2) {
                return Some((1, " minus ".to_string()));
            }
            return None;
        }
        if index > 0
            && index + 1 < chars.len()
            && scan::is_digit(chars[index - 1])
            && scan::is_digit(chars[index + 1])
        {
            return None;
        }
        None
    });
    let chars = scan::chars(&text);
    let text = scan::substitute(&chars, |chars, index| {
        let character = chars[index];
        if character != '-' {
            return None;
        }
        let mut end = index;
        while end < chars.len() && chars[end] == '-' {
            end += 1;
        }
        if end - index >= 2 {
            return Some((end - index, "\u{2014}".to_string()));
        }
        // A dash with a space on both sides is a pause.
        if index > 0
            && index + 1 < chars.len()
            && scan::is_space(chars[index - 1])
            && scan::is_space(chars[index + 1])
        {
            return Some((1, "\u{2014}".to_string()));
        }
        None
    });
    // "10-3=7": the sign after a figure and before another, with an "=" after it.
    let chars = scan::chars(&text);
    scan::substitute(&chars, |chars, index| {
        if chars[index] != '-' {
            return None;
        }
        let mut start = index;
        while start > 0
            && (scan::is_digit(chars[start - 1]) || matches!(chars[start - 1], '.' | ','))
        {
            start -= 1;
        }
        if start == index {
            return None;
        }
        if start > 0
            && (scan::is_digit(chars[start - 1]) || matches!(chars[start - 1], '.' | ',' | '/'))
        {
            return None;
        }
        if !scan::is_digit(chars[index + 1]) {
            return None;
        }
        if has_equals_after(chars, index + 1) {
            Some((1, " minus ".to_string()))
        } else {
            None
        }
    })
}

/// Whether a run of digits, points and commas after `index` ends with "=".
fn has_equals_after(chars: &[char], index: usize) -> bool {
    let mut position = index;
    while position < chars.len()
        && (scan::is_digit(chars[position]) || matches!(chars[position], '.' | ',' | ' '))
    {
        position += 1;
    }
    position > index && position < chars.len() && chars[position] == '='
}

/// Replace a word form, case insensitively, when it stands alone.
fn replace_word_forms(text: &str, form: &str, replacement: &str) -> String {
    let chars = scan::chars(text);
    let target: Vec<char> = form.chars().collect();
    scan::substitute(&chars, |chars, index| {
        if index > 0 && !chars[index - 1].is_whitespace() {
            return None;
        }
        for (offset, character) in target.iter().enumerate() {
            if index + offset >= chars.len()
                || chars[index + offset].to_lowercase().to_string() != character.to_string()
            {
                return None;
            }
        }
        let end = index + target.len();
        if end < chars.len()
            && !chars[end].is_whitespace()
            && !tokens::PUNCTUATION.contains(&chars[end])
        {
            return None;
        }
        Some((target.len(), replacement.to_string()))
    })
}

/// "w/" before a space is "with".
fn with_forms(text: &str) -> String {
    let chars = scan::chars(text);
    scan::substitute(&chars, |chars, index| {
        if !scan::starts_with(chars, index, "w/") && !scan::starts_with(chars, index, "W/") {
            return None;
        }
        if index > 0 && !chars[index - 1].is_whitespace() {
            return None;
        }
        let end = index + 2;
        if end == chars.len() || scan::is_space(chars[end]) {
            Some((2, " with ".to_string()))
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::engine;

    fn normalizer() -> Normalizer {
        Normalizer::new(Some(engine::is_word))
    }

    fn words(tokens: &[Token]) -> Vec<String> {
        tokens
            .iter()
            .map(|token| match token {
                Token::Punct(mark) => mark.0.to_string(),
                Token::Word(word) => {
                    if word.spell {
                        format!("<{}>", word.text)
                    } else {
                        word.text.clone()
                    }
                }
            })
            .collect()
    }

    #[test]
    fn plain_text_is_words_and_marks() {
        let got = words(&normalizer().tokens("Hello, world!"));
        assert_eq!(got, vec!["hello", ",", "world", "!"]);
    }

    #[test]
    fn an_inline_pronunciation_is_kept() {
        let mut normalizer = normalizer();
        let got = normalizer.tokens("{HH AH0 L OW1} there");
        match &got[0] {
            Token::Word(word) => {
                assert_eq!(word.phones.as_ref().map(|phones| phones.len()), Some(4))
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_digit_run_becomes_words() {
        let got = words(&normalizer().tokens("42 birds"));
        assert_eq!(got, vec!["forty", "two", "birds"]);
    }

    /// One line per token, in the dump's format.
    #[cfg(feature = "reference-fixtures")]
    fn render(tokens: &[Token]) -> String {
        let mut out = String::new();
        for token in tokens {
            match token {
                Token::Punct(mark) => out.push_str(&format!("P\t{}\n", mark.0)),
                Token::Word(word) => {
                    let phones = match &word.phones {
                        Some(phones) => phone::to_text(phones),
                        None => "-".to_string(),
                    };
                    out.push_str(&format!(
                        "W\t{}\t{}\t{}\t{}\t{}\n",
                        word.text,
                        if word.attach { 1 } else { 0 },
                        word.raw,
                        if word.spell { 1 } else { 0 },
                        phones
                    ));
                }
            }
        }
        out
    }

    #[test]
    #[cfg(feature = "reference-fixtures")]
    fn matches_the_reference_token_stream() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("dev")
            .join("fixtures-dizione");
        let corpus = std::fs::read_to_string(root.join("corpus.txt"))
            .unwrap_or_else(|error| panic!("corpus.txt: {error}"));
        let mut normalizer = Normalizer::new(Some(engine::is_word));
        let mut failures = Vec::new();
        let mut detail = String::new();
        let mut total = 0;
        for (index, line) in corpus.lines().enumerate() {
            let Ok(expected) =
                std::fs::read_to_string(root.join("tokens").join(format!("{index}.txt")))
            else {
                continue;
            };
            total += 1;
            let got = render(&normalizer.tokens(line));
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
                    detail.push_str(&format!("\n--- {index} got ---\n{got}"));
                }
            }
        }
        assert!(total > 100, "only {total} cases");
        assert!(
            failures.is_empty(),
            "{} of {total} cases differ:\n  {}{detail}",
            failures.len(),
            failures.join("\n  ")
        );
    }
}
