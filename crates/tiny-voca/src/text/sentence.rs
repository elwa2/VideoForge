//! What a word's pronunciation owes to its neighbours.
//!
//! Works on one clause, the words between two punctuation marks: sentence
//! stress, "the" and "to" before a vowel, linking r, and the flap at the end of
//! "it" and "at".

use super::phone::{Phone, Phoneme, Pronunciation};
use super::tables::StressClass;

/// Where a pronunciation came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Dictionary,
    Ending,
    Model,
    Letters,
    Inline,
    Name,
    Phrase,
    Override,
    Homograph,
    Function,
}

impl Source {
    pub fn as_str(self) -> &'static str {
        match self {
            Source::Dictionary => "dictionary",
            Source::Ending => "ending",
            Source::Model => "model",
            Source::Letters => "letters",
            Source::Inline => "inline",
            Source::Name => "name",
            Source::Phrase => "phrase",
            Source::Override => "override",
            Source::Homograph => "homograph",
            Source::Function => "function",
        }
    }
}

/// One spoken unit of a clause.
#[derive(Clone, Debug)]
pub struct Unit {
    /// Spelling in lower case; several words for a phrase.
    pub word: String,
    pub phones: Pronunciation,
    /// Stress class; `Written` means "as given".
    pub class: StressClass,
    /// The class as a table writes it ("u", "uf", "si", ...), for reports.
    pub kind: &'static str,
    /// Form to use when the word is promoted.
    pub final_form: Option<Pronunciation>,
    /// No word boundary before this unit (a hyphenated compound).
    pub attach: bool,
    pub source: Source,
}

impl Unit {
    pub fn new(word: impl Into<String>, phones: Pronunciation, class: StressClass) -> Unit {
        Unit {
            word: word.into(),
            phones,
            class,
            kind: "c",
            final_form: None,
            attach: false,
            source: Source::Dictionary,
        }
    }

    /// The last word of the spelling (a phrase may hold several).
    pub fn last_word(&self) -> &str {
        self.word.rsplit(' ').next().unwrap_or("")
    }

    /// The first word of the spelling.
    pub fn first_word(&self) -> &str {
        self.word.split(' ').next().unwrap_or("")
    }
}

/// Every phone unstressed.
pub fn unstress(phones: &[Phoneme]) -> Pronunciation {
    phones
        .iter()
        .map(|phoneme| Phoneme::plain(phoneme.phone))
        .collect()
}

/// Give the word a primary stress: on its marked vowel, else on its first vowel.
pub fn promote(phones: &[Phoneme]) -> Pronunciation {
    let marks: Vec<u8> = phones.iter().map(|phoneme| phoneme.stress).collect();
    let target = if marks.contains(&1) {
        return phones.to_vec();
    } else if marks.contains(&2) {
        // The last secondary.
        marks.iter().rposition(|stress| *stress == 2)
    } else {
        phones.iter().position(|phoneme| phoneme.phone.is_vowel())
    };
    let Some(target) = target else {
        return phones.to_vec();
    };
    phones
        .iter()
        .enumerate()
        .map(|(index, phoneme)| {
            Phoneme::new(
                phoneme.phone,
                if index == target { 1 } else { phoneme.stress },
            )
        })
        .collect()
}

/// Resolve the stress class of every unit of a clause, right to left.
pub fn stress_clause(units: &mut [Unit]) {
    let count = units.len();
    let mut primary_follows = false;
    for index in (0..count).rev() {
        let unit = &mut units[index];
        let promoted = || {
            unit.final_form
                .clone()
                .unwrap_or_else(|| promote(&unit.phones))
        };
        let phones = match unit.class {
            StressClass::Unstressed => unstress(&unit.phones),
            StressClass::UnstressedFinal => {
                if index == count - 1 {
                    promoted()
                } else {
                    unstress(&unit.phones)
                }
            }
            StressClass::UnstressedUnlessPrimary => {
                if primary_follows {
                    unstress(&unit.phones)
                } else {
                    promoted()
                }
            }
            StressClass::StressedAfterPrimary => {
                if primary_follows {
                    unit.phones.clone()
                } else {
                    promoted()
                }
            }
            StressClass::StressedInterior => {
                if !primary_follows {
                    promoted()
                } else if index == 0 {
                    unit.phones.clone()
                } else {
                    unstress(&unit.phones)
                }
            }
            StressClass::StressedFinal => {
                if index == count - 1 {
                    promoted()
                } else {
                    unit.phones.clone()
                }
            }
            // "c", "p" and "ss": as written.
            StressClass::Phrase | StressClass::Written => unit.phones.clone(),
        };
        unit.phones = phones;
        if unit.phones.iter().any(|phoneme| phoneme.stress == 1) {
            primary_follows = true;
        }
    }
    // A clause is never without any stress.
    if count > 0
        && !units
            .iter()
            .any(|unit| unit.phones.iter().any(|phoneme| phoneme.stress != 0))
    {
        for unit in units.iter_mut().rev() {
            if unit.phones.iter().any(|phoneme| phoneme.phone.is_vowel()) {
                unit.phones = promote(&unit.phones);
                break;
            }
        }
    }
}

/// Adjust the end of each word to the beginning of the next.
pub fn join_clause(units: &mut [Unit]) {
    for index in 0..units.len().saturating_sub(1) {
        let (before, after) = units.split_at_mut(index + 1);
        let unit = &mut before[index];
        let following = &mut after[0];
        if unit.phones.is_empty()
            || following.phones.is_empty()
            || !following.phones[0].phone.is_vowel()
        {
            continue;
        }
        let last = unit.phones[unit.phones.len() - 1];
        if unit.last_word() == "the" && last.phone == Phone::SCHWA {
            set_last(&mut unit.phones, Phone::IH, last.stress);
        } else if unit.last_word() == "to" && last.phone == Phone::SCHWA {
            set_last(&mut unit.phones, Phone::UH, last.stress);
        } else if matches!(following.first_word(), "and" | "or" | "if") {
            continue;
        } else if let Some(split) = split_r_coloured(last.phone) {
            set_last(&mut unit.phones, split, last.stress);
            unit.phones.push(Phoneme::plain(Phone::R));
        } else if is_rhotic(last.phone) {
            unit.phones.push(Phoneme::plain(Phone::R));
        } else if last.phone == Phone::T
            && matches!(unit.word.as_str(), "it" | "at")
            && unit.phones.len() > 1
            && unit.phones[unit.phones.len() - 2].phone.is_vowel()
        {
            set_last(&mut unit.phones, Phone::TAP, 0);
        }
    }
}

fn set_last(phones: &mut [Phoneme], phone: Phone, stress: u8) {
    let len = phones.len();
    phones[len - 1] = Phoneme::new(phone, stress);
}

fn split_r_coloured(phone: Phone) -> Option<Phone> {
    Some(match phone {
        Phone::AA_R => Phone::AA,
        Phone::AO_R => Phone::AO_LONG,
        Phone::O_R => Phone::O_LONG,
        Phone::IH_R => Phone::IH,
        Phone::EH_R => Phone::EH,
        Phone::UH_R => Phone::UH,
        _ => return None,
    })
}

fn is_rhotic(phone: Phone) -> bool {
    matches!(phone, Phone::ER | Phone::ER_LONG | Phone::AY_R)
}

/// Units of a clause as spoken words: an attached unit continues the one before.
pub fn groups(units: &[Unit]) -> Vec<Pronunciation> {
    let mut out: Vec<Pronunciation> = Vec::new();
    for unit in units {
        if unit.attach {
            if let Some(last) = out.last_mut() {
                last.extend_from_slice(&unit.phones);
                continue;
            }
        }
        out.push(unit.phones.clone());
    }
    out.retain(|group| !group.is_empty());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::phone::from_text;

    fn phones(text: &str) -> Pronunciation {
        from_text(text).unwrap()
    }

    fn unit(word: &str, text: &str, class: StressClass) -> Unit {
        Unit::new(word, phones(text), class)
    }

    #[test]
    fn promote_moves_stress_to_the_marked_vowel() {
        let got = promote(&phones("k \u{0259} m j \u{02cc}u\u{02d0} n"));
        let long_u = got.iter().find(|p| p.phone == Phone::UW).unwrap();
        assert_eq!(long_u.stress, 1, "a secondary becomes primary");
        let got = promote(&phones("k \u{0259} m j u\u{02d0} n"));
        assert_eq!(got[1].stress, 1, "otherwise the first vowel");
        let already = phones("h \u{0259} l \u{02c8}o\u{028a}");
        assert_eq!(promote(&already), already);
    }

    #[test]
    fn a_function_word_unstresses_and_the_last_one_keeps_stress() {
        let mut units = vec![
            unit("the", "\u{00f0} \u{0259}", StressClass::Unstressed),
            unit("cat", "k \u{02c8}\u{00e6} t", StressClass::Written),
        ];
        stress_clause(&mut units);
        assert!(units[0].phones.iter().all(|p| p.stress == 0));
        assert_eq!(units[1].phones[1].stress, 1);
    }

    #[test]
    fn a_clause_never_loses_all_stress() {
        let mut units = vec![unit("a", "\u{0259}", StressClass::Unstressed)];
        stress_clause(&mut units);
        assert_eq!(units[0].phones[0].stress, 1);
    }

    #[test]
    fn the_and_to_take_their_linked_form() {
        let mut units = vec![
            unit("the", "\u{00f0} \u{0259}", StressClass::Written),
            unit("end", "\u{02c8}\u{025b} n d", StressClass::Written),
        ];
        join_clause(&mut units);
        assert_eq!(units[0].phones[1].phone, Phone::IH);

        let mut units = vec![
            unit("to", "t \u{0259}", StressClass::Written),
            unit("us", "\u{02c8}\u{028c} s", StressClass::Written),
        ];
        join_clause(&mut units);
        assert_eq!(units[0].phones[1].phone, Phone::UH);
    }

    #[test]
    fn a_rhotic_word_gains_a_linking_r() {
        let mut units = vec![
            unit(
                "for",
                "f \u{02c8}\u{0254}\u{02d0}\u{0279}",
                StressClass::Written,
            ),
            unit("all", "\u{02c8}\u{0254}\u{02d0} l", StressClass::Written),
        ];
        join_clause(&mut units);
        assert_eq!(units[0].phones.last().unwrap().phone, Phone::R);
        // "and" blocks the link.
        let mut units = vec![
            unit(
                "for",
                "f \u{02c8}\u{0254}\u{02d0}\u{0279}",
                StressClass::Written,
            ),
            unit("and", "\u{02c8}\u{00e6} n d", StressClass::Written),
        ];
        join_clause(&mut units);
        assert_eq!(units[0].phones.last().unwrap().phone, Phone::AO_R);
    }

    #[test]
    fn it_before_a_vowel_flaps() {
        let mut units = vec![
            unit("it", "\u{02c8}\u{026a} t", StressClass::Written),
            unit("is", "\u{02c8}\u{026a} z", StressClass::Written),
        ];
        join_clause(&mut units);
        assert_eq!(units[0].phones.last().unwrap().phone, Phone::TAP);
    }

    #[test]
    fn attached_units_join_the_previous_group() {
        let mut second = unit("time", "t \u{02c8}a\u{026a} m", StressClass::Written);
        second.attach = true;
        let units = vec![
            unit(
                "part",
                "p \u{02c8}\u{0251}\u{02d0}\u{0279} t",
                StressClass::Written,
            ),
            second,
        ];
        let groups = groups(&units);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].len(), 6);
    }
}
