//! توقيتات الكلمات: توزيع تناسبي بالحروف، ثم مطابقة LCS مع النص المنطوق.
//!
//! المزوّد قد يعيد نصاً منطوقاً مختلف الإملاء (تشكيل، همزات، ترقيم)؛ نوزّع المدة
//! على كلمات النص المنطوق، ثم نطابق كلمات النص الأصلي معها بـ LCS. كل كلمة بلا
//! مطابقة تُعلَّم `weak` حتى تعرض الواجهة تحذيراً بدل توقيت خاطئ صامت.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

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
    if words.is_empty() || duration.is_nan() || duration <= 0.0 {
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

/// توزيع المدة على الكلمات مع مطابقة نص منطوق إن وُجد.
///
/// بلا نص منطوق: نفس `proportional_split`. معه: وقت كل كلمة يأتي من الكلمة
/// المقابلة في النص المنطوق، والباقي يُعلَّم `weak`.
pub fn build_timings(script: &str, duration: f64, transcript: Option<&str>) -> Vec<WordTiming> {
    let original: Vec<&str> = script.split_whitespace().collect();
    if original.is_empty() || duration.is_nan() || duration <= 0.0 {
        return Vec::new();
    }
    match transcript.map(str::trim).filter(|text| !text.is_empty()) {
        Some(text) => align(script, duration, text),
        None => proportional_split(script, duration),
    }
}

/// حدود الكلمات في النص المنطوق (توزيع بالحروف).
fn spoken_spans(words: &[&str], duration: f64) -> Vec<(f64, f64)> {
    let total: f64 = words
        .iter()
        .map(|word| word.chars().count().max(1) as f64)
        .sum();
    let mut spans = Vec::with_capacity(words.len());
    let mut start = 0.0_f64;
    for (index, word) in words.iter().enumerate() {
        let share = word.chars().count().max(1) as f64 / total;
        let end = if index + 1 == words.len() {
            duration
        } else {
            start + share * duration
        };
        spans.push((start, end));
        start = end;
    }
    spans
}

fn align(script: &str, duration: f64, transcript: &str) -> Vec<WordTiming> {
    let original: Vec<&str> = script.split_whitespace().collect();
    let spoken: Vec<&str> = transcript.split_whitespace().collect();
    let mut timings = proportional_split(script, duration);

    // جداول LCS كبيرة تصبح مكلفة بلا فائدة؛ نكتفي بالتوزيع التناسبي.
    if spoken.is_empty() || original.len() > 800 || spoken.len() > 800 {
        return timings;
    }

    let spans = spoken_spans(&spoken, duration);
    let original_keys: Vec<String> = original.iter().map(|word| fold(word)).collect();
    let spoken_keys: Vec<String> = spoken.iter().map(|word| fold(word)).collect();
    let pairs = lcs_pairs(&original_keys, &spoken_keys);

    let mut matched: HashSet<usize> = HashSet::new();
    for (index, spoken_index) in &pairs {
        if let (Some(timing), Some(span)) = (timings.get_mut(*index), spans.get(*spoken_index)) {
            timing.s = span.0;
            timing.e = span.1;
            matched.insert(*index);
        }
    }

    for timing in &mut timings {
        timing.weak = !matched.contains(&timing.i);
    }
    enforce_monotonic(&mut timings, duration);
    timings
}

/// إصلاح الترتيب الزمني بعد استبدال بعض الأوقات بأوقات النص المنطوق.
fn enforce_monotonic(timings: &mut [WordTiming], duration: f64) {
    let mut previous = 0.0_f64;
    for timing in timings.iter_mut() {
        if timing.s < previous {
            timing.s = previous;
        }
        if timing.e < timing.s {
            timing.e = timing.s;
        }
        previous = timing.e;
    }
    if let Some(last) = timings.last_mut() {
        last.e = duration.max(last.s);
    }
}

/// توحيد الكلمة للمقارنة: حذف التشكيل والتطويل، وتوحيد الهمزات والتاء المربوطة.
fn fold(token: &str) -> String {
    token
        .chars()
        .filter(|character| !is_arabic_diacritic(*character) && *character != '\u{0640}')
        .map(|character| match character {
            'أ' | 'إ' | 'آ' | 'ٱ' => 'ا',
            'ة' => 'ه',
            'ى' => 'ي',
            other => other,
        })
        .filter(|character| character.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn is_arabic_diacritic(character: char) -> bool {
    matches!(character, '\u{064B}'..='\u{0652}' | '\u{0670}')
}

/// أزواج المطابقة (فهرس الأصلي، فهرس المنطوق) بأطول تسلسل مشترك.
fn lcs_pairs(original: &[String], spoken: &[String]) -> Vec<(usize, usize)> {
    let (rows, columns) = (original.len(), spoken.len());
    let mut table = vec![vec![0u32; columns + 1]; rows + 1];

    for row in (0..rows).rev() {
        for column in (0..columns).rev() {
            table[row][column] = if original[row] == spoken[column] {
                table[row + 1][column + 1] + 1
            } else {
                table[row + 1][column].max(table[row][column + 1])
            };
        }
    }

    let mut pairs = Vec::new();
    let (mut row, mut column) = (0usize, 0usize);
    while row < rows && column < columns {
        if original[row] == spoken[column] {
            pairs.push((row, column));
            row += 1;
            column += 1;
        } else if table[row + 1][column] >= table[row][column + 1] {
            row += 1;
        } else {
            column += 1;
        }
    }
    pairs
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
    fn fold_unifies_arabic_variants() {
        assert_eq!(fold("أَحْمَد"), fold("احمد"));
        assert_eq!(fold("مدرسة،"), fold("مدرسه"));
        assert_eq!(fold("على!"), fold("علي"));
    }

    #[test]
    fn timings_without_transcript_match_proportional() {
        let script = "واحد اثنين ثلاثة";
        let timings = build_timings(script, 9.0, None);
        assert_eq!(timings.len(), 3);
        assert!((timings[2].e - 9.0).abs() < 0.001);
        assert!(timings.iter().all(|timing| !timing.weak));
    }

    #[test]
    fn transcript_alignment_marks_missing_words_weak() {
        let timings = build_timings("واحد اثنين ثلاثة", 6.0, Some("واحد ثلاثة"));
        assert_eq!(timings.len(), 3);
        assert!(!timings[0].weak);
        assert!(timings[1].weak);
        assert!(!timings[2].weak);
        assert!((timings.last().map(|t| t.e).unwrap_or_default() - 6.0).abs() < 0.001);
    }

    #[test]
    fn transcript_with_different_orthography_matches() {
        let timings = build_timings("أحمد مدرسة", 4.0, Some("احمد مدرسه"));
        assert!(timings.iter().all(|timing| !timing.weak));
        assert!(timings[0].e > timings[0].s);
    }

    #[test]
    fn empty_input_is_safe() {
        assert!(proportional_split("   ", 10.0).is_empty());
        assert!(proportional_split("نص", 0.0).is_empty());
        assert!(proportional_split("نص", -1.0).is_empty());
    }
}
