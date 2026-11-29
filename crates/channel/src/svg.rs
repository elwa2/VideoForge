//! تعقيم شعار SVG المولَّد قبل قبوله وعرضه أو تصديره PNG.
//!
//! قائمة السماح صريحة: لا script، لا foreignObject، لا روابط خارجية، ولا
//! `style` تحتوي `url()`. الشعار البسيط (monogram أو wordmark هندسي) يكفي بها.

use crate::Error;

/// الوسوم المسموحة في الشعار (lowercase).
const ALLOWED_ELEMENTS: &[&str] = &[
    "svg",
    "g",
    "path",
    "circle",
    "rect",
    "ellipse",
    "line",
    "polyline",
    "polygon",
    "defs",
    "lineargradient",
    "stop",
];

/// أنماط ممنوعة كلياً.
const FORBIDDEN_TOKENS: &[&str] = &[
    "<script",
    "<foreignobject",
    "<!doctype",
    "<!entity",
    "<image",
    "<use",
    "<style",
    "javascript:",
    "xlink:href",
    "href=",
    "@import",
    "expression(",
];

/// فحص شعار SVG وإرجاعه كما هو (بعد trim) لو كان آمناً.
pub fn sanitize(source: &str) -> Result<String, Error> {
    let trimmed = source.trim();
    if trimmed.is_empty() {
        return Err(Error::EmptySvg);
    }

    let lower = trimmed.to_lowercase();
    if !lower.starts_with("<svg") {
        return Err(Error::NotSvg);
    }

    for &token in FORBIDDEN_TOKENS {
        if lower.contains(token) {
            return Err(Error::ForbiddenSvgToken(token.to_string()));
        }
    }

    if has_inline_handler(&lower) {
        return Err(Error::ForbiddenSvgToken("on* handler".to_string()));
    }

    // قاعدة متحفظة: أي `style` مع `url()` مرفوضة (حتى لو كان url داخلياً).
    if lower.contains("style=") && lower.contains("url(") {
        return Err(Error::ForbiddenSvgToken("style + url()".to_string()));
    }

    check_elements(&lower)?;

    Ok(trimmed.to_string())
}

/// فحص أسماء الوسوم المفتوحة مقابل قائمة السماح.
fn check_elements(lower: &str) -> Result<(), Error> {
    let mut rest = lower;
    while let Some(position) = rest.find('<') {
        rest = &rest[position + 1..];

        // إغلاق وسم أو تعليق أو تعليمات XML: نتجاهلها ونكمل.
        if rest.starts_with('/') || rest.starts_with('!') || rest.starts_with('?') {
            continue;
        }

        let name: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect();
        if name.is_empty() {
            continue;
        }
        if !ALLOWED_ELEMENTS.contains(&name.as_str()) {
            return Err(Error::ForbiddenSvgElement(name));
        }
    }
    Ok(())
}

/// هل توجد خاصية حدث مثل `onload=`؟
fn has_inline_handler(lower: &str) -> bool {
    let bytes = lower.as_bytes();
    for (index, byte) in bytes.iter().enumerate() {
        if !matches!(*byte, b' ' | b'\t' | b'\n' | b'\r') {
            continue;
        }
        let rest = &lower[index + 1..];
        if !rest.starts_with("on") {
            continue;
        }
        let name_len = rest[2..]
            .chars()
            .take_while(|c| c.is_ascii_alphabetic())
            .count();
        if name_len == 0 {
            continue;
        }
        let after = &rest[2 + name_len..];
        if after.starts_with('=') {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOGO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48">
  <defs><linearGradient id="g"><stop offset="0" stop-color="#4caf50"/></linearGradient></defs>
  <circle cx="24" cy="24" r="20" fill="url(#g)"/>
  <path d="M16 30 L24 14 L32 30 Z" fill="#1b1b1c"/>
</svg>"##;

    #[test]
    fn keeps_a_clean_geometric_logo() {
        let cleaned = sanitize(LOGO).expect("logo should pass");
        assert!(cleaned.starts_with("<svg"));
    }

    #[test]
    fn rejects_script_and_foreign_objects() {
        let cases = [
            r#"<svg><script>alert(1)</script></svg>"#,
            r#"<svg><foreignObject><div/></foreignObject></svg>"#,
            r#"<svg><image href="https://x/y.png"/></svg>"#,
            r##"<svg><use href="#a"/></svg>"##,
        ];
        for case in cases {
            assert!(sanitize(case).is_err(), "should reject: {case}");
        }
    }

    #[test]
    fn rejects_event_handlers_and_external_links() {
        for case in [
            r#"<svg onload="alert(1)"><rect width="4" height="4"/></svg>"#,
            r##"<svg><a xlink:href="http://evil">x</a></svg>"##,
        ] {
            assert!(sanitize(case).is_err(), "should reject: {case}");
        }
    }

    #[test]
    fn rejects_style_with_url() {
        let case = r#"<svg><rect width="4" height="4" style="fill: url(#g)"/></svg>"#;
        assert!(sanitize(case).is_err());
    }

    #[test]
    fn rejects_unknown_elements() {
        let case = r#"<svg><text x="1" y="1">x</text></svg>"#;
        assert_eq!(
            sanitize(case),
            Err(Error::ForbiddenSvgElement("text".to_string()))
        );
    }

    #[test]
    fn rejects_empty_and_non_svg() {
        assert_eq!(sanitize("   "), Err(Error::EmptySvg));
        assert_eq!(sanitize("<div></div>"), Err(Error::NotSvg));
    }
}
