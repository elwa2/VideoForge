//! استخراج JSON من رد نموذج قد يحيط به شرح أو علامات ```.

/// إرجاع أول قيمة JSON في النص، كائناً كان (`{...}`) أو مصفوفة (`[...]`).
///
/// يطابق الأقواس بعمق ويتجاهل ما بداخل النصوص، فلا تُقصّ مصفوفة تحوي كائنات.
/// لا يتحقق من صحة JSON؛ التحقق يحدث عند فك التسلسل.
pub fn extract_json(raw: &str) -> Option<&str> {
    let start = raw.find(['{', '['])?;
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for (offset, byte) in raw.as_bytes()[start..].iter().copied().enumerate() {
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'{' | b'[' => depth += 1,
            b'}' | b']' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(&raw[start..=start + offset]);
                }
            }
            _ => {}
        }
    }
    None
}

/// تنظيف نص: تقليم، وحذف الأسطر الفارغة.
pub fn clean_text(raw: &str) -> String {
    raw.trim().to_string()
}

/// تنظيف قائمة نصوص: تقليم، تجاهل الفارغ، حذف التكرار، بحد أقصى.
pub fn clean_list(items: Vec<String>, max: usize) -> Vec<String> {
    let mut cleaned: Vec<String> = Vec::new();
    for item in items {
        let value = item.trim();
        if value.is_empty() {
            continue;
        }
        if cleaned.iter().any(|existing| existing == value) {
            continue;
        }
        cleaned.push(value.to_string());
        if cleaned.len() == max {
            break;
        }
    }
    cleaned
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_from_fenced_output() {
        let raw = "هذه النتيجة:\n```json\n{\"a\":1}\n```\nشكراً";
        assert_eq!(extract_json(raw), Some("{\"a\":1}"));
    }

    #[test]
    fn extracts_nested_object() {
        assert_eq!(extract_json("{\"a\":{\"b\":2}}"), Some("{\"a\":{\"b\":2}}"));
    }

    #[test]
    fn extracts_bare_arrays() {
        let raw = "النتيجة:\n[{\"a\":1},{\"b\":2}]\nانتهى";
        assert_eq!(extract_json(raw), Some("[{\"a\":1},{\"b\":2}]"));
    }

    #[test]
    fn returns_none_without_object() {
        assert_eq!(extract_json("لا يوجد شيء"), None);
        assert_eq!(extract_json("}"), None);
    }

    #[test]
    fn cleans_lists() {
        let items = vec![
            "  أ ".to_string(),
            String::new(),
            "أ".to_string(),
            "ب".to_string(),
        ];
        assert_eq!(clean_list(items, 5), vec!["أ".to_string(), "ب".to_string()]);
        assert_eq!(clean_list(vec!["a".into(), "b".into()], 1).len(), 1);
    }
}
