//! The passes that need a digit: money, times, dates, telephone numbers,
//! versions, codes, units and fractions.
//!
//! Each pass is one walk over the text; the reference implementation writes
//! them as regular expressions, and the order they run in is the order below.

use super::consts;
use super::normalizer::Normalizer;
use super::numbers;
use super::scan;
use super::tokens::spelled;

/// A figure in a formula that closes it: `$x = 2$`.
const FORMULA_SIGN: char = '\u{e004}';

fn text_of(chars: &[char], start: usize, end: usize) -> String {
    chars[start..end].iter().collect()
}

/// The words just before `index` in the same clause, lower case.
pub(super) fn before_words_at(chars: &[char], index: usize, count: usize) -> Vec<String> {
    before_words(chars, index, count)
}

fn before_words(chars: &[char], index: usize, count: usize) -> Vec<String> {
    let start = index.saturating_sub(80);
    let slice = &chars[start..index];
    // A clause ends at a full stop, a semicolon or a bracket.
    let mut clause_start = 0;
    let mut position = 0;
    while position < slice.len() {
        let ends = matches!(
            slice[position],
            '!' | '?' | ';' | '\u{2026}' | '(' | ')' | '"'
        ) || (slice[position] == '.'
            && position + 1 < slice.len()
            && scan::is_space(slice[position + 1]));
        if ends {
            clause_start = position + 1;
        }
        position += 1;
    }
    let mut words: Vec<String> = Vec::new();
    let mut index = clause_start;
    while index < slice.len() {
        if scan::is_alpha(slice[index]) {
            let mut end = index;
            while end < slice.len() && scan::is_alpha(slice[end]) {
                end += 1;
            }
            words.push(text_of(slice, index, end).to_lowercase());
            index = end;
        } else {
            index += 1;
        }
    }
    let keep = words.len().saturating_sub(count);
    words.split_off(keep)
}

/// What the words before a figure say it is.
fn identifier(chars: &[char], index: usize) -> Option<&'static str> {
    let words = before_words(chars, index, 4);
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

/// The letter run starting at `index`, lower case.
fn word_at(chars: &[char], index: usize) -> String {
    let width = scan::letter_run(chars, index);
    text_of(chars, index, index + width).to_lowercase()
}

/// Grouped digits: `\d{1,3}(?:,\d{3})+` first, otherwise `\d+`.
fn amount_whole(chars: &[char], index: usize) -> Option<usize> {
    // A grouped run.
    let mut end = index;
    let mut digits = 0;
    while end < chars.len() && scan::is_digit(chars[end]) {
        end += 1;
        digits += 1;
    }
    if digits == 0 {
        return None;
    }
    let plain = end - index;
    if (1..=3).contains(&plain) {
        let mut position = end;
        loop {
            if position + 3 < chars.len()
                && chars[position] == ','
                && scan::is_digit(chars[position + 1])
                && scan::is_digit(chars[position + 2])
                && scan::is_digit(chars[position + 3])
                && (position + 4 == chars.len() || !scan::is_digit(chars[position + 4]))
            {
                position += 4;
            } else {
                break;
            }
        }
        if position > end {
            return Some(position);
        }
    }
    Some(end)
}

impl Normalizer {
    /// The digit passes, in the reference order: formulas, continental
    /// decimals, money, times, dates, addresses, versions, codes, units.
    pub(super) fn figures(&mut self, text: &str) -> String {
        let chars = scan::chars(text);
        let text = scan::substitute(&chars, formula_end);

        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, continental);

        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, comma_after_sign);
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, comma_before_sign);

        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.money(chars, index));
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, range_before_sign);
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.money_after(chars, index));
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, cents);

        // Times of day, lengths of time, ratios.
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, clock_zone);
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, clock_dot);
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.dot_times(chars, index));
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, clock_range);
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.ratio(chars, index));
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.time(chars, index));
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.bare_hour(chars, index));

        // Dates. The notation of the whole text decides whether a day comes first.
        let (day_first, dated) = self.date_style(&text);
        self.day_first = day_first;
        self.dated = dated;
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.iso_date(chars, index));
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.slash_iso_date(chars, index));
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.dot_date(chars, index));
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.slash_date(chars, index));
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.days_of_month(chars, index));
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.month_day(chars, index));
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.day_month(chars, index));

        // Telephone numbers, versions, codes.
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.phone_long(chars, index));
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.phone_short(chars, index));
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.version(chars, index));
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.version_v(chars, index));
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.version_named(chars, index));
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.code(chars, index));
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, slashed);
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.grouped(chars, index));

        // Signs and the figures that are left.
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, minus_before_digit);
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.by_measure(chars, index));
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, times);
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.chat_form(chars, index));
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, decades);
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, ordinal_suffix);
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, resolution);
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, percent);
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.area(chars, index, false));
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.measure(chars, index));
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.mixed_fraction(chars, index));
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.fraction(chars, index));
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.year_range(chars, index));
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, |chars, index| self.number_range(chars, index));
        let chars = scan::chars(&text);
        let text = scan::substitute(&chars, times_x);
        let chars = scan::chars(&text);
        scan::substitute(&chars, power)
    }

    // -- money ------------------------------------------------------------

    fn money_words(
        &self,
        symbol: &str,
        whole: &str,
        fraction: Option<&str>,
        scale: Option<&str>,
    ) -> String {
        let Some((one, many, cent, cents)) = consts::currency(symbol) else {
            return String::new();
        };
        let clean: String = whole.chars().filter(|c| !matches!(c, ',' | ' ')).collect();
        if let Some(scale) = scale {
            let scale = consts::scale_letter(&scale.to_lowercase())
                .unwrap_or_else(|| Box::leak(scale.to_lowercase().into_boxed_str()));
            let written = match fraction {
                Some(fraction) => format!("{clean}.{fraction}"),
                None => clean,
            };
            return format!("{} {scale} {many}", numbers::number_words(&written));
        }
        if let Some(fraction) = fraction
            && (fraction.chars().count() > 2 || cent.is_empty())
        {
            return format!(
                "{} {many}",
                numbers::number_words(&format!("{clean}.{fraction}"))
            );
        }
        // An amount too large for the integer the cardinal is computed from is
        // still read, digit by digit rather than as "zero".
        let Some(amount) = clean.parse::<u128>().ok() else {
            let written = match fraction {
                Some(fraction) => format!("{clean}.{fraction}"),
                None => clean,
            };
            return format!("{} {many}", numbers::number_words(&written));
        };
        let padded = {
            let mut text = fraction.unwrap_or("").to_string();
            while text.chars().count() < 2 {
                text.push('0');
            }
            text
        };
        let change: u128 = if padded.is_empty() {
            0
        } else {
            padded.parse().unwrap_or(0)
        };
        let mut parts: Vec<String> = Vec::new();
        if amount != 0 || change == 0 {
            parts.push(format!(
                "{} {}",
                numbers::cardinal(amount),
                if amount == 1 { one } else { many }
            ));
        }
        if change != 0 && !cent.is_empty() {
            parts.push(format!(
                "{} {}",
                numbers::cardinal(change),
                if change == 1 { cent } else { cents }
            ));
        }
        parts.join(" and ")
    }

    fn money(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        let mut position = index;
        let mut minus = false;
        if chars[position] == '-' {
            if position > 0
                && (scan::is_word_char(chars[position - 1]) || chars[position - 1] == '.')
            {
                return None;
            }
            minus = true;
            position += 1;
            if position < chars.len() && scan::is_space(chars[position]) {
                position += 1;
            }
        }
        let (symbol, width) = currency_at(chars, position)?;
        position += width;
        if position < chars.len() && scan::is_space(chars[position]) {
            position += 1;
        }
        let mut inner = false;
        if position < chars.len() && chars[position] == '-' {
            inner = true;
            position += 1;
        }
        let whole_end = amount_whole(chars, position)?;
        let whole = text_of(chars, position, whole_end);
        position = whole_end;
        let mut fraction = None;
        if position + 1 < chars.len()
            && chars[position] == '.'
            && scan::is_digit(chars[position + 1])
        {
            let mut end = position + 1;
            while end < chars.len() && scan::is_digit(chars[end]) {
                end += 1;
            }
            fraction = Some(text_of(chars, position + 1, end));
            position = end;
        }
        let mut scale = None;
        {
            let mut start = position;
            if start < chars.len() && scan::is_space(chars[start]) {
                start += 1;
            }
            let width = scan::letter_run(chars, start);
            if width > 0 {
                let candidate = text_of(chars, start, start + width);
                let lower = candidate.to_lowercase();
                let known = matches!(
                    lower.as_str(),
                    "thousand" | "million" | "billion" | "trillion" | "bn" | "k" | "m" | "b" | "t"
                );
                let bordered =
                    start + width == chars.len() || !scan::is_alpha(chars[start + width]);
                if known && bordered {
                    scale = Some(Box::leak(lower.into_boxed_str()) as &str);
                    position = start + width;
                }
            }
        }
        let words = self.money_words(&symbol, &whole, fraction.as_deref(), scale);
        if words.is_empty() {
            return None;
        }
        let lead = if minus || inner { " minus " } else { " " };
        Some((position - index, format!("{lead}{words} ")))
    }

    fn money_after(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        let mut position = index;
        let mut minus = false;
        if chars[position] == '-' {
            if position > 0
                && (scan::is_word_char(chars[position - 1]) || chars[position - 1] == '.')
            {
                return None;
            }
            minus = true;
            position += 1;
            if position < chars.len() && scan::is_space(chars[position]) {
                position += 1;
            }
        }
        if position > 0
            && matches!(
                chars[position - 1],
                c if scan::is_word_char(c) || matches!(c, '.' | ',' | '^')
            )
        {
            return None;
        }
        // Grouped thousands, spaced thousands or a plain run.
        let start = position;
        let mut end = position;
        while end < chars.len() && scan::is_digit(chars[end]) {
            end += 1;
        }
        if end == start {
            return None;
        }
        // A spaced group: "750 000".
        loop {
            if end + 3 < chars.len()
                && chars[end] == ' '
                && scan::is_digit(chars[end + 1])
                && scan::is_digit(chars[end + 2])
                && scan::is_digit(chars[end + 3])
                && (end + 4 == chars.len() || !scan::is_digit(chars[end + 4]))
            {
                end += 4;
            } else {
                break;
            }
        }
        let whole = text_of(chars, start, end);
        position = end;
        let mut fraction = None;
        if position + 1 < chars.len()
            && chars[position] == '.'
            && scan::is_digit(chars[position + 1])
        {
            let mut stop = position + 1;
            while stop < chars.len() && scan::is_digit(chars[stop]) {
                stop += 1;
            }
            fraction = Some(text_of(chars, position + 1, stop));
            position = stop;
        }
        if position < chars.len() && scan::is_space(chars[position]) {
            position += 1;
        }
        let (symbol, width) = currency_at(chars, position)?;
        let after = position + width;
        if after < chars.len()
            && (scan::is_word_char(chars[after])
                || currency_char(chars[after])
                || matches!(chars[after], '$'))
        {
            return None;
        }
        let words = self.money_words(&symbol, &whole, fraction.as_deref(), None);
        if words.is_empty() {
            return None;
        }
        let lead = if minus { " minus " } else { " " };
        Some((after - index, format!("{lead}{words} ")))
    }

    // -- times ------------------------------------------------------------

    /// `7:30`, `19:05`, `2:03:45`, each with an optional half of the day.
    fn time(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        if index > 0 && (scan::is_digit(chars[index - 1]) || chars[index - 1] == ':') {
            return None;
        }
        let hour_width = digit_width(chars, index);
        if hour_width == 0 || hour_width > 2 {
            return None;
        }
        let hour_text = text_of(chars, index, index + hour_width);
        let mut position = index + hour_width;
        if position >= chars.len() || chars[position] != ':' {
            return None;
        }
        if position + 2 >= chars.len()
            || !scan::is_digit(chars[position + 1])
            || !scan::is_digit(chars[position + 2])
            || chars[position + 1] > '5'
        {
            return None;
        }
        let minute_text = text_of(chars, position + 1, position + 3);
        position += 3;
        let mut second: Option<u32> = None;
        if position + 3 <= chars.len()
            && chars[position] == ':'
            && position + 3 <= chars.len()
            && scan::is_digit(chars[position + 1])
            && scan::is_digit(chars[position + 2])
            && chars[position + 1] <= '5'
        {
            second = Some(
                text_of(chars, position + 1, position + 3)
                    .parse()
                    .unwrap_or(0),
            );
            position += 3;
        }
        let half_start = position;
        let half = half_day_at(chars, position);
        if let Some((width, _, _)) = half {
            position += width;
        }
        if position < chars.len() && (scan::is_digit(chars[position]) || chars[position] == ':') {
            return None;
        }
        let hour: u32 = hour_text.parse().unwrap_or(0);
        let minute: u32 = minute_text.parse().unwrap_or(0);
        let before = before_words(chars, index, 3);
        let has_half = half.is_some();
        if let Some(second) = second
            && !has_half
            && before.last().map(String::as_str) != Some("at")
        {
            return Some((
                position - index,
                format!(
                    " {} ",
                    numbers::duration(hour as u128, minute as u128, second as u128)
                ),
            ));
        }
        if hour > 24 && second.is_none() && !has_half {
            let after = { word_at(chars, scan::skip_space(chars, position)) };
            let long = before
                .iter()
                .any(|word| consts::has(consts::DURATION_WORDS, word))
                || consts::has(consts::DURATION_WORDS, &after);
            if long {
                return Some((
                    position - index,
                    format!(" {} ", numbers::duration(0, hour as u128, minute as u128)),
                ));
            }
            return Some((
                position - index,
                format!(
                    " {}{}{} ",
                    numbers::cardinal(hour as u128),
                    if minute < 10 { " oh " } else { " " },
                    numbers::cardinal(minute as u128)
                ),
            ));
        }
        if hour > 24 {
            return None;
        }
        let mut words = numbers::cardinal(hour as u128);
        if minute == 0 {
            if has_half {
                // "7 p.m." keeps the bare hour.
            } else if hour == 0 {
                words = "midnight".to_string();
            } else if hour > 12 {
                words.push_str(" hundred");
            } else {
                words.push_str(" o'clock");
            }
        } else {
            words.push_str(if minute < 10 { " oh " } else { " " });
            words.push_str(&numbers::cardinal(minute as u128));
        }
        if let Some(second) = second
            && second != 0
        {
            words.push_str(" and ");
            words.push_str(&numbers::cardinal(second as u128));
            words.push_str(if second == 1 { " second" } else { " seconds" });
        }
        let half_text = match half {
            Some((width, dotted, plain)) => {
                self.half_day(chars, half_start, half_start + width, dotted, plain)
            }
            None => String::new(),
        };
        Some((position - index, format!(" {words} {half_text}")))
    }

    /// `8 p.m.` with no minute: the hour and the letters.
    fn bare_hour(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        if index > 0
            && (scan::is_digit(chars[index - 1]) || matches!(chars[index - 1], '.' | ':' | ','))
        {
            return None;
        }
        let width = digit_width(chars, index);
        if width == 0 || width > 2 {
            return None;
        }
        let hour = text_of(chars, index, index + width);
        let half_start = index + width;
        let (half_width, dotted, plain) = half_day_at(chars, half_start)?;
        let position = half_start + half_width;
        if position < chars.len() && scan::is_alpha(chars[position]) {
            return None;
        }
        let half = self.half_day(chars, half_start, position, dotted, plain);
        Some((
            position - index,
            format!(" {} {half}", numbers::cardinal(hour.parse().unwrap_or(0))),
        ))
    }

    /// The letters of the half of the day, and the full stop that ends the
    /// sentence after them. `start` is where the letters begin, which may be a
    /// space before them.
    fn half_day(
        &self,
        chars: &[char],
        start: usize,
        end: usize,
        dotted: bool,
        plain: bool,
    ) -> String {
        if !(dotted || plain) {
            return String::new();
        }
        let mut at = start;
        while at < chars.len() && scan::is_space(chars[at]) {
            at += 1;
        }
        let letter = chars.get(at).map(|c| c.to_ascii_uppercase()).unwrap_or('P');
        // Whether the stop closes a sentence: a new one follows.
        let following: String = chars[end.min(chars.len())..].iter().collect();
        let following = following.trim_start();
        let first_word: String = following
            .chars()
            .take_while(|c| c.is_ascii_alphabetic() || *c == '\'')
            .collect::<String>()
            .to_lowercase();
        let closed = dotted
            && chars.get(end.wrapping_sub(1)) == Some(&'.')
            && (following.is_empty()
                || (following.chars().next().is_some_and(|c| c.is_uppercase())
                    && consts::has(consts::SENTENCE_STARTERS, &first_word)));
        format!(
            "{}{}{}",
            spelled(&format!("{letter}M")),
            if closed { " ." } else { "" },
            " "
        )
    }

    /// `9.30 to 11.30` where the words before say it is a time of day.
    fn dot_times(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        if index > 0
            && (scan::is_digit(chars[index - 1]) || matches!(chars[index - 1], '.' | ',' | ':'))
        {
            return None;
        }
        let first_width = digit_width(chars, index);
        if first_width == 0 || first_width > 2 {
            return None;
        }
        let first = text_of(chars, index, index + first_width);
        let mut position = index + first_width;
        if position >= chars.len() || chars[position] != '.' {
            return None;
        }
        let minute = text_of(chars, position + 1, (position + 3).min(chars.len()));
        if minute != "00" && minute != "15" && minute != "30" && minute != "45" {
            return None;
        }
        position += 3;
        // The link between the two times.
        let link_start = position;
        if position < chars.len() && scan::is_space(chars[position]) {
            position += 1;
        }
        let link_end = position;
        while position < chars.len() && scan::is_alpha(chars[position]) {
            position += 1;
        }
        let link = text_of(chars, link_end, position).to_lowercase();
        let spaced = if link.is_empty() {
            matches!(chars.get(position), Some('-') | Some('\u{2014}'))
        } else {
            matches!(link.as_str(), "to" | "until" | "till" | "and")
        };
        if !spaced {
            return None;
        }
        if link.is_empty() {
            position += 1;
        }
        if position < chars.len() && scan::is_space(chars[position]) {
            position += 1;
        }
        let second_width = digit_width(chars, position);
        if second_width == 0 || second_width > 2 {
            return None;
        }
        let second_start = position;
        let second = text_of(chars, position, position + second_width);
        let mut after = position + second_width;
        if after >= chars.len() || chars[after] != '.' {
            return None;
        }
        let second_minute = text_of(chars, after + 1, (after + 3).min(chars.len()));
        if second_minute != "00"
            && second_minute != "15"
            && second_minute != "30"
            && second_minute != "45"
        {
            return None;
        }
        after += 3;
        if after < chars.len() && scan::is_digit(chars[after]) {
            return None;
        }
        if after + 1 < chars.len() && chars[after] == '.' && scan::is_digit(chars[after + 1]) {
            return None;
        }
        let following: String = chars[after..].iter().collect();
        let following = following.trim_start();
        let known_unit = self
            .unit_names
            .iter()
            .any(|name| starts_with_ignore_case(following, name));
        let clock = before_words(chars, index, 4)
            .iter()
            .any(|word| consts::has(consts::CLOCK_WORDS, word));
        if known_unit || !clock {
            return None;
        }
        // Rebuild as "H:MM to H:MM" so the clock pass reads both.
        let link_text = text_of(chars, link_start, second_start);
        Some((
            after - index,
            format!("{first}:{minute}{link_text}{second}:{second_minute}"),
        ))
    }

    /// `16:9`, `3:1`: a ratio, unless it is a time of day.
    fn ratio(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        if index > 0
            && (scan::is_digit(chars[index - 1]) || matches!(chars[index - 1], ':' | '.' | ','))
        {
            return None;
        }
        let first_width = digit_width(chars, index);
        if first_width == 0 || first_width > 3 {
            return None;
        }
        let first = text_of(chars, index, index + first_width);
        let position = index + first_width;
        if position >= chars.len() || chars[position] != ':' {
            return None;
        }
        let second_start = position + 1;
        let mut end = second_start;
        while end < chars.len() && (scan::is_digit(chars[end]) || chars[end] == ',') {
            end += 1;
        }
        if end == second_start {
            return None;
        }
        let second = text_of(chars, second_start, end);
        if chars[second_start] == ',' || second.ends_with(',') {
            return None;
        }
        if end < chars.len() && (scan::is_digit(chars[end]) || chars[end] == ':') {
            return None;
        }
        if end + 1 < chars.len()
            && matches!(chars[end], '.' | ',')
            && scan::is_digit(chars[end + 1])
        {
            return None;
        }
        if first.chars().count() <= 2
            && second.chars().count() == 2
            && matches!(second.chars().next(), Some('0'..='5'))
        {
            let following: String = chars[end..].iter().collect();
            let following = following.trim_start();
            let width = following
                .chars()
                .take_while(|c| c.is_ascii_alphabetic())
                .count();
            let after_word = following[..width].to_lowercase();
            let ratio = before_words(chars, index, 3)
                .iter()
                .any(|word| consts::has(consts::RATIO_WORDS, word))
                || consts::has(consts::RATIO_WORDS, &after_word);
            if !ratio {
                return None;
            }
        }
        Some((
            end - index,
            format!(
                " {} to {} ",
                numbers::number_words(&first),
                numbers::number_words(&second)
            ),
        ))
    }

    /// Whether slashed dates in `text` are read day-first, and whether they
    /// carry a year.
    ///
    /// Day-first when some `a/b` has `a > 12` and `b <= 12` and none has
    /// `b > 12` and `a <= 12`; `24/7` is not a date.
    fn date_style(&self, text: &str) -> (bool, bool) {
        let chars = scan::chars(text);
        let mut pairs: Vec<(u32, u32)> = Vec::new();
        let mut index = 0;
        while index < chars.len() {
            if !scan::is_digit(chars[index]) {
                index += 1;
                continue;
            }
            let start = index;
            let width = digit_width(&chars, index);
            if width > 2 {
                index = start + width;
                continue;
            }
            let first: u32 = text_of(&chars, start, start + width).parse().unwrap_or(0);
            let mut position = start + width;
            if position >= chars.len() || chars[position] != '/' {
                index = position;
                continue;
            }
            let second_start = position + 1;
            let second_width = digit_width(&chars, second_start);
            if second_width == 0 || second_width > 2 {
                index = second_start;
                continue;
            }
            let second: u32 = text_of(&chars, second_start, second_start + second_width)
                .parse()
                .unwrap_or(0);
            position = second_start + second_width;
            // An optional year.
            if position < chars.len() && chars[position] == '/' {
                let year_start = position + 1;
                let year_width = digit_width(&chars, year_start);
                if year_width == 4 || year_width == 2 {
                    position = year_start + year_width;
                }
            }
            if position < chars.len() && (scan::is_digit(chars[position]) || chars[position] == '/')
            {
                index = position;
                continue;
            }
            pairs.push((first, second));
            index = position;
        }
        pairs.retain(|pair| *pair != (24, 7));
        let day_first = pairs
            .iter()
            .any(|(first, second)| *first > 12 && *second <= 12)
            && !pairs
                .iter()
                .any(|(first, second)| *second > 12 && *first <= 12);
        let dated = {
            let mut dated = false;
            let mut index = 0;
            while index < chars.len() && !dated {
                if !scan::is_digit(chars[index]) {
                    index += 1;
                    continue;
                }
                let start = index;
                let first_width = digit_width(&chars, index);
                if first_width > 2 {
                    index = start + first_width;
                    continue;
                }
                let mut position = start + first_width;
                if position < chars.len() && chars[position] == '/' {
                    let second_width = digit_width(&chars, position + 1);
                    if (1..=2).contains(&second_width) {
                        position += 1 + second_width;
                        if position < chars.len() && chars[position] == '/' {
                            let year_width = digit_width(&chars, position + 1);
                            dated = year_width == 4 || year_width == 2;
                        }
                    }
                }
                index = start + first_width;
            }
            dated
        };
        (day_first, dated)
    }

    /// `March 21st, 1999` or `21 March 1999`.
    fn date_words(
        &self,
        month: u32,
        day: u32,
        year_text: Option<&str>,
        the: bool,
    ) -> Option<String> {
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return None;
        }
        let name = consts::MONTHS[(month - 1) as usize];
        let mut words = if the {
            format!("the {} of {name}", numbers::ordinal(day as u128))
        } else {
            format!("{name} {}", numbers::ordinal(day as u128))
        };
        if let Some(year_text) = year_text {
            if year_text.chars().count() == 4 {
                words.push(' ');
                words.push_str(&numbers::year(year_text.parse().unwrap_or(0)));
            } else {
                let value: u128 = year_text.parse().unwrap_or(0);
                words.push(' ');
                if value < 10 {
                    words.push_str("oh ");
                }
                words.push_str(&numbers::cardinal(value));
            }
        }
        Some(format!(" {words} "))
    }

    fn iso_date(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        if index > 0 && (scan::is_digit(chars[index - 1]) || chars[index - 1] == '-') {
            return None;
        }
        let year_width = digit_width(chars, index);
        if year_width != 4 {
            return None;
        }
        let mut position = index + 4;
        if position >= chars.len() || chars[position] != '-' {
            return None;
        }
        let month_width = digit_width(chars, position + 1);
        if !(1..=2).contains(&month_width) {
            return None;
        }
        let month: u32 = text_of(chars, position + 1, position + 1 + month_width)
            .parse()
            .unwrap_or(0);
        position += 1 + month_width;
        if position >= chars.len() || chars[position] != '-' {
            return None;
        }
        let day_width = digit_width(chars, position + 1);
        if !(1..=2).contains(&day_width) {
            return None;
        }
        let day: u32 = text_of(chars, position + 1, position + 1 + day_width)
            .parse()
            .unwrap_or(0);
        position += 1 + day_width;
        if position < chars.len() && (scan::is_digit(chars[position]) || chars[position] == '-') {
            return None;
        }
        let year_text = text_of(chars, index, index + 4);
        let words = self.date_words(month, day, Some(&year_text), false)?;
        Some((position - index, words))
    }

    fn slash_iso_date(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        if index > 0 && (scan::is_digit(chars[index - 1]) || chars[index - 1] == '/') {
            return None;
        }
        let year_width = digit_width(chars, index);
        if year_width != 4 {
            return None;
        }
        let mut position = index + 4;
        if position >= chars.len() || chars[position] != '/' {
            return None;
        }
        let month_width = digit_width(chars, position + 1);
        if !(1..=2).contains(&month_width) {
            return None;
        }
        let month: u32 = text_of(chars, position + 1, position + 1 + month_width)
            .parse()
            .unwrap_or(0);
        position += 1 + month_width;
        if position >= chars.len() || chars[position] != '/' {
            return None;
        }
        let day_width = digit_width(chars, position + 1);
        if !(1..=2).contains(&day_width) {
            return None;
        }
        let day: u32 = text_of(chars, position + 1, position + 1 + day_width)
            .parse()
            .unwrap_or(0);
        position += 1 + day_width;
        if position < chars.len() && (scan::is_digit(chars[position]) || chars[position] == '/') {
            return None;
        }
        let year_text = text_of(chars, index, index + 4);
        let words = self.date_words(month, day, Some(&year_text), false)?;
        Some((position - index, words))
    }

    /// `15.11.2026`: dates written with full stops put the day first.
    fn dot_date(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        if index > 0 && (scan::is_digit(chars[index - 1]) || chars[index - 1] == '.') {
            return None;
        }
        let day_width = digit_width(chars, index);
        if !(1..=2).contains(&day_width) {
            return None;
        }
        let mut position = index + day_width;
        if position >= chars.len() || chars[position] != '.' {
            return None;
        }
        let month_width = digit_width(chars, position + 1);
        if !(1..=2).contains(&month_width) {
            return None;
        }
        position += 1 + month_width;
        if position >= chars.len() || chars[position] != '.' {
            return None;
        }
        let year_width = digit_width(chars, position + 1);
        if year_width != 4 {
            return None;
        }
        position += 1 + year_width;
        if position < chars.len() && scan::is_digit(chars[position]) {
            return None;
        }
        if position + 1 < chars.len()
            && chars[position] == '.'
            && scan::is_digit(chars[position + 1])
        {
            return None;
        }
        let mut day: u32 = text_of(chars, index, index + day_width)
            .parse()
            .unwrap_or(0);
        let mut month: u32 = text_of(
            chars,
            index + day_width + 1,
            index + day_width + 1 + month_width,
        )
        .parse()
        .unwrap_or(0);
        if month > 12 && day <= 12 {
            std::mem::swap(&mut day, &mut month);
        }
        let year_text = text_of(chars, position - 4, position);
        let words = self.date_words(month, day, Some(&year_text), false)?;
        Some((position - index, words))
    }

    fn slash_date(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        if index > 0 && (scan::is_digit(chars[index - 1]) || chars[index - 1] == '/') {
            return None;
        }
        let first_width = digit_width(chars, index);
        if !(1..=2).contains(&first_width) {
            return None;
        }
        let mut position = index + first_width;
        if position >= chars.len() || chars[position] != '/' {
            return None;
        }
        let second_width = digit_width(chars, position + 1);
        if !(1..=2).contains(&second_width) {
            return None;
        }
        position += 1 + second_width;
        if position >= chars.len() || chars[position] != '/' {
            return None;
        }
        let year_width = digit_width(chars, position + 1);
        if year_width != 4 && year_width != 2 {
            return None;
        }
        position += 1 + year_width;
        if position < chars.len() && (scan::is_digit(chars[position]) || chars[position] == '/') {
            return None;
        }
        let mut first: u32 = text_of(chars, index, index + first_width)
            .parse()
            .unwrap_or(0);
        let mut second: u32 = text_of(
            chars,
            index + first_width + 1,
            index + first_width + 1 + second_width,
        )
        .parse()
        .unwrap_or(0);
        if (first > 12 && second <= 12) || (self.day_first && second <= 12) {
            std::mem::swap(&mut first, &mut second);
        }
        let year_text = text_of(chars, position - year_width, position);
        let words = self.date_words(first, second, Some(&year_text), false)?;
        Some((position - index, words))
    }

    /// `3-17 November` and `November 3-17`.
    fn days_of_month(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        // The month first.
        if index == 0 || !scan::is_alpha(chars[index - 1]) {
            if let Some((width, month)) = month_at(chars, index) {
                let mut position = index + width;
                if position < chars.len() && chars[position] == '.' {
                    position += 1;
                }
                let gap = scan::skip_space(chars, position);
                if gap > position {
                    position = gap;
                    let first_width = digit_width(chars, position);
                    if (1..=2).contains(&first_width) {
                        let first: u32 = text_of(chars, position, position + first_width)
                            .parse()
                            .unwrap_or(0);
                        position += first_width;
                        position = skip_ordinal(chars, position);
                        let mut link = position;
                        if link < chars.len() && scan::is_space(chars[link]) {
                            link += 1;
                        }
                        if link < chars.len()
                            && matches!(chars[link], '-' | '\u{2014}' | '\u{2013}')
                        {
                            link += 1;
                            if link < chars.len() && scan::is_space(chars[link]) {
                                link += 1;
                            }
                            let second_width = digit_width(chars, link);
                            if (1..=2).contains(&second_width) {
                                let second: u32 = text_of(chars, link, link + second_width)
                                    .parse()
                                    .unwrap_or(0);
                                position = skip_ordinal(chars, link + second_width);
                                // An optional year.
                                let mut year_text: Option<String> = None;
                                let mut after = position;
                                if after < chars.len() && chars[after] == ',' {
                                    after += 1;
                                }
                                if after < chars.len() && scan::is_space(chars[after]) {
                                    after = scan::skip_space(chars, after);
                                    let year_width = digit_width(chars, after);
                                    if year_width == 4 {
                                        year_text = Some(text_of(chars, after, after + 4));
                                        position = after + 4;
                                    }
                                }
                                if position < chars.len() && chars[position] == ':' {
                                    return None;
                                }
                                if !(1..=31).contains(&first) || !(1..=31).contains(&second) {
                                    return None;
                                }
                                let name = consts::MONTHS[(month - 1) as usize];
                                let mut words = format!(
                                    "{name} {} to {}",
                                    numbers::ordinal(first as u128),
                                    numbers::ordinal(second as u128)
                                );
                                if let Some(year_text) = year_text {
                                    words.push(' ');
                                    words.push_str(&numbers::year(year_text.parse().unwrap_or(0)));
                                }
                                return Some((position - index, format!(" {words} ")));
                            }
                        }
                    }
                }
            }
        }
        // The day first.
        if index > 0 && (scan::is_digit(chars[index - 1]) || matches!(chars[index - 1], '-')) {
            return None;
        }
        let first_width = digit_width(chars, index);
        if !(1..=2).contains(&first_width) {
            return None;
        }
        let first: u32 = text_of(chars, index, index + first_width)
            .parse()
            .unwrap_or(0);
        let mut position = skip_ordinal(chars, index + first_width);
        let mut link = position;
        if link < chars.len() && scan::is_space(chars[link]) {
            link += 1;
        }
        if link >= chars.len() || !matches!(chars[link], '-' | '\u{2014}' | '\u{2013}') {
            return None;
        }
        link += 1;
        if link < chars.len() && scan::is_space(chars[link]) {
            link += 1;
        }
        let second_width = digit_width(chars, link);
        if !(1..=2).contains(&second_width) {
            return None;
        }
        let second: u32 = text_of(chars, link, link + second_width)
            .parse()
            .unwrap_or(0);
        position = skip_ordinal(chars, link + second_width);
        let gap = scan::skip_space(chars, position);
        if gap == position {
            return None;
        }
        let (month_width, month) = month_at(chars, gap)?;
        position = gap + month_width;
        if position < chars.len() && scan::is_alpha(chars[position]) {
            return None;
        }
        let mut year_text: Option<String> = None;
        let mut after = position;
        if after < chars.len() && chars[after] == ',' {
            after += 1;
        }
        let space = scan::skip_space(chars, after);
        if space > after {
            let year_width = digit_width(chars, space);
            if year_width == 4 {
                year_text = Some(text_of(chars, space, space + 4));
                position = space + 4;
            }
        }
        if !(1..=31).contains(&first) || !(1..=31).contains(&second) {
            return None;
        }
        let name = consts::MONTHS[(month - 1) as usize];
        let mut words = format!(
            "the {} to the {} of {name}",
            numbers::ordinal(first as u128),
            numbers::ordinal(second as u128)
        );
        if let Some(year_text) = year_text {
            words.push(' ');
            words.push_str(&numbers::year(year_text.parse().unwrap_or(0)));
        }
        Some((position - index, format!(" {words} ")))
    }

    /// `March 21st`, `March 21st, 1999`.
    fn month_day(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        if index > 0 && scan::is_alpha(chars[index - 1]) {
            return None;
        }
        let (width, month) = month_at(chars, index)?;
        let mut position = index + width;
        if position < chars.len() && chars[position] == '.' {
            position += 1;
        }
        let gap = scan::skip_space(chars, position);
        if gap == position {
            return None;
        }
        let day_width = digit_width(chars, gap);
        if !(1..=2).contains(&day_width) {
            return None;
        }
        let day: u32 = text_of(chars, gap, gap + day_width).parse().unwrap_or(0);
        position = skip_ordinal(chars, gap + day_width);
        // An optional year after a comma.
        let mut year_text: Option<String> = None;
        let mut after = position;
        if after < chars.len() && chars[after] == ',' {
            after += 1;
        }
        let space = scan::skip_space(chars, after);
        if space > after {
            let year_width = digit_width(chars, space);
            if year_width == 4 {
                year_text = Some(text_of(chars, space, space + 4));
                position = space + 4;
            }
        }
        if position < chars.len() && (scan::is_digit(chars[position]) || chars[position] == ':') {
            return None;
        }
        let words = self.date_words(month, day, year_text.as_deref(), false)?;
        Some((position - index, words))
    }

    /// `21st March`, `5 Jan. 2026`.
    fn day_month(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        if index > 0
            && (scan::is_digit(chars[index - 1])
                || matches!(chars[index - 1], '.' | ',' | '/' | ':' | '-'))
        {
            return None;
        }
        let day_width = digit_width(chars, index);
        if !(1..=2).contains(&day_width) {
            return None;
        }
        let day: u32 = text_of(chars, index, index + day_width)
            .parse()
            .unwrap_or(0);
        let mut position = skip_ordinal(chars, index + day_width);
        let gap = scan::skip_space(chars, position);
        if gap == position {
            return None;
        }
        let (month_width, month) = month_at(chars, gap)?;
        position = gap + month_width;
        if position < chars.len() && scan::is_alpha(chars[position]) {
            return None;
        }
        // A stop after a short month name: it goes when a small word or a
        // figure follows, and ends the sentence otherwise.
        let mut stop = false;
        if position < chars.len() && chars[position] == '.' {
            let next = scan::skip_space(chars, position + 1);
            if next > position + 1
                && next < chars.len()
                && (chars[next].is_ascii_lowercase() || scan::is_digit(chars[next]))
            {
                stop = true;
                position += 1;
            }
        }
        let mut year_text: Option<String> = None;
        let mut after = position;
        if after < chars.len() && chars[after] == ',' {
            after += 1;
        }
        let space = scan::skip_space(chars, after);
        if space > after {
            let year_width = digit_width(chars, space);
            if year_width == 4 {
                year_text = Some(text_of(chars, space, space + 4));
                position = space + 4;
            }
        }
        let words = self.date_words(month, day, year_text.as_deref(), true)?;
        // Only a full month name keeps the stop that ended it.
        let full_name = consts::MONTHS.contains(&text_of(chars, gap, gap + month_width).as_str());
        let tail = if stop && full_name { ". " } else { "" };
        Some((position - index, format!("{words}{tail}")))
    }

    // -- telephone numbers, versions, codes --------------------------------

    fn phone_long(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        if index > 0 && (scan::is_digit(chars[index - 1]) || chars[index - 1] == '-') {
            return None;
        }
        let mut position = index;
        let mut groups: Vec<String> = Vec::new();
        // An optional country code.
        if chars[position] == '+' {
            position += 1;
        }
        if position < chars.len() && chars[position] == '1' {
            let after = position + 1;
            if after < chars.len() && matches!(chars[after], '-' | '.' | ' ') {
                groups.push("1".to_string());
                position = after + 1;
            }
        }
        // (212) or 212
        let mut core: Vec<String> = Vec::new();
        if position < chars.len() && chars[position] == '(' {
            let width = digit_width(chars, position + 1);
            if width != 3 {
                return None;
            }
            core.push(text_of(chars, position + 1, position + 4));
            position += 4;
            if position >= chars.len() || chars[position] != ')' {
                return None;
            }
            position += 1;
        } else {
            let width = digit_width(chars, position);
            if width != 3 {
                return None;
            }
            core.push(text_of(chars, position, position + 3));
            position += 3;
        }
        if position >= chars.len() || !matches!(chars[position], '-' | '.' | ' ') {
            return None;
        }
        position += 1;
        let width = digit_width(chars, position);
        if width != 3 {
            return None;
        }
        core.push(text_of(chars, position, position + 3));
        position += 3;
        if position >= chars.len() || !matches!(chars[position], '-' | '.' | ' ') {
            return None;
        }
        position += 1;
        let width = digit_width(chars, position);
        if width != 4 {
            return None;
        }
        core.push(text_of(chars, position, position + 4));
        position += 4;
        if position < chars.len() && (scan::is_digit(chars[position]) || chars[position] == '-') {
            return None;
        }
        if !groups.is_empty() {
            groups.extend(core);
        } else {
            groups = core;
        }
        let spoken: Vec<String> = groups
            .iter()
            .map(|group| {
                if group == "800" {
                    "eight hundred".to_string()
                } else {
                    numbers::digits(group, "oh")
                }
            })
            .collect();
        Some((position - index, format!(" {} ", spoken.join(", "))))
    }

    fn phone_short(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        if index > 0
            && (scan::is_word_char(chars[index - 1]) || matches!(chars[index - 1], '.' | ',' | '-'))
        {
            return None;
        }
        let width = digit_width(chars, index);
        if width != 3 {
            return None;
        }
        let mut position = index + 3;
        if position >= chars.len() || chars[position] != '-' {
            return None;
        }
        let second = digit_width(chars, position + 1);
        if second != 4 {
            return None;
        }
        position += 1 + 4;
        if position < chars.len() && (scan::is_word_char(chars[position]) || chars[position] == '-')
        {
            return None;
        }
        let groups = [
            text_of(chars, index, index + 3),
            text_of(chars, index + 4, index + 8),
        ];
        let spoken: Vec<String> = groups
            .iter()
            .map(|group| {
                if group == "800" {
                    "eight hundred".to_string()
                } else {
                    numbers::digits(group, "oh")
                }
            })
            .collect();
        Some((position - index, format!(" {} ", spoken.join(", "))))
    }

    /// `2.3.1`, `v2.3.1`, `2.3.1-4`.
    fn version(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        if index > 0 && (scan::is_word_char(chars[index - 1]) || chars[index - 1] == '.') {
            return None;
        }
        let mut position = index;
        let mut letter = None;
        if matches!(chars[position], 'v' | 'V') {
            letter = Some(chars[position].to_string());
            position += 1;
        }
        let mut parts: Vec<String> = Vec::new();
        let width = digit_width(chars, position);
        if width == 0 {
            return None;
        }
        parts.push(text_of(chars, position, position + width));
        position += width;
        while position + 1 < chars.len()
            && chars[position] == '.'
            && scan::is_digit(chars[position + 1])
        {
            let width = digit_width(chars, position + 1);
            parts.push(text_of(chars, position + 1, position + 1 + width));
            position += 1 + width;
        }
        if parts.len() < 3 {
            return None;
        }
        if position < chars.len() && scan::is_word_char(chars[position]) {
            return None;
        }
        let mut dash = None;
        if position + 1 < chars.len()
            && chars[position] == '-'
            && scan::is_digit(chars[position + 1])
        {
            let width = digit_width(chars, position + 1);
            let after = position + 1 + width;
            let free = after == chars.len()
                || (!scan::is_word_char(chars[after])
                    && !(chars[after] == '.'
                        && after + 1 < chars.len()
                        && scan::is_digit(chars[after + 1])));
            if free {
                dash = Some(text_of(chars, position + 1, after));
                position = after;
            }
        }
        let mut out = String::from(" ");
        if let Some(letter) = &letter {
            out.push_str(&spelled(letter));
            out.push(' ');
        }
        let written: Vec<String> = parts
            .iter()
            .map(|part| numbers::version_part(part))
            .collect();
        out.push_str(&written.join(" point "));
        if let Some(dash) = dash {
            out.push_str(" dash ");
            out.push_str(&numbers::number_words(&dash));
        }
        out.push(' ');
        Some((position - index, out))
    }

    /// `v1.25`: a version with two places after the point.
    fn version_v(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        if index > 0 && (scan::is_word_char(chars[index - 1]) || chars[index - 1] == '.') {
            return None;
        }
        if !matches!(chars[index], 'v' | 'V') {
            return None;
        }
        let width = digit_width(chars, index + 1);
        if width == 0 {
            return None;
        }
        let major: u128 = text_of(chars, index + 1, index + 1 + width)
            .parse()
            .unwrap_or(0);
        let mut position = index + 1 + width;
        if position >= chars.len() || chars[position] != '.' {
            return None;
        }
        let minor_width = digit_width(chars, position + 1);
        if minor_width != 2 && minor_width != 3 {
            return None;
        }
        let minor = text_of(chars, position + 1, position + 1 + minor_width);
        position += 1 + minor_width;
        if position < chars.len()
            && (scan::is_digit(chars[position])
                || scan::is_word_char(chars[position])
                || (chars[position] == '.'
                    && position + 1 < chars.len()
                    && scan::is_digit(chars[position + 1])))
        {
            return None;
        }
        Some((
            position - index,
            format!(
                " {} {} point {} ",
                spelled(&chars[index].to_string()),
                numbers::cardinal(major),
                numbers::minor(&minor)
            ),
        ))
    }

    /// `Python 3.12`, `version 2.10`, with two or three decimals after the stop.
    fn version_named(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        let word = word_at(chars, index);
        if word.is_empty() || !consts::has(consts::VERSIONED, &word) {
            return None;
        }
        if index > 0 && scan::is_word_char(chars[index - 1]) {
            return None;
        }
        let mut position = index + word.chars().count();
        // A stop and then whitespace: "Python 3.12". Without the whitespace
        // the word and the figure are one token ("Python3"), which the glued
        // pass reads.
        let mut gap = position;
        if gap < chars.len() && chars[gap] == '.' {
            gap += 1;
        }
        let spaced = scan::skip_space(chars, gap);
        if spaced == gap {
            return None;
        }
        position = spaced;
        let link_end = {
            let mut at = position;
            while at < chars.len() && scan::is_alpha(chars[at]) {
                at += 1;
            }
            at
        };
        let link = text_of(chars, position, link_end).to_lowercase();
        if matches!(link.as_str(), "from" | "to") {
            let next = scan::skip_space(chars, link_end);
            if next > link_end {
                position = next;
            }
        }
        let width = digit_width(chars, position);
        if width == 0 {
            return None;
        }
        let major: u128 = text_of(chars, position, position + width)
            .parse()
            .unwrap_or(0);
        position += width;
        if position >= chars.len() || chars[position] != '.' {
            return None;
        }
        let minor_width = digit_width(chars, position + 1);
        if minor_width != 2 && minor_width != 3 {
            return None;
        }
        let minor = text_of(chars, position + 1, position + 1 + minor_width);
        position += 1 + minor_width;
        let mut out = format!(
            "{}{} point {}",
            text_of(chars, index, index + word.chars().count()),
            numbers::cardinal(major),
            numbers::minor(&minor)
        );
        // A second version after "to", "or" or "and".
        let mut at = position;
        let space = scan::skip_space(chars, at);
        if space > at {
            let mut link_end = space;
            while link_end < chars.len() && scan::is_alpha(chars[link_end]) {
                link_end += 1;
            }
            let link = text_of(chars, space, link_end).to_lowercase();
            if matches!(link.as_str(), "to" | "or" | "and") {
                let next = scan::skip_space(chars, link_end);
                if next > link_end {
                    let width = digit_width(chars, next);
                    if width > 0 && next + width < chars.len() && chars[next + width] == '.' {
                        let minor_width = digit_width(chars, next + width + 1);
                        if minor_width == 2 || minor_width == 3 {
                            let major2: u128 =
                                text_of(chars, next, next + width).parse().unwrap_or(0);
                            let minor2 =
                                text_of(chars, next + width + 1, next + width + 1 + minor_width);
                            at = next + width + 1 + minor_width;
                            out.push_str(&format!(
                                "{} {} point {}",
                                text_of(chars, space, link_end),
                                numbers::cardinal(major2),
                                numbers::minor(&minor2)
                            ));
                        }
                    }
                }
            }
        }
        if at == position {
            at = position;
        }
        let at = if out.contains(" point ") && at > position {
            at
        } else {
            position
        };
        if at < chars.len() && scan::is_digit(chars[at]) {
            return None;
        }
        if at + 1 < chars.len() && chars[at] == '.' && scan::is_digit(chars[at + 1]) {
            return None;
        }
        // "percent", "million" and "billion" after the figure keep it a figure.
        let following: String = chars[at.min(chars.len())..].iter().collect();
        let following = following.trim_start();
        if following.starts_with('%') {
            return None;
        }
        for word in ["percent", "million", "billion"] {
            if following.starts_with(word) {
                return None;
            }
        }
        out.push(' ');
        Some((at - index, out))
    }

    /// Codes written with hyphens: `AB-4471-Z`, `91-220-0017`, `#A7-4419`.
    fn code(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        if index > 0
            && (scan::is_word_char(chars[index - 1])
                || matches!(chars[index - 1], '.' | ',' | '/' | '-'))
        {
            return None;
        }
        let mut position = index;
        let mut hash = false;
        if chars[position] == '#' {
            hash = true;
            position += 1;
        }
        let mut groups: Vec<String> = Vec::new();
        loop {
            let width = alnum_run(chars, position);
            if width == 0 {
                return None;
            }
            groups.push(text_of(chars, position, position + width));
            position += width;
            if position < chars.len()
                && chars[position] == '-'
                && position + 1 < chars.len()
                && chars[position + 1].is_ascii_alphanumeric()
            {
                position += 1;
                continue;
            }
            break;
        }
        if groups.len() < 2 {
            return None;
        }
        if position < chars.len()
            && (scan::is_word_char(chars[position])
                || (chars[position] == '.'
                    && position + 1 < chars.len()
                    && scan::is_digit(chars[position + 1])))
        {
            return None;
        }
        let spoken = self.code_words(&groups, chars, index)?;
        Some((
            position - index,
            format!("{}{} ", if hash { " number " } else { " " }, spoken),
        ))
    }

    fn code_words(&self, groups: &[String], chars: &[char], index: usize) -> Option<String> {
        let token = groups.join("-");
        if !token.chars().any(|c| c.is_ascii_digit()) {
            return None;
        }
        let kinds: Vec<char> = groups
            .iter()
            .map(|group| {
                if group.chars().all(|c| c.is_ascii_digit()) {
                    'd'
                } else if group.chars().any(|c| c.is_ascii_digit()) {
                    'm'
                } else if group.chars().all(|c| c.is_uppercase()) {
                    'u'
                } else {
                    'l'
                }
            })
            .collect();
        if kinds.iter().all(|kind| *kind == 'd') {
            let two = groups.len() == 2;
            if two {
                let years = groups.iter().all(|g| {
                    g.chars().count() == 4
                        && (1000..=2100).contains(&g.parse::<u128>().unwrap_or(0))
                });
                let leading = groups
                    .iter()
                    .any(|g| g.chars().count() > 1 && g.starts_with('0'));
                let shortest = groups.iter().map(|g| g.chars().count()).min().unwrap_or(0);
                let kind = identifier(chars, index);
                if !(leading
                    || (shortest >= 4 && !years)
                    || matches!(kind, Some("strong") | Some("pin")))
                {
                    return None;
                }
            }
            return Some(digit_groups(groups, "zero"));
        }
        if groups.len() == 2 && kinds[1] == 'd' && matches!(kinds[0], 'u' | 'l') {
            let letters = &groups[0];
            let number = &groups[1];
            if (kinds[0] == 'l' && letters.chars().count() > 1) || self.reads_as_word(letters) {
                return None;
            }
            if numbers::short_number(number) {
                return Some(format!(
                    "{} {}",
                    spelled(letters),
                    numbers::cardinal(number.parse().unwrap_or(0))
                ));
            }
            return Some(format!(
                "{} , {}",
                spelled(letters),
                numbers::digits(number, "zero")
            ));
        }
        if groups.len() == 2
            && kinds[0] == 'd'
            && (kinds[1] == 'l'
                || groups[1].chars().count() == 1
                || (groups[1].chars().next().is_some_and(|c| c.is_ascii_digit())
                    && groups[1].chars().skip(1).all(|c| c.is_ascii_alphabetic())
                    && groups[1]
                        .chars()
                        .filter(|c| c.is_ascii_alphabetic())
                        .count()
                        > 0
                    && groups[1].starts_with(|c: char| c.is_ascii_digit())))
        {
            return None;
        }
        for (kind, group) in kinds.iter().zip(groups) {
            if (*kind == 'l' && group.chars().count() > 2)
                || (*kind == 'm' && is_ordinal_group(group))
            {
                return None;
            }
        }
        if !token.chars().any(|c| c.is_uppercase())
            && (kinds.contains(&'l') || kinds.contains(&'m'))
        {
            return None;
        }
        let mut parts: Vec<String> = Vec::new();
        for (kind, group) in kinds.iter().zip(groups) {
            match kind {
                'd' => parts.push(numbers::digits(group, "zero")),
                'm' => parts.push(alnum(group, "zero")),
                'u' => {
                    if group.chars().count() > 3 && self.is_word(&group.to_lowercase()) {
                        parts.push(group.clone());
                    } else if group.chars().count() <= 5 {
                        parts.push(spelled(group));
                    } else {
                        parts.push(group.clone());
                    }
                }
                _ => {
                    if group.chars().count() > 3 && self.is_word(&group.to_lowercase()) {
                        parts.push(group.clone());
                    } else if group.chars().count() <= 5 {
                        parts.push(spelled(group));
                    } else {
                        parts.push(group.clone());
                    }
                }
            }
        }
        Some(parts.join(" , "))
    }

    /// Letters inside a code that are a word to say, not letters to name.
    pub(super) fn reads_as_word(&self, letters: &str) -> bool {
        let lower = letters.to_lowercase();
        if lower.chars().count() < 3 || !self.is_word(&lower) {
            return false;
        }
        lower.chars().count() > 3
            || ["s", "es", "ed", "ing"]
                .iter()
                .any(|ending| self.is_word(&format!("{lower}{ending}")))
    }

    // -- grouped digits ---------------------------------------------------

    /// Digits written in groups with spaces: a telephone number, a card or
    /// tracking number, or a large number with spaces between the thousands.
    fn grouped(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        if index > 0
            && (scan::is_word_char(chars[index - 1])
                || matches!(chars[index - 1], '.' | ',' | ':' | '/' | '#' | '+' | '-'))
        {
            return None;
        }
        let mut position = index;
        let mut plus = false;
        if chars[position] == '+' {
            plus = true;
            position += 1;
        }
        let mut lead: Option<String> = None;
        if position + 3 <= chars.len()
            && chars[position].is_ascii_uppercase()
            && chars[position + 1].is_ascii_uppercase()
            && chars[position + 2] == ' '
        {
            lead = Some(text_of(chars, position, position + 2));
            position += 3;
        }
        // The core: groups of letters and digits that hold a digit, at least two.
        let mut core: Vec<String> = Vec::new();
        loop {
            let width = alnum_run(chars, position);
            if width == 0 {
                break;
            }
            let group = text_of(chars, position, position + width);
            if !group.chars().any(|c| c.is_ascii_digit()) {
                break;
            }
            core.push(group);
            position += width;
            if position < chars.len() && chars[position] == ' ' && position + 1 < chars.len() {
                // The next group must hold a digit and be alphanumeric.
                let next_width = alnum_run(chars, position + 1);
                if next_width > 0 {
                    let next = text_of(chars, position + 1, position + 1 + next_width);
                    if next.chars().any(|c| c.is_ascii_digit()) {
                        position += 1;
                        continue;
                    }
                }
            }
            break;
        }
        if core.len() < 2 {
            return None;
        }
        let mut trail: Option<String> = None;
        if lead.is_some()
            && position + 3 <= chars.len()
            && chars[position] == ' '
            && chars[position + 1].is_ascii_uppercase()
            && chars[position + 2].is_ascii_uppercase()
            && (position + 3 == chars.len() || !scan::is_word_char(chars[position + 3]))
        {
            trail = Some(text_of(chars, position + 1, position + 3));
            position += 3;
        }
        if position < chars.len() && scan::is_word_char(chars[position]) {
            return None;
        }
        if position + 1 < chars.len()
            && matches!(chars[position], '.' | ',' | ':' | '/' | '-')
            && scan::is_digit(chars[position + 1])
        {
            return None;
        }
        if position + 2 < chars.len()
            && scan::is_space(chars[position])
            && matches!(chars[position + 1], '%' | '\u{00b0}')
        {
            return None;
        }
        let pure = core
            .iter()
            .all(|group| group.chars().all(|c| c.is_ascii_digit()));
        let kind = identifier(chars, index);
        let mut head = String::new();
        let mut tail = String::new();
        if let Some(name) = &lead {
            if consts::has(consts::CAPITAL_WORDS, &name.to_lowercase()) {
                head = format!("{name} ");
                tail = trail.take().map(|t| format!(" {t}")).unwrap_or_default();
                lead = None;
            }
        }
        if pure && !plus && lead.is_none() {
            let following: String = chars[position..].iter().collect();
            let amount = self.counted(chars, position)
                || self
                    .unit_names
                    .iter()
                    .any(|name| starts_with_ignore_case(following.trim_start(), name));
            if kind.is_none()
                && core[0].starts_with(|c: char| c != '0')
                && core[0].chars().count() <= 3
                && core[1..].iter().all(|group| group.chars().count() == 3)
                && (core.last().map(String::as_str) == Some("000") || (amount && core.len() > 2))
            {
                return Some((position - index, format!("{head}{}{tail}", core.join(","))));
            }
            let leading_zero = core[0].chars().count() > 1 && core[0].starts_with('0');
            let long_group = core.len() > 2 && core.iter().any(|group| group.chars().count() > 2);
            if !(kind.is_some() || leading_zero || long_group) {
                return None;
            }
        } else if !pure && lead.is_none() && !plus && kind.is_none() {
            return None;
        }
        let zero = if plus
            || kind == Some("phone")
            || (pure
                && core[0].starts_with('0')
                && core
                    .iter()
                    .map(|group| group.chars().count())
                    .sum::<usize>()
                    >= 10)
        {
            "oh"
        } else {
            "zero"
        };
        let mut spoken = if pure {
            digit_groups(&core, zero)
        } else {
            core.iter()
                .map(|group| {
                    if group.chars().all(|c| c.is_ascii_digit()) {
                        numbers::digits(group, zero)
                    } else {
                        alnum(group, zero)
                    }
                })
                .collect::<Vec<String>>()
                .join(" , ")
        };
        if let Some(name) = lead {
            spoken = format!("{} , {spoken}", spelled(&name));
        }
        if let Some(name) = trail {
            spoken = format!("{spoken} , {}", spelled(&name));
        }
        Some((
            position - index,
            format!("{head}{}{spoken} {tail}", if plus { " plus " } else { " " }),
        ))
    }

    /// True when a plural noun follows a figure: it is an amount, not a
    /// reference.
    pub(super) fn counted(&self, chars: &[char], end: usize) -> bool {
        let start = scan::skip_space(chars, end);
        let width = scan::letter_run(chars, start);
        if width == 0 {
            return false;
        }
        let word = text_of(chars, start, start + width).to_lowercase();
        if ["people", "men", "women", "children", "feet", "miles"].contains(&word.as_str()) {
            return true;
        }
        word.chars().count() > 3
            && word.ends_with('s')
            && !word.ends_with("ss")
            && !consts::has(consts::NOT_COUNTED, &word)
            && self.is_word(&word[..word.len() - 1])
    }

    // -- units and fractions ----------------------------------------------

    fn by_measure(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        // "3 × 4 metres" and "3 x 4 metres" are "three by four metres": the
        // sign is a "by" only between two figures with a measure after them.
        let mut position = index;
        if !matches!(chars[position], 'x' | 'X' | '\u{00d7}') {
            return None;
        }
        if position == 0 {
            return None;
        }
        if scan::is_space(chars[position - 1]) {
            if position < 2 || !scan::is_digit(chars[position - 2]) {
                return None;
            }
        } else if !scan::is_digit(chars[position - 1]) {
            return None;
        }
        position += 1;
        if position < chars.len() && scan::is_space(chars[position]) {
            position += 1;
        }
        let width = digit_width(chars, position);
        if width == 0 {
            return None;
        }
        let mut end = position + width;
        while end < chars.len() && matches!(chars[end], ',' | '.') {
            if end + 1 < chars.len() && scan::is_digit(chars[end + 1]) {
                end += 2;
            } else {
                break;
            }
        }
        let gap = scan::skip_space(chars, end);
        let following: String = chars[gap..].iter().collect();
        let measure = consts::LENGTHS.iter().any(|name| {
            starts_with_ignore_case(&following, name)
                && following
                    .chars()
                    .nth(name.chars().count())
                    .map(|c| !c.is_ascii_alphabetic())
                    .unwrap_or(true)
        });
        if !measure {
            return None;
        }
        // Only the sign itself is replaced: the figure after it is read by the
        // digit passes, and the space between them stays.
        Some((1, " by ".to_string()))
    }

    /// `120 m²`, `3 m³` (superscripts, read before they become words) and
    /// `120 m2`, `3 m3` (the plain form, read with the other figures).
    pub(super) fn area(
        &self,
        chars: &[char],
        index: usize,
        superscript: bool,
    ) -> Option<(usize, String)> {
        if index > 0 && (scan::is_digit(chars[index - 1]) || chars[index - 1] == '.') {
            return None;
        }
        let mut position = index;
        let width = digit_width(chars, position);
        if width == 0 {
            return None;
        }
        position += width;
        while position < chars.len() && matches!(chars[position], ',' | '.') {
            if position + 1 < chars.len() && scan::is_digit(chars[position + 1]) {
                position += 2;
            } else {
                break;
            }
        }
        let value = text_of(chars, index, position);
        let gap = scan::skip_space(chars, position);
        // Longest first, so "mi" is not read as "m".
        let units: [&str; 8] = ["km", "cm", "mm", "in", "mi", "ft", "yd", "m"];
        let mut found: Option<(&str, usize)> = None;
        for unit in units {
            if starts_with(chars, gap, unit) {
                let after = gap + unit.chars().count();
                if after < chars.len() && chars[after].is_ascii_alphabetic() {
                    continue;
                }
                found = Some((unit, after));
                break;
            }
        }
        let (unit, after) = found?;
        let kind = if superscript {
            let mark = *chars.get(after)?;
            if mark != '\u{00b2}' && mark != '\u{00b3}' {
                return None;
            }
            if mark == '\u{00b2}' {
                "square"
            } else {
                "cubic"
            }
        } else {
            let width = digit_width(chars, after);
            if width != 1 || !matches!(chars[after], '2' | '3') {
                return None;
            }
            if chars[after] == '2' {
                "square"
            } else {
                "cubic"
            }
        };
        if after + 1 < chars.len() && scan::is_word_char(chars[after + 1]) {
            return None;
        }
        let (one, many) = if unit == "in" {
            ("inch", "inches")
        } else {
            self.exact_units
                .get(unit)
                .or_else(|| self.units.get(unit))
                .copied()
                .unwrap_or(("", ""))
        };
        let value = numbers::decimal_comma(&value);
        let unit_word = if value == "1" || value == "1.0" {
            one
        } else {
            many
        };
        Some((
            after + 1 - index,
            format!(" {} {kind} {unit_word} ", numbers::number_words(&value)),
        ))
    }

    /// `2.5 kg`, `3-5 kg`, `10 m.`
    fn measure(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        if index > 0 && (scan::is_digit(chars[index - 1]) || chars[index - 1] == '.') {
            return None;
        }
        let width = digit_width(chars, index);
        if width == 0 {
            return None;
        }
        let mut position = index + width;
        while position < chars.len() && matches!(chars[position], ',' | '.') {
            if position + 1 < chars.len() && scan::is_digit(chars[position + 1]) {
                position += 2;
            } else {
                break;
            }
        }
        let value = text_of(chars, index, position);
        // An upper bound of a range.
        let mut upper: Option<String> = None;
        if position < chars.len() && matches!(chars[position], '-' | '\u{2013}') {
            let start = position + 1;
            let width = digit_width(chars, start);
            if width > 0 {
                let mut end = start + width;
                while end < chars.len() && matches!(chars[end], ',' | '.') {
                    if end + 1 < chars.len() && scan::is_digit(chars[end + 1]) {
                        end += 2;
                    } else {
                        break;
                    }
                }
                upper = Some(text_of(chars, start, end));
                position = end;
            }
        }
        let gap = scan::skip_space(chars, position);
        // The longest unit name, regardless of case.
        let mut found: Option<(&'static str, usize)> = None;
        let mut length = 0;
        for name in &self.unit_names {
            if name.chars().count() >= length && starts_with_ignore_case_at(chars, gap, name) {
                found = Some((name, gap + name.chars().count()));
                length = name.chars().count();
            }
        }
        let (name, after) = found?;
        if after < chars.len() && chars[after].is_ascii_alphabetic() {
            return None;
        }
        let written = text_of(chars, gap, after);
        let names = self
            .exact_units
            .get(written.as_str())
            .or_else(|| self.units.get(written.to_lowercase().as_str()))
            .copied();
        let (one, many) = names?;
        if name.chars().count() == 1
            && after < chars.len()
            && matches!(chars[after], '-' | '\'' | '/')
        {
            return None;
        }
        // A stop after the unit goes when a small word follows.
        let mut end = after;
        if end < chars.len() && chars[end] == '.' {
            let next = scan::skip_space(chars, end + 1);
            if next > end + 1 && next < chars.len() && chars[next].is_ascii_lowercase() {
                end += 1;
            }
        }
        let value = numbers::decimal_comma(&value);
        if let Some(upper) = upper {
            let upper = numbers::decimal_comma(&upper);
            return Some((
                end - index,
                format!(
                    " {} to {} {many} ",
                    numbers::number_words(&value),
                    numbers::number_words(&upper)
                ),
            ));
        }
        let word = if value == "1" || value == "1.0" {
            one
        } else {
            many
        };
        Some((
            end - index,
            format!(" {} {word} ", numbers::number_words(&value)),
        ))
    }

    /// `2 1/2`: two and a half.
    fn mixed_fraction(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        if index > 0
            && (scan::is_digit(chars[index - 1]) || matches!(chars[index - 1], '/' | '.' | ','))
        {
            return None;
        }
        let width = digit_width(chars, index);
        if width == 0 {
            return None;
        }
        let whole = text_of(chars, index, index + width);
        let mut position = index + width;
        if position >= chars.len() || chars[position] != ' ' {
            return None;
        }
        position += 1;
        let top_width = digit_width(chars, position);
        if top_width == 0 {
            return None;
        }
        let top: u128 = text_of(chars, position, position + top_width)
            .parse()
            .unwrap_or(0);
        position += top_width;
        if position >= chars.len() || chars[position] != '/' {
            return None;
        }
        let bottom_width = digit_width(chars, position + 1);
        if bottom_width == 0 || bottom_width > 2 {
            return None;
        }
        let bottom: u128 = text_of(chars, position + 1, position + 1 + bottom_width)
            .parse()
            .unwrap_or(0);
        if !matches!(bottom, 2 | 3 | 4 | 5 | 6 | 8 | 10 | 16) {
            return None;
        }
        position += 1 + bottom_width;
        if position < chars.len() && (scan::is_digit(chars[position]) || chars[position] == '/') {
            return None;
        }
        if position + 1 < chars.len()
            && chars[position] == '.'
            && scan::is_digit(chars[position + 1])
        {
            return None;
        }
        if !(top != 0 && top < bottom) {
            return None;
        }
        Some((
            position - index,
            format!(
                " {} and {} ",
                numbers::number_words(&whole),
                numbers::fraction_words(top, bottom, true)
            ),
        ))
    }

    fn fraction(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        if index > 0 && (scan::is_digit(chars[index - 1]) || matches!(chars[index - 1], '/' | '.'))
        {
            return None;
        }
        let top_width = digit_width(chars, index);
        if top_width == 0 {
            return None;
        }
        let mut position = index + top_width;
        if position >= chars.len() || chars[position] != '/' {
            return None;
        }
        let bottom_width = digit_width(chars, position + 1);
        if bottom_width == 0 {
            return None;
        }
        position += 1 + bottom_width;
        if position < chars.len() && (scan::is_digit(chars[position]) || chars[position] == '/') {
            return None;
        }
        if position + 1 < chars.len()
            && chars[position] == '.'
            && scan::is_digit(chars[position + 1])
        {
            return None;
        }
        let top_text = text_of(chars, index, index + top_width);
        let bottom_text = text_of(
            chars,
            index + top_width + 1,
            index + top_width + 1 + bottom_width,
        );
        if let Some(spoken) = self.short_date(chars, index, &top_text, &bottom_text) {
            return Some((position - index, spoken));
        }
        let top: u128 = top_text.parse().unwrap_or(0);
        let bottom: u128 = bottom_text.parse().unwrap_or(0);
        if (top, bottom) == (24, 7) || top == bottom {
            return Some((
                position - index,
                format!(" {} {} ", numbers::cardinal(top), numbers::cardinal(bottom)),
            ));
        }
        if !(top > 0 && top < 100) || !(bottom > 1 && bottom <= 100) {
            return Some((
                position - index,
                format!(
                    " {} over {} ",
                    numbers::cardinal(top),
                    numbers::cardinal(bottom)
                ),
            ));
        }
        Some((
            position - index,
            format!(" {} ", numbers::fraction_words(top, bottom, false)),
        ))
    }

    /// `14/03`, `12/10` as a day of the year, or `None` when it is a fraction.
    fn short_date(
        &self,
        chars: &[char],
        index: usize,
        first_text: &str,
        second_text: &str,
    ) -> Option<String> {
        if first_text.chars().count() > 2 || second_text.chars().count() > 2 {
            return None;
        }
        let first: u32 = first_text.parse().ok()?;
        let second: u32 = second_text.parse().ok()?;
        let before = before_words(chars, index, 4);
        if (1..=12).contains(&first)
            && (20..=49).contains(&second)
            && before.iter().any(|w| w == "card")
        {
            return Some(format!(
                " {} {} ",
                consts::MONTHS[(first - 1) as usize],
                numbers::year(2000 + second as u128)
            ));
        }
        let last = before.last().cloned().unwrap_or_default();
        let classic = first < second && consts::CLASSIC_FRACTIONS.contains(&(second as u128));
        let zero = (first_text.chars().count() == 2 && first_text.starts_with('0'))
            || (second_text.chars().count() == 2 && second_text.starts_with('0'));
        let day_first_shape =
            first > 12 && first <= 31 && second <= 12 && (first, second) != (24, 7);
        if !(zero
            || day_first_shape
            || (consts::has(consts::DATE_BEFORE, &last) && (!classic || last == "on"))
            || (self.dated && !classic && first != second))
        {
            return None;
        }
        let (first, second) = if first > 12 || (self.day_first && second <= 12) {
            (second, first)
        } else {
            (first, second)
        };
        self.date_words(first, second, None, false)
    }

    fn year_range(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        if index > 0
            && (scan::is_word_char(chars[index - 1]) || matches!(chars[index - 1], '.' | ',' | '-'))
        {
            return None;
        }
        let width = digit_width(chars, index);
        if width != 4 {
            return None;
        }
        let mut position = index + 4;
        if position >= chars.len() || !matches!(chars[position], '-' | '\u{2013}') {
            return None;
        }
        let second_width = digit_width(chars, position + 1);
        if second_width != 4 {
            return None;
        }
        position += 1 + 4;
        if position < chars.len()
            && (scan::is_word_char(chars[position]) || matches!(chars[position], '-' | '.' | ','))
        {
            return None;
        }
        Some((
            position - index,
            format!(
                " {} to {} ",
                numbers::year(text_of(chars, index, index + 4).parse().unwrap_or(0)),
                numbers::year(text_of(chars, index + 5, index + 9).parse().unwrap_or(0))
            ),
        ))
    }

    fn number_range(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        if index > 0
            && (scan::is_word_char(chars[index - 1]) || matches!(chars[index - 1], '.' | ',' | '-'))
        {
            return None;
        }
        let width = digit_width(chars, index);
        if width == 0 {
            return None;
        }
        let mut position = index + width;
        if position >= chars.len() || !matches!(chars[position], '-' | '\u{2013}') {
            return None;
        }
        let second_width = digit_width(chars, position + 1);
        if second_width == 0 {
            return None;
        }
        position += 1 + second_width;
        if position < chars.len() && (scan::is_word_char(chars[position]) || chars[position] == '-')
        {
            return None;
        }
        if position + 1 < chars.len()
            && matches!(chars[position], '.' | ',')
            && scan::is_digit(chars[position + 1])
        {
            return None;
        }
        Some((
            position - index,
            format!(
                " {} to {} ",
                numbers::number_words(&text_of(chars, index, index + width)),
                numbers::number_words(&text_of(
                    chars,
                    index + width + 1,
                    index + width + 1 + second_width
                ))
            ),
        ))
    }

    /// Chat spellings that contain a digit or a slash: gr8, b4, 2day.
    fn chat_form(&self, chars: &[char], index: usize) -> Option<(usize, String)> {
        if index > 0
            && (scan::is_word_char(chars[index - 1]) || matches!(chars[index - 1], '/' | '\''))
        {
            return None;
        }
        let mut end = index;
        while end < chars.len() && (chars[end].is_ascii_alphanumeric() || chars[end] == '/') {
            end += 1;
        }
        if end == index {
            return None;
        }
        let word = text_of(chars, index, end);
        if !word.chars().any(|c| c.is_ascii_digit() || c == '/') {
            return None;
        }
        if end < chars.len()
            && (scan::is_word_char(chars[end]) || chars[end] == '/' || chars[end] == '\'')
        {
            return None;
        }
        let said = self.chat.get(word.to_lowercase().as_str())?;
        if *said == "-" {
            return Some((end - index, " ".to_string()));
        }
        let spoken: Vec<String> = said
            .split(' ')
            .filter(|part| !part.is_empty())
            .map(|part| match part.strip_prefix('*') {
                Some(letters) => spelled(letters),
                None => part.to_string(),
            })
            .collect();
        Some((end - index, format!(" {} ", spoken.join(" "))))
    }
}

// -- free helpers ---------------------------------------------------------

fn digit_width(chars: &[char], index: usize) -> usize {
    let mut end = index;
    while end < chars.len() && scan::is_digit(chars[end]) {
        end += 1;
    }
    end - index
}

fn alnum_run(chars: &[char], index: usize) -> usize {
    let mut end = index;
    while end < chars.len() && chars[end].is_ascii_alphanumeric() {
        end += 1;
    }
    end - index
}

fn skip_ordinal(chars: &[char], index: usize) -> usize {
    for suffix in ["st", "nd", "rd", "th"] {
        if scan::starts_with(chars, index, suffix) {
            return index + 2;
        }
    }
    index
}

fn is_ordinal_group(group: &str) -> bool {
    let lower = group.to_lowercase();
    for suffix in ["st", "nd", "rd", "th"] {
        if let Some(stem) = lower.strip_suffix(suffix) {
            if !stem.is_empty() && stem.chars().all(|c| c.is_ascii_digit()) {
                return true;
            }
        }
    }
    false
}

fn currency_char(character: char) -> bool {
    matches!(
        character,
        '$' | '\u{00a3}' | '\u{20ac}' | '\u{00a5}' | '\u{20b9}'
    )
}

fn currency_at(chars: &[char], index: usize) -> Option<(String, usize)> {
    if index >= chars.len() {
        return None;
    }
    if currency_char(chars[index]) {
        return Some((chars[index].to_string(), 1));
    }
    for code in consts::CURRENCY_CODES {
        let width = code.chars().count();
        if starts_with_ignore_case_at(chars, index, code) {
            let before_ok = index == 0 || !chars[index - 1].is_ascii_alphabetic();
            let after_ok =
                index + width == chars.len() || !chars[index + width].is_ascii_alphabetic();
            if before_ok && after_ok {
                return Some((code.to_string(), width));
            }
        }
    }
    None
}

fn starts_with_ignore_case_at(chars: &[char], index: usize, text: &str) -> bool {
    text.chars().enumerate().all(|(offset, character)| {
        chars
            .get(index + offset)
            .is_some_and(|next| next.eq_ignore_ascii_case(&character))
    })
}

fn starts_with_ignore_case(text: &str, prefix: &str) -> bool {
    let mut chars = text.chars();
    prefix.chars().all(|character| {
        chars
            .next()
            .is_some_and(|next| next.eq_ignore_ascii_case(&character))
    })
}

fn starts_with(chars: &[char], index: usize, text: &str) -> bool {
    scan::starts_with(chars, index, text)
}

/// A month name at `index`, longest first: `(width, number)`.
fn month_at(chars: &[char], index: usize) -> Option<(usize, u32)> {
    for name in consts::MONTH_NAMES {
        if starts_with_ignore_case_at(chars, index, name) {
            let after = index + name.chars().count();
            if after < chars.len() && chars[after].is_ascii_alphabetic() {
                continue;
            }
            return consts::month_number(name).map(|month| (name.chars().count(), month as u32));
        }
    }
    None
}

/// `\d{1,2}:[0-5]\d` with an optional half of the day: `(width, dotted, plain)`.
fn half_day_at(chars: &[char], index: usize) -> Option<(usize, bool, bool)> {
    for offset in [0usize, 1usize] {
        if offset == 1 {
            if index >= chars.len() || !scan::is_space(chars[index]) {
                continue;
            }
            if index + 1 >= chars.len() || !matches!(chars[index + 1], 'a' | 'A' | 'p' | 'P') {
                continue;
            }
        } else if index >= chars.len() || !matches!(chars[index], 'a' | 'A' | 'p' | 'P') {
            continue;
        }
        let letter = index + offset;
        // "p.m." and "p.m"
        if letter + 2 < chars.len() && chars[letter + 1] == '.' {
            if matches!(chars[letter + 2], 'm' | 'M') {
                let mut end = letter + 3;
                if end < chars.len() && chars[end] == '.' {
                    end += 1;
                }
                return Some((end - index, true, false));
            }
            continue;
        }
        // "pm"
        if letter + 1 < chars.len() && matches!(chars[letter + 1], 'm' | 'M') {
            let end = letter + 2;
            let bordered = end == chars.len() || !scan::is_alpha(chars[end]);
            if bordered {
                return Some((end - index, false, true));
            }
        }
    }
    None
}

fn digit_groups(groups: &[String], zero: &str) -> String {
    if groups
        .iter()
        .all(|group| numbers::short_number(group) && group.chars().count() <= 2)
    {
        return groups
            .iter()
            .map(|group| numbers::cardinal(group.parse().unwrap_or(0)))
            .collect::<Vec<String>>()
            .join(" , ");
    }
    groups
        .iter()
        .map(|group| numbers::digits(group, zero))
        .collect::<Vec<String>>()
        .join(" , ")
}

/// A group that mixes letters and digits: the letters are named, the digits
/// read one by one.
fn alnum(group: &str, zero: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut run = String::new();
    let mut digits = false;
    for character in group.chars() {
        let is_digit = character.is_ascii_digit();
        if is_digit != digits && !run.is_empty() {
            parts.push(if digits {
                numbers::digits(&run, zero)
            } else {
                spelled(&run)
            });
            run.clear();
        }
        digits = is_digit;
        run.push(character);
    }
    if !run.is_empty() {
        parts.push(if digits {
            numbers::digits(&run, zero)
        } else {
            spelled(&run)
        });
    }
    parts.join(" ")
}

// The passes that stand alone, so the closure stays small.

fn formula_end(chars: &[char], index: usize) -> Option<(usize, String)> {
    if chars[index] != '$' {
        return None;
    }
    let next = *chars.get(index + 1)?;
    let kind = if next.is_whitespace() {
        3
    } else if scan::is_digit(next) {
        2
    } else if matches!(next, '$' | '.' | ',' | ';' | ':' | '!' | '?' | ')') {
        return None;
    } else {
        1
    };
    let mut end = index + 1;
    while end < chars.len() && chars[end] != '$' && chars[end] != '\n' && end - index <= 82 {
        end += 1;
    }
    if end >= chars.len() || chars[end] != '$' || end - index > 83 {
        return None;
    }
    // The sign before the closing mark must be a figure.
    let closes = scan::is_digit(chars[end - 1])
        || (end >= index + 3 && chars[end - 1] == ' ' && scan::is_digit(chars[end - 2]));
    if !closes {
        return None;
    }
    let content = text_of(chars, index + 1, end);
    let has_sign = content.chars().any(|c| {
        matches!(
            c,
            '=' | '^' | '_' | '\\' | '{' | '}' | '+' | '*' | '/' | '<' | '>'
        )
    });
    let ok = match kind {
        1 => true,
        2 | 3 => has_sign,
        _ => false,
    };
    if !ok {
        return None;
    }
    let mut replacement = content;
    replacement.push(FORMULA_SIGN);
    Some((end + 1 - index, replacement))
}

/// `1.299,50` as `1,299.50`.
fn continental(chars: &[char], index: usize) -> Option<(usize, String)> {
    if index > 0 && (scan::is_word_char(chars[index - 1]) || matches!(chars[index - 1], '.' | ','))
    {
        return None;
    }
    if !matches!(chars[index], '1'..='9') {
        return None;
    }
    let mut position = index;
    let mut digits = 0;
    while position < chars.len() && scan::is_digit(chars[position]) {
        position += 1;
        digits += 1;
    }
    if digits > 3 || position >= chars.len() || chars[position] != '.' {
        return None;
    }
    let mut groups: Vec<String> = vec![text_of(chars, index, position)];
    while position + 3 < chars.len()
        && chars[position] == '.'
        && scan::is_digit(chars[position + 1])
        && scan::is_digit(chars[position + 2])
        && scan::is_digit(chars[position + 3])
    {
        groups.push(text_of(chars, position + 1, position + 4));
        position += 4;
    }
    if groups.len() < 2 || position >= chars.len() || chars[position] != ',' {
        return None;
    }
    let fraction_width = digit_width(chars, position + 1);
    if !(1..=2).contains(&fraction_width) {
        return None;
    }
    let after = position + 1 + fraction_width;
    if after < chars.len() && (scan::is_digit(chars[after]) || matches!(chars[after], '.' | ','))
        || (after + 1 < chars.len()
            && matches!(chars[after], '.' | ',')
            && scan::is_digit(chars[after + 1]))
    {
        return None;
    }
    if groups.len() == 4
        && groups.iter().all(|group| {
            group
                .parse::<u32>()
                .map(|value| value <= 255)
                .unwrap_or(false)
        })
    {
        return None;
    }
    Some((
        after - index,
        format!(
            "{}.{}",
            groups.join(","),
            text_of(chars, position + 1, after)
        ),
    ))
}

fn comma_after_sign(chars: &[char], index: usize) -> Option<(usize, String)> {
    if index > 0 && (scan::is_word_char(chars[index - 1]) || matches!(chars[index - 1], '.' | ','))
    {
        return None;
    }
    let (_, mut position) = currency_at(chars, index)?;
    if position < chars.len() && scan::is_space(chars[position]) {
        position += 1;
    }
    if position < chars.len() && chars[position] == '-' {
        position += 1;
    }
    let width = digit_width(chars, position);
    if width == 0 {
        return None;
    }
    position += width;
    if position >= chars.len() || chars[position] != ',' {
        return None;
    }
    let fraction_width = digit_width(chars, position + 1);
    if !(1..=2).contains(&fraction_width) {
        return None;
    }
    let after = position + 1 + fraction_width;
    if after < chars.len() && scan::is_digit(chars[after]) {
        return None;
    }
    if after + 1 < chars.len()
        && matches!(chars[after], '.' | ',')
        && scan::is_digit(chars[after + 1])
    {
        return None;
    }
    Some((
        after - index,
        format!(
            "{}.{}",
            text_of(chars, index, position),
            text_of(chars, position + 1, after)
        ),
    ))
}

fn comma_before_sign(chars: &[char], index: usize) -> Option<(usize, String)> {
    if index > 0 && (scan::is_word_char(chars[index - 1]) || matches!(chars[index - 1], '.' | ','))
    {
        return None;
    }
    let width = digit_width(chars, index);
    if width == 0 {
        return None;
    }
    let position = index + width;
    if position >= chars.len() || chars[position] != ',' {
        return None;
    }
    let fraction_width = digit_width(chars, position + 1);
    if !(1..=2).contains(&fraction_width) {
        return None;
    }
    let after = position + 1 + fraction_width;
    let gap = scan::skip_space(chars, after);
    let percent = gap < chars.len() && chars[gap] == '%';
    let sign = gap < chars.len() && currency_char(chars[gap]);
    let code = consts::CURRENCY_CODES.iter().any(|code| {
        starts_with_ignore_case_at(chars, gap, code) && {
            let end = gap + code.chars().count();
            end == chars.len() || !chars[end].is_ascii_alphabetic()
        }
    });
    if !(percent || sign || code) {
        return None;
    }
    Some((
        after - index,
        format!(
            "{}.{}",
            text_of(chars, index, position),
            text_of(chars, position + 1, after)
        ),
    ))
}

/// `5-10 €`: the sign after the range says it is money.
fn range_before_sign(chars: &[char], index: usize) -> Option<(usize, String)> {
    if index > 0
        && (scan::is_word_char(chars[index - 1]) || matches!(chars[index - 1], '.' | ',' | '-'))
    {
        return None;
    }
    let mut position = index;
    let mut digits = 0;
    while position < chars.len()
        && (scan::is_digit(chars[position]) || matches!(chars[position], ',' | '.'))
    {
        if scan::is_digit(chars[position]) {
            digits += 1;
        }
        position += 1;
    }
    if digits == 0 || position >= chars.len() || chars[position] != '-' {
        return None;
    }
    let second_digits = {
        let mut at = position + 1;
        let mut count = 0;
        while at < chars.len() && (scan::is_digit(chars[at]) || matches!(chars[at], ',' | '.')) {
            if scan::is_digit(chars[at]) {
                count += 1;
            }
            at += 1;
        }
        count
    };
    if second_digits == 0 {
        return None;
    }
    let after = position + 1 + {
        let mut at = position + 1;
        while at < chars.len() && (scan::is_digit(chars[at]) || matches!(chars[at], ',' | '.')) {
            at += 1;
        }
        at - position - 1
    };
    let gap = scan::skip_space(chars, after);
    let sign = gap < chars.len()
        && (currency_char(chars[gap])
            || consts::CURRENCY_CODES.iter().any(|code| {
                starts_with_ignore_case_at(chars, gap, code) && {
                    let end = gap + code.chars().count();
                    end == chars.len() || !chars[end].is_ascii_alphabetic()
                }
            }));
    if !sign {
        return None;
    }
    Some((
        position - index,
        format!("{} to ", text_of(chars, index, position)),
    ))
}

fn cents(chars: &[char], index: usize) -> Option<(usize, String)> {
    if index > 0 && (scan::is_digit(chars[index - 1]) || chars[index - 1] == '.') {
        return None;
    }
    let mut position = index;
    let mut digits = 0;
    while position < chars.len()
        && (scan::is_digit(chars[position]) || matches!(chars[position], ',' | '.'))
    {
        if scan::is_digit(chars[position]) {
            digits += 1;
        }
        position += 1;
    }
    if digits == 0 {
        return None;
    }
    let gap = scan::skip_space(chars, position);
    if gap >= chars.len() || chars[gap] != '\u{00a2}' {
        return None;
    }
    let value = text_of(chars, index, position);
    Some((
        gap + 1 - index,
        format!(
            " {} {} ",
            numbers::number_words(&value),
            if value == "1" { "cent" } else { "cents" }
        ),
    ))
}

fn clock_zone(chars: &[char], index: usize) -> Option<(usize, String)> {
    // A time, then a zone written as letters.
    let hour_width = digit_width(chars, index);
    if !(1..=2).contains(&hour_width) {
        return None;
    }
    let mut position = index + hour_width;
    if position < chars.len() && scan::is_space(chars[position]) {
        position += 1;
    }
    let mut has_minutes = false;
    if position < chars.len() && chars[position] == ':' {
        let width = digit_width(chars, position + 1);
        if width == 2 {
            has_minutes = true;
            position += 1 + 2;
        }
    }
    if let Some((width, _, _)) = half_day_at(chars, position) {
        position += width;
        has_minutes = true;
    }
    if !has_minutes {
        return None;
    }
    let gap = scan::skip_space(chars, position);
    if gap == position {
        return None;
    }
    for zone in consts::ZONES {
        if starts_with(chars, gap, zone) {
            let after = gap + zone.chars().count();
            if after < chars.len() && scan::is_word_char(chars[after]) {
                continue;
            }
            return Some((
                after - index,
                format!("{} {}", text_of(chars, index, position), spelled(zone)),
            ));
        }
    }
    None
}

/// `7.30 pm` is a time with a point instead of a colon.
fn clock_dot(chars: &[char], index: usize) -> Option<(usize, String)> {
    if index > 0
        && (scan::is_digit(chars[index - 1]) || matches!(chars[index - 1], '.' | ',' | ':'))
    {
        return None;
    }
    let hour_width = digit_width(chars, index);
    if !(1..=2).contains(&hour_width) {
        return None;
    }
    let position = index + hour_width;
    if position >= chars.len() || chars[position] != '.' {
        return None;
    }
    let minute_width = digit_width(chars, position + 1);
    if minute_width != 2 || chars[position + 1] > '5' {
        return None;
    }
    let after = position + 1 + 2;
    let half = half_day_at(chars, after)?;
    // Both "pm" and "p.m." are a time of day.
    if half.0 == 0 || (!half.1 && !half.2) {
        return None;
    }
    Some((
        after - index,
        format!(
            "{}:{}",
            text_of(chars, index, index + hour_width),
            text_of(chars, position + 1, after)
        ),
    ))
}

fn clock_range(chars: &[char], index: usize) -> Option<(usize, String)> {
    // A time, then a dash, then another time.
    let hour_width = digit_width(chars, index);
    if !(1..=2).contains(&hour_width) {
        return None;
    }
    let mut position = index + hour_width;
    if position >= chars.len() || chars[position] != ':' {
        return None;
    }
    let minute_width = digit_width(chars, position + 1);
    if minute_width != 2 {
        return None;
    }
    position += 1 + 2;
    if let Some((width, _, _)) = half_day_at(chars, position) {
        position += width;
    }
    if position < chars.len() && scan::is_space(chars[position]) {
        position += 1;
    }
    if position >= chars.len() || !matches!(chars[position], '-' | '\u{2014}') {
        return None;
    }
    let dash = position;
    position += 1;
    if position < chars.len() && scan::is_space(chars[position]) {
        position += 1;
    }
    // What follows must be another time.
    let width = digit_width(chars, position);
    if !(1..=2).contains(&width) {
        return None;
    }
    let second = position;
    let mut after = position + width;
    let mut time = false;
    if after < chars.len() && chars[after] == ':' {
        let minutes = digit_width(chars, after + 1);
        if minutes == 2 {
            time = true;
            after += 1 + 2;
        }
    }
    if !time {
        if let Some((width, _, _)) = half_day_at(chars, after) {
            time = true;
            after += width;
        }
    }
    if !time {
        return None;
    }
    // Both times are kept: the dash becomes the "to" between them, not a word
    // after them.
    let (left, right) = (text_of(chars, index, dash), text_of(chars, second, after));
    Some((after - index, format!("{left} to {right}")))
}

fn minus_before_digit(chars: &[char], index: usize) -> Option<(usize, String)> {
    if chars[index] != '-' {
        return None;
    }
    if index > 0 && (scan::is_word_char(chars[index - 1]) || chars[index - 1] == '.') {
        return None;
    }
    if index + 1 < chars.len() && scan::is_digit(chars[index + 1]) {
        Some((1, " minus ".to_string()))
    } else {
        None
    }
}

/// `3 × 4` and `3 x 4` as "times".
fn times(chars: &[char], index: usize) -> Option<(usize, String)> {
    let character = chars[index];
    if !matches!(character, 'x' | 'X' | '\u{00d7}') {
        return None;
    }
    if index == 0 {
        return None;
    }
    // A figure before it, with or without a space.
    let left = chars[index - 1];
    let after_figure = scan::is_digit(left)
        || (scan::is_space(left) && index >= 2 && scan::is_digit(chars[index - 2]));
    if !after_figure {
        return None;
    }
    let mut position = index + 1;
    if position < chars.len() && scan::is_space(chars[position]) {
        position += 1;
    } else {
        return None;
    }
    if position >= chars.len() || !scan::is_digit(chars[position]) {
        return None;
    }
    Some((position - index, " times ".to_string()))
}

fn decades(chars: &[char], index: usize) -> Option<(usize, String)> {
    if index > 0 && (scan::is_word_char(chars[index - 1]) || chars[index - 1] == '.') {
        return None;
    }
    let mut position = index;
    if chars[position] == '\'' {
        position += 1;
    }
    let width = digit_width(chars, position);
    if width != 2 && width != 4 {
        return None;
    }
    let number = text_of(chars, position, position + width);
    position += width;
    if position < chars.len() && chars[position] == '\'' {
        position += 1;
    }
    if position >= chars.len() || chars[position] != 's' {
        return None;
    }
    position += 1;
    if position < chars.len() && scan::is_word_char(chars[position]) {
        return None;
    }
    let base = if width == 4 {
        numbers::year(number.parse().unwrap_or(0))
    } else {
        numbers::cardinal(number.parse().unwrap_or(0))
    };
    Some((position - index, format!(" {} ", numbers::plural_of(&base))))
}

fn ordinal_suffix(chars: &[char], index: usize) -> Option<(usize, String)> {
    if index > 0 && (scan::is_word_char(chars[index - 1]) || chars[index - 1] == '.') {
        return None;
    }
    let width = digit_width(chars, index);
    if width == 0 {
        return None;
    }
    let after = skip_ordinal(chars, index + width);
    if after == index + width {
        return None;
    }
    if after < chars.len() && scan::is_word_char(chars[after]) {
        return None;
    }
    Some((
        after - index,
        format!(
            " {} ",
            numbers::ordinal(text_of(chars, index, index + width).parse().unwrap_or(0))
        ),
    ))
}

/// `1080p`.
fn resolution(chars: &[char], index: usize) -> Option<(usize, String)> {
    if index > 0 && (scan::is_word_char(chars[index - 1]) || chars[index - 1] == '.') {
        return None;
    }
    let width = digit_width(chars, index);
    if width == 0 || width > 4 {
        return None;
    }
    let number = text_of(chars, index, index + width);
    let known = matches!(
        number.as_str(),
        "144"
            | "240"
            | "360"
            | "480"
            | "540"
            | "576"
            | "720"
            | "900"
            | "1080"
            | "1440"
            | "2160"
            | "4320"
    );
    if !known {
        return None;
    }
    let mut position = index + width;
    if position >= chars.len() || !matches!(chars[position], 'p' | 'i') {
        return None;
    }
    let value: u128 = number.parse().unwrap_or(0);
    position += 1;
    if position < chars.len() && scan::is_word_char(chars[position]) {
        return None;
    }
    Some((
        position - index,
        format!(
            " {} {} ",
            numbers::pairs(value),
            spelled(&chars[index + width].to_string())
        ),
    ))
}

fn percent(chars: &[char], index: usize) -> Option<(usize, String)> {
    let mut position = index;
    let mut digits = 0;
    while position < chars.len()
        && (scan::is_digit(chars[position]) || matches!(chars[position], ',' | '.'))
    {
        if scan::is_digit(chars[position]) {
            digits += 1;
        }
        position += 1;
    }
    if digits == 0 {
        return None;
    }
    let gap = scan::skip_space(chars, position);
    if gap >= chars.len() || chars[gap] != '%' {
        return None;
    }
    Some((
        gap + 1 - index,
        format!(
            " {} percent ",
            numbers::number_words(&text_of(chars, index, position))
        ),
    ))
}

fn times_x(chars: &[char], index: usize) -> Option<(usize, String)> {
    if index > 0 && (scan::is_word_char(chars[index - 1]) || chars[index - 1] == '.') {
        return None;
    }
    let width = digit_width(chars, index);
    if width == 0 {
        return None;
    }
    let mut position = index + width;
    if position >= chars.len() || chars[position] != 'x' {
        return None;
    }
    position += 1;
    if position < chars.len() && scan::is_word_char(chars[position]) {
        return None;
    }
    Some((
        position - index,
        format!(
            " {} times ",
            numbers::number_words(&text_of(chars, index, index + width))
        ),
    ))
}

fn power(chars: &[char], index: usize) -> Option<(usize, String)> {
    if chars[index] != '^' {
        return None;
    }
    if index == 0 || index + 1 >= chars.len() {
        return None;
    }
    if !scan::is_digit(chars[index - 1]) || !scan::is_digit(chars[index + 1]) {
        return None;
    }
    Some((1, " to the power of ".to_string()))
}

fn slashed(chars: &[char], index: usize) -> Option<(usize, String)> {
    if index > 0
        && (scan::is_word_char(chars[index - 1])
            || matches!(chars[index - 1], '.' | ',' | '/' | '-'))
    {
        return None;
    }
    let mut position = index;
    let mut groups: Vec<String> = Vec::new();
    loop {
        let width = digit_width(chars, position);
        if width == 0 {
            return None;
        }
        groups.push(text_of(chars, position, position + width));
        position += width;
        if position < chars.len() && chars[position] == '/' {
            position += 1;
            continue;
        }
        break;
    }
    if groups.len() < 3 {
        return None;
    }
    if position < chars.len() && (scan::is_word_char(chars[position]) || chars[position] == '/') {
        return None;
    }
    if position + 1 < chars.len()
        && matches!(chars[position], '.' | ',')
        && scan::is_digit(chars[position + 1])
    {
        return None;
    }
    Some((
        position - index,
        format!(" {} ", digit_groups(&groups, "zero")),
    ))
}
