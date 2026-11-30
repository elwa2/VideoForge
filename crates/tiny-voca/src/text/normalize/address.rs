//! Web and mail addresses, file names and paths: the dots, slashes,
//! underscores and `@` are spoken. The ending is a word when `endings.txt` says
//! so ("dot com") and letters otherwise ("dot P D F").

use super::consts;
use super::normalizer::Normalizer;
use super::numbers;
use super::scan;
use super::tokens::{camel_parts, spelled};

fn is_word_char(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

fn text_of(chars: &[char], start: usize, end: usize) -> String {
    chars[start..end].iter().collect()
}

/// The match: `(width, kind, text)`.
fn find_address(chars: &[char], index: usize) -> Option<(usize, Address)> {
    // A web address.
    for prefix in ["https://", "http://", "www."] {
        if scan::starts_with(chars, index, prefix) {
            let mut end = index;
            while end < chars.len()
                && !scan::is_space(chars[end])
                && !matches!(chars[end], '<' | '>' | '"' | '\'')
            {
                end += 1;
            }
            if end > index + prefix.chars().count() {
                return Some((end - index, Address::Url(text_of(chars, index, end))));
            }
        }
    }
    // A mail address: the local part, "@", then a host of several labels.
    if index == 0 || !is_word_char(chars[index - 1]) {
        let mut at = index;
        while at < chars.len() && (is_word_char(chars[at]) || matches!(chars[at], '.' | '+' | '-'))
        {
            at += 1;
        }
        if at > index && at < chars.len() && chars[at] == '@' {
            let mut end = at + 1;
            loop {
                let start = end;
                while end < chars.len() && (is_word_char(chars[end]) || chars[end] == '-') {
                    end += 1;
                }
                if end == start {
                    break;
                }
                if end + 1 < chars.len() && chars[end] == '.' && is_word_char(chars[end + 1]) {
                    end += 1;
                    continue;
                }
                break;
            }
            // The host needs a dot of its own: `a.b@host` is a word, a stop, a
            // word and an "at", not a mail address.
            if end > at + 1 && chars[at + 1..end].contains(&'.') {
                return Some((end - index, Address::Mail(text_of(chars, index, end))));
            }
        }
    }
    // A file name: an optional folder, a stem, a dot, an ending, an optional
    // path.
    if index > 0
        && (is_word_char(chars[index - 1]) || matches!(chars[index - 1], '@' | '.' | '/' | '-'))
    {
        return None;
    }
    let mut position = index;
    let mut folder = false;
    // "/a/b/" or "a/b/"
    {
        let mut look = position;
        if look < chars.len() && chars[look] == '/' {
            look += 1;
        }
        let mut scanned = false;
        loop {
            let start = look;
            while look < chars.len()
                && (is_word_char(chars[look]) || matches!(chars[look], '~' | '-'))
            {
                look += 1;
            }
            if look == start || look >= chars.len() || chars[look] != '/' {
                break;
            }
            look += 1;
            scanned = true;
        }
        if scanned {
            folder = true;
            position = look;
        }
    }
    let stem_start = position;
    // The stem: word characters and hyphens, then any number of ".part".
    while position < chars.len() && (is_word_char(chars[position]) || chars[position] == '-') {
        position += 1;
    }
    let mut stem_end = position;
    loop {
        if position + 1 < chars.len()
            && chars[position] == '.'
            && (is_word_char(chars[position + 1]) || chars[position + 1] == '-')
        {
            // Only if another dot follows later: the last dot starts the ending.
            let mut look = position + 1;
            let mut has_dot = false;
            while look < chars.len() && (is_word_char(chars[look]) || chars[look] == '-') {
                if chars[look] == '.' {
                    has_dot = true;
                }
                look += 1;
            }
            if !has_dot {
                break;
            }
            // Extend the stem by this part.
            position = look;
            stem_end = position;
            continue;
        }
        break;
    }
    if stem_end == stem_start || stem_end >= chars.len() || chars[stem_end] != '.' {
        return None;
    }
    let ending_start = stem_end + 1;
    if ending_start >= chars.len() || !chars[ending_start].is_ascii_alphabetic() {
        return None;
    }
    let mut end = ending_start + 1;
    while end < chars.len() && end - ending_start <= 10 && chars[end].is_ascii_alphanumeric() {
        end += 1;
    }
    if end - ending_start > 10 {
        return None;
    }
    if end < chars.len() && (is_word_char(chars[end]) || chars[end] == '-') {
        return None;
    }
    // An optional path after the ending.
    let mut path = false;
    if end < chars.len() && chars[end] == '/' {
        path = true;
        while end < chars.len()
            && !scan::is_space(chars[end])
            && !matches!(chars[end], '<' | '>' | '"' | '\'')
        {
            end += 1;
        }
    }
    let stem = text_of(chars, stem_start, stem_end);
    Some((
        end - index,
        Address::File {
            whole: text_of(chars, index, end),
            stem,
            ending: text_of(
                chars,
                ending_start,
                ending_start + (end_ending(chars, ending_start)),
            ),
            folder,
            path,
        },
    ))
}

fn end_ending(chars: &[char], start: usize) -> usize {
    let mut end = start + 1;
    while end < chars.len() && end - start <= 10 && chars[end].is_ascii_alphanumeric() {
        end += 1;
    }
    end - start
}

enum Address {
    Url(String),
    Mail(String),
    File {
        whole: String,
        stem: String,
        ending: String,
        folder: bool,
        path: bool,
    },
}

impl Normalizer {
    /// The pass over a whole text: every address is replaced by its words.
    pub(super) fn address(&self, text: &str) -> String {
        let chars = scan::chars(text);
        scan::substitute(&chars, |chars, index| self.address_at(chars, index))
    }

    fn address_at(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        let (width, found) = find_address(chars, index)?;
        match found {
            Address::File {
                whole,
                stem,
                ending,
                folder,
                path,
            } => {
                let lower = ending.to_lowercase();
                let known = self.endings.contains_key(lower.as_str());
                let marked = folder || path || stem.contains('_');
                let casual = marked
                    && ending.chars().count() <= 5
                    && (ending.chars().all(|c| c.is_lowercase())
                        || ending.chars().all(|c| c.is_uppercase()))
                    && !self.is_word(&lower);
                if !(known || casual) {
                    return None;
                }
                let (text, tail) = split_tail(&whole);
                Some((width, format!(" {} {} ", self.spoken_address(&text), tail)))
            }
            Address::Url(whole) | Address::Mail(whole) => {
                let (text, tail) = split_tail(&whole);
                Some((width, format!(" {} {} ", self.spoken_address(&text), tail)))
            }
        }
    }

    /// The pieces of an address, one by one.
    fn spoken_address(&self, core: &str) -> String {
        let stripped = strip_prefix(core);
        let core = stripped.trim_end_matches('/');
        let pieces = split_pieces(core);
        let mail = core.contains('@');
        let mut host = false;
        let mut out: Vec<String> = Vec::new();
        let mut letters = String::new();
        for (index, piece) in pieces.iter().enumerate() {
            let following = pieces.get(index + 1).map(String::as_str).unwrap_or("");
            if piece == "@" {
                host = true;
            }
            let first = piece.chars().next().unwrap_or(' ');
            if !piece.is_empty() && piece.chars().all(|c| c.is_ascii_digit()) {
                if !letters.is_empty() {
                    out.push(spelled(&letters));
                    letters.clear();
                }
                out.push(numbers::address_digits(piece));
            } else if !piece.chars().all(|c| c.is_alphabetic()) {
                if !letters.is_empty() {
                    out.push(spelled(&letters));
                    letters.clear();
                }
                if let Some(word) = consts::separator_word(first) {
                    out.push(word.to_string());
                }
            } else if index > 0
                && pieces[index - 1] == "."
                && (host || !mail)
                && (matches!(following, "" | "/" | ":" | "?" | "#")
                    || (piece.chars().count() <= 3
                        && (self.endings.contains_key(piece.to_lowercase().as_str())
                            || !self.is_word(&piece.to_lowercase()))))
            {
                if !letters.is_empty() {
                    out.push(spelled(&letters));
                    letters.clear();
                }
                let lower = piece.to_lowercase();
                if self.endings.get(lower.as_str()) == Some(&"word") {
                    out.push(lower);
                } else {
                    out.push(spelled(piece));
                }
            } else {
                for part in camel_parts(piece) {
                    let spoken = self.address_part(&part);
                    if spoken.starts_with(super::tokens::SPELL) {
                        letters.push_str(&part);
                        continue;
                    }
                    if !letters.is_empty() {
                        out.push(spelled(&letters));
                        letters.clear();
                    }
                    out.push(spoken);
                }
            }
        }
        if !letters.is_empty() {
            out.push(spelled(&letters));
        }
        out.retain(|item| !item.is_empty());
        out.join(" ")
    }

    /// One run of letters inside an address: a word, or letters to name.
    fn address_part(&self, part: &str) -> String {
        let lower = part.to_lowercase();
        if part.chars().count() > 1
            && self.is_word(&lower)
            && (part.chars().count() > 2 || consts::has(consts::SHORT_WORDS, &lower))
        {
            return part.to_string();
        }
        if part.chars().count() <= 3 {
            spelled(part)
        } else {
            part.to_string()
        }
    }
}

/// The address without the prefix it may be written with.
fn strip_prefix(text: &str) -> &str {
    for prefix in ["https://", "http://", "www."] {
        if let Some(rest) = text.strip_prefix(prefix) {
            return rest;
        }
    }
    text
}

fn split_tail(whole: &str) -> (String, String) {
    let trimmed = whole.trim_end_matches(['.', ',', ';', ':', '!', '?', ')']);
    (trimmed.to_string(), whole[trimmed.len()..].to_string())
}

/// Runs of letters, runs of digits, and single characters.
fn split_pieces(text: &str) -> Vec<String> {
    let mut pieces: Vec<String> = Vec::new();
    let mut run = String::new();
    let mut class = 0u8;
    for character in text.chars() {
        let next = if character.is_alphabetic() {
            0
        } else if character.is_ascii_digit() {
            1
        } else {
            2
        };
        if next != class && !run.is_empty() {
            pieces.push(std::mem::take(&mut run));
        }
        class = next;
        run.push(character);
    }
    if !run.is_empty() {
        pieces.push(run);
    }
    pieces
}
