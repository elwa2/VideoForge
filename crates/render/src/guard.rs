//! الفحص الثابت لأي كود HTML/JS مولَّد بالذكاء الاصطناعي.
//!
//! يُعتبر الكود المولَّد غير موثوق تماماً: يعمل في iframe بـ sandbox بدون
//! `allow-same-origin`، ولا يملك أي IPC أو صلاحيات Tauri. هذا الملف يمنع
//! الأنماط التي تحاول الوصول إلى الشبكة أو الملفات أو الوقت العشوائي.

/// خصائص الـ iframe المسموحة فقط.
pub const SANDBOX_ALLOW: &str = "allow-scripts";

/// سياسة CSP الصارمة لصفحة الـ sandbox.
pub const SANDBOX_CSP: &str = "default-src 'none'; script-src 'unsafe-inline'; \
style-src 'unsafe-inline'; img-src data:; font-src data:; media-src data: blob:";

/// الأنماط الممنوعة داخل الكود المولَّد (بند د من قيود المشروع).
///
/// المقارنة حرفية على كل سطر، وهي كافية لأن الهدف منع الوصول وليس تحليل JS كاملاً.
pub const FORBIDDEN: &[&str] = &[
    "eval(",
    "new Function",
    "fetch(",
    "XMLHttpRequest",
    "WebSocket",
    "import(",
    "importScripts",
    "localStorage",
    "document.cookie",
    "window.parent",
    "window.top",
    "__TAURI__",
    "speechSynthesis",
    "requestAnimationFrame",
    "Math.random",
    "Date.now",
    "performance.now",
];

/// مخالفة واحدة مع رقم السطر.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    /// النمط الممنوع الذي وُجد.
    pub pattern: &'static str,
    /// رقم السطر (يبدأ من 1).
    pub line: usize,
}

impl Violation {
    /// رسالة عربية جاهزة للعرض.
    pub fn message_ar(&self) -> String {
        format!(
            "السطر {} يحتوي على «{}» وهو ممنوع في الكود المولَّد",
            self.line, self.pattern
        )
    }
}

/// فحص كود كامل وإرجاع كل المخالفات.
pub fn scan(source: &str) -> Vec<Violation> {
    let mut violations = Vec::new();
    for (index, line) in source.lines().enumerate() {
        for &pattern in FORBIDDEN {
            if line.contains(pattern) {
                violations.push(Violation {
                    pattern,
                    line: index + 1,
                });
            }
        }
    }
    violations
}

/// هل الكود خالٍ من كل الأنماط الممنوعة؟
pub fn is_safe(source: &str) -> bool {
    scan(source).is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_a_clean_scene() {
        let code = "function scene_intro(g, p, T, vf) {\n  vf.card(g, p, 'مرحباً');\n}";
        assert!(scan(code).is_empty());
    }

    #[test]
    fn rejects_network_and_storage_access() {
        for bad in [
            "fetch('https://example.com')",
            "new XMLHttpRequest()",
            "new WebSocket('ws://x')",
            "localStorage.setItem('a', 'b')",
            "importScripts('x.js')",
            "const m = await import('x')",
        ] {
            assert!(!is_safe(bad), "should reject: {bad}");
        }
    }

    #[test]
    fn rejects_tauri_and_parent_access() {
        for bad in [
            "window.__TAURI__.core.invoke('x')",
            "window.parent.postMessage('x', '*')",
            "window.top.location = 'https://evil'",
            "document.cookie = 'a=1'",
        ] {
            assert!(!is_safe(bad), "should reject: {bad}");
        }
    }

    #[test]
    fn rejects_nondeterministic_drawing() {
        for bad in [
            "const r = Math.random();",
            "const t = Date.now();",
            "const t = performance.now();",
            "requestAnimationFrame(loop)",
            "speechSynthesis.speak(u)",
        ] {
            assert!(!is_safe(bad), "should reject: {bad}");
        }
    }

    #[test]
    fn reports_line_numbers() {
        let violations = scan("const a = 1;\nconst b = Math.random();\n");
        assert_eq!(
            violations,
            vec![Violation {
                pattern: "Math.random",
                line: 2
            }]
        );
        assert!(violations[0].message_ar().contains('2'));
    }

    #[test]
    fn csp_keeps_the_sandbox_locked_down() {
        assert!(SANDBOX_CSP.contains("default-src 'none'"));
        assert!(SANDBOX_CSP.contains("img-src data:"));
        assert!(!SANDBOX_ALLOW.contains("allow-same-origin"));
    }
}
