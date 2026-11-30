//! Letters outside ASCII: the accents the dictionary does not carry, and the
//! compatibility forms a text may be typed in.
//!
//! Unicode normalisation needs tables the standard library does not have, so
//! the forms that occur in prose are written out here: an accented Latin letter
//! with its accent, and the compatibility forms a storefront or a keyboard
//! produces. Everything else is left as it is.

/// `ß`, `æ` and the other letters whose plain form is more than the letter.
fn letter_form(character: char) -> Option<&'static str> {
    Some(match character {
        '\u{00df}' => "ss",
        '\u{00e6}' => "ae",
        '\u{00c6}' => "Ae",
        '\u{0153}' => "oe",
        '\u{0152}' => "Oe",
        '\u{00f8}' => "o",
        '\u{00d8}' => "O",
        '\u{0111}' => "d",
        '\u{0110}' => "D",
        '\u{0142}' => "l",
        '\u{0141}' => "L",
        '\u{00fe}' => "th",
        '\u{00de}' => "Th",
        '\u{00f0}' => "d",
        '\u{00d0}' => "D",
        _ => return None,
    })
}

/// An accented Latin letter without its accent ("café" is in the dictionary as
/// "cafe"). `None` for a character that has none, or that is not a letter.
pub fn plain_letter(character: char) -> Option<&'static str> {
    if character.is_ascii() || !character.is_alphabetic() {
        return None;
    }
    if let Some(form) = letter_form(character) {
        return Some(form);
    }
    accent_letter(character)
}

/// The accent-free form of a letter, `None` when the character is not a single
/// letter carrying an accent.
///
/// Unlike [`plain_letter`], a letter that is a different letter with a stroke
/// or a ligature (`ß`, `æ`, `ø`, `þ`) gives `None`: it is not "the same letter
/// with an accent".
pub fn unaccent(character: char) -> Option<&'static str> {
    if character.is_ascii() || !character.is_alphabetic() || letter_form(character).is_some() {
        return None;
    }
    accent_letter(character)
}

/// The plain form of an accented Latin letter.
fn accent_letter(character: char) -> Option<&'static str> {
    Some(match character {
        '\u{00e0}' | '\u{00e1}' | '\u{00e2}' | '\u{00e3}' | '\u{00e4}' | '\u{00e5}'
        | '\u{0101}' | '\u{0103}' | '\u{0105}' | '\u{01ce}' => "a",
        '\u{00c0}' | '\u{00c1}' | '\u{00c2}' | '\u{00c3}' | '\u{00c4}' | '\u{00c5}'
        | '\u{0100}' | '\u{0102}' | '\u{0104}' | '\u{01cd}' => "A",
        '\u{00e7}' | '\u{0107}' | '\u{0109}' | '\u{010d}' | '\u{010f}' => "c",
        '\u{00c7}' | '\u{0106}' | '\u{0108}' | '\u{010c}' | '\u{010e}' => "C",
        '\u{00e8}' | '\u{00e9}' | '\u{00ea}' | '\u{00eb}' | '\u{0113}' | '\u{0115}'
        | '\u{0117}' | '\u{0119}' | '\u{011b}' => "e",
        '\u{00c8}' | '\u{00c9}' | '\u{00ca}' | '\u{00cb}' | '\u{0112}' | '\u{0114}'
        | '\u{0116}' | '\u{0118}' | '\u{011a}' => "E",
        '\u{011d}' | '\u{011f}' | '\u{0121}' | '\u{0123}' => "g",
        '\u{011c}' | '\u{011e}' | '\u{0120}' | '\u{0122}' => "G",
        '\u{00ec}' | '\u{00ed}' | '\u{00ee}' | '\u{00ef}' | '\u{0129}' | '\u{012b}'
        | '\u{012d}' | '\u{012f}' | '\u{0131}' => "i",
        '\u{00cc}' | '\u{00cd}' | '\u{00ce}' | '\u{00cf}' | '\u{0128}' | '\u{012a}'
        | '\u{012c}' | '\u{012e}' | '\u{0130}' => "I",
        '\u{00f1}' | '\u{0144}' | '\u{0146}' | '\u{0148}' => "n",
        '\u{00d1}' | '\u{0143}' | '\u{0145}' | '\u{0147}' => "N",
        '\u{00f2}' | '\u{00f3}' | '\u{00f4}' | '\u{00f5}' | '\u{00f6}' | '\u{014d}'
        | '\u{014f}' | '\u{0151}' | '\u{01d2}' => "o",
        '\u{00d2}' | '\u{00d3}' | '\u{00d4}' | '\u{00d5}' | '\u{00d6}' | '\u{00d8}'
        | '\u{014c}' | '\u{014e}' | '\u{0150}' | '\u{01d1}' => "O",
        '\u{0155}' | '\u{0157}' | '\u{0159}' => "r",
        '\u{0154}' | '\u{0156}' | '\u{0158}' => "R",
        '\u{015b}' | '\u{015d}' | '\u{015f}' | '\u{0161}' | '\u{0219}' => "s",
        '\u{015a}' | '\u{015c}' | '\u{015e}' | '\u{0160}' | '\u{0218}' => "S",
        '\u{0163}' | '\u{0165}' | '\u{0167}' | '\u{021b}' => "t",
        '\u{0162}' | '\u{0164}' | '\u{0166}' | '\u{021a}' => "T",
        '\u{00f9}' | '\u{00fa}' | '\u{00fb}' | '\u{00fc}' | '\u{0169}' | '\u{016b}'
        | '\u{016d}' | '\u{016f}' | '\u{0171}' | '\u{0173}' => "u",
        '\u{00d9}' | '\u{00da}' | '\u{00db}' | '\u{00dc}' | '\u{0168}' | '\u{016a}'
        | '\u{016c}' | '\u{016e}' | '\u{0170}' | '\u{0172}' => "U",
        '\u{00fd}' | '\u{00ff}' | '\u{0177}' => "y",
        '\u{00dd}' | '\u{0176}' | '\u{0178}' => "Y",
        '\u{017a}' | '\u{017c}' | '\u{017e}' => "z",
        '\u{0179}' | '\u{017b}' | '\u{017d}' => "Z",
        _ => return None,
    })
}

/// The compatibility form of a character, as NFKC would produce it. `None`
/// when the character stands for itself.
///
/// Fullwidth forms are single characters and go through [`fullwidth`]; the
/// quotes and dashes are replaced by the rewriting pass, which knows where they
/// are a pause.
pub fn compatible(character: char) -> Option<&'static str> {
    Some(match character {
        '\u{00a0}' | '\u{2007}' | '\u{202f}' | '\u{2009}' => " ",
        '\u{fb00}' => "ff",
        '\u{fb01}' => "fi",
        '\u{fb02}' => "fl",
        '\u{fb03}' => "ffi",
        '\u{fb04}' => "ffl",
        '\u{fb05}' | '\u{fb06}' => "st",
        '\u{2070}' => "0",
        '\u{00b9}' => "1",
        '\u{2074}' => "4",
        '\u{2075}' => "5",
        '\u{2076}' => "6",
        '\u{2077}' => "7",
        '\u{2078}' => "8",
        '\u{2079}' => "9",
        '\u{2122}' => "TM",
        // `℃` and `℉` decompose to the degree sign and a letter; `©` and `®`
        // have no decomposition and reach the symbol words pass unchanged.
        '\u{2103}' => "\u{00b0}C",
        '\u{2109}' => "\u{00b0}F",
        '\u{2044}' => "/",
        _ => return None,
    })
}

/// The ASCII character a fullwidth letter or digit stands for.
pub fn fullwidth(character: char) -> Option<char> {
    const OFFSET: u32 = 0xfee0;
    let code = character as u32;
    match code {
        0xff10..=0xff19 | 0xff21..=0xff3a | 0xff41..=0xff5a => char::from_u32(code - OFFSET),
        _ => None,
    }
}

/// The ASCII character a fullwidth punctuation mark stands for.
pub fn fullwidth_mark(character: char) -> Option<char> {
    const OFFSET: u32 = 0xfee0;
    let code = character as u32;
    match code {
        0xff01..=0xff0f | 0xff1a..=0xff20 | 0xff3b..=0xff40 | 0xff5b..=0xff5e => {
            char::from_u32(code - OFFSET)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accents_come_off() {
        assert_eq!(plain_letter('\u{00e9}'), Some("e"));
        assert_eq!(plain_letter('\u{00e7}'), Some("c"));
        assert_eq!(plain_letter('\u{00df}'), Some("ss"));
        assert_eq!(plain_letter('a'), None);
        assert_eq!(plain_letter('4'), None);
    }

    #[test]
    fn fullwidth_forms_become_ascii() {
        // U+FF10 is the fullwidth zero; U+FF11 is the fullwidth one.
        assert_eq!(fullwidth('\u{ff10}'), Some('0'));
        assert_eq!(fullwidth('\u{ff11}'), Some('1'));
        assert_eq!(fullwidth('\u{ff21}'), Some('A'));
        assert_eq!(fullwidth_mark('\u{ff0c}'), Some(','));
    }
}
