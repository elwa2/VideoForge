//! Text normalisation and the phones that come out of it, on a fixed list of
//! inputs whose expected wording was taken from the reference implementation.
//!
//! No fixture files: these cases stand on their own in a checkout.

use tiny_voca::phonemize;
use tiny_voca::text::engine::is_word;
use tiny_voca::text::normalize::{Normalizer, Token};

/// The words and marks of `text`, one space apart, a mark written `[c]` and a
/// spelling read letter by letter written with a trailing `*`.
fn words(text: &str) -> String {
    let mut normalizer = Normalizer::new(Some(is_word));
    let mut out: Vec<String> = Vec::new();
    for token in normalizer.tokens(text) {
        match token {
            Token::Word(word) => out.push(if word.spell {
                format!("{}*", word.text)
            } else {
                word.text
            }),
            Token::Punct(mark) => out.push(format!("[{}]", mark.0)),
        }
    }
    out.join(" ")
}

#[test]
fn a_number_carries_its_unit() {
    assert_eq!(words("120 m\u{b2}"), "one hundred twenty square meters");
    assert_eq!(words("m\u{b2}"), "m* squared");
    assert_eq!(words("3 m\u{b3}"), "three cubic meters");
    assert_eq!(words("120 m2"), "one hundred twenty square meters");
}

#[test]
fn an_uppercase_unit_is_read_without_the_area_form() {
    // The area form is lower case only: an upper-case unit followed by a 2 is
    // read as a length and a figure, and a superscript as "squared".
    assert_eq!(words("120 KM2"), "one hundred twenty kilometers two");
    assert_eq!(
        words("120 KM\u{b2}"),
        "one hundred twenty kilometers squared"
    );
}

#[test]
fn a_measure_sign_is_by() {
    assert_eq!(words("3 \u{d7} 4 metres"), "three by four metres");
    assert_eq!(words("3 x 4 metres"), "three by four metres");
}

#[test]
fn a_mail_address_needs_a_dot_somewhere() {
    assert_eq!(words("user@example.com"), "user at example dot com");
    assert_eq!(
        words("v1.2 user@localhost"),
        "v* one point two user at localhost"
    );
    assert_eq!(words("a.b@host"), "a [.] b* at host");
}

#[test]
fn a_fraction_is_written_out() {
    assert_eq!(words("\u{bd} cup"), "one half cup");
    assert_eq!(words("2\u{bd} miles"), "two and a half miles");
    assert_eq!(words("1\u{2044}2"), "one half");
}

#[test]
fn a_figure_between_words_keeps_them_apart() {
    // The face is not a word: it becomes the space between the two words
    // instead of joining them.
    assert_eq!(words("I\u{1F600}love"), "i love");
}

#[test]
fn a_minus_sign_is_a_word() {
    assert_eq!(words("5 \u{2212} 3"), "five minus three");
}

#[test]
fn a_sign_names_itself() {
    assert_eq!(words("\u{a9} 2024"), "copyright twenty twenty four");
}

#[test]
fn an_emoticon_is_dropped_whole() {
    assert_eq!(words("hello :) world"), "hello world");
}

#[test]
fn a_day_range_reads_to() {
    assert_eq!(words("Mon-Fri"), "monday to friday");
    assert_eq!(words("Mon-Fri 9-5"), "monday to friday nine to five");
}

#[test]
fn a_clock_time_with_letters_keeps_its_mark() {
    assert_eq!(words("7.30 p.m."), "seven thirty pm* [.]");
}

#[test]
fn a_day_and_a_month_read_as_a_date() {
    assert_eq!(
        words("5 Jan. 2026"),
        "the fifth of january twenty twenty six"
    );
}

#[test]
fn a_tilde_is_about() {
    assert_eq!(words("~5"), "about five");
}

#[test]
fn an_abbreviation_is_written_out() {
    assert_eq!(words("Ref.No. 5"), "reference number five");
}

#[test]
fn a_clock_range_keeps_both_times() {
    assert_eq!(words("9:00-11:30"), "nine o'clock to eleven thirty");
    assert_eq!(words("9:00 - 11:30"), "nine o'clock to eleven thirty");
    assert_eq!(words("9:00 to 11:30"), "nine o'clock to eleven thirty");
}

#[test]
fn a_dotted_initialism_is_one_word() {
    assert_eq!(words("U.S."), "us* [.]");
    assert_eq!(words("e.g."), "for example [.]");
    // Not an initialism, so the stop stays a mark and the last letter is
    // spelled by itself.
    assert_eq!(words("a.b"), "a [.] b*");
}

#[test]
fn a_text_is_cut_into_sentences_the_way_the_reference_cuts_it() {
    use tiny_voca::text::sentences::{finished, shorter, split};
    assert_eq!(split("One. Two."), ["One.", "Two."]);
    // A lower-case word after the stop is not a new sentence.
    assert_eq!(split("One. two."), ["One. two."]);
    assert_eq!(split("One. 2nd."), ["One.", "2nd."]);
    assert_eq!(split("Go! He said."), ["Go!", "He said."]);
    // A title, an initial and a figure after a stop do not end a sentence.
    assert_eq!(split("Mr. Smith came."), ["Mr. Smith came."]);
    assert_eq!(split("J. R. Smith came."), ["J. R. Smith came."]);
    assert_eq!(
        split("Prof. Adams came. Then left."),
        ["Prof. Adams came.", "Then left."]
    );
    assert_eq!(
        split("It cost 3. 50 more came."),
        ["It cost 3.", "50 more came."]
    );
    assert_eq!(
        split("He said \"Go.\" Then left."),
        ["He said \"Go.\"", "Then left."]
    );
    // The mark that opens a sentence is part of it, not of the one before.
    assert_eq!(
        split("He stopped. \"Go,\" she said."),
        ["He stopped.", "\"Go,\" she said."]
    );
    assert_eq!(
        split("It rained. (Then it stopped.)"),
        ["It rained.", "(Then it stopped.)"]
    );
    // A text without a mark gets one, so the voice falls at the end.
    assert_eq!(finished("hello there"), "hello there.");
    assert_eq!(finished("hello there.  "), "hello there.  ");
    assert_eq!(finished("are you sure?"), "are you sure?");
    assert_eq!(finished("well, then"), "well, then.");
    assert_eq!(finished("see you :)"), "see you :).");
    // A piece still too long is cut after a comma, else in two.
    assert_eq!(shorter("one, two, three"), ["one,", "two,", "three"]);
    assert_eq!(shorter("one two three four"), ["one two", "three four"]);
    assert!(shorter("word").is_empty());
}

#[test]
fn a_run_of_the_same_letter_is_spelled() {
    assert_eq!(words("Sss ss!"), "sss ss [!]");
}

#[test]
fn a_misspelt_ending_reads_as_the_regular_one() {
    // The reference maps the British spelling onto the regular one; the phones
    // are the dictionary's for "inquisitive".
    let tokens = phonemize("enquisitive").expect("a word");
    assert_eq!(
        tokens.symbols,
        [
            "<bos>", "\u{26a}", "\u{14b}", "k", "w", "\u{26a}", "z", "\u{26a}", "\u{27e}",
            "\u{26a}", "v", "<eos>",
        ]
    );
}
