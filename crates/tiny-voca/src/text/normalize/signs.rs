//! The passes that follow the figures: signs, abbreviations, and the numbers
//! that are left.

use super::consts;
use super::normalizer::{IS, Normalizer};
use super::numbers;
use super::scan;
use super::tokens::{END, SPELL, spelled};

const ANGLE_MARK: char = '\u{e005}';

fn text_of(chars: &[char], start: usize, end: usize) -> String {
    chars[start..end].iter().collect()
}

/// The words of a text before `index`, lower case.
fn words_before(chars: &[char], index: usize) -> Vec<String> {
    let start = index.saturating_sub(24);
    let mut words: Vec<String> = Vec::new();
    let mut at = start;
    while at < index {
        if scan::is_alpha(chars[at]) {
            let end = at + scan::letter_run(chars, at);
            words.push(text_of(chars, at, end).to_lowercase());
            at = end;
        } else {
            at += 1;
        }
    }
    words
}

/// Positions of the `<` and `>` that enclose something rather than compare two
/// values.
fn angles(text: &[char]) -> Vec<bool> {
    let mut marked = vec![false; text.len()];
    let mut index = 0;
    while index < text.len() {
        if text[index] == '<' {
            let before_word = index > 0
                && (text[index - 1].is_alphanumeric()
                    || matches!(text[index - 1], ')' | ANGLE_MARK | IS | END));
            let mut end = index + 1;
            let mut blocked = false;
            while end < text.len() && text[end] != '>' {
                if matches!(
                    text[end],
                    '<' | '(' | ')' | '{' | '}' | '+' | '*' | ';' | '|' | '\n'
                ) {
                    blocked = true;
                    break;
                }
                end += 1;
            }
            let inside = &text[index + 1..end.min(text.len())];
            let opens_tag = inside
                .first()
                .is_some_and(|c| c.is_alphanumeric() || matches!(c, '/' | '!' | '?'));
            let closes_ok = end < text.len()
                && text[end] == '>'
                && (end + 1 == text.len() || !text[end + 1].is_alphanumeric() || !before_word);
            let short = inside.len() <= 80 && !inside.is_empty();
            if !blocked && opens_tag && closes_ok && short {
                marked[index] = true;
                marked[end] = true;
                index = end + 1;
                continue;
            }
        }
        index += 1;
    }
    marked
}

fn without_angles(text: &[char]) -> Vec<char> {
    let marked = angles(text);
    text.iter()
        .enumerate()
        .map(|(index, character)| {
            if marked[index] {
                ANGLE_MARK
            } else {
                *character
            }
        })
        .collect()
}

/// True for a sign that compares two values.
fn is_sign(character: char) -> bool {
    matches!(
        character,
        '<' | '>'
            | '='
            | '\u{2265}'
            | '\u{2264}'
            | '\u{2260}'
            | '!'
            | '+'
            | '*'
            | '/'
            | '^'
            | '\u{00b1}'
            | '\u{00d7}'
            | '\u{00f7}'
            | '\u{2248}'
    )
}

fn is_spaced_sign(character: char) -> bool {
    matches!(
        character,
        '<' | '>'
            | '+'
            | '*'
            | '\u{2264}'
            | '\u{2265}'
            | '\u{2260}'
            | '\u{2248}'
            | '\u{00d7}'
            | '\u{00f7}'
            | '\u{00b1}'
    )
}

/// The clause keywords after which a comparison needs no "is".
fn no_phrase(chars: &[char], index: usize) -> bool {
    let mut at = index;
    while at < chars.len() && scan::is_space(chars[at]) {
        at += 1;
    }
    if at >= chars.len() || !scan::is_alpha(chars[at]) {
        return true;
    }
    let end = at + scan::letter_run(chars, at);
    let word = text_of(chars, at, end).to_lowercase();
    const KEEP: [&str; 14] = [
        "and", "or", "then", "if", "when", "where", "while", "for", "is", "are", "was", "but",
        "so", "in",
    ];
    if KEEP.contains(&word.as_str()) || word == "to" {
        return true;
    }
    false
}

/// A figure, a single letter or a closing bracket: the end of a value.
fn value_before(plain: &[char], end: usize) -> Option<usize> {
    if end == 0 {
        return None;
    }
    let last = plain[end - 1];
    if matches!(last, ')' | ']') {
        return Some(end - 1);
    }
    if scan::is_alpha(last) {
        if end >= 2
            && (scan::is_word_char(plain[end - 2])
                || matches!(plain[end - 2], '\'' | '\u{2019}' | '.' | '-'))
        {
            return None;
        }
        return Some(end - 1);
    }
    // A figure, possibly with a percent sign.
    let mut at = end;
    if at > 0 && plain[at - 1] == '%' {
        at -= 1;
    }
    let mut seen = false;
    while at > 0 && (scan::is_digit(plain[at - 1]) || matches!(plain[at - 1], '.' | ',')) {
        if scan::is_digit(plain[at - 1]) {
            seen = true;
        }
        at -= 1;
    }
    if !seen {
        return None;
    }
    if at > 0 && (scan::is_word_char(plain[at - 1]) || matches!(plain[at - 1], '.' | ',')) {
        return None;
    }
    Some(at)
}

/// A figure, a single letter or an opening bracket: the start of a value.
fn value_after(plain: &[char], start: usize) -> bool {
    if start >= plain.len() {
        return false;
    }
    let first = plain[start];
    if matches!(first, '(' | '[') {
        return true;
    }
    if first == '.' && start + 1 < plain.len() && scan::is_digit(plain[start + 1]) {
        return true;
    }
    let mut at = start;
    if matches!(plain[at], '-' | '+') {
        at += 1;
    }
    if at < plain.len()
        && matches!(
            plain[at],
            '$' | '\u{00a3}' | '\u{20ac}' | '\u{00a5}' | '\u{20b9}'
        )
    {
        at += 1;
    }
    if at < plain.len() && scan::is_digit(plain[at]) {
        while at < plain.len() && (scan::is_digit(plain[at]) || matches!(plain[at], '.' | ',')) {
            at += 1;
        }
        if at < plain.len() && plain[at] == '%' {
            at += 1;
        }
        return at >= plain.len() || !scan::is_word_char(plain[at]);
    }
    if scan::is_alpha(first) {
        return start + 1 >= plain.len()
            || (!scan::is_word_char(plain[start + 1]) && plain[start + 1] != '\u{2019}');
    }
    false
}

/// Mark the "is" of every comparison between two values.
pub(super) fn mark_comparisons(text: &str) -> String {
    if !text
        .chars()
        .any(|c| matches!(c, '<' | '>' | '\u{2265}' | '\u{2264}' | '\u{2260}'))
        && !text.contains("!=")
    {
        return text.to_string();
    }
    let chars = scan::chars(text);
    let plain = without_angles(&chars);
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    while index < chars.len() {
        let character = chars[index];
        // A comparison sign, with the same gap on both sides.
        let width = if scan::starts_with(&chars, index, ">=")
            || scan::starts_with(&chars, index, "<=")
            || scan::starts_with(&chars, index, "!=")
        {
            2
        } else if matches!(character, '<' | '>' | '\u{2265}' | '\u{2264}' | '\u{2260}') {
            1
        } else {
            out.push(character);
            index += 1;
            continue;
        };
        let spaced = index > 0 && matches!(chars[index - 1], ' ' | '\t');
        if spaced != (index + width < chars.len() && matches!(chars[index + width], ' ' | '\t')) {
            out.push(character);
            index += 1;
            continue;
        }
        if plain[index] != character {
            out.push(character);
            index += 1;
            continue;
        }
        let value_end = if spaced { index - 1 } else { index };
        let after_start = if spaced {
            index + width + 1
        } else {
            index + width
        };
        let before = value_before(&plain, value_end);
        let after = value_after(&plain, after_start);
        if before.is_none() || !after {
            out.push(character);
            index += 1;
            continue;
        }
        let mut start = before.unwrap();
        if matches!(plain[start], ')' | ']') {
            // The whole bracket group is the value.
            let mut depth = 0i32;
            let mut at = start as isize;
            while at >= 0 {
                let c = plain[at as usize];
                if matches!(c, ')' | ']') {
                    depth += 1;
                } else if matches!(c, '(' | '[') {
                    depth -= 1;
                }
                if depth == 0 {
                    break;
                }
                at -= 1;
            }
            if at >= 0 {
                start = at as usize;
            }
            while start > 0
                && (plain[start - 1].is_alphanumeric() || matches!(plain[start - 1], '_' | '.'))
            {
                start -= 1;
            }
        }
        // A clause opener before the value never takes an "is".
        let mut word_end = start;
        while word_end > 0 && scan::is_space(plain[word_end - 1]) {
            word_end -= 1;
        }
        let mut word_start = word_end;
        while word_start > 0
            && (scan::is_alpha(plain[word_start - 1]) || plain[word_start - 1] == '\'')
        {
            word_start -= 1;
        }
        let word = text_of(&plain, word_start, word_end).to_lowercase();
        if !word.is_empty() && !consts::has(consts::CLAUSE_OPENERS, &word) {
            out.push(character);
            index += 1;
            continue;
        }
        out.push(IS);
        out.push_str(&text_of(&chars, index, index + width));
        index += width;
    }
    out
}

impl Normalizer {
    /// Signs, abbreviations, and the numbers that are left.
    pub(super) fn signs(&self, text: &str) -> String {
        let mut text = named_letters(text);
        if text.contains('<') || text.contains('>') {
            text = self.joined_comparisons(&text);
        }
        let chars = scan::chars(&text);
        text = scan::substitute(&chars, sizes);
        let chars = scan::chars(&text);
        text = scan::substitute(&chars, hashes);
        let chars = scan::chars(&text);
        text = scan::substitute(&chars, about);
        let chars = scan::chars(&text);
        text = scan::substitute(&chars, |chars, index| self.comparisons(chars, index));
        let chars = scan::chars(&text);
        text = scan::substitute(&chars, ti);
        let chars = scan::chars(&text);
        text = scan::substitute(&chars, reference_number);
        if text.contains('.') {
            let chars = scan::chars(&text);
            text = scan::substitute(&chars, |chars, index| self.dotted(chars, index));
        }
        let chars = scan::chars(&text);
        text = scan::substitute(&chars, |chars, index| self.abbreviation(chars, index));
        if text.chars().any(|c| c.is_ascii_digit()) {
            let chars = scan::chars(&text);
            text = scan::substitute(&chars, |chars, index| self.glued(chars, index));
            let chars = scan::chars(&text);
            text = scan::substitute(&chars, |chars, index| self.number(chars, index));
        }
        let chars = scan::chars(&text);
        text = scan::substitute(&chars, letter_slash);
        let chars = scan::chars(&text);
        text = scan::substitute(&chars, |chars, index| self.angle_compare(chars, index));
        let chars = scan::chars(&text);
        text = scan::substitute(&chars, symbol_word);
        text.replace(IS, "")
    }

    /// `b>a`, `x<5`, `p<.05`: the words for a sign written with no spaces.
    fn joined_comparisons(&self, text: &str) -> String {
        let chars = scan::chars(text);
        let plain = without_angles(&chars);
        let mut out = String::with_capacity(text.len());
        let mut index = 0;
        while index < chars.len() {
            let character = chars[index];
            if !matches!(character, '<' | '>') {
                out.push(character);
                index += 1;
                continue;
            }
            if plain[index] != character {
                out.push(character);
                index += 1;
                continue;
            }
            let before: Vec<char> = chars[..index]
                .iter()
                .copied()
                .rev()
                .take_while(|c| *c != IS)
                .collect();
            let mut before = before;
            before.reverse();
            let mut after = index + 1;
            while after < chars.len() && chars[after] == IS {
                after += 1;
            }
            let figure_before = before
                .iter()
                .rposition(|c| !matches!(c, '.' | ','))
                .map(|at| {
                    // The figure must reach the end of the text before the sign.
                    at == before.len() - 1 && scan::is_digit(before[at])
                        || before.last().is_some_and(|c| scan::is_digit(*c))
                })
                .unwrap_or(false);
            let figure_after = after < chars.len()
                && (scan::is_digit(chars[after])
                    || (chars[after] == '.'
                        && after + 1 < chars.len()
                        && scan::is_digit(chars[after + 1])));
            let letter_before = before
                .last()
                .is_some_and(|c| scan::is_alpha(*c) || matches!(*c, ')' | END));
            let letter_after = after < chars.len()
                && (scan::is_alpha(chars[after]) || matches!(chars[after], '(' | SPELL));
            if !(figure_before || figure_after || (letter_before && letter_after)) {
                out.push(character);
                index += 1;
                continue;
            }
            let marked = out.trim_end().ends_with(IS);
            out.push_str(if marked { " is " } else { " " });
            out.push_str(if character == '<' {
                "less than"
            } else {
                "greater than"
            });
            out.push(' ');
            index += 1;
        }
        out
    }

    fn comparisons(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        for (sign, words) in [
            (">=", "greater than or equal to"),
            ("<=", "less than or equal to"),
            ("!=", "not equal to"),
        ] {
            if scan::starts_with(chars, index, sign)
                && (index == 0 || !scan::is_word_char(chars[index - 1]))
                && index + 2 < chars.len()
                && (scan::is_word_char(chars[index + 2]) || scan::is_space(chars[index + 2]))
            {
                let marked = index > 0
                    && (chars[index - 1] == IS
                        || text_of(chars, 0, index).trim_end().ends_with(IS));
                return Some((2, format!(" {}{words} ", if marked { "is " } else { "" })));
            }
        }
        None
    }

    /// `U.S.`, `e.g.`, `p.m.`: letters with stops inside one token.
    ///
    /// A pair of lower-case letters is not one of these — `a.b` is a word, a
    /// stop and a word — and neither is a pair of capitals that is not in the
    /// initialism list.
    fn dotted(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        if index > 0 && (scan::is_word_char(chars[index - 1]) || chars[index - 1] == '.') {
            return None;
        }
        let mut position = index;
        let mut letters = String::new();
        loop {
            if position >= chars.len() || !scan::is_alpha(chars[position]) {
                break;
            }
            letters.push(chars[position]);
            position += 1;
            if position < chars.len() && chars[position] == '.' {
                position += 1;
            } else {
                break;
            }
        }
        if letters.chars().count() < 2 {
            return None;
        }
        let following: String = chars[position..].iter().collect();
        let following = following.trim_start();
        let key = letters.to_lowercase();
        let words = match key.as_str() {
            "eg" => "for example".to_string(),
            "ie" => "that is".to_string(),
            _ if letters.chars().all(char::is_uppercase)
                && consts::has(consts::INITIALISMS, &key) =>
            {
                spelled(&letters.to_uppercase())
            }
            _ => return None,
        };
        let first: String = following
            .chars()
            .take_while(|c| c.is_ascii_alphabetic() || *c == '\'')
            .collect();
        let ends = following.is_empty()
            || (following.chars().next().is_some_and(|c| c.is_uppercase())
                && consts::has(consts::SENTENCE_STARTERS, &first.to_lowercase()));
        let stop = chars.get(position.wrapping_sub(1)) == Some(&'.');
        Some((
            position - index,
            format!(" {words}{} ", if ends && stop { " ." } else { "" }),
        ))
    }

    fn abbreviation(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        if index > 0 && scan::is_word_char(chars[index - 1]) {
            return None;
        }
        let width = scan::letter_run(chars, index);
        if width == 0 || width > 6 {
            return None;
        }
        let token = text_of(chars, index, index + width);
        let mut position = index + width;
        let mut stop = false;
        if position < chars.len() && chars[position] == '.' {
            stop = true;
            position += 1;
        }
        if position < chars.len()
            && (scan::is_alpha(chars[position]) || chars[position] == '\u{2019}')
        {
            return None;
        }
        let key = token.to_lowercase();
        let following: String = chars[position..].iter().collect();
        let following_trim = following.trim_start();
        let next_word: Option<String> = {
            let text = following_trim;
            let mut end = 0;
            let mut chars = text.chars();
            if let Some(first) = chars.next() {
                if first.is_ascii_digit() {
                    Some(first.to_string())
                } else if first.is_ascii_alphabetic() {
                    end += first.len_utf8();
                    for character in chars {
                        if character.is_ascii_alphabetic() {
                            end += character.len_utf8();
                        } else {
                            break;
                        }
                    }
                    Some(text[..end].to_string())
                } else {
                    None
                }
            } else {
                None
            }
        };
        let capital_next = next_word
            .as_deref()
            .and_then(|word| word.chars().next())
            .is_some_and(|c| c.is_uppercase());
        let capital_before = {
            // A Capitalised word, then whitespace: "Main St." is a street,
            // "St. Mary" is a saint.
            let before: Vec<char> = chars[..index].to_vec();
            if before.last().map(|c| c.is_whitespace()) != Some(true) {
                false
            } else {
                let mut end = before.len();
                while end > 0 && before[end - 1].is_whitespace() {
                    end -= 1;
                }
                let mut start = end;
                while start > 0 && before[start - 1].is_alphabetic() {
                    start -= 1;
                }
                end > start + 1
                    && before[start].is_uppercase()
                    && before[start + 1..end].iter().all(|c| c.is_lowercase())
            }
        };
        let number_next = next_word
            .as_deref()
            .and_then(|word| word.chars().next())
            .is_some_and(|c| c.is_ascii_digit());
        if matches!(key.as_str(), "st" | "dr")
            && token.chars().next().is_some_and(|c| c.is_uppercase())
        {
            if capital_next && (stop || key == "dr") {
                return Some((
                    position - index,
                    if key == "st" { " saint " } else { " doctor " }.to_string(),
                ));
            }
            if capital_before && stop {
                let word = if key == "st" { " street" } else { " drive" };
                return Some((
                    position - index,
                    format!(
                        "{word}{}",
                        if following.trim().is_empty() {
                            " ."
                        } else {
                            " "
                        }
                    ),
                ));
            }
            return None;
        }
        let (when, words) = *self.abbreviations.get(key.as_str())?;
        match when {
            "title" => {
                if !(token.chars().next().is_some_and(|c| c.is_uppercase())
                    && (capital_next || stop))
                {
                    return None;
                }
            }
            "number" => {
                let previous_numbered = words_before(chars, index)
                    .last()
                    .is_some_and(|word| consts::has(consts::NUMBERED, word));
                if !(stop && (number_next || (key == "no" && previous_numbered))) {
                    return None;
                }
            }
            _ => {
                if !stop || (when == "small" && token.chars().all(|c| c.is_uppercase())) {
                    return None;
                }
            }
        }
        let mut words = words;
        if matches!(
            key.as_str(),
            "mar" | "sun" | "sat" | "jan" | "dec" | "max" | "min" | "est" | "no"
        ) && !token.chars().next().is_some_and(|c| c.is_uppercase())
            && !number_next
        {
            // "max. load" and "est. time" are the abbreviation; "he sat." is not.
            let lower_follows = following_trim
                .chars()
                .next()
                .is_some_and(|c| c.is_lowercase());
            if !(matches!(key.as_str(), "max" | "min" | "est") && lower_follows) {
                return None;
            }
        }
        if key == "est" && !number_next {
            words = "estimated";
        }
        let ends = when != "title"
            && (following.trim().is_empty()
                || (capital_next
                    && next_word.as_deref().is_some_and(|word| {
                        consts::has(consts::SENTENCE_STARTERS, &word.to_lowercase())
                    })));
        Some((
            position - index,
            format!(" {words}{} ", if ends { " ." } else { "" }),
        ))
    }

    /// Letters and digits written together: `B12`, `14C`, `PS5`.
    fn glued(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        if index > 0
            && (scan::is_word_char(chars[index - 1]) || matches!(chars[index - 1], '.' | '\''))
        {
            return None;
        }
        let mut end = index;
        let mut letters = false;
        let mut digits = false;
        while end < chars.len() && chars[end].is_ascii_alphanumeric() {
            if chars[end].is_ascii_digit() {
                digits = true;
            } else {
                letters = true;
            }
            end += 1;
        }
        if end == index || !letters || !digits {
            return None;
        }
        if end < chars.len()
            && (scan::is_word_char(chars[end])
                || chars[end] == '\''
                || (chars[end] == '.' && end + 1 < chars.len() && scan::is_digit(chars[end + 1])))
        {
            return None;
        }
        let mut parts: Vec<String> = Vec::new();
        let mut run = String::new();
        let mut run_digits = false;
        for character in chars[index..end].iter() {
            let is_digit = character.is_ascii_digit();
            if is_digit != run_digits && !run.is_empty() {
                parts.push(self.glued_part(&run, run_digits));
                run.clear();
            }
            run_digits = is_digit;
            run.push(*character);
        }
        if !run.is_empty() {
            parts.push(self.glued_part(&run, run_digits));
        }
        Some((end - index, format!(" {} ", parts.join(" "))))
    }

    fn glued_part(&self, run: &str, digits: bool) -> String {
        if digits {
            return if numbers::short_number(run) {
                numbers::cardinal(run.parse().unwrap_or(0))
            } else {
                numbers::digits(run, "zero")
            };
        }
        let single = run.chars().count() == 1;
        let upper = run.chars().all(|c| c.is_uppercase());
        if single || ((upper || run.chars().count() <= 3) && !self.reads_as_word(run)) {
            spelled(run)
        } else {
            run.to_string()
        }
    }

    /// A figure that is still a figure.
    fn number(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        // Only a figure that runs on is refused: a letter before the figure
        // leaves it readable ("Python3.12" is "Python" and "three point one two").
        if index > 0 && (scan::is_digit(chars[index - 1]) || chars[index - 1] == '.') {
            return None;
        }
        let mut end = index;
        let mut digits = 0;
        while end < chars.len() && scan::is_digit(chars[end]) {
            end += 1;
            digits += 1;
        }
        if digits == 0 {
            return None;
        }
        // Grouped thousands.
        loop {
            if end + 3 < chars.len()
                && chars[end] == ','
                && scan::is_digit(chars[end + 1])
                && scan::is_digit(chars[end + 2])
                && scan::is_digit(chars[end + 3])
            {
                end += 4;
            } else {
                break;
            }
        }
        let mut fraction = false;
        if end + 1 < chars.len() && chars[end] == '.' && scan::is_digit(chars[end + 1]) {
            fraction = true;
            end += 1;
            while end < chars.len() && scan::is_digit(chars[end]) {
                end += 1;
            }
        }
        let value = text_of(chars, index, end);
        let plain: String = value.replace(',', "");
        let comma = value.contains(',');
        if !fraction && !comma && !plain.starts_with('0') && plain.chars().count() > 2 {
            let kind = identifier(chars, index);
            let limit = match kind {
                Some("phone") | Some("pin") => 3,
                Some("strong") | Some("enter") => 4,
                Some("weak") => 5,
                _ => 7,
            };
            let long_enough = plain.chars().count() >= limit;
            let round = kind.is_none() && plain.ends_with("000");
            let a_year = kind == Some("enter")
                && plain.chars().count() == 4
                && (1900..=2099).contains(&plain.parse::<u128>().unwrap_or(0));
            let amount =
                matches!(kind, None | Some("phone") | Some("weak")) && self.counted(chars, end);
            if long_enough && !round && !a_year && !amount {
                return Some((
                    end - index,
                    format!(
                        " {} ",
                        numbers::digits(&plain, if kind == Some("phone") { "oh" } else { "zero" })
                    ),
                ));
            }
        }
        if !fraction && !comma && plain.chars().count() == 4 && !plain.starts_with('0') {
            let number: u128 = plain.parse().unwrap_or(0);
            let before = words_before(chars, index);
            let following: String = chars[end..].iter().collect();
            let following = following.trim_start();
            let after_width = following
                .chars()
                .take_while(|c| c.is_ascii_alphabetic())
                .count();
            let after_word = following[..after_width].to_lowercase();
            let counted = after_width > 0
                && (is_plural(&after_word)
                    || ["people", "men", "women", "children", "feet", "miles"]
                        .contains(&after_word.as_str()));
            let dated = before.last().is_some_and(|word| {
                consts::has(consts::YEAR_CONTEXT, word) || consts::month_number(word).is_some()
            });
            let model = {
                // Two to five capitals with a space before the figure.
                let before_text: String = chars[..index].iter().collect();
                let trimmed = before_text.trim_end();
                let mut start = trimmed.len();
                let mut count = 0;
                while start > 0 {
                    let character = trimmed[..start].chars().next_back().unwrap();
                    if character.is_ascii_uppercase() {
                        start -= character.len_utf8();
                        count += 1;
                    } else {
                        break;
                    }
                }
                let bounded = start == 0
                    || !trimmed[..start]
                        .chars()
                        .next_back()
                        .is_some_and(|c| c.is_ascii_alphabetic());
                if (2..=5).contains(&count)
                    && bounded
                    && trimmed.len() > start
                    && before_text.trim_end().len() == trimmed.len()
                    && before_text.ends_with(' ')
                {
                    Some(trimmed[start..].to_string())
                } else {
                    None
                }
            };
            if let Some(model) = model {
                if !consts::has(consts::CAPITAL_WORDS, &model.to_lowercase()) && !counted {
                    return Some((end - index, format!(" {} ", numbers::pairs(number))));
                }
            }
            if (1100..=1999).contains(&number)
                || ((2000..=2099).contains(&number) && (dated || !counted))
            {
                return Some((end - index, format!(" {} ", numbers::year(number))));
            }
        }
        Some((end - index, format!(" {} ", numbers::number_words(&value))))
    }

    /// `<` or `>` between two figures with spaces: a comparison.
    fn angle_compare(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        if !matches!(chars[index], '<' | '>') {
            return None;
        }
        let words = if chars[index] == '<' {
            "less than"
        } else {
            "greater than"
        };
        // After a figure, or alone between spaces.
        let after_figure =
            index > 0 && (scan::is_digit(chars[index - 1]) || chars[index - 1] == IS);
        if after_figure {
            let mut at = index + 1;
            if at < chars.len() && chars[at] == IS {
                at += 1;
            }
            while at < chars.len() && scan::is_space(chars[at]) {
                at += 1;
            }
            if at < chars.len() && scan::is_digit(chars[at]) {
                let marked = index > 0 && chars[index - 1] == IS;
                return Some((
                    at - index,
                    format!(" {}{words} ", if marked { "is " } else { "" }),
                ));
            }
        }
        if index > 0
            && index + 1 < chars.len()
            && scan::is_space(chars[index - 1])
            && scan::is_space(chars[index + 1])
        {
            return Some((1, format!(" {words} ")));
        }
        None
    }
}

// -- free passes ----------------------------------------------------------

/// Mark the letters that stand for something, to be named: `a=10`, `b>a`, `(k)`.
fn named_letters(text: &str) -> String {
    if !text
        .chars()
        .any(|c| "=<>+*/^()\u{2264}\u{2265}\u{2260}\u{2248}\u{00d7}\u{00f7}\u{00b1}".contains(c))
    {
        return text.to_string();
    }
    let chars = scan::chars(text);
    let plain = without_angles(&chars);
    let mut places = vec![false; chars.len()];
    let mut index = 0;
    while index < plain.len() {
        let character = plain[index];
        if !matches!(character, 'a' | 'A' | 'k' | 'u' | 'r') {
            index += 1;
            continue;
        }
        let boundary_before = index == 0
            || !(scan::is_word_char(plain[index - 1])
                || matches!(plain[index - 1], '\'' | '\u{2019}' | '.' | '-'));
        let mut place = false;
        // a=10, a = 10, a >= b
        if boundary_before {
            let mut at = index + 1;
            if at < plain.len() && plain[at] == IS {
                at += 1;
            }
            while at < plain.len() && matches!(plain[at], ' ' | '\t') {
                at += 1;
            }
            if at < plain.len() && matches!(plain[at], '<' | '>' | '!' | '=') {
                at += 1;
            }
            if at < plain.len() && plain[at] == '=' {
                place = true;
            }
        }
        // x=a, c = a + b
        if !place {
            let mut at = index;
            let mut back = 0;
            while at > 0 && matches!(plain[at - 1], ' ' | '\t') {
                at -= 1;
                back += 1;
            }
            if at > 0 && plain[at - 1] == '=' {
                place = back <= 1 && no_phrase(&plain, index + 1);
            }
        }
        // a>b, a+b, a/b, a^2
        if !place && boundary_before {
            let mut at = index + 1;
            if at < plain.len() && plain[at] == IS {
                at += 1;
            }
            if at < plain.len() && is_sign(plain[at]) {
                let after = at + 1;
                if after < plain.len()
                    && (scan::is_word_char(plain[after])
                        || matches!(plain[after], '(' | '$')
                        || (plain[after] == '.'
                            && after + 1 < plain.len()
                            && scan::is_digit(plain[after + 1])))
                {
                    place = true;
                }
            }
        }
        // b>a, 1/a (but not "w/a")
        if !place && index > 0 && is_sign(plain[index - 1]) {
            let not_w = !(index >= 2
                && matches!(plain[index - 1], '/')
                && matches!(plain[index - 2], 'w' | 'W'));
            let before_sign_ok = index >= 2
                && (scan::is_word_char(plain[index - 2])
                    || matches!(plain[index - 2], ')' | IS | END));
            let clean_after = index + 1 >= plain.len()
                || !(scan::is_word_char(plain[index + 1])
                    || matches!(plain[index + 1], '\'' | '\u{2019}' | '-'));
            if not_w && before_sign_ok && clean_after {
                place = true;
            }
        }
        // a > b
        if !place && boundary_before {
            let mut at = index + 1;
            if at < plain.len() && plain[at] == IS {
                at += 1;
            }
            if at < plain.len() && scan::is_space(plain[at]) {
                let sign_at = scan::skip_space(&plain, at);
                if sign_at > at
                    && sign_at < plain.len()
                    && is_spaced_sign(plain[sign_at])
                    && sign_at + 1 < plain.len()
                    && scan::is_space(plain[sign_at + 1])
                {
                    place = true;
                }
            }
        }
        // b > a
        if !place && index > 0 && scan::is_space(plain[index - 1]) {
            // The word before the space must be a value, then a spaced sign.
            let mut at = index;
            while at > 0 && scan::is_space(plain[at - 1]) {
                at -= 1;
            }
            if at >= 2 && is_spaced_sign(plain[at - 1]) && scan::is_space(plain[at - 2]) {
                place = no_phrase(&plain, index + 1);
            }
        }
        // (a), f(a, b), f(b, a)
        if !place
            && index > 0
            && plain[index - 1] == '('
            && index + 1 < plain.len()
            && matches!(plain[index + 1], ')' | ',')
        {
            place = plain[index + 1] == ')' || (index + 2 < plain.len() && plain[index + 2] == ' ');
        }
        if !place
            && index >= 2
            && plain[index - 1] == ' '
            && plain[index - 2] == ','
            && index + 1 < plain.len()
            && plain[index + 1] == ')'
        {
            place = true;
        }
        // a) the first point
        if !place
            && matches!(character, 'a' | 'k' | 'u' | 'r')
            && (index == 0 || scan::is_space(plain[index - 1]))
            && scan::starts_with(&plain, index + 1, ")\u{20}")
        {
            place = true;
        }
        places[index] = place;
        index += 1;
    }
    let mut out = String::with_capacity(text.len());
    for (index, character) in chars.iter().enumerate() {
        if places[index] {
            out.push_str(&spelled(&character.to_uppercase().to_string()));
        } else {
            out.push(*character);
        }
    }
    out
}

fn sizes(chars: &[char], index: usize) -> Option<(usize, String)> {
    for first in consts::SIZES {
        if !scan::starts_with(chars, index, first) {
            continue;
        }
        let before_ok = index == 0 || !scan::is_word_char(chars[index - 1]);
        let after_first = index + first.chars().count();
        if !before_ok || after_first >= chars.len() || chars[after_first] != '-' {
            continue;
        }
        for second in consts::SIZES {
            if scan::starts_with(chars, after_first + 1, second) {
                let after = after_first + 1 + second.chars().count();
                if after < chars.len() && scan::is_word_char(chars[after]) {
                    continue;
                }
                return Some((
                    after - index,
                    format!(" {} to {} ", spelled(first), spelled(second)),
                ));
            }
        }
    }
    None
}

fn hashes(chars: &[char], index: usize) -> Option<(usize, String)> {
    if chars[index] != '#' {
        return None;
    }
    let next = *chars.get(index + 1)?;
    if scan::is_digit(next) {
        return Some((1, " number ".to_string()));
    }
    // "#A7": a few capitals, then a hyphen and a figure, or a figure at once.
    if next.is_ascii_uppercase() {
        let mut at = index + 1;
        while at < chars.len() && chars[at].is_ascii_uppercase() && at - index <= 4 {
            at += 1;
        }
        if at > index + 1
            && at < chars.len()
            && (scan::is_digit(chars[at])
                || (chars[at] == '-' && at + 1 < chars.len() && scan::is_digit(chars[at + 1])))
        {
            return Some((1, " number ".to_string()));
        }
    }
    if next.is_ascii_alphabetic() {
        return Some((1, " hashtag ".to_string()));
    }
    None
}

fn about(chars: &[char], index: usize) -> Option<(usize, String)> {
    if chars[index] != '~' {
        return None;
    }
    // The space before the figure is optional, and at most one.
    let mut at = index + 1;
    if at < chars.len() && scan::is_space(chars[at]) {
        at += 1;
    }
    if at < chars.len() && scan::is_digit(chars[at]) {
        return Some((1, " about ".to_string()));
    }
    None
}

fn ti(chars: &[char], index: usize) -> Option<(usize, String)> {
    if index == 0 || !scan::is_digit(chars[index - 1]) {
        return None;
    }
    if !scan::starts_with(chars, index, " Ti") {
        return None;
    }
    let after = index + 3;
    if after < chars.len() && scan::is_word_char(chars[after]) {
        return None;
    }
    Some((3, format!(" {}", spelled("TI"))))
}

fn reference_number(chars: &[char], index: usize) -> Option<(usize, String)> {
    if index > 0 && scan::is_word_char(chars[index - 1]) {
        return None;
    }
    // "Ref.No." and "Ref. No.": the space is optional.
    let lower: Vec<char> = chars[index..]
        .iter()
        .map(|c| c.to_ascii_lowercase())
        .collect();
    let width = if lower.len() >= 8 && lower.starts_with(&['r', 'e', 'f', '.', ' ', 'n', 'o', '.'])
    {
        8
    } else if lower.len() >= 7 && lower.starts_with(&['r', 'e', 'f', '.', 'n', 'o', '.']) {
        7
    } else {
        return None;
    };
    let after = index + width;
    if after < chars.len() && !scan::is_space(chars[after]) {
        return None;
    }
    let lead = if chars[index] == 'R' { "R" } else { "r" };
    Some((width, format!("{lead}eference number")))
}

/// `A 10` and `a/b` are separate words.
fn letter_slash(chars: &[char], index: usize) -> Option<(usize, String)> {
    if chars[index] != '/' {
        return None;
    }
    if index > 0
        && index + 1 < chars.len()
        && scan::is_alpha(chars[index - 1])
        && scan::is_alpha(chars[index + 1])
    {
        return Some((1, " ".to_string()));
    }
    None
}

fn symbol_word(chars: &[char], index: usize) -> Option<(usize, String)> {
    let words = consts::symbol_word(chars[index])?;
    if matches!(chars[index], '\u{2265}' | '\u{2264}' | '\u{2260}') {
        let marked = index > 0 && chars[index - 1] == IS;
        return Some((1, format!(" {}{words} ", if marked { "is " } else { "" })));
    }
    Some((1, format!(" {words} ")))
}

fn is_plural(word: &str) -> bool {
    let chars: Vec<char> = word.chars().collect();
    chars.len() >= 2 && chars[chars.len() - 1] == 's' && chars[chars.len() - 2] != 's'
}

/// What the words before a figure say it is.
fn identifier(chars: &[char], index: usize) -> Option<&'static str> {
    let words = super::figures::before_words_at(chars, index, 4);
    let last = words.last()?;
    if consts::has(consts::PHONE_WORDS, last)
        || (consts::has(consts::PHONE_LINKS, last)
            && words[words.len().saturating_sub(3)..words.len() - 1]
                .iter()
                .any(|word| consts::has(consts::PHONE_WORDS, word)))
    {
        return Some("phone");
    }
    let mut at = words.len() - 1;
    while at > 0 && consts::has(consts::LINK_WORDS, &words[at]) {
        at -= 1;
    }
    for (kind, group) in [
        ("phone", consts::PHONE_WORDS),
        ("pin", consts::PIN_WORDS),
        ("strong", consts::STRONG_WORDS),
        ("weak", consts::WEAK_WORDS),
    ] {
        if consts::has(group, &words[at]) {
            return Some(kind);
        }
    }
    if last == "enter" { Some("enter") } else { None }
}
