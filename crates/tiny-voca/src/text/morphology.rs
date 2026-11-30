//! Words the dictionary lacks but can be built from words it has.
//!
//! Plurals, possessives, `-ed`, `-ing`, `-ly` and other regular endings, a few
//! prefixes, compounds of two dictionary words and British spellings. The
//! stem's pronunciation comes from the dictionary; the ending is added by rule,
//! with the adjustments English makes at the seam: the flap of "waited", the r
//! of "starring", the voicing of "dogs" against "cats".

use std::sync::OnceLock;

use super::phone::{Phone, Phoneme, Pronunciation};

/// Lookup of a spelling's dictionary pronunciation.
pub type Lookup<'a> = &'a dyn Fn(&str) -> Option<Pronunciation>;
/// Lookup of a spelling that may be half of a compound.
pub type Part<'a> = &'a dyn Fn(&str) -> Option<Pronunciation>;

const CONSONANT_LETTERS: &str = "bcdfghjklmnpqrstvwxz";
const SIBILANTS: [Phone; 6] = [
    Phone::S,
    Phone::Z,
    Phone::SH,
    Phone::ZH,
    Phone::CH,
    Phone::JH,
];
const VOICELESS: [Phone; 6] = [
    Phone::P,
    Phone::T,
    Phone::K,
    Phone::F,
    Phone::TH,
    Phone::GLOTTAL,
];

fn split_phone(phone: Phone) -> Option<Phone> {
    // The r-coloured vowels that lose their r before a vowel.
    Some(match phone {
        Phone::AA_R => Phone::AA,
        Phone::AO_R => Phone::AO_LONG,
        Phone::O_R => Phone::O_LONG,
        Phone::IH_R => Phone::IH,
        Phone::EH_R => Phone::EH,
        _ => return None,
    })
}

fn is_rhotic(phone: Phone) -> bool {
    matches!(
        phone,
        Phone::ER | Phone::ER_LONG | Phone::AY_R | Phone::UH_R
    )
}

fn unstressed(phones: &[Phone]) -> Pronunciation {
    phones.iter().map(|phone| Phoneme::plain(*phone)).collect()
}

/// Stem + ending, adjusted at the seam.
pub fn join(stem: &[Phoneme], ending: &[Phoneme]) -> Pronunciation {
    let mut out = stem.to_vec();
    if out.is_empty() || ending.is_empty() {
        out.extend_from_slice(ending);
        return out;
    }
    let last = out[out.len() - 1];
    let first = ending[0];
    if first.phone.is_vowel() {
        if let Some(split) = split_phone(last.phone) {
            // star + ing
            let len = out.len();
            out[len - 1] = Phoneme::new(split, last.stress);
            out.push(Phoneme::plain(Phone::R));
        } else if is_rhotic(last.phone) {
            // wander + ing, sure + er
            out.push(Phoneme::plain(Phone::R));
        } else if last.phone == Phone::T
            && out.len() > 1
            && (out[out.len() - 2].phone.is_vowel() || out[out.len() - 2].phone == Phone::R)
            && first.stress == 0
            && !(first.phone == Phone::SCHWA && ending.len() > 1 && ending[1].phone == Phone::N)
        {
            // wait + ed
            let len = out.len();
            out[len - 1] = Phoneme::plain(Phone::TAP);
        } else if last.phone == Phone::IY {
            // storm·y + er; carry + ing
            let len = out.len();
            out[len - 1] = Phoneme::new(
                if first.phone == Phone::IH {
                    Phone::IY
                } else {
                    Phone::IH
                },
                last.stress,
            );
        }
    } else if last.phone == Phone::IY
        && matches!(first.phone, Phone::N | Phone::L | Phone::F | Phone::M)
    {
        // happi + ness, happi + ly
        let len = out.len();
        out[len - 1] = Phoneme::new(Phone::IH, last.stress);
    } else if last.phone == Phone::N && matches!(first.phone, Phone::K | Phone::G) {
        let len = out.len();
        out[len - 1] = Phoneme::plain(Phone::NG);
    }
    out.extend_from_slice(ending);
    out
}

/// The regular plural.
pub fn plural(stem: &[Phoneme]) -> Pronunciation {
    let Some(last) = stem.last() else {
        return Vec::new();
    };
    let last = last.phone;
    let ending = if SIBILANTS.contains(&last) {
        unstressed(&[Phone::I_BAR, Phone::Z])
    } else if VOICELESS.contains(&last) {
        unstressed(&[Phone::S])
    } else {
        unstressed(&[Phone::Z])
    };
    join(stem, &ending)
}

/// The regular past tense.
pub fn past(stem: &[Phoneme]) -> Pronunciation {
    let Some(last) = stem.last() else {
        return Vec::new();
    };
    let last = last.phone;
    let ending = if matches!(last, Phone::T | Phone::D | Phone::TAP) {
        unstressed(&[Phone::I_BAR, Phone::D])
    } else if VOICELESS.contains(&last) || matches!(last, Phone::S | Phone::SH | Phone::CH) {
        unstressed(&[Phone::T])
    } else {
        unstressed(&[Phone::D])
    };
    join(stem, &ending)
}

/// The regular adverb.
pub fn adverb(stem: &[Phoneme]) -> Pronunciation {
    let Some(last) = stem.last() else {
        return Vec::new();
    };
    let last = last.phone;
    let ending = if matches!(last, Phone::EL | Phone::L) {
        unstressed(&[Phone::IY])
    } else {
        unstressed(&[Phone::L, Phone::IY])
    };
    join(stem, &ending)
}

/// The letters of a spelling, for the pattern checks below.
fn letters(text: &str) -> Vec<char> {
    text.chars().collect()
}

fn ends_with(text: &str, suffix: &str) -> bool {
    text.ends_with(suffix)
}

fn ends_with_any(text: &str, suffixes: &[&str]) -> bool {
    suffixes.iter().any(|suffix| text.ends_with(suffix))
}

/// `(?:^|[^aeiou])[aeiou](?:[bcdfgklmnprstvz]|th)$`
fn short_stem(body: &[char]) -> bool {
    const VOWELS: [char; 5] = ['a', 'e', 'i', 'o', 'u'];
    let n = body.len();
    // Ends with "th": the vowel is two before the end.
    if n >= 2 && body[n - 2] == 't' && body[n - 1] == 'h' && n >= 3 && VOWELS.contains(&body[n - 3])
    {
        return n < 4 || !VOWELS.contains(&body[n - 4]);
    }
    // Ends with one consonant: the vowel is right before it.
    if n >= 2 && "bcdfgklmnprstvz".contains(body[n - 1]) && VOWELS.contains(&body[n - 2]) {
        return n < 3 || !VOWELS.contains(&body[n - 3]);
    }
    false
}

/// Spellings the stem may have had before an ending starting with a vowel.
pub fn stems(body: &str) -> Vec<String> {
    let chars = letters(body);
    let mut out = vec![body.to_string()];
    if chars.len() > 2
        && chars[chars.len() - 1] == chars[chars.len() - 2]
        && CONSONANT_LETTERS.contains(chars[chars.len() - 1])
    {
        // stopp-ed
        out.push(chars[..chars.len() - 1].iter().collect());
    }
    if let Some(last) = chars.last() {
        if CONSONANT_LETTERS.contains(*last) || *last == 'u' {
            // A short vowel before a single consonant would have doubled it
            // ("hopped"), so "hoped" comes from "hope".
            let with_e = format!("{body}e");
            if short_stem(&chars) {
                out.insert(0, with_e);
            } else {
                out.push(with_e);
            }
        }
    }
    if body.ends_with('i') && chars.len() > 2 {
        // stormi-er
        out.push(format!("{}y", &body[..body.len() - 1]));
    }
    out
}

/// Demote the primary stress of the second part of a compound.
fn secondary(phones: &[Phoneme]) -> Pronunciation {
    phones
        .iter()
        .map(|phoneme| {
            Phoneme::new(
                phoneme.phone,
                if phoneme.stress == 1 {
                    2
                } else {
                    phoneme.stress
                },
            )
        })
        .collect()
}

/// Two words said as one: the second keeps only a lesser stress ("sandpiper").
pub fn compound(first: &[Phoneme], second: &[Phoneme]) -> Pronunciation {
    join(first, &secondary(second))
}

/// Endings that leave the stem's stress alone: spelling and phones.
fn endings() -> &'static [(&'static str, Vec<Phoneme>)] {
    static TABLE: OnceLock<Vec<(&'static str, Vec<Phoneme>)>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let p = unstressed;
        vec![
            ("fully", p(&[Phone::F, Phone::EL, Phone::IY])),
            (
                "lessly",
                p(&[Phone::L, Phone::SCHWA, Phone::S, Phone::L, Phone::IY]),
            ),
            ("ness", p(&[Phone::N, Phone::SCHWA, Phone::S])),
            ("less", p(&[Phone::L, Phone::SCHWA, Phone::S])),
            (
                "ments",
                p(&[Phone::M, Phone::SCHWA, Phone::N, Phone::T, Phone::S]),
            ),
            ("ment", p(&[Phone::M, Phone::SCHWA, Phone::N, Phone::T])),
            ("ful", p(&[Phone::F, Phone::EL])),
            (
                "ship",
                vec![
                    Phoneme::plain(Phone::SH),
                    Phoneme::new(Phone::IH, 2),
                    Phoneme::plain(Phone::P),
                ],
            ),
            (
                "hood",
                vec![
                    Phoneme::plain(Phone::H),
                    Phoneme::new(Phone::UH, 2),
                    Phoneme::plain(Phone::D),
                ],
            ),
            (
                "like",
                vec![
                    Phoneme::plain(Phone::L),
                    Phoneme::new(Phone::AY, 2),
                    Phoneme::plain(Phone::K),
                ],
            ),
            ("dom", p(&[Phone::D, Phone::SCHWA, Phone::M])),
            ("ish", p(&[Phone::IH, Phone::SH])),
            ("able", p(&[Phone::SCHWA, Phone::B, Phone::EL])),
            ("ism", p(&[Phone::IH, Phone::Z, Phone::SCHWA, Phone::M])),
            ("ist", p(&[Phone::IH, Phone::S, Phone::T])),
            ("wards", p(&[Phone::W, Phone::ER, Phone::D, Phone::Z])),
            ("ward", p(&[Phone::W, Phone::ER, Phone::D])),
            ("age", p(&[Phone::IH, Phone::JH])),
            ("ers", p(&[Phone::ER, Phone::Z])),
            ("er", p(&[Phone::ER])),
            ("est", p(&[Phone::IH, Phone::S, Phone::T])),
            ("y", p(&[Phone::IY])),
        ]
    })
}

/// Prefix spelling -> the form before a stem stressed on its first syllable,
/// and the form otherwise.
type PrefixRow = (&'static str, Vec<Phoneme>, Vec<Phoneme>);
type PrefixTable = [PrefixRow];

fn prefixes() -> &'static PrefixTable {
    static TABLE: OnceLock<Vec<PrefixRow>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let same = |phones: &[Phoneme]| phones.to_vec();
        vec![
            (
                "under",
                same(&[
                    Phoneme::new(Phone::AH, 2),
                    Phoneme::plain(Phone::N),
                    Phoneme::plain(Phone::D),
                    Phoneme::plain(Phone::ER),
                ]),
                same(&[
                    Phoneme::new(Phone::AH, 2),
                    Phoneme::plain(Phone::N),
                    Phoneme::plain(Phone::D),
                    Phoneme::plain(Phone::ER),
                ]),
            ),
            (
                "over",
                same(&[
                    Phoneme::new(Phone::OW, 2),
                    Phoneme::plain(Phone::V),
                    Phoneme::plain(Phone::ER),
                ]),
                same(&[
                    Phoneme::new(Phone::OW, 2),
                    Phoneme::plain(Phone::V),
                    Phoneme::plain(Phone::ER),
                ]),
            ),
            (
                "anti",
                same(&[
                    Phoneme::new(Phone::AE, 2),
                    Phoneme::plain(Phone::N),
                    Phoneme::plain(Phone::T),
                    Phoneme::plain(Phone::IY),
                ]),
                same(&[
                    Phoneme::new(Phone::AE, 2),
                    Phoneme::plain(Phone::N),
                    Phoneme::plain(Phone::T),
                    Phoneme::plain(Phone::IY),
                ]),
            ),
            (
                "semi",
                same(&[
                    Phoneme::plain(Phone::S),
                    Phoneme::new(Phone::EH, 2),
                    Phoneme::plain(Phone::M),
                    Phoneme::plain(Phone::IY),
                ]),
                same(&[
                    Phoneme::plain(Phone::S),
                    Phoneme::new(Phone::EH, 2),
                    Phoneme::plain(Phone::M),
                    Phoneme::plain(Phone::IY),
                ]),
            ),
            (
                "non",
                same(&[
                    Phoneme::plain(Phone::N),
                    Phoneme::new(Phone::AA, 2),
                    Phoneme::plain(Phone::N),
                ]),
                same(&[
                    Phoneme::plain(Phone::N),
                    Phoneme::new(Phone::AA, 2),
                    Phoneme::plain(Phone::N),
                ]),
            ),
            (
                "out",
                same(&[Phoneme::new(Phone::AW, 2), Phoneme::plain(Phone::T)]),
                same(&[Phoneme::new(Phone::AW, 2), Phoneme::plain(Phone::T)]),
            ),
            (
                "dis",
                unstressed(&[Phone::D, Phone::IH, Phone::S]),
                vec![
                    Phoneme::plain(Phone::D),
                    Phoneme::new(Phone::IH, 2),
                    Phoneme::plain(Phone::S),
                ],
            ),
            (
                "mis",
                unstressed(&[Phone::M, Phone::IH, Phone::S]),
                vec![
                    Phoneme::plain(Phone::M),
                    Phoneme::new(Phone::IH, 2),
                    Phoneme::plain(Phone::S),
                ],
            ),
            (
                "un",
                unstressed(&[Phone::AH, Phone::N]),
                vec![Phoneme::new(Phone::AH, 2), Phoneme::plain(Phone::N)],
            ),
            (
                "in",
                unstressed(&[Phone::IH, Phone::N]),
                vec![Phoneme::new(Phone::IH, 2), Phoneme::plain(Phone::N)],
            ),
            (
                "re",
                unstressed(&[Phone::R, Phone::I_BAR]),
                vec![Phoneme::plain(Phone::R), Phoneme::new(Phone::IY_LONG, 2)],
            ),
            (
                "pre",
                vec![
                    Phoneme::plain(Phone::P),
                    Phoneme::plain(Phone::R),
                    Phoneme::new(Phone::IY_LONG, 2),
                ],
                vec![
                    Phoneme::plain(Phone::P),
                    Phoneme::plain(Phone::R),
                    Phoneme::new(Phone::IY_LONG, 2),
                ],
            ),
        ]
    })
}

const BRITISH: [(&str, &str); 23] = [
    ("isation", "ization"),
    ("ising", "izing"),
    ("ised", "ized"),
    ("ises", "izes"),
    ("ise", "ize"),
    ("yse", "yze"),
    ("our", "or"),
    ("ourable", "orable"),
    ("ours", "ors"),
    ("oured", "ored"),
    ("ouring", "oring"),
    ("tre", "ter"),
    ("tres", "ters"),
    ("bre", "ber"),
    ("ence", "ense"),
    ("ogue", "og"),
    ("mme", "m"),
    ("lled", "led"),
    ("lling", "ling"),
    ("ller", "ler"),
    ("oul", "ol"),
    ("ae", "e"),
    ("enqui", "inqui"),
];

/// Pronunciation of `word` from a shorter dictionary word, or `None`.
///
/// `lookup` returns the dictionary pronunciation of a spelling; `part` does the
/// same for a word that may be half of a compound (by default, `lookup`).
pub fn derive(
    word: &str,
    lookup: Lookup,
    part: Option<Part>,
    depth: usize,
) -> Option<Pronunciation> {
    let own_part: Part = match part {
        Some(part) => part,
        None => lookup,
    };

    let stem = |spelling: &str| -> Option<Pronunciation> {
        if spelling.chars().count() < 2 {
            return None;
        }
        lookup(spelling).or_else(|| {
            if depth < 2 {
                derive(spelling, lookup, Some(own_part), depth + 1)
            } else {
                None
            }
        })
    };

    let first = |candidates: &[String],
                 build: &dyn Fn(&[Phoneme]) -> Option<Pronunciation>|
     -> Option<Pronunciation> {
        for spelling in candidates {
            if let Some(found) = stem(spelling) {
                if let Some(built) = build(&found) {
                    return Some(built);
                }
            }
        }
        None
    };

    let plural_build = |found: &[Phoneme]| Some(plural(found));
    let past_build = |found: &[Phoneme]| Some(past(found));
    let adverb_build = |found: &[Phoneme]| Some(adverb(found));
    let identity = |found: &[Phoneme]| Some(found.to_vec());

    let chars: Vec<char> = word.chars().collect();
    let length = chars.len();
    let cut = |n: usize| -> String { chars[..length - n].iter().collect() };

    if ends_with(word, "'s") {
        return first(&[cut(2)], &plural_build);
    }
    if ends_with(word, "s'") {
        return first(&[cut(1)], &identity);
    }
    if ends_with(word, "ies") && length > 4 {
        if let Some(found) = first(&[format!("{}y", cut(3))], &plural_build) {
            return Some(found);
        }
    }
    if ends_with(word, "ves") && length > 4 {
        let found = first(
            &[format!("{}f", cut(3)), format!("{}fe", cut(3))],
            &|candidate: &[Phoneme]| {
                if candidate.last().map(|p| p.phone) == Some(Phone::F) {
                    let mut stem_phones = candidate[..candidate.len() - 1].to_vec();
                    stem_phones.push(Phoneme::plain(Phone::V));
                    Some(join(&stem_phones, &unstressed(&[Phone::Z])))
                } else {
                    None
                }
            },
        );
        if found.is_some() {
            return found;
        }
    }
    if ends_with(word, "es") && length > 3 {
        let candidates = if "sxzh".contains(chars[length - 3]) {
            vec![cut(2)]
        } else {
            Vec::new()
        };
        if let Some(found) = first(&candidates, &plural_build) {
            return Some(found);
        }
    }
    if ends_with(word, "s") && !ends_with_any(word, &["ss", "us", "is"]) && length > 3 {
        if let Some(found) = first(&[cut(1)], &plural_build) {
            return Some(found);
        }
    }
    if ends_with(word, "ied") && length > 4 {
        if let Some(found) = first(&[format!("{}y", cut(3))], &past_build) {
            return Some(found);
        }
    }
    if ends_with(word, "ed") && length > 3 {
        if let Some(found) = first(&stems(&cut(2)), &past_build) {
            return Some(found);
        }
    }
    if ends_with(word, "ing") && length > 4 {
        let build = |found: &[Phoneme]| Some(join(found, &unstressed(&[Phone::IH, Phone::NG])));
        if let Some(found) = first(&stems(&cut(3)), &build) {
            return Some(found);
        }
    }
    if ends_with(word, "ily") && length > 4 {
        if let Some(found) = first(&[format!("{}y", cut(3))], &adverb_build) {
            return Some(found);
        }
    }
    if ends_with(word, "ly") && length > 3 {
        let candidates = if ends_with(word, "bly") || ends_with(word, "ply") {
            vec![cut(2), format!("{}le", cut(2)), format!("{}e", cut(1))]
        } else {
            vec![cut(2)]
        };
        if let Some(found) = first(&candidates, &adverb_build) {
            return Some(found);
        }
    }

    for (spelling, phones) in endings() {
        if ends_with(word, spelling) && length - spelling.chars().count() > 2 {
            let body = cut(spelling.chars().count());
            if *spelling == "y"
                && !CONSONANT_LETTERS.contains(chars[length - spelling.chars().count() - 1])
            {
                continue; // "copay" is not "copa" + y
            }
            let vowel_first = phones[0].phone.is_vowel();
            let candidates = if vowel_first {
                stems(&body)
            } else if body.ends_with('i') {
                vec![format!("{}y", &body[..body.len() - 1]), body.clone()]
            } else {
                vec![body.clone()]
            };
            let build = |found: &[Phoneme]| Some(join(found, phones));
            if let Some(found) = first(&candidates, &build) {
                return Some(found);
            }
        }
    }

    for (spelling, plain, stressed) in prefixes() {
        if word.starts_with(spelling) && length - spelling.chars().count() > 2 {
            if let Some(found) = stem(&word[spelling.len()..]) {
                let first_stress = found
                    .iter()
                    .find(|phoneme| phoneme.phone.is_vowel())
                    .map(|phoneme| phoneme.stress)
                    .unwrap_or(0);
                let head = if first_stress == 1 { plain } else { stressed };
                return Some(join(head, &found));
            }
        }
    }

    for (old, new) in BRITISH {
        if let Some(position) = word.find(old) {
            let mut replaced = String::with_capacity(word.len());
            replaced.push_str(&word[..position]);
            replaced.push_str(new);
            replaced.push_str(&word[position + old.len()..]);
            if let Some(found) = stem(&replaced) {
                return Some(found);
            }
        }
    }

    if depth == 0 {
        // Two dictionary words of four letters or more: "sandpiper",
        // "houseplant". Shorter halves turn up by chance too often.
        let mut best: Option<(usize, Pronunciation, Pronunciation)> = None;
        for split in 4..length.saturating_sub(3) {
            let left = own_part(&chars[..split].iter().collect::<String>());
            let right = own_part(&chars[split..].iter().collect::<String>());
            if let (Some(left), Some(right)) = (left, right) {
                let score = split.min(length - split);
                if best
                    .as_ref()
                    .is_none_or(|(best_score, _, _)| score > *best_score)
                {
                    best = Some((score, left, right));
                }
            }
        }
        if let Some((_, left, right)) = best {
            return Some(compound(&left, &right));
        }
    }
    None
}

/// Is this spelling a dictionary word that may also be half of a compound?
///
/// CMUdict is full of surnames, so a word that is also listed with a regular
/// ending ("webs", "screens") is the ordinary one.
pub fn ordinary(word: &str, known: Lookup) -> Option<Pronunciation> {
    if word.chars().count() < 3 {
        return None;
    }
    let has_ending = ["s", "es", "ed", "ing"]
        .iter()
        .any(|ending| super::data::lexicon_lookup(&format!("{word}{ending}")).is_some());
    if !has_ending {
        return None;
    }
    known(word)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(phones: &[Phone]) -> Vec<Phoneme> {
        phones.iter().map(|phone| Phoneme::plain(*phone)).collect()
    }

    fn text(phones: &[Phoneme]) -> String {
        super::super::phone::to_text(phones)
    }

    #[test]
    fn join_star_plus_ing_keeps_the_r() {
        let star = p(&[Phone::S, Phone::T, Phone::AA_R]);
        let got = join(&star, &p(&[Phone::IH, Phone::NG]));
        assert_eq!(
            text(&got),
            "s t \u{0251}\u{02d0} \u{0279} \u{026a} \u{014b}"
        );
    }

    #[test]
    fn join_wait_plus_ed_flaps() {
        let wait = p(&[Phone::W, Phone::EY, Phone::T]);
        let got = join(&wait, &p(&[Phone::I_BAR, Phone::D]));
        assert_eq!(got[2].phone, Phone::TAP);
    }

    #[test]
    fn plurals_voice_by_the_last_phone() {
        let cat = p(&[Phone::K, Phone::AE, Phone::T]);
        assert_eq!(text(&plural(&cat)), "k \u{00e6} t s");
        let dog = p(&[Phone::D, Phone::AO_LONG, Phone::G]);
        assert_eq!(text(&plural(&dog)), "d \u{0254}\u{02d0} \u{0261} z");
        let bus = p(&[Phone::B, Phone::AH, Phone::S]);
        assert_eq!(text(&plural(&bus)), "b \u{028c} s \u{1d7b} z");
    }

    #[test]
    fn stems_offer_the_silent_e() {
        // `derive` passes the body without the ending, so "hoped" asks about "hop".
        assert_eq!(stems("hop"), vec!["hope", "hop"]);
        // A doubled consonant offers the undoubled spelling as well.
        assert_eq!(stems("stopp"), vec!["stopp", "stop", "stoppe"]);
        // A body that still carries the ending only gains the silent e.
        assert_eq!(stems("stopped"), vec!["stoppede", "stopped"]);
        assert!(stems("stormi").contains(&"stormy".to_string()));
    }

    #[test]
    fn derive_builds_regular_forms() {
        let lookup = |word: &str| -> Option<Pronunciation> {
            match word {
                "cat" => Some(p(&[Phone::K, Phone::AE, Phone::T])),
                "dog" => Some(p(&[Phone::D, Phone::AO_LONG, Phone::G])),
                "hope" => Some(vec![
                    Phoneme::plain(Phone::H),
                    Phoneme::new(Phone::OW, 1),
                    Phoneme::plain(Phone::P),
                ]),
                "happy" => Some(vec![
                    Phoneme::plain(Phone::H),
                    Phoneme::new(Phone::AE, 1),
                    Phoneme::plain(Phone::P),
                    Phoneme::plain(Phone::IY),
                ]),
                _ => None,
            }
        };
        let cats = derive("cats", &lookup, None, 0).unwrap();
        assert_eq!(text(&cats), "k \u{00e6} t s");
        let dogs = derive("dogs", &lookup, None, 0).unwrap();
        assert_eq!(text(&dogs), "d \u{0254}\u{02d0} \u{0261} z");
        let hoped = derive("hoped", &lookup, None, 0).unwrap();
        assert_eq!(text(&hoped), "h \u{02c8}o\u{028a} p t");
        let happily = derive("happily", &lookup, None, 0).unwrap();
        assert!(
            text(&happily).ends_with("p \u{026a} l i"),
            "{}",
            text(&happily)
        );
    }
}
