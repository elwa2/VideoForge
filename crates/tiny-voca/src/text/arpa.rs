//! CMUdict's phoneme set, the input of the conversion rules.
//!
//! A symbol carries an optional stress digit on its vowels: `AH0`, `EY1`.

/// The 39 base symbols of CMUdict.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Arpa {
    // Consonants.
    B,
    CH,
    D,
    DH,
    F,
    G,
    HH,
    JH,
    K,
    L,
    M,
    N,
    NG,
    P,
    R,
    S,
    SH,
    T,
    TH,
    V,
    W,
    Y,
    Z,
    ZH,
    // Vowels.
    AA,
    AE,
    AH,
    AO,
    AW,
    AY,
    EH,
    ER,
    EY,
    IH,
    IY,
    OW,
    OY,
    UH,
    UW,
}

impl Arpa {
    pub const ALL: [Arpa; 39] = [
        Arpa::AA,
        Arpa::AE,
        Arpa::AH,
        Arpa::AO,
        Arpa::AW,
        Arpa::AY,
        Arpa::B,
        Arpa::CH,
        Arpa::D,
        Arpa::DH,
        Arpa::EH,
        Arpa::ER,
        Arpa::EY,
        Arpa::F,
        Arpa::G,
        Arpa::HH,
        Arpa::IH,
        Arpa::IY,
        Arpa::JH,
        Arpa::K,
        Arpa::L,
        Arpa::M,
        Arpa::N,
        Arpa::NG,
        Arpa::OW,
        Arpa::OY,
        Arpa::P,
        Arpa::R,
        Arpa::S,
        Arpa::SH,
        Arpa::T,
        Arpa::TH,
        Arpa::UH,
        Arpa::UW,
        Arpa::V,
        Arpa::W,
        Arpa::Y,
        Arpa::Z,
        Arpa::ZH,
    ];

    /// The symbol as CMUdict writes it.
    pub fn name(self) -> &'static str {
        match self {
            Arpa::AA => "AA",
            Arpa::AE => "AE",
            Arpa::AH => "AH",
            Arpa::AO => "AO",
            Arpa::AW => "AW",
            Arpa::AY => "AY",
            Arpa::B => "B",
            Arpa::CH => "CH",
            Arpa::D => "D",
            Arpa::DH => "DH",
            Arpa::EH => "EH",
            Arpa::ER => "ER",
            Arpa::EY => "EY",
            Arpa::F => "F",
            Arpa::G => "G",
            Arpa::HH => "HH",
            Arpa::IH => "IH",
            Arpa::IY => "IY",
            Arpa::JH => "JH",
            Arpa::K => "K",
            Arpa::L => "L",
            Arpa::M => "M",
            Arpa::N => "N",
            Arpa::NG => "NG",
            Arpa::OW => "OW",
            Arpa::OY => "OY",
            Arpa::P => "P",
            Arpa::R => "R",
            Arpa::S => "S",
            Arpa::SH => "SH",
            Arpa::T => "T",
            Arpa::TH => "TH",
            Arpa::UH => "UH",
            Arpa::UW => "UW",
            Arpa::V => "V",
            Arpa::W => "W",
            Arpa::Y => "Y",
            Arpa::Z => "Z",
            Arpa::ZH => "ZH",
        }
    }

    pub fn from_name(name: &str) -> Option<Arpa> {
        Arpa::ALL
            .iter()
            .copied()
            .find(|symbol| symbol.name() == name)
    }

    /// Whether the symbol is a vowel, which is where a stress digit may stand.
    pub fn is_vowel(self) -> bool {
        matches!(
            self,
            Arpa::AA
                | Arpa::AE
                | Arpa::AH
                | Arpa::AO
                | Arpa::AW
                | Arpa::AY
                | Arpa::EH
                | Arpa::ER
                | Arpa::EY
                | Arpa::IH
                | Arpa::IY
                | Arpa::OW
                | Arpa::OY
                | Arpa::UH
                | Arpa::UW
        )
    }

    /// Whether the symbol is a sibilant, which decides the `-es` vowel.
    pub fn is_sibilant(self) -> bool {
        matches!(
            self,
            Arpa::S | Arpa::Z | Arpa::SH | Arpa::ZH | Arpa::CH | Arpa::JH
        )
    }
}

/// One CMUdict symbol with its stress digit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Arpabet {
    pub base: Arpa,
    pub stress: Option<u8>,
}

impl Arpabet {
    /// Parse `"AH0"`, `"EY1"` or `"T"`.
    pub fn parse(symbol: &str) -> Option<Arpabet> {
        let (name, stress) = match symbol.as_bytes().last() {
            Some(b'0'..=b'2') => (
                &symbol[..symbol.len() - 1],
                Some(symbol.as_bytes()[symbol.len() - 1] - b'0'),
            ),
            _ => (symbol, None),
        };
        let base = Arpa::from_name(name)?;
        if stress.is_some() && !base.is_vowel() {
            return None;
        }
        Some(Arpabet { base, stress })
    }

    /// Parse a whole pronunciation; returns the symbol that did not parse.
    pub fn parse_all(text: &str) -> Result<Vec<Arpabet>, String> {
        text.split_whitespace()
            .map(|symbol| Arpabet::parse(symbol).ok_or_else(|| symbol.to_string()))
            .collect()
    }

    /// CMUdict spelling with the stress digit, e.g. `"AH0"`.
    pub fn symbol(&self) -> String {
        match self.stress {
            Some(stress) => format!("{}{stress}", self.base.name()),
            None => self.base.name().to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_round_trips() {
        assert_eq!(Arpa::ALL.len(), 39);
        for symbol in Arpa::ALL {
            assert_eq!(Arpa::from_name(symbol.name()), Some(symbol));
        }
        assert_eq!(Arpa::from_name("AHH"), None);
        assert_eq!(
            Arpa::ALL.iter().filter(|symbol| symbol.is_vowel()).count(),
            15
        );
    }

    #[test]
    fn stress_digits_parse_and_print() {
        assert_eq!(
            Arpabet::parse("AH0"),
            Some(Arpabet {
                base: Arpa::AH,
                stress: Some(0)
            })
        );
        assert_eq!(
            Arpabet::parse("T"),
            Some(Arpabet {
                base: Arpa::T,
                stress: None
            })
        );
        assert_eq!(Arpabet::parse("T0"), None, "a consonant takes no stress");
        assert_eq!(Arpabet::parse("ZZ"), None);
        assert_eq!(Arpabet::parse("EY1").unwrap().symbol(), "EY1");
        let phones = Arpabet::parse_all("HH AH0 L OW1").unwrap();
        assert_eq!(phones.len(), 4);
        assert_eq!(phones[3].base, Arpa::OW);
        assert_eq!(phones[3].stress, Some(1));
        assert_eq!(Arpabet::parse_all("HH XX").unwrap_err(), "XX");
    }
}
