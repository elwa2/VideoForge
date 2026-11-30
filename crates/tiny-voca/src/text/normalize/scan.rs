//! Scanning text character by character.
//!
//! The reference implementation expresses these passes as regular expressions.
//! Without a regular-expression crate, each pass gets a function that looks at
//! one position and says what it found; [`substitute`] runs one over the text.

/// The characters of a text, which every pass works on.
pub fn chars(text: &str) -> Vec<char> {
    text.chars().collect()
}

/// Replace every match a pass finds, left to right.
///
/// `at(chars, index)` returns the width of the match in characters and what
/// replaces it, or `None` when no match starts there. A match of width zero is
/// ignored so a pass cannot stop making progress.
pub fn substitute(
    text: &[char],
    mut at: impl FnMut(&[char], usize) -> Option<(usize, String)>,
) -> String {
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    while index < text.len() {
        match at(text, index) {
            Some((width, replacement)) if width > 0 => {
                out.push_str(&replacement);
                index += width;
            }
            _ => {
                out.push(text[index]);
                index += 1;
            }
        }
    }
    out
}

pub fn is_digit(character: char) -> bool {
    character.is_ascii_digit()
}

pub fn is_alpha(character: char) -> bool {
    character.is_alphabetic()
}

pub fn is_space(character: char) -> bool {
    character.is_whitespace()
}

/// A character a word is made of: a letter, a digit or an underscore.
pub fn is_word_char(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

/// The width of a run of letters at `index`.
pub fn letter_run(text: &[char], index: usize) -> usize {
    let mut end = index;
    while end < text.len() && is_alpha(text[end]) {
        end += 1;
    }
    end - index
}

/// Does `text[index..]` start with `prefix`?
pub fn starts_with(text: &[char], index: usize, prefix: &str) -> bool {
    prefix
        .chars()
        .enumerate()
        .all(|(offset, character)| text.get(index + offset) == Some(&character))
}

/// Skip whitespace forward.
pub fn skip_space(text: &[char], index: usize) -> usize {
    let mut position = index;
    while position < text.len() && is_space(text[position]) {
        position += 1;
    }
    position
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn substitute_replaces_by_position() {
        let text = chars("a1b22");
        let out = substitute(&text, |chars, index| {
            let mut end = index;
            while end < chars.len() && is_digit(chars[end]) {
                end += 1;
            }
            let run = end - index;
            if run == 0 {
                None
            } else {
                Some((run, format!("<{run}>")))
            }
        });
        assert_eq!(out, "a<1>b<2>");
    }

    #[test]
    fn a_zero_width_match_is_skipped() {
        // A pass that keeps matching without consuming would never finish.
        let text = chars("ab");
        let out = substitute(&text, |_, _| Some((0, "x".to_string())));
        assert_eq!(out, "ab");
    }
}
