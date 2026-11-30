//! النص المنطوق: مقاطع نصية، تقدير المدة، prompt، وتحقق.

use crate::ideas::VideoIdea;
use crate::Error;
use serde::{Deserialize, Serialize};
use videoforge_channel::json::{clean_text, extract_json};
use videoforge_channel::{ChannelBrief, ChannelIdentity};

/// سرعة القراءة التقديرية بالكلمات في الدقيقة (عربية، نبرة شرح).
pub const WORDS_PER_MINUTE: f64 = 150.0;

/// عدد المقاطع المسموح به.
const MAX_SECTIONS: usize = 12;

/// مقطع واحد من النص.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ScriptSection {
    /// اسم داخلي قصير للمقطع (لا يُقرأ).
    #[serde(default)]
    pub heading: String,
    /// النص المنطوق.
    #[serde(default)]
    pub narration: String,
}

/// نص الفيديو الكامل.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct VideoScript {
    /// عنوان الفيديو.
    #[serde(default)]
    pub title: String,
    /// المقاطع بالترتيب.
    #[serde(default)]
    pub sections: Vec<ScriptSection>,
    /// جملة الختام/الدعوة.
    #[serde(default)]
    pub cta: String,
}

impl VideoScript {
    /// تنظيف الحقول وحذف المقاطع الفارغة.
    pub fn normalized(mut self) -> Self {
        self.title = clean_text(&self.title);
        self.cta = clean_text(&self.cta);
        self.sections = self
            .sections
            .into_iter()
            .map(|section| ScriptSection {
                heading: clean_text(&section.heading),
                narration: clean_text(&section.narration),
            })
            .filter(|section| !section.heading.is_empty() || !section.narration.is_empty())
            .take(MAX_SECTIONS)
            .collect();
        self
    }

    /// التحقق من صلاحية النص.
    pub fn validate(&self) -> Result<(), Error> {
        if self.title.trim().is_empty() {
            return Err(Error::InvalidScript("العنوان مطلوب".to_string()));
        }
        if self.sections.len() < 2 {
            return Err(Error::InvalidScript(
                "النص يحتاج مقطعين على الأقل".to_string(),
            ));
        }
        if self
            .sections
            .iter()
            .any(|section| section.narration.trim().is_empty())
        {
            return Err(Error::InvalidScript("كل مقطع يحتاج نصاً منطوقاً".to_string()));
        }
        Ok(())
    }

    /// النص المنطوق كاملاً (المقاطع + الختام).
    pub fn narration(&self) -> String {
        let mut parts: Vec<&str> = self
            .sections
            .iter()
            .map(|section| section.narration.trim())
            .collect();
        if !self.cta.trim().is_empty() {
            parts.push(self.cta.trim());
        }
        parts.join(" ")
    }

    /// عدد الكلمات.
    pub fn word_count(&self) -> usize {
        self.narration().split_whitespace().count()
    }

    /// المدة المتوقعة بالثواني حسب سرعة القراءة.
    pub fn estimated_seconds(&self) -> f64 {
        let words = self.word_count() as f64;
        if words <= 0.0 {
            return 0.0;
        }
        words / WORDS_PER_MINUTE * 60.0
    }
}

/// فك تسلسل رد النموذج إلى نص صالح.
pub fn parse_script(raw: &str) -> Result<VideoScript, Error> {
    let object = extract_json(raw)
        .ok_or_else(|| Error::InvalidScript("لم يُرجع النموذج JSON".to_string()))?;
    let script: VideoScript = serde_json::from_str(object)
        .map_err(|error| Error::InvalidScript(format!("JSON غير متوافق: {error}")))?;
    let script = script.normalized();
    script.validate()?;
    Ok(script)
}

/// تعليمات النظام لكتابة النص.
pub const SCRIPT_SYSTEM: &str = "أنت كاتب سكربت لقناة يوتيوب عربية. تكتب نصاً منطوقاً فقط، بلا \
وصف مشاهد ولا توقيتات ولا markdown.

أعد JSON فقط، بلا شرح ولا علامات ``` ولا أي نص قبله أو بعده:
{ \"title\": \"…\", \"sections\": [ { \"heading\": \"…\", \"narration\": \"…\" } ], \"cta\": \"…\" }

القواعد:
- sections: من 4 إلى 7 مقاطع، أولها الخطاف (أول ثلاث ثوان) وآخرها خاتمة قصيرة.
- narration: جمل منطوقة فقط، عربية فصحى مبسطة، بلا رموز ولا هاشتاجات ولا أقواس ولا أرقام مكتوبة.
- heading: اسم داخلي قصير للمقطع، لا يُقرأ.
- cta: جملة دعوة واحدة في النهاية.
- التزم بعدد الكلمات المطلوب بتفاوت 10% كأقصى حد، لأن النص سيُقرأ آلياً.
- لا تكتب أي شيء خارج JSON.";

/// بناء رسالة المستخدم لكتابة النص من فكرة.
pub fn script_prompt(
    idea: &VideoIdea,
    brief: &ChannelBrief,
    identity: Option<&ChannelIdentity>,
    target_seconds: u32,
    language: &str,
) -> String {
    let words = ((f64::from(target_seconds.max(10)) / 60.0) * WORDS_PER_MINUTE).round() as u32;
    let mut prompt = String::new();
    prompt.push_str("الفكرة المختارة:\n");
    let title = idea.title.trim();
    prompt.push_str(&format!("- العنوان: {title}\n"));
    let hook = idea.hook.trim();
    if !hook.is_empty() {
        prompt.push_str(&format!("- الخطاف: {hook}\n"));
    }
    let angle = idea.angle.trim();
    if !angle.is_empty() {
        prompt.push_str(&format!("- الزاوية: {angle}\n"));
    }
    if !idea.outline.is_empty() {
        prompt.push_str("- النقاط:\n");
        for point in &idea.outline {
            let point = point.trim();
            prompt.push_str(&format!("  - {point}\n"));
        }
    }

    let tone = brief.tone.trim();
    if !tone.is_empty() {
        prompt.push_str(&format!("- النبرة: {tone}\n"));
    }
    let audience = brief.audience.trim();
    if !audience.is_empty() {
        prompt.push_str(&format!("- الجمهور: {audience}\n"));
    }
    if let Some(identity) = identity {
        let style = identity.visual_style.trim();
        if !style.is_empty() {
            prompt.push_str(&format!("- الأسلوب البصري (للتلميح فقط): {style}\n"));
        }
    }

    prompt.push_str(&format!(
        "\n- المدة المستهدفة: {target_seconds} ثانية (حوالي {words} كلمة).\n"
    ));
    prompt.push_str(&format!("- لغة المحتوى: {language}\n"));
    prompt.push_str("\nاكتب النص الآن بصيغة JSON فقط.");
    prompt
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script() -> VideoScript {
        VideoScript {
            title: "عنوان".to_string(),
            sections: vec![
                ScriptSection {
                    heading: "خطاف".to_string(),
                    narration: "جملة أولى قصيرة".to_string(),
                },
                ScriptSection {
                    heading: "جسم".to_string(),
                    narration: "جملة ثانية أطول قليلاً".to_string(),
                },
            ],
            cta: "تابعنا".to_string(),
        }
    }

    #[test]
    fn counts_words_and_estimates_duration() {
        let script = script();
        // 7 كلمات في المقاطع + كلمة الختام.
        assert_eq!(script.word_count(), 8);
        // 8 كلمات على 150 كلمة/دقيقة = 3.2 ثانية.
        assert!((script.estimated_seconds() - 3.2).abs() < 0.01);
    }

    #[test]
    fn parses_and_drops_empty_sections() {
        let raw = r#"{"title":"ع","sections":[{"heading":"أ","narration":"نص"},{"heading":"ب","narration":"نص٢"},{"heading":"","narration":""}],"cta":""}"#;
        let script = parse_script(raw).expect("script");
        assert_eq!(script.sections.len(), 2);
        assert!(script.validate().is_ok());
    }

    #[test]
    fn rejects_incomplete_script() {
        assert!(parse_script("{}").is_err());
        assert!(parse_script(r#"{"title":"ع","sections":[{"narration":"واحد"}]}"#).is_err());
        assert!(parse_script(
            r#"{"title":"ع","sections":[{"narration":"واحد"},{"narration":" "}]}"#
        )
        .is_err());
    }

    #[test]
    fn prompt_includes_word_budget() {
        let idea = VideoIdea {
            title: "عنوان".to_string(),
            hook: "خطاف".to_string(),
            duration_sec: 60,
            outline: vec!["نقطة".to_string()],
            ..Default::default()
        };
        let brief = ChannelBrief::default();
        let prompt = script_prompt(&idea, &brief, None, 60, "ar");
        assert!(prompt.contains("150 كلمة"));
        assert!(prompt.contains("- نقطة"));
    }
}
