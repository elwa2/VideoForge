//! فحوص التباين (WCAG) على لوحة ألوان الهوية.
//!
//! شرط قبول الهوية: تباين النص على الخلفية ≥ 4.5 قبل أي إنتاج فيديو.

use crate::Error;

/// حد WCAG AA للنص العادي.
pub const MIN_TEXT_CONTRAST: f64 = 4.5;

/// لون RGB بسيط.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    /// الأحمر.
    pub r: u8,
    /// الأخضر.
    pub g: u8,
    /// الأزرق.
    pub b: u8,
}

impl Rgb {
    /// إنشاء لون.
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Rgb { r, g, b }
    }

    /// قراءة لون من `#rrggbb` أو `#rgb`.
    pub fn from_hex(hex: &str) -> Result<Rgb, Error> {
        let trimmed = hex.trim().trim_start_matches('#');
        let expanded = match trimmed.len() {
            3 => trimmed.chars().flat_map(|c| [c, c]).collect::<String>(),
            6 => trimmed.to_string(),
            _ => return Err(Error::InvalidColor(hex.to_string())),
        };

        let parse = |slice: &str| u8::from_str_radix(slice, 16).ok();
        let red = parse(&expanded[0..2]);
        let green = parse(&expanded[2..4]);
        let blue = parse(&expanded[4..6]);

        match (red, green, blue) {
            (Some(r), Some(g), Some(b)) => Ok(Rgb::new(r, g, b)),
            _ => Err(Error::InvalidColor(hex.to_string())),
        }
    }

    /// السطوع النسبي حسب WCAG 2.x.
    pub fn luminance(self) -> f64 {
        0.2126 * channel(self.r) + 0.7152 * channel(self.g) + 0.0722 * channel(self.b)
    }

    /// نسبة التباين مقابل لون آخر (من 1 إلى 21).
    pub fn contrast_with(self, other: Rgb) -> f64 {
        contrast_ratio(self, other)
    }
}

fn channel(value: u8) -> f64 {
    let normalized = f64::from(value) / 255.0;
    if normalized <= 0.039_28 {
        normalized / 12.92
    } else {
        ((normalized + 0.055) / 1.055).powf(2.4)
    }
}

/// نسبة التباين بين لونين حسب WCAG.
pub fn contrast_ratio(first: Rgb, second: Rgb) -> f64 {
    let a = first.luminance();
    let b = second.luminance();
    let (lighter, darker) = if a >= b { (a, b) } else { (b, a) };
    (lighter + 0.05) / (darker + 0.05)
}

/// هل التباين كافٍ للنص العادي؟
pub fn passes_text_contrast(first: Rgb, second: Rgb) -> bool {
    contrast_ratio(first, second) >= MIN_TEXT_CONTRAST
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn black_on_white_is_maximum() {
        let ratio = contrast_ratio(Rgb::new(0, 0, 0), Rgb::new(255, 255, 255));
        assert!((ratio - 21.0).abs() < 0.01, "ratio = {ratio}");
        assert!(passes_text_contrast(
            Rgb::new(0, 0, 0),
            Rgb::new(255, 255, 255)
        ));
    }

    #[test]
    fn weak_pair_is_rejected() {
        let ratio = contrast_ratio(Rgb::new(255, 255, 0), Rgb::new(255, 255, 255));
        assert!(ratio < MIN_TEXT_CONTRAST);
    }

    #[test]
    fn parses_hex_colors() {
        assert_eq!(Rgb::from_hex("#4caf50"), Ok(Rgb::new(0x4c, 0xaf, 0x50)));
        assert_eq!(Rgb::from_hex("#fff"), Ok(Rgb::new(255, 255, 255)));
        assert!(Rgb::from_hex("#12").is_err());
        assert!(Rgb::from_hex("#zzzzzz").is_err());
    }

    #[test]
    fn default_brand_palette_is_readable() {
        let text = Rgb::from_hex("#e8e8ea").expect("valid");
        let bg = Rgb::from_hex("#1b1b1c").expect("valid");
        assert!(passes_text_contrast(text, bg));
    }
}
