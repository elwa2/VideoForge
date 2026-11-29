//! تقدير التوقيتات عندما لا يعيدها المزوّد: توزيع تناسبي بالحروف.
//!
//! هذه مجرد خطوة أولى؛ الطبقات الأعلى تُجري بعدها مطابقة LCS على مستوى الحرف
//! مع الإملاء الأصلي وتعلّم الكلمات ضعيفة المطابقة بـ `weak`.

use serde::{Deserialize, Serialize};

/// توقيت كلمة واحدة، بصيغة `VF_DATA.words[]` نفسها.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WordTiming {
    /// فهرس الكلمة داخل النص.
    pub i: usize,
    /// الكلمة كما ستُعرض في الكابشن.
    pub w: String,
    /// بداية الكلمة بالثواني.
    pub s: f64,
    /// نهاية الكلمة بالثواني.
    pub e: f64,
    /// هل المطابقة ضعيفة (تُعالج بلون/أسلوب مختلف)؟
    #[serde(default)]
    pub weak: bool,
}

/// توزيع المدة على الكلمات بحسب عدد الحروف.
///
/// الكلمة الأخيرة تنتهي عند `duration` بالضبط حتى تتزامن الكابشن مع الصوت.
/// يرجع قائمة فارغة لو كان النص فارغاً أو المدة غير موجبة.
pub fn proportional_split(script: &str, duration: f64) -> Vec<WordTiming> {
    let words: Vec<&str> = script.split_whitespace().collect();
    if words.is_empty() || !(duration > 0.0) {
        return Vec::new();
    }

    let total: f64 = words
        .iter()
        .map(|word| word.chars().count().max(1) as f64)
        .sum();

    let mut timings = Vec::with_capacity(words.len());
    let mut start = 0.0_f64;
    let last = words.len() - 1;

    for (index, word) in words.iter().enumerate() {
        let share = word.chars().count().max(1) as f64 / total;
        let end = if index == last {
            duration
        } else {
            start + share * duration
        };
        timings.push(WordTiming {
            i: index,
            w: (*word).to_string(),
            s: start,
            e: end,
            weak: false,
        });
        start = end;
    }

    timings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_whole_duration() {
        let timings = proportional_split("عارف ليه الفيديو ده مهم", 30.0);
        assert_eq!(timings.len(), 5);
        assert!((timings[0].s - 0.0).abs() < f64::EPSILON);
        assert!((timings[4].e - 30.0).abs() < f64::EPSILON);
        for pair in timings.windows(2) {
            assert!((pair[0].e - pair[1].s).abs() < f64::EPSILON);
        }
    }

    #[test]
    fn longer_words_get_more_time() {
        let timings = proportional_split("a bbbbbbbbbb", 10.0);
        assert!(timings[1].e - timings[1].s > timings[0].e - timings[0].s);
    }

    #[test]
    fn empty_input_is_safe() {
        assert!(proportional_split("   ", 10.0).is_empty());
        assert!(proportional_split("نص", 0.0).is_empty());
        assert!(proportional_split("نص", -1.0).is_empty());
    }
}
