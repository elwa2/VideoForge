//! The 59 phones, as indices into the inventory.
//!
//! The id of a phone is its position in [`crate::text::symbols::SYMBOLS`] minus
//! the offset of the first phone, so a phone converts to a symbol id by adding
//! that offset. Working in ids rather than strings keeps the conversion rules —
//! which compare a phone against a handful of constants hundreds of times per
//! word — to integer comparisons.

use super::symbols::SYMBOLS;

/// Number of phones (26 consonants followed by 33 vowels).
pub const PHONE_COUNT: usize = 59;

/// First and last phone, in inventory order (the tail of `SYMBOLS`).
pub const FIRST_SYMBOL: usize = 17;
pub const LAST_SYMBOL: usize = 75;

/// One phone of the inventory.
///
/// The value is an index into the phone table, so it comes from a constant or
/// from [`Phone::from_name`], never from a number a caller made up.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Phone(u8);

impl Phone {
    // Consonants, in inventory order.
    pub const P: Phone = Phone(0);
    pub const B: Phone = Phone(1);
    pub const T: Phone = Phone(2);
    pub const D: Phone = Phone(3);
    pub const K: Phone = Phone(4);
    pub const G: Phone = Phone(5);
    pub const F: Phone = Phone(6);
    pub const V: Phone = Phone(7);
    pub const TH: Phone = Phone(8);
    pub const DH: Phone = Phone(9);
    pub const S: Phone = Phone(10);
    pub const Z: Phone = Phone(11);
    pub const SH: Phone = Phone(12);
    pub const ZH: Phone = Phone(13);
    pub const H: Phone = Phone(14);
    pub const M: Phone = Phone(15);
    pub const N: Phone = Phone(16);
    pub const NG: Phone = Phone(17);
    pub const L: Phone = Phone(18);
    pub const R: Phone = Phone(19);
    pub const Y: Phone = Phone(20);
    pub const W: Phone = Phone(21);
    pub const CH: Phone = Phone(22);
    pub const JH: Phone = Phone(23);
    pub const TAP: Phone = Phone(24);
    pub const GLOTTAL: Phone = Phone(25);

    // Vowels, in inventory order.
    pub const SCHWA: Phone = Phone(26);
    pub const A_OPEN: Phone = Phone(27);
    pub const ER: Phone = Phone(28);
    pub const I_BAR: Phone = Phone(29);
    pub const IH: Phone = Phone(30);
    pub const IY: Phone = Phone(31);
    pub const IY_LONG: Phone = Phone(32);
    pub const EH: Phone = Phone(33);
    pub const AE: Phone = Phone(34);
    pub const AH: Phone = Phone(35);
    pub const AA: Phone = Phone(36);
    pub const AO: Phone = Phone(37);
    pub const AO_LONG: Phone = Phone(38);
    pub const UH: Phone = Phone(39);
    pub const UW: Phone = Phone(40);
    pub const ER_LONG: Phone = Phone(41);
    pub const EY: Phone = Phone(42);
    pub const AY: Phone = Phone(43);
    pub const OY: Phone = Phone(44);
    pub const OW: Phone = Phone(45);
    pub const AW: Phone = Phone(46);
    pub const IA: Phone = Phone(47);
    pub const O_LONG: Phone = Phone(48);
    pub const AA_R: Phone = Phone(49);
    pub const AO_R: Phone = Phone(50);
    pub const O_R: Phone = Phone(51);
    pub const IH_R: Phone = Phone(52);
    pub const EH_R: Phone = Phone(53);
    pub const UH_R: Phone = Phone(54);
    pub const AY_R: Phone = Phone(55);
    pub const AY_A: Phone = Phone(56);
    pub const EL: Phone = Phone(57);
    pub const N_SYLLABIC: Phone = Phone(58);

    /// The phone's spelling, e.g. `"tʃ"`.
    pub fn name(self) -> &'static str {
        SYMBOLS[FIRST_SYMBOL + self.0 as usize]
    }

    /// The symbol id, which is what the model's embedding is indexed by.
    pub fn symbol_id(self) -> u32 {
        (FIRST_SYMBOL + self.0 as usize) as u32
    }

    /// Whether this phone is a vowel (33 of the 59).
    pub fn is_vowel(self) -> bool {
        self.0 as usize >= Self::SCHWA.0 as usize
    }

    /// Whether a stress mark may stand on this phone.
    pub fn takes_stress(self) -> bool {
        self.is_vowel()
    }

    /// The phone with a given spelling, if the inventory has it.
    pub fn from_name(name: &str) -> Option<Phone> {
        SYMBOLS[FIRST_SYMBOL..=LAST_SYMBOL]
            .iter()
            .position(|candidate| *candidate == name)
            .map(|index| Phone(index as u8))
    }
}

/// One phone with its stress (0 none, 1 primary, 2 secondary).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Phoneme {
    pub phone: Phone,
    pub stress: u8,
}

impl Phoneme {
    pub const fn new(phone: Phone, stress: u8) -> Phoneme {
        Phoneme { phone, stress }
    }

    pub const fn plain(phone: Phone) -> Phoneme {
        Phoneme { phone, stress: 0 }
    }
}

/// A word's pronunciation.
pub type Pronunciation = Vec<Phoneme>;

/// A pronunciation written with stress marks, e.g. `"h ə l ˈoʊ"`.
pub fn to_text(phones: &[Phoneme]) -> String {
    let mut out = String::new();
    for (index, phoneme) in phones.iter().enumerate() {
        if index > 0 {
            out.push(' ');
        }
        match phoneme.stress {
            1 => out.push('\u{02c8}'),
            2 => out.push('\u{02cc}'),
            _ => {}
        }
        out.push_str(phoneme.phone.name());
    }
    out
}

/// Parse a pronunciation written with stress marks.
///
/// Returns the name that was not a phone, so the caller can report it.
pub fn from_text(text: &str) -> Result<Pronunciation, String> {
    let mut phones = Vec::new();
    for unit in text.split_whitespace() {
        let mut rest = unit;
        let mut stress = 0u8;
        if let Some(tail) = rest.strip_prefix('\u{02c8}') {
            stress = 1;
            rest = tail;
        } else if let Some(tail) = rest.strip_prefix('\u{02cc}') {
            stress = 2;
            rest = tail;
        }
        let Some(phone) = Phone::from_name(rest) else {
            return Err(format!("{rest:?} is not a phone of the inventory"));
        };
        if stress != 0 && !phone.takes_stress() {
            return Err(format!("stress mark on the consonant {rest:?}"));
        }
        phones.push(Phoneme { phone, stress });
    }
    Ok(phones)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_their_names() {
        // Every constant must read back as the spelling it is named after; a
        // misnumbered id would otherwise only show up as a wrong vowel.
        let cases: [(Phone, &str); 59] = [
            (Phone::P, "p"),
            (Phone::B, "b"),
            (Phone::T, "t"),
            (Phone::D, "d"),
            (Phone::K, "k"),
            (Phone::G, "\u{0261}"),
            (Phone::F, "f"),
            (Phone::V, "v"),
            (Phone::TH, "\u{03b8}"),
            (Phone::DH, "\u{00f0}"),
            (Phone::S, "s"),
            (Phone::Z, "z"),
            (Phone::SH, "\u{0283}"),
            (Phone::ZH, "\u{0292}"),
            (Phone::H, "h"),
            (Phone::M, "m"),
            (Phone::N, "n"),
            (Phone::NG, "\u{014b}"),
            (Phone::L, "l"),
            (Phone::R, "\u{0279}"),
            (Phone::Y, "j"),
            (Phone::W, "w"),
            (Phone::CH, "t\u{0283}"),
            (Phone::JH, "d\u{0292}"),
            (Phone::TAP, "\u{027e}"),
            (Phone::GLOTTAL, "\u{0294}"),
            (Phone::SCHWA, "\u{0259}"),
            (Phone::A_OPEN, "\u{0250}"),
            (Phone::ER, "\u{025a}"),
            (Phone::I_BAR, "\u{1d7b}"),
            (Phone::IH, "\u{026a}"),
            (Phone::IY, "i"),
            (Phone::IY_LONG, "i\u{02d0}"),
            (Phone::EH, "\u{025b}"),
            (Phone::AE, "\u{00e6}"),
            (Phone::AH, "\u{028c}"),
            (Phone::AA, "\u{0251}\u{02d0}"),
            (Phone::AO, "\u{0254}"),
            (Phone::AO_LONG, "\u{0254}\u{02d0}"),
            (Phone::UH, "\u{028a}"),
            (Phone::UW, "u\u{02d0}"),
            (Phone::ER_LONG, "\u{025c}\u{02d0}"),
            (Phone::EY, "e\u{026a}"),
            (Phone::AY, "a\u{026a}"),
            (Phone::OY, "\u{0254}\u{026a}"),
            (Phone::OW, "o\u{028a}"),
            (Phone::AW, "a\u{028a}"),
            (Phone::IA, "i\u{0259}"),
            (Phone::O_LONG, "o\u{02d0}"),
            (Phone::AA_R, "\u{0251}\u{02d0}\u{0279}"),
            (Phone::AO_R, "\u{0254}\u{02d0}\u{0279}"),
            (Phone::O_R, "o\u{02d0}\u{0279}"),
            (Phone::IH_R, "\u{026a}\u{0279}"),
            (Phone::EH_R, "\u{025b}\u{0279}"),
            (Phone::UH_R, "\u{028a}\u{0279}"),
            (Phone::AY_R, "a\u{026a}\u{025a}"),
            (Phone::AY_A, "a\u{026a}\u{0259}"),
            (Phone::EL, "\u{0259}l"),
            (Phone::N_SYLLABIC, "n\u{0329}"),
        ];
        assert_eq!(cases.len(), PHONE_COUNT);
        for (phone, name) in cases {
            assert_eq!(phone.name(), name, "phone {} is named wrong", phone.0);
            assert_eq!(Phone::from_name(name), Some(phone));
        }
        // Ids are 0..=58 in order.
        for (index, (phone, _)) in cases.iter().enumerate() {
            assert_eq!(phone.0 as usize, index);
        }
    }

    #[test]
    fn vowels_are_the_tail() {
        assert!(!Phone::GLOTTAL.is_vowel());
        assert!(Phone::SCHWA.is_vowel());
        assert!(Phone::N_SYLLABIC.is_vowel());
        assert_eq!(
            (0..PHONE_COUNT)
                .filter(|index| Phone(*index as u8).is_vowel())
                .count(),
            33
        );
    }

    #[test]
    fn symbol_ids_follow_the_inventory() {
        assert_eq!(Phone::P.symbol_id(), 17);
        assert_eq!(Phone::N_SYLLABIC.symbol_id(), 75);
    }

    #[test]
    fn text_round_trips() {
        let phones = from_text("h \u{0259} l \u{02c8}o\u{028a}").unwrap();
        assert_eq!(phones.len(), 4);
        assert_eq!(phones[0], Phoneme::plain(Phone::H));
        assert_eq!(phones[2], Phoneme::plain(Phone::L));
        assert_eq!(
            phones[3],
            Phoneme::new(Phone::OW, 1),
            "the mark goes on the vowel"
        );
        assert_eq!(to_text(&phones), "h \u{0259} l \u{02c8}o\u{028a}");
        assert!(from_text("\u{02c8}s").is_err(), "stress on a consonant");
        assert!(from_text("zzz").is_err());
        assert_eq!(from_text("").unwrap().len(), 0);
    }
}
