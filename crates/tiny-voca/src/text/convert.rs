//! CMUdict pronunciation to the inventory's phones, by rule.
//!
//! CMUdict writes a broad phonemic transcription. This model was trained on a
//! narrower one: flaps, a glottal stop before syllabic n, r-coloured vowels as
//! single phones, syllabic l, several reduced vowels. The rules below add what
//! CMUdict lacks, and many of them depend on how the vowel is written, so they
//! work on the pronunciation aligned to the spelling.
//!
//! The result is the citation form of the word. What depends on neighbouring
//! words is in [`super::sentence`].

use super::arpa::{Arpa, Arpabet};
use super::phone::{Phone, Phoneme, Pronunciation};

/// Words of the FORCE set written "or" before a consonant keep the closer vowel.
const FORCE_SPELLINGS: [&str; 10] = [
    "forc", "ford", "sword", "worn", "torn", "sworn", "borne", "shorn", "pork", "divorc",
];
const PREFIXES: [&str; 8] = ["dis", "mis", "un", "in", "re", "non", "over", "pre"];
const WEAK_PREFIXES: [&str; 4] = ["be", "de", "re", "pre"];
const IRE_ENDINGS: [&str; 8] = ["ing", "ings", "ingly", "able", "y", "er", "ers", "est"];
const VOWEL_LETTERS: [char; 6] = ['a', 'e', 'i', 'o', 'u', 'y'];

/// One word's pronunciation, its spelling and the alignment between them.
struct Word<'a> {
    chars: &'a [char],
    bases: Vec<Arpa>,
    stress: Vec<Option<u8>>,
    runs: &'a [Vec<char>],
    starts: Vec<usize>,
    aligned: bool,
}

impl<'a> Word<'a> {
    fn new(chars: &'a [char], arpabet: &[Arpabet], runs: Option<&'a [Vec<char>]>) -> Word<'a> {
        let starts = {
            let mut starts = Vec::with_capacity(arpabet.len());
            let mut position = 0;
            if let Some(runs) = runs {
                for run in runs {
                    starts.push(position);
                    position += run.len();
                }
            }
            starts
        };
        Word {
            chars,
            bases: arpabet.iter().map(|symbol| symbol.base).collect(),
            stress: arpabet.iter().map(|symbol| symbol.stress).collect(),
            runs: runs.unwrap_or(&[]),
            starts,
            aligned: runs.is_some(),
        }
    }

    fn count(&self) -> usize {
        self.bases.len()
    }

    fn base(&self, i: isize) -> Option<Arpa> {
        if i < 0 {
            return None;
        }
        self.bases.get(i as usize).copied()
    }

    fn vowel(&self, i: isize) -> bool {
        self.base(i).is_some_and(|symbol| symbol.is_vowel())
    }

    fn unstressed(&self, i: isize) -> bool {
        self.vowel(i) && self.stress_at(i) == Some(0)
    }

    fn stress_at(&self, i: isize) -> Option<u8> {
        if i < 0 {
            return None;
        }
        self.stress.get(i as usize).copied().flatten()
    }

    /// The vowel letters of the run at `i`.
    fn letters(&self, i: usize) -> String {
        match self.runs.get(i) {
            Some(run) => run
                .iter()
                .copied()
                .filter(|c| VOWEL_LETTERS.contains(c))
                .collect(),
            None => String::new(),
        }
    }

    /// The spelling before the letters of segment `i`.
    fn before(&self, i: usize) -> String {
        if !self.aligned {
            return String::new();
        }
        let end = self.starts.get(i).copied().unwrap_or(0);
        self.chars[..end.min(self.chars.len())].iter().collect()
    }

    /// The spelling after the letters of segment `i`.
    fn after(&self, i: usize) -> String {
        if !self.aligned {
            return String::new();
        }
        let start = self
            .starts
            .get(i)
            .map(|start| start + self.runs.get(i).map_or(0, |run| run.len()))
            .unwrap_or(0);
        self.chars[start.min(self.chars.len())..].iter().collect()
    }

    fn run_text(&self, i: usize) -> String {
        match self.runs.get(i) {
            Some(run) => run.iter().collect(),
            None => String::new(),
        }
    }

    fn tail(&self, i: usize) -> &[Arpa] {
        let start = i + 1;
        if start >= self.bases.len() {
            &[]
        } else {
            &self.bases[start..]
        }
    }

    /// Exactly `symbols` follow segment `i` to the end of the word.
    fn ends_with(&self, i: usize, symbols: &[Arpa]) -> bool {
        self.tail(i) == symbols
    }

    fn first_vowel(&self, i: usize) -> bool {
        let end = i.min(self.bases.len());
        !self.bases[..end].iter().any(|symbol| symbol.is_vowel())
    }

    fn next_vowel_stress(&self, i: usize) -> Option<u8> {
        for j in i + 1..self.count() {
            if self.bases[j].is_vowel() {
                return self.stress[j];
            }
        }
        None
    }

    /// Segment `i` is the "e" of an unstressed be-, de-, re- or pre-.
    fn weak_prefix(&self, i: usize) -> bool {
        self.aligned
            && self.first_vowel(i)
            && self.letters(i) == "e"
            && starts_with_any(self.chars, &WEAK_PREFIXES)
            && matches!(self.before(i).as_str(), "b" | "d" | "r" | "pr")
    }

    fn word_text(&self) -> String {
        self.chars.iter().collect()
    }
}

fn starts_with_any(chars: &[char], prefixes: &[&str]) -> bool {
    prefixes.iter().any(|prefix| {
        chars.len() >= prefix.chars().count()
            && chars.iter().zip(prefix.chars()).all(|(a, b)| *a == b)
    })
}

fn word_ends_with(chars: &[char], suffix: &str) -> bool {
    let length = suffix.chars().count();
    chars.len() >= length
        && chars[chars.len() - length..]
            .iter()
            .zip(suffix.chars())
            .all(|(a, b)| *a == b)
}

/// AO + R: `oː` for the FORCE set (more, four, port, story), `ɔː` for NORTH
/// (for, short, war).
fn north_or_force(w: &Word, i: usize, before_vowel: bool) -> Phone {
    if !w.aligned {
        return Phone::AO_LONG;
    }
    let spelled = w.letters(i);
    if spelled == "oa" || spelled == "oo" || spelled == "ou" {
        return Phone::O_LONG;
    }
    if spelled != "o" {
        return Phone::AO_LONG;
    }
    let run = w.run_text(i);
    let after_o = match run.find('o') {
        Some(position) => run[position + 1..].to_string(),
        None => String::new(),
    };
    let tail = after_o + &w.after(i);
    // `tail[1:]`: the letter after the "o", normally starting with "r".
    let rest: String = tail.chars().skip(1).collect();
    if !before_vowel {
        if rest.starts_with('e') {
            return Phone::O_LONG;
        }
        if w.before(i).ends_with('p') && rest.starts_with('t') {
            return Phone::O_LONG;
        }
        let word = w.word_text();
        return if FORCE_SPELLINGS.iter().any(|part| word.contains(part)) {
            Phone::O_LONG
        } else {
            Phone::AO_LONG
        };
    }
    if rest.starts_with('r') {
        return Phone::AO_LONG;
    }
    const CLOSE: [&str; 8] = ["y", "ies", "ied", "a", "as", "ah", "er", "ers"];
    const CLOSE_STARTS: [&str; 5] = ["ia", "io", "iu", "ing", "age"];
    if CLOSE.contains(&rest.as_str()) || CLOSE_STARTS.iter().any(|prefix| rest.starts_with(prefix))
    {
        return Phone::O_LONG;
    }
    Phone::AO_LONG
}

/// A reduced vowel written "i": the barred i of "possible", the happy vowel of
/// "beautiful", otherwise ɪ.
fn weak_i(w: &Word, i: usize) -> Phone {
    let nxt = w.base(i as isize + 1);
    let nxt2 = w.base(i as isize + 2);
    if nxt == Some(Arpa::F) && nxt2 == Some(Arpa::AH) && w.base(i as isize + 3) == Some(Arpa::L) {
        return Phone::IY;
    }
    if (nxt == Some(Arpa::T) && nxt2 == Some(Arpa::IY))
        || (nxt == Some(Arpa::B) && matches!(nxt2, Some(Arpa::AH) | Some(Arpa::L)))
        || (nxt == Some(Arpa::F) && nxt2 == Some(Arpa::AY))
    {
        return Phone::I_BAR;
    }
    if nxt == Some(Arpa::T)
        && w.ends_with(i, &[Arpa::T])
        && matches!(w.base(i as isize - 1), Some(Arpa::R) | Some(Arpa::ER))
        && word_ends_with(w.chars, "ite")
    {
        return Phone::I_BAR;
    }
    Phone::IH
}

/// A reduced vowel written "e" outside a weak prefix.
fn weak_e(w: &Word, i: usize) -> Phone {
    let nxt = w.base(i as isize + 1);
    let prev = w.base(i as isize - 1);
    if nxt == Some(Arpa::T) && (w.ends_with(i, &[Arpa::T]) || w.ends_with(i, &[Arpa::T, Arpa::S])) {
        return match prev {
            Some(Arpa::L) => Phone::SCHWA,
            Some(Arpa::R) => Phone::I_BAR,
            _ => Phone::IH,
        };
    }
    if nxt == Some(Arpa::S)
        && (w.ends_with(i, &[Arpa::S, Arpa::T])
            || w.ends_with(i, &[Arpa::S, Arpa::T, Arpa::L, Arpa::IY]))
    {
        return Phone::IH;
    }
    if nxt == Some(Arpa::JH) {
        return Phone::IH;
    }
    if nxt == Some(Arpa::K) && w.base(i as isize + 2) == Some(Arpa::T) {
        return Phone::EH;
    }
    if nxt == Some(Arpa::D) && w.ends_with(i, &[Arpa::D]) {
        return Phone::IH;
    }
    Phone::SCHWA
}

/// The vowel of "-ed" after t/d and of "-es" after a sibilant.
fn inflection(w: &Word, i: usize) -> bool {
    let nxt_index = i + 1;
    if nxt_index >= w.count() {
        return false;
    }
    if w.aligned {
        let mut letters = w.run_text(i);
        letters.push_str(&w.run_text(nxt_index));
        if !letters.contains('e') {
            return false;
        }
    }
    let nxt = w.base(nxt_index as isize);
    let prev = w.base(i as isize - 1);
    if nxt == Some(Arpa::D)
        && matches!(prev, Some(Arpa::T) | Some(Arpa::D))
        && (w.ends_with(i, &[Arpa::D]) || w.ends_with(i, &[Arpa::D, Arpa::L, Arpa::IY]))
    {
        return true;
    }
    nxt == Some(Arpa::Z)
        && prev.is_some_and(|symbol| symbol.is_sibilant())
        && w.ends_with(i, &[Arpa::Z])
}

/// An unstressed first vowel right before the stressed syllable: the weak
/// prefixes of "before", "return", "expect", "enjoy".
fn first_syllable(w: &Word, i: usize) -> Option<Phone> {
    if !w.aligned || !w.first_vowel(i) || w.next_vowel_stress(i).unwrap_or(0) == 0 {
        return None;
    }
    let vowel_letter = |index: usize| -> Option<char> { w.chars.get(index).copied() };
    if i == 0 && w.chars.first() == Some(&'e') {
        if starts_with_any(w.chars, &["ex"]) {
            return Some(Phone::EH);
        }
        if matches!(vowel_letter(1), Some('n') | Some('m') | Some('s'))
            && vowel_letter(2).is_some_and(|c| !VOWEL_LETTERS.contains(&c))
            && vowel_letter(2) != vowel_letter(1)
        {
            return Some(Phone::EH); // enjoy, embrace, escape
        }
        return Some(Phone::IH); // eleven, effect, enough
    }
    if w.weak_prefix(i) {
        if starts_with_any(w.chars, &["pre"])
            || (starts_with_any(w.chars, &["be"])
                && matches!(vowel_letter(2), Some('c') | Some('g')))
        {
            return Some(Phone::IH); // prevent; because, began
        }
        return Some(Phone::I_BAR); // before, return, decide
    }
    if w.letters(i) == "i"
        && starts_with_any(w.chars, &["di"])
        && w.chars.len() > 3
        && vowel_letter(2).is_some_and(|c| !VOWEL_LETTERS.contains(&c))
        && vowel_letter(2) != Some('s')
        && vowel_letter(3).is_some_and(|c| VOWEL_LETTERS.contains(&c))
    {
        return Some(Phone::I_BAR); // divide, direct
    }
    None
}

/// Quality of an unstressed AH or IH.
fn reduced(w: &Word, i: usize) -> Phone {
    let name = w.base(i as isize);
    let spelled = w.letters(i);
    let nxt = w.base(i as isize + 1);
    let prev = w.base(i as isize - 1);
    if name == Some(Arpa::IH) && nxt == Some(Arpa::NG) {
        return Phone::IH;
    }
    if inflection(w, i) {
        return Phone::I_BAR;
    }
    if name == Some(Arpa::AH) {
        if prev == Some(Arpa::Y) {
            let mut runs = w.run_text(i.saturating_sub(1));
            runs.push_str(&w.run_text(i));
            if runs.contains('u') {
                return Phone::UH; // popular, document
            }
        }
        if i == 0 && w.chars.first() == Some(&'a') {
            return Phone::A_OPEN; // about, again
        }
        if i == 0 && nxt == Some(Arpa::N) && starts_with_any(w.chars, &["un"]) {
            return Phone::AH; // until, unhappy
        }
        if spelled == "a"
            && PREFIXES.contains(&w.before(i).as_str())
            && w.run_text(i).starts_with('a')
        {
            return Phone::A_OPEN; // disappoint, inability
        }
    }
    if let Some(prefix) = first_syllable(w, i) {
        return prefix;
    }
    if spelled == "e"
        && matches!(nxt, Some(Arpa::K) | Some(Arpa::G))
        && w.run_text(i + 1).starts_with('x')
        && w.next_vowel_stress(i).unwrap_or(0) != 0
    {
        return Phone::EH; // unexpected, inexperienced
    }
    if matches!(spelled.as_str(), "i" | "ai" | "ui" | "y") {
        return weak_i(w, i);
    }
    if spelled == "e" {
        return weak_e(w, i);
    }
    if spelled == "a" {
        if nxt == Some(Arpa::JH)
            || (nxt == Some(Arpa::N) && w.base(i as isize + 2) == Some(Arpa::JH))
        {
            return Phone::IH; // village, orange
        }
        if nxt == Some(Arpa::S) && w.ends_with(i, &[Arpa::S]) && word_ends_with(w.chars, "ace") {
            return Phone::IH; // palace, surface
        }
        if name == Some(Arpa::IH) && !(nxt == Some(Arpa::T) && w.ends_with(i, &[Arpa::T])) {
            return Phone::IH; // character; but private keeps ɪ from the rule above
        }
        return Phone::SCHWA;
    }
    if name == Some(Arpa::AH)
        && nxt == Some(Arpa::M)
        && w.ends_with(i, &[Arpa::M])
        && word_ends_with(w.chars, "ome")
    {
        return Phone::AH; // handsome, welcome
    }
    if name == Some(Arpa::IH) && !matches!(spelled.as_str(), "o" | "u" | "ou") {
        Phone::IH
    } else {
        Phone::SCHWA
    }
}

fn unstressed_iy(w: &Word, i: usize) -> Phoneme {
    let nxt = w.base(i as isize + 1);
    if nxt.is_none() || w.ends_with(i, &[Arpa::Z]) || w.ends_with(i, &[Arpa::D]) {
        return Phoneme::plain(Phone::IY); // happy, stories, married
    }
    if w.vowel(i as isize + 1) {
        // carrying; video, earlier
        let phone = if nxt == Some(Arpa::IH) && w.base(i as isize + 2) == Some(Arpa::NG) {
            Phone::IY
        } else {
            Phone::IH
        };
        return Phoneme::plain(phone);
    }
    if w.weak_prefix(i) {
        return if w.next_vowel_stress(i) == Some(1) {
            Phoneme::plain(Phone::I_BAR) // remind
        } else {
            Phoneme::new(Phone::IY_LONG, 2) // reconsider
        };
    }
    Phoneme::plain(Phone::IH) // anything, happiness
}

fn consonant(symbol: Arpa) -> Phone {
    match symbol {
        Arpa::B => Phone::B,
        Arpa::CH => Phone::CH,
        Arpa::D => Phone::D,
        Arpa::DH => Phone::DH,
        Arpa::F => Phone::F,
        Arpa::G => Phone::G,
        Arpa::HH => Phone::H,
        Arpa::JH => Phone::JH,
        Arpa::K => Phone::K,
        Arpa::L => Phone::L,
        Arpa::M => Phone::M,
        Arpa::N => Phone::N,
        Arpa::NG => Phone::NG,
        Arpa::P => Phone::P,
        Arpa::R => Phone::R,
        Arpa::S => Phone::S,
        Arpa::SH => Phone::SH,
        Arpa::T => Phone::T,
        Arpa::TH => Phone::TH,
        Arpa::V => Phone::V,
        Arpa::W => Phone::W,
        Arpa::Y => Phone::Y,
        Arpa::Z => Phone::Z,
        Arpa::ZH => Phone::ZH,
        _ => unreachable!("a vowel has no consonant"),
    }
}

fn full_vowel(symbol: Arpa) -> Phone {
    match symbol {
        Arpa::AA => Phone::AA,
        Arpa::AE => Phone::AE,
        Arpa::AH => Phone::AH,
        Arpa::AO => Phone::AO_LONG,
        Arpa::AW => Phone::AW,
        Arpa::AY => Phone::AY,
        Arpa::EH => Phone::EH,
        Arpa::ER => Phone::ER_LONG,
        Arpa::EY => Phone::EY,
        Arpa::IH => Phone::IH,
        Arpa::IY => Phone::IY_LONG,
        Arpa::OW => Phone::OW,
        Arpa::OY => Phone::OY,
        Arpa::UH => Phone::UH,
        Arpa::UW => Phone::UW,
        _ => unreachable!("a consonant has no vowel"),
    }
}

/// Citation form of `word` as phones with stress.
///
/// `arpabet` is a CMUdict pronunciation and `runs` the letters aligned to each
/// symbol, or `None`; the spelling-dependent rules fall back to their default
/// without an alignment.
pub fn convert(
    word: &str,
    arpabet: &[Arpabet],
    runs: Option<&[Vec<char>]>,
) -> Result<Pronunciation, String> {
    if let Some(runs) = runs {
        if runs.len() != arpabet.len() {
            return Err(format!(
                "{word:?}: {} letter runs for {} phonemes",
                runs.len(),
                arpabet.len()
            ));
        }
    }
    let chars: Vec<char> = word.chars().collect();
    let w = Word::new(&chars, arpabet, runs);
    let mut out: Pronunciation = Vec::with_capacity(w.count() + 2);
    let mut i = 0usize;
    while i < w.count() {
        let name = w.bases[i];
        let stress = w.stress[i].unwrap_or(0);
        let nxt = w.base(i as isize + 1);
        if !name.is_vowel() {
            // opinion, million, brilliant
            if name == Arpa::Y
                && nxt == Some(Arpa::AH)
                && w.unstressed(i as isize + 1)
                && matches!(w.base(i as isize - 1), Some(Arpa::N) | Some(Arpa::L))
                && w.base(i as isize + 2) != Some(Arpa::L)
                && (!w.aligned || {
                    let mut runs = w.run_text(i);
                    runs.push_str(&w.run_text(i + 1));
                    runs.contains('i')
                })
            {
                out.push(Phoneme::plain(Phone::IA));
                i += 2;
                continue;
            }
            out.push(Phoneme::new(consonant(name), stress));
            i += 1;
            continue;
        }

        let before_vowel = w.vowel(i as isize + 2); // only meaningful when the next is R
        if name == Arpa::ER {
            out.push(Phoneme::new(
                if stress != 0 {
                    Phone::ER_LONG
                } else {
                    Phone::ER
                },
                stress,
            ));
            if nxt == Some(Arpa::R) {
                i += 1;
            }
            if w.vowel(i as isize + 1) {
                out.push(Phoneme::plain(Phone::R)); // around, history
            }
        } else if nxt == Some(Arpa::R) && name == Arpa::AW {
            out.push(Phoneme::new(Phone::AW, stress)); // hour, flour
            out.push(Phoneme::plain(Phone::ER));
            if before_vowel {
                out.push(Phoneme::plain(Phone::R));
            }
            i += 1;
        } else if nxt == Some(Arpa::R)
            && matches!(
                name,
                Arpa::AA
                    | Arpa::AO
                    | Arpa::IH
                    | Arpa::IY
                    | Arpa::EH
                    | Arpa::UH
                    | Arpa::UW
                    | Arpa::AY
            )
        {
            let (quality, single) = match name {
                Arpa::AA => (Phone::AA, Phone::AA_R),
                Arpa::AO => {
                    let quality = north_or_force(&w, i, before_vowel);
                    // The r-coloured single phone keeps the same vowel quality.
                    let single = if quality == Phone::O_LONG {
                        Phone::O_R
                    } else {
                        Phone::AO_R
                    };
                    (quality, single)
                }
                Arpa::IH | Arpa::IY => (
                    if stress != 0 && matches!(w.letters(i).as_str(), "e" | "eo") {
                        Phone::IA // zero, period; hearing, spirit
                    } else {
                        Phone::IH
                    },
                    Phone::IH_R,
                ),
                Arpa::EH => {
                    let doubled = {
                        let mut after = w.run_text(i + 1);
                        after.push_str(&w.after(i + 1));
                        after.starts_with("rr")
                            || (w.run_text(i).ends_with('r') && w.run_text(i + 1).starts_with('r'))
                    };
                    (
                        if w.letters(i) == "a" && doubled {
                            Phone::AE // marry; very
                        } else {
                            Phone::EH
                        },
                        Phone::EH_R,
                    )
                }
                Arpa::UH | Arpa::UW => (Phone::UH_R, Phone::UH_R), // "during" keeps the r-coloured vowel
                _ => (
                    if !w.aligned || IRE_ENDINGS.contains(&w.after(i + 1).as_str()) {
                        Phone::AY_R // hiring; pirate
                    } else {
                        Phone::AY
                    },
                    Phone::AY_R,
                ),
            };
            if before_vowel {
                out.push(Phoneme::new(quality, stress));
                out.push(Phoneme::plain(Phone::R));
            } else {
                out.push(Phoneme::new(single, stress));
            }
            i += 1;
        } else if name == Arpa::AY
            && nxt == Some(Arpa::ER)
            && w.unstressed(i as isize + 1)
            && w.run_text(i + 1) == "er"
            && w.run_text(i) != "i"
        {
            out.push(Phoneme::new(Phone::AY, stress)); // higher, buyer, flyer
        } else if name == Arpa::AY && nxt == Some(Arpa::ER) && w.unstressed(i as isize + 1) {
            out.push(Phoneme::new(Phone::AY_R, stress)); // fire, tired, iron
            i += 1;
            if w.vowel(i as isize + 1) {
                out.push(Phoneme::plain(Phone::R));
            }
        } else if name == Arpa::AY && nxt == Some(Arpa::AH) && w.unstressed(i as isize + 1) {
            out.push(Phoneme::new(Phone::AY_A, stress)); // quiet, society
            i += 1;
        } else if name == Arpa::IY
            && nxt == Some(Arpa::AH)
            && w.unstressed(i as isize + 1)
            && !w.weak_prefix(i)
        {
            let after = w.base(i as isize + 2);
            if stress != 1
                && (matches!(after, Some(Arpa::L) | Some(Arpa::D) | Some(Arpa::T))
                    || (after == Some(Arpa::N) && w.base(i as isize + 3) == Some(Arpa::S)))
            {
                out.push(Phoneme::plain(Phone::IH)); // material, period, immediate
            } else {
                out.push(Phoneme::new(Phone::IA, stress)); // idea, various, museum
                i += 1;
            }
        } else if stress == 0
            && name == Arpa::AH
            && nxt == Some(Arpa::N)
            && w.base(i as isize - 1) == Some(Arpa::T)
            && w.base(i as isize + 2) != Some(Arpa::T)
            && out.len() >= 2
            && out[out.len() - 1].phone == Phone::T
            && out[out.len() - 2].phone.is_vowel()
            && out[out.len() - 2].stress != 0
        {
            // button, certain, frightened
            let last = out.len() - 1;
            out[last].phone = Phone::GLOTTAL;
            out.push(Phoneme::plain(Phone::N_SYLLABIC));
            i += 1;
        } else if stress == 0
            && name == Arpa::AH
            && nxt == Some(Arpa::W)
            && w.base(i as isize + 2) == Some(Arpa::AH)
            && w.unstressed(i as isize + 2)
            && {
                let mut runs = w.run_text(i);
                runs.push_str(&w.run_text(i + 1));
                runs.contains('u')
            }
        {
            out.push(Phoneme::plain(Phone::UW)); // usual, individual
            i += 1;
        } else if stress == 0
            && name == Arpa::AH
            && nxt == Some(Arpa::L)
            && i > 0
            && !(w.vowel(i as isize + 2) && w.stress_at(i as isize + 2).unwrap_or(0) != 0)
        {
            if w.letters(i) == "i" && w.vowel(i as isize + 2) {
                out.push(Phoneme::plain(Phone::IH)); // family, easily
            } else if w.base(i as isize - 1) == Some(Arpa::Y) && {
                let mut runs = w.run_text(i - 1);
                runs.push_str(&w.run_text(i));
                runs.contains('u')
            } {
                out.push(Phoneme::plain(Phone::UH)); // popular, regular
            } else {
                out.push(Phoneme::plain(Phone::EL)); // little, finally
                i += 1;
            }
        } else if stress == 0 && matches!(name, Arpa::AH | Arpa::IH) {
            out.push(Phoneme::plain(reduced(&w, i)));
        } else if name == Arpa::IY && (stress == 0 || (stress == 2 && nxt.is_none())) {
            out.push(unstressed_iy(&w, i));
        } else if stress == 0
            && name == Arpa::AE
            && i == 0
            && starts_with_any(w.chars, &["ad", "acc"])
            && matches!(nxt, Some(Arpa::D) | Some(Arpa::K))
        {
            out.push(Phoneme::plain(Phone::A_OPEN)); // advice, accept
        } else if stress == 0 && name == Arpa::ER {
            out.push(Phoneme::plain(Phone::ER));
        } else if matches!(name, Arpa::AA | Arpa::AO)
            && w.letters(i) == "a"
            && (w.before(i).ends_with('w') || w.before(i).ends_with("qu"))
            && nxt == Some(Arpa::N)
        {
            out.push(Phoneme::new(Phone::AO, stress)); // want, quantity
        } else if name == Arpa::AO && w.letters(i) == "o" {
            out.push(Phoneme::new(Phone::AO, stress)); // long, off, lost
        } else {
            out.push(Phoneme::new(full_vowel(name), stress));
        }
        i += 1;
    }

    flap(&mut out);
    for k in 0..out.len().saturating_sub(1) {
        if out[k].phone == Phone::N && matches!(out[k + 1].phone, Phone::K | Phone::G) {
            out[k].phone = Phone::NG; // income, engaged
        }
    }
    settle_stress_in_place(&mut out);
    Ok(out)
}

/// t between a vowel (or r) and an unstressed vowel: water, city, party.
fn flap(out: &mut [Phoneme]) {
    for k in 1..out.len().saturating_sub(1) {
        if out[k].phone != Phone::T {
            continue;
        }
        let before = out[k - 1].phone;
        let (after, stress) = (out[k + 1].phone, out[k + 1].stress);
        if (!before.is_vowel() && before != Phone::R)
            || matches!(before, Phone::N_SYLLABIC | Phone::EL)
            || !after.is_vowel()
            || after == Phone::N_SYLLABIC
        {
            continue;
        }
        // A word-final "o" is weak whatever stress digit CMUdict gives it.
        let final_o = after == Phone::OW
            && (k + 2 == out.len() || (k + 3 == out.len() && out[k + 2].phone == Phone::Z));
        if stress != 0 && !final_o {
            continue;
        }
        if matches!(after, Phone::SCHWA | Phone::ER)
            && k + 2 < out.len()
            && out[k + 2].phone == Phone::N
        {
            continue; // skeleton, important, pattern
        }
        out[k].phone = Phone::TAP;
    }
}

/// The stress settling of the conversion rules, for a pronunciation that was
/// built elsewhere (compounds, prefixed words).
pub fn settle_stress(phones: &[Phoneme]) -> Pronunciation {
    let mut out = phones.to_vec();
    settle_stress_in_place(&mut out);
    out
}

/// One primary stress per word, and no secondary stress on a syllable next to
/// the primary one (weekend, notebook, important).
fn settle_stress_in_place(out: &mut [Phoneme]) {
    let vowels: Vec<usize> = (0..out.len())
        .filter(|k| out[*k].phone.is_vowel())
        .collect();
    let primaries: Vec<usize> = vowels
        .iter()
        .copied()
        .filter(|k| out[*k].stress == 1)
        .collect();
    for k in primaries
        .iter()
        .take(primaries.len().saturating_sub(1))
        .copied()
    {
        out[k].stress = 2;
    }
    for (position, k) in vowels.iter().copied().enumerate() {
        if out[k].stress != 2 {
            continue;
        }
        let neighbours = [
            position.checked_sub(1).map(|p| vowels[p]),
            vowels.get(position + 1).copied(),
        ];
        if neighbours.iter().flatten().any(|n| out[*n].stress == 1) {
            out[k].stress = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "reference-fixtures")]
    use crate::text::align::Aligner;

    /// Compares against the reference's dumped table: one row per ARPABET entry
    /// in the exception and homograph tables, holding the word, the ARPABET, the
    /// reference's runs and its converted phones.
    #[test]
    #[cfg(feature = "reference-fixtures")]
    fn matches_the_reference_on_the_dumped_table() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("dev")
            .join("fixtures-dizione")
            .join("convert.tsv");
        let table = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let aligner = Aligner::new();
        let mut cases = 0;
        let mut failures = Vec::new();
        for line in table.lines().skip(1) {
            if line.is_empty() {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            if fields.len() != 4 {
                panic!("convert.tsv: {line:?}");
            }
            let (word, arpabet, runs, expected) = (fields[0], fields[1], fields[2], fields[3]);
            let phones = match Arpabet::parse_all(arpabet) {
                Ok(phones) => phones,
                Err(symbol) => panic!("{word}: {symbol:?} does not parse"),
            };
            let reference_runs: Vec<Vec<char>> = if runs == "-" {
                Vec::new()
            } else {
                runs.split('|').map(|run| run.chars().collect()).collect()
            };
            if runs != "-" {
                let ours = aligner.align(word, &phones).unwrap_or_default();
                let ours_text: Vec<String> = ours;
                let reference_text: Vec<String> = reference_runs
                    .iter()
                    .map(|run| run.iter().collect())
                    .collect();
                if ours_text != reference_text {
                    failures.push(format!(
                        "{word}: alignment {ours_text:?} vs {reference_text:?}"
                    ));
                }
            }
            let aligned = if runs == "-" {
                None
            } else {
                Some(reference_runs.as_slice())
            };
            let got = match convert(word, &phones, aligned) {
                Ok(pronunciation) => pronunciation,
                Err(error) => {
                    failures.push(format!("{word}: {error}"));
                    continue;
                }
            };
            let got_text = super::super::phone::to_text(&got);
            if got_text != expected {
                failures.push(format!("{word}: {got_text:?} vs {expected:?}"));
            }
            cases += 1;
        }
        assert!(cases > 150, "only {cases} cases were compared");
        assert!(
            failures.is_empty(),
            "{} of {cases} entries differ:\n  {}",
            failures.len(),
            failures.join("\n  ")
        );
    }

    #[test]
    fn a_word_without_an_alignment_still_converts() {
        let phones = Arpabet::parse_all("HH AH0 L OW1").unwrap();
        let got = convert("hello", &phones, None).unwrap();
        assert_eq!(
            got.iter().map(|p| p.phone).collect::<Vec<_>>(),
            vec![Phone::H, Phone::SCHWA, Phone::L, Phone::OW]
        );
    }

    #[test]
    fn mismatched_runs_are_rejected() {
        let phones = Arpabet::parse_all("T AH0").unwrap();
        let runs = vec![vec!['t']];
        assert!(convert("two", &phones, Some(&runs)).is_err());
    }

    #[test]
    fn settle_stress_keeps_one_primary() {
        use Phoneme as P;
        // A secondary next to a primary is dropped.
        let phones = [
            P::new(Phone::W, 0),
            P::new(Phone::IY, 1),
            P::new(Phone::K, 0),
            P::new(Phone::EH, 2),
            P::new(Phone::N, 0),
            P::new(Phone::D, 0),
        ];
        let settled = settle_stress(&phones);
        assert_eq!(settled[1].stress, 1);
        assert_eq!(settled[3].stress, 0, "a secondary next to a primary goes");

        // Two primaries: every primary but the last is demoted to secondary,
        // and then the dropped-neighbour rule applies to it as well.
        let phones = [
            P::new(Phone::W, 0),
            P::new(Phone::IY, 1),
            P::new(Phone::K, 0),
            P::new(Phone::EH, 1),
            P::new(Phone::N, 0),
            P::new(Phone::D, 0),
        ];
        let settled = settle_stress(&phones);
        assert_eq!(settled[3].stress, 1, "the last primary stays");
        assert_eq!(
            settled[1].stress, 0,
            "the earlier one is demoted, then dropped as a neighbour of the primary"
        );
    }
}
