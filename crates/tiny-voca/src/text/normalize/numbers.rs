//! A number written out as the words for it.
//!
//! The readings differ by what the number is: a year is "nineteen eighty four",
//! a model number is "forty seventy", a reference is digit by digit, and an
//! amount is "one thousand two hundred thirty four".

const ONES: [&str; 20] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];

const TENS: [&str; 8] = [
    "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];

const SCALES: [&str; 6] = [
    "thousand",
    "million",
    "billion",
    "trillion",
    "quadrillion",
    "quintillion",
];

/// The last word of a cardinal that is not formed by adding "th".
fn ordinal_word(word: &str) -> String {
    match word {
        "one" => "first".to_string(),
        "two" => "second".to_string(),
        "three" => "third".to_string(),
        "five" => "fifth".to_string(),
        "eight" => "eighth".to_string(),
        "nine" => "ninth".to_string(),
        "twelve" => "twelfth".to_string(),
        other => match other.strip_suffix('y') {
            Some(stem) => format!("{stem}ieth"),
            None => format!("{other}th"),
        },
    }
}

fn power(base: u128, exponent: u32) -> u128 {
    let mut out = 1u128;
    for _ in 0..exponent {
        out *= base;
    }
    out
}

/// `1234` -> `"one thousand two hundred thirty four"`.
pub fn cardinal(number: u128) -> String {
    if number < 20 {
        return ONES[number as usize].to_string();
    }
    if number < 100 {
        let tens = (number / 10) as usize;
        let ones = (number % 10) as usize;
        return if ones == 0 {
            TENS[tens - 2].to_string()
        } else {
            format!("{} {}", TENS[tens - 2], ONES[ones])
        };
    }
    if number < 1000 {
        let hundreds = (number / 100) as usize;
        let rest = number % 100;
        let mut out = format!("{} hundred", ONES[hundreds]);
        if rest != 0 {
            out.push(' ');
            out.push_str(&cardinal(rest));
        }
        return out;
    }
    if number >= power(1000, SCALES.len() as u32 + 1) {
        return digits(&number.to_string(), "zero");
    }
    let mut rest = number;
    let mut parts: Vec<String> = Vec::new();
    for exponent in (1..=SCALES.len() as u32).rev() {
        let unit = power(1000, exponent);
        let count = rest / unit;
        rest %= unit;
        if count != 0 {
            parts.push(format!(
                "{} {}",
                cardinal(count),
                SCALES[exponent as usize - 1]
            ));
        }
    }
    if rest != 0 {
        parts.push(cardinal(rest));
    }
    parts.join(" ")
}

/// `21` -> `"twenty first"`.
pub fn ordinal(number: u128) -> String {
    let written = cardinal(number);
    let mut words: Vec<&str> = written.split(' ').collect();
    let last = words.pop().unwrap_or("");
    let mut out = words.join(" ");
    if !out.is_empty() {
        out.push(' ');
    }
    out.push_str(&ordinal_word(last));
    out
}

/// Every digit on its own: `800` -> `"eight zero zero"`.
pub fn digits(text: &str, zero: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for character in text.chars() {
        if let Some(value) = character.to_digit(10) {
            out.push(if value == 0 {
                zero
            } else {
                ONES[value as usize]
            });
        }
    }
    out.join(" ")
}

/// How a year is said: 1984, 1905, 1900, 2005, 2026.
pub fn year(number: u128) -> String {
    if !(1000..=2999).contains(&number) {
        return cardinal(number);
    }
    let high = number / 100;
    let low = number % 100;
    if low == 0 {
        return if high % 10 == 0 {
            cardinal(number)
        } else {
            format!("{} hundred", cardinal(high))
        };
    }
    if high == 20 && low < 10 {
        return format!("two thousand {}", ONES[low as usize]);
    }
    if low < 10 {
        format!("{} oh {}", cardinal(high), ONES[low as usize])
    } else {
        format!("{} {}", cardinal(high), cardinal(low))
    }
}

/// A number read two digits at a time, the way model numbers are: 4070
/// "forty seventy", 9001 "ninety oh one", 720 "seven twenty".
pub fn pairs(number: u128) -> String {
    let high = number / 100;
    let low = number % 100;
    let round = low == 0 && (high < 10 || high % 10 == 0);
    if !(100..=9999).contains(&number) || round {
        return cardinal(number);
    }
    if low == 0 {
        return format!("{} hundred", cardinal(high));
    }
    if low < 10 {
        format!("{} oh {}", cardinal(high), ONES[low as usize])
    } else {
        format!("{} {}", cardinal(high), cardinal(low))
    }
}

/// An unsigned number as written: `1,234`, `3.14`, `007`.
pub fn number_words(text: &str) -> String {
    let plain: String = text.chars().filter(|character| *character != ',').collect();
    let (whole, fraction) = match plain.split_once('.') {
        Some((whole, fraction)) => (whole, fraction),
        None => (&plain[..], ""),
    };
    if !fraction.is_empty() {
        let mut out = String::new();
        if !whole.is_empty() {
            out.push_str(&cardinal(whole.parse::<u128>().unwrap_or(0)));
        }
        out.push_str(" point ");
        out.push_str(&digits(fraction, "zero"));
        return out;
    }
    let leading_zero = whole.len() > 1 && whole.starts_with('0');
    if leading_zero || whole.len() > 18 {
        return digits(whole, "zero");
    }
    cardinal(whole.parse::<u128>().unwrap_or(0))
}

/// `2:03:45` as a length of time.
pub fn duration(hours: u128, minutes: u128, seconds: u128) -> String {
    let mut parts: Vec<String> = Vec::new();
    for (count, name) in [(hours, "hour"), (minutes, "minute"), (seconds, "second")] {
        if count != 0 {
            parts.push(format!(
                "{} {}",
                cardinal(count),
                if count == 1 {
                    name.to_string()
                } else {
                    format!("{name}s")
                }
            ));
        }
    }
    if parts.len() < 2 {
        return parts.pop().unwrap_or_else(|| "zero seconds".to_string());
    }
    let last = parts.pop().unwrap();
    format!("{} and {}", parts.join(", "), last)
}

/// Plural of a spelled number, for decades: "nineteen nineties".
pub fn plural_of(words: &str) -> String {
    let (head, last) = match words.rfind(' ') {
        Some(index) => (&words[..index], &words[index + 1..]),
        None => ("", words),
    };
    let plural = match last.strip_suffix('y') {
        Some(stem) => format!("{stem}ies"),
        None => format!("{last}s"),
    };
    if head.is_empty() {
        plural
    } else {
        format!("{head} {plural}")
    }
}

/// "three quarters", "one half"; after a whole number "a half", "an eighth".
pub fn fraction_words(top: u128, bottom: u128, article: bool) -> String {
    let (one, many) = match bottom {
        2 => ("half".to_string(), "halves".to_string()),
        4 => ("quarter".to_string(), "quarters".to_string()),
        _ => (ordinal(bottom), format!("{}s", ordinal(bottom))),
    };
    if top != 1 {
        return format!("{} {many}", cardinal(top));
    }
    let prefix = if article {
        if one.starts_with(['a', 'e', 'i', 'o', 'u']) {
            "an "
        } else {
            "a "
        }
    } else {
        "one "
    };
    format!("{prefix}{one}")
}

/// One part of a version number: "4" four, "12" twelve, "03" zero three,
/// "129" one two nine.
pub fn version_part(part: &str) -> String {
    if part.chars().count() > 2 {
        digits(part, "zero")
    } else {
        number_words(part)
    }
}

/// The part after the point of a version: "12" twelve, "04" oh four.
pub fn minor(part: &str) -> String {
    if part.starts_with('0') {
        digits(part, "oh")
    } else {
        cardinal(part.parse::<u128>().unwrap_or(0))
    }
}

/// A number in a code that is said as a number: one or two digits, or a round
/// one (B-12, KX-300). A leading zero means it is read digit by digit instead.
pub fn short_number(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    if chars.first() == Some(&'0') || chars.is_empty() {
        return false;
    }
    chars.len() <= 2 || chars[1..].iter().all(|character| *character == '0')
}

/// Digits inside a file name or an address: 3, 2026, 0412.
pub fn address_digits(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let length = chars.len();
    if length <= 2 && !(length == 2 && chars[0] == '0') {
        return cardinal(text.parse::<u128>().unwrap_or(0));
    }
    if length == 4 {
        let number: u128 = text.parse().unwrap_or(0);
        if (1900..=2099).contains(&number) {
            return year(number);
        }
    }
    digits(text, "zero")
}

/// "1,5" before a unit is one number: a comma with one or two digits after it
/// does not part thousands. "1,250" is left as it is.
pub fn decimal_comma(text: &str) -> String {
    let Some((whole, fraction)) = text.split_once(',') else {
        return text.to_string();
    };
    let whole_ok = !whole.is_empty() && whole.chars().all(|character| character.is_ascii_digit());
    let fraction_ok = (1..=2).contains(&fraction.len())
        && fraction.chars().all(|character| character.is_ascii_digit());
    if whole_ok && fraction_ok {
        format!("{whole}.{fraction}")
    } else {
        text.to_string()
    }
}

#[cfg(all(test, feature = "reference-fixtures"))]
mod tests {
    use super::*;
    use std::path::Path;

    fn table(name: &str) -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("dev")
            .join("fixtures-dizione")
            .join(name);
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    }

    fn rows(name: &str) -> Vec<Vec<String>> {
        table(name)
            .lines()
            .skip(1)
            .filter(|line| !line.is_empty())
            .map(|line| line.split('\t').map(|field| field.to_string()).collect())
            .collect()
    }

    fn compare(name: &str, mut produce: impl FnMut(&[String]) -> Option<String>) {
        let rows = rows(name);
        assert!(!rows.is_empty(), "{name} has no rows");
        let mut failures = Vec::new();
        for row in &rows {
            let expected = row.last().unwrap();
            match produce(row) {
                Some(got) if got == *expected => {}
                Some(got) => failures.push(format!("{row:?}: {got:?} vs {expected:?}")),
                None => failures.push(format!("{row:?}: not parsed")),
            }
        }
        assert!(
            failures.is_empty(),
            "{} of {} rows of {name} differ:\n  {}",
            failures.len(),
            rows.len(),
            failures.join("\n  ")
        );
    }

    fn number(field: &str) -> u128 {
        field
            .parse()
            .unwrap_or_else(|error| panic!("{field}: {error}"))
    }

    #[test]
    fn cardinals_match_the_reference() {
        compare("numbers-cardinal.tsv", |row| {
            Some(cardinal(number(&row[0])))
        });
    }

    #[test]
    fn ordinals_match_the_reference() {
        compare("numbers-ordinal.tsv", |row| Some(ordinal(number(&row[0]))));
    }

    #[test]
    fn years_match_the_reference() {
        compare("numbers-year.tsv", |row| Some(year(number(&row[0]))));
    }

    #[test]
    fn pairs_match_the_reference() {
        compare("numbers-pairs.tsv", |row| Some(pairs(number(&row[0]))));
    }

    #[test]
    fn written_numbers_match_the_reference() {
        compare("numbers-text.tsv", |row| Some(number_words(&row[0])));
    }

    #[test]
    fn digit_by_digit_matches_the_reference() {
        compare("numbers-digits.tsv", |row| Some(digits(&row[0], &row[1])));
    }

    #[test]
    fn durations_match_the_reference() {
        compare("numbers-duration.tsv", |row| {
            Some(duration(number(&row[0]), number(&row[1]), number(&row[2])))
        });
    }

    #[test]
    fn decades_match_the_reference() {
        compare("numbers-plural.tsv", |row| {
            Some(plural_of(&cardinal(number(&row[0]))))
        });
    }

    #[test]
    fn fractions_match_the_reference() {
        compare("numbers-fraction.tsv", |row| {
            Some(fraction_words(
                number(&row[0]),
                number(&row[1]),
                row[2] == "1",
            ))
        });
    }

    #[test]
    fn version_parts_match_the_reference() {
        let rows = rows("numbers-version.tsv");
        assert!(!rows.is_empty(), "numbers-version.tsv has no rows");
        let mut failures = Vec::new();
        for row in &rows {
            let part = &row[0];
            if version_part(part) != row[1] {
                failures.push(format!(
                    "{part}: version_part {:?} vs {:?}",
                    version_part(part),
                    row[1]
                ));
            }
            if minor(part) != row[2] {
                failures.push(format!("{part}: minor {:?} vs {:?}", minor(part), row[2]));
            }
        }
        assert!(
            failures.is_empty(),
            "{}\n  {}",
            failures.len(),
            failures.join("\n  ")
        );
    }

    #[test]
    fn short_numbers_match_the_reference() {
        compare("numbers-short.tsv", |row| {
            Some(if short_number(&row[0]) { "1" } else { "0" }.to_string())
        });
    }

    #[test]
    fn address_digits_match_the_reference() {
        compare("numbers-address.tsv", |row| Some(address_digits(&row[0])));
    }

    #[test]
    fn decimal_commas_match_the_reference() {
        compare("numbers-comma.tsv", |row| Some(decimal_comma(&row[0])));
    }
}
