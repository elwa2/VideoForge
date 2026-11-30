//! Cutting a text into the pieces one call of the model can read.
//!
//! Three steps, in this order: [`finished`] gives the text a mark to end on,
//! [`split`] cuts it at sentence ends (but not after a title or a single
//! capital letter, and not inside a number), and [`shorter`] cuts a sentence
//! that is still too long.

/// Words that end in a stop without ending a sentence.
const TITLES: [&str; 17] = [
    "mr", "mrs", "ms", "dr", "prof", "sr", "jr", "st", "vs", "etc", "no", "inc", "ltd", "co",
    "e.g", "i.e", "p.m",
];

/// Characters that may stand between the last mark and the space.
const CLOSERS: [char; 6] = ['"', '\'', ')', ']', '\u{201d}', '\u{2019}'];

fn is_space(character: char) -> bool {
    character.is_whitespace() || character == '\u{feff}'
}

/// Every run of whitespace as one space, without leading or trailing ones.
fn collapsed(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut pending = false;
    for character in text.chars() {
        if is_space(character) {
            pending = !out.is_empty();
            continue;
        }
        if pending {
            out.push(' ');
            pending = false;
        }
        out.push(character);
    }
    out
}

/// Does `piece` end inside a title or after a single capital letter?
fn a_stop_without_an_end(piece: &str) -> bool {
    let Some(body) = piece.strip_suffix('.') else {
        return false;
    };
    let Some(last) = body.split(' ').next_back() else {
        return false;
    };
    if last.chars().count() == 1 && last.chars().all(|c| c.is_ascii_uppercase()) {
        return true;
    }
    TITLES.contains(&last.to_lowercase().as_str())
}

/// The sentences of `text`, whitespace collapsed.
pub fn split(text: &str) -> Vec<String> {
    let text = collapsed(text);
    let chars: Vec<char> = text.chars().collect();
    let mut out: Vec<String> = Vec::new();
    let mut start = 0;
    let mut index = 0;
    while index < chars.len() {
        if !matches!(chars[index], '.' | '!' | '?' | '\u{2026}') {
            index += 1;
            continue;
        }
        // Optional closing mark, then the space, then an opening mark, then a
        // capital letter or a digit.
        let mut after = index + 1;
        if after < chars.len() && CLOSERS.contains(&chars[after]) {
            after += 1;
        }
        if after >= chars.len() || chars[after] != ' ' {
            index += 1;
            continue;
        }
        let mut next = after + 1;
        if next < chars.len() && matches!(chars[next], '"' | '\'' | '(' | '[') {
            next += 1;
        }
        let starts_new = next < chars.len()
            && (chars[next].is_ascii_uppercase() || chars[next].is_ascii_digit());
        if !starts_new {
            index += 1;
            continue;
        }
        let piece: String = chars[start..after].iter().collect();
        if a_stop_without_an_end(&piece) {
            index += 1;
            continue;
        }
        out.push(piece);
        // The next piece starts at the opening mark, not after it: the mark
        // belongs to the sentence it opens.
        start = after + 1;
        index = after + 1;
    }
    if start < chars.len() {
        let rest: String = chars[start..].iter().collect();
        if !rest.is_empty() {
            out.push(rest);
        }
    }
    out.retain(|piece| piece.chars().any(char::is_alphanumeric));
    out
}

/// `text` with a full stop when it ends without a mark.
///
/// Before a mark the voice lengthens the last syllable and lets the sound
/// fall; without one the audio breaks off. A face or another sign after the
/// last word is no mark ("see you :)"), a comma or a colon is one.
pub fn finished(text: &str) -> String {
    let body = text.trim_end();
    if body.is_empty() {
        return text.to_string();
    }
    let last = body.split(' ').next_back().unwrap_or("");
    let marked = if last.chars().any(char::is_alphanumeric) {
        let stripped = last.trim_end_matches(CLOSERS);
        stripped
            .chars()
            .next_back()
            .is_some_and(|c| matches!(c, '.' | '!' | '?' | '\u{2026}' | ',' | ';' | ':'))
    } else {
        last.chars()
            .any(|c| matches!(c, '.' | '!' | '?' | '\u{2026}'))
            || matches!(last, "," | ";" | ":")
    };
    if marked {
        text.to_string()
    } else {
        format!("{body}.")
    }
}

/// `text` in smaller pieces: cut after a comma or the like if it has one, else
/// in two between words. Empty for a single word.
pub fn shorter(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut pieces: Vec<String> = Vec::new();
    let mut start = 0;
    let mut index = 0;
    while index + 1 < chars.len() {
        if matches!(chars[index], ',' | ';' | ':' | '\u{2014}') && chars[index + 1] == ' ' {
            pieces.push(chars[start..=index].iter().collect());
            index += 2;
            start = index;
            continue;
        }
        index += 1;
    }
    if start < chars.len() {
        pieces.push(chars[start..].iter().collect());
    }
    pieces.retain(|piece| !piece.trim().is_empty());
    if pieces.len() > 1 {
        return pieces;
    }
    let words: Vec<&str> = text.split(' ').collect();
    if words.len() < 2 {
        return Vec::new();
    }
    let half = words.len().div_ceil(2);
    vec![words[..half].join(" "), words[half..].join(" ")]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sentence_break_needs_a_capital_or_a_digit() {
        assert_eq!(split("One. Two."), vec!["One.", "Two."]);
        assert_eq!(split("One. two."), vec!["One. two."]);
        assert_eq!(split("One. 2nd."), vec!["One.", "2nd."]);
        assert_eq!(split("Go! He said."), vec!["Go!", "He said."]);
    }

    #[test]
    fn a_title_or_an_initial_is_not_an_end() {
        assert_eq!(split("Mr. Smith came."), vec!["Mr. Smith came."]);
        assert_eq!(split("J. R. Smith came."), vec!["J. R. Smith came."]);
        assert_eq!(
            split("Prof. Adams came. Then left."),
            vec!["Prof. Adams came.", "Then left."]
        );
    }

    #[test]
    fn a_number_after_a_stop_keeps_the_piece_together() {
        assert_eq!(
            split("It cost 3. 50 more came."),
            vec!["It cost 3.", "50 more came."]
        );
    }

    #[test]
    fn a_closing_mark_may_stand_after_the_stop() {
        assert_eq!(
            split("He said \"Go.\" Then left."),
            vec!["He said \"Go.\"", "Then left."]
        );
    }

    #[test]
    fn an_opening_mark_belongs_to_the_sentence_it_opens() {
        assert_eq!(
            split("He stopped. \"Go,\" she said."),
            vec!["He stopped.", "\"Go,\" she said."]
        );
        assert_eq!(
            split("It rained. (Then it stopped.)"),
            vec!["It rained.", "(Then it stopped.)"]
        );
    }

    #[test]
    fn a_missing_end_mark_is_added() {
        assert_eq!(finished("hello there"), "hello there.");
        assert_eq!(finished("hello there.  "), "hello there.  ");
        assert_eq!(finished("are you sure?"), "are you sure?");
        assert_eq!(finished("well, then"), "well, then.");
        assert_eq!(finished("see you :)"), "see you :).");
    }

    #[test]
    fn a_long_piece_is_cut_at_a_comma_or_in_two() {
        assert_eq!(shorter("one, two, three"), vec!["one,", "two,", "three"]);
        assert_eq!(shorter("one two three four"), vec!["one two", "three four"]);
        assert_eq!(shorter("word"), Vec::<String>::new());
    }
}
