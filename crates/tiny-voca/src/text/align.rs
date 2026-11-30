//! Which letters spell which phoneme.
//!
//! Every phoneme of a pronunciation gets a run of zero to four letters, in
//! order, so that the runs spell the word. Several conversion rules need this:
//! the reduced vowel of "cabin" is not that of "sofa", and "more" and "for"
//! differ, though both are AO R in CMUdict.

use super::arpa::{Arpa, Arpabet};
use super::data::align_table;

/// Longest letter run one phoneme may take.
const MAX_RUN: usize = 4;
/// Score of a pair the table has never seen.
const UNSEEN: f64 = -14.0;
/// Score floor for an unreachable cell.
const FLOOR: f64 = -1e18;

/// Aligns pronunciations to spellings with the trained table.
#[derive(Clone, Copy, Debug, Default)]
pub struct Aligner;

impl Aligner {
    pub fn new() -> Aligner {
        Aligner
    }

    /// Log probability of `run` spelling `phone`; unseen pairs are penalised by
    /// how far their length is from one.
    pub fn score(&self, phone: Arpa, run: &str) -> f64 {
        match align_table().get(&(phone, run)) {
            Some(value) => *value,
            None => UNSEEN - 2.0 * ((run.chars().count() as f64) - 1.0).abs(),
        }
    }

    /// Split `word` into one letter run per phoneme.
    ///
    /// Returns `None` when the word is too long for the pronunciation, which
    /// happens for abbreviations such as "dept".
    pub fn align(&self, word: &str, phones: &[Arpabet]) -> Option<Vec<String>> {
        let letters: Vec<char> = word.chars().collect();
        let count = phones.len();
        if count == 0 || letters.len() > MAX_RUN * count {
            return None;
        }
        let width = letters.len() + 1;
        let mut best = vec![FLOOR; (count + 1) * width];
        let mut step = vec![0usize; (count + 1) * width];
        best[0] = 0.0;

        // `run` is a small stack buffer to avoid an allocation per cell.
        let mut run = String::with_capacity(MAX_RUN);
        for j in 1..=count {
            let phone = phones[j - 1].base;
            for i in 0..width {
                for k in 0..=MAX_RUN.min(i) {
                    let previous = best[(j - 1) * width + i - k];
                    if previous <= FLOOR {
                        continue;
                    }
                    run.clear();
                    run.extend(&letters[i - k..i]);
                    let value = previous + self.score(phone, &run);
                    if value > best[j * width + i] {
                        best[j * width + i] = value;
                        step[j * width + i] = k;
                    }
                }
            }
        }
        if best[count * width + letters.len()] <= FLOOR {
            return None;
        }

        let mut runs = Vec::with_capacity(count);
        let mut i = letters.len();
        for j in (1..=count).rev() {
            let k = step[j * width + i];
            runs.push(letters[i - k..i].iter().collect::<String>());
            i -= k;
        }
        runs.reverse();
        Some(runs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phones(text: &str) -> Vec<Arpabet> {
        Arpabet::parse_all(text).unwrap()
    }

    #[test]
    fn runs_spell_the_word() {
        let aligner = Aligner::new();
        for (word, arpabet) in [
            ("thought", "TH AO1 T"),
            ("box", "B AA1 K S"),
            ("hello", "HH AH0 L OW1"),
            ("straightforward", "S T R EY2 T F AO1 R W ER0 D"),
        ] {
            let runs = aligner.align(word, &phones(arpabet)).unwrap();
            assert_eq!(runs.len(), phones(arpabet).len());
            assert_eq!(runs.concat(), word, "{word}");
        }
    }

    #[test]
    fn the_shape_of_the_runs_is_sensible() {
        let aligner = Aligner::new();
        let runs = aligner.align("thought", &phones("TH AO1 T")).unwrap();
        assert_eq!(runs, vec!["th", "ough", "t"]);
        let runs = aligner.align("box", &phones("B AA1 K S")).unwrap();
        assert_eq!(runs.concat(), "box");
        // The final s has no letters of its own.
        assert_eq!(runs.last().map(String::as_str), Some(""));
    }

    #[test]
    fn a_word_too_long_for_its_pronunciation_fails() {
        let aligner = Aligner::new();
        assert!(aligner.align("abcdefghijklmnop", &phones("T")).is_none());
        assert!(aligner.align("word", &[]).is_none());
    }

    #[test]
    fn unseen_runs_are_penalised_by_length() {
        let aligner = Aligner::new();
        let unseen = aligner.score(Arpa::T, "zzzz");
        assert!(unseen < UNSEEN);
        assert!(aligner.score(Arpa::T, "zzzz") < aligner.score(Arpa::T, ""));
    }
}
