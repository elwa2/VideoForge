//! أفكار الفيديوهات: نموذج، prompt، فك تسلسل، وتحقق.

use crate::Error;
use serde::{Deserialize, Deserializer, Serialize};
use videoforge_channel::json::{clean_list, clean_text, extract_json};
use videoforge_channel::{ChannelBrief, ChannelIdentity};

/// أقصى عدد أفكار في طلب واحد.
pub const MAX_IDEAS: usize = 8;

/// مدة افتراضية (ثانية) للفيديو القصير.
pub const DEFAULT_DURATION_SEC: u32 = 45;

/// أقل وأعلى مدة مقبولة للفيديو.
const MIN_DURATION_SEC: u32 = 20;
const MAX_DURATION_SEC: u32 = 600;

/// فكرة فيديو واحدة.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct VideoIdea {
    /// العنوان المقترح.
    #[serde(default)]
    pub title: String,
    /// أول ثلاث ثوان.
    #[serde(default)]
    pub hook: String,
    /// الزاوية التي تميّز الفكرة.
    #[serde(default)]
    pub angle: String,
    /// نقاط النص.
    #[serde(default)]
    pub outline: Vec<String>,
    /// المدة المستهدفة بالثواني (يقبل رقماً أو نصاً رقمياً).
    #[serde(default, deserialize_with = "duration")]
    pub duration_sec: u32,
    /// لماذا تناسب هذه القناة.
    #[serde(default)]
    pub why: String,
}

impl VideoIdea {
    /// تنظيف وتقصير الحقول.
    pub fn normalized(mut self) -> Self {
        self.title = clean_text(&self.title);
        self.hook = clean_text(&self.hook);
        self.angle = clean_text(&self.angle);
        self.why = clean_text(&self.why);
        self.outline = clean_list(self.outline, 8);
        if self.duration_sec == 0 {
            self.duration_sec = DEFAULT_DURATION_SEC;
        }
        self.duration_sec = self.duration_sec.clamp(MIN_DURATION_SEC, MAX_DURATION_SEC);
        self
    }

    /// التحقق من اكتمال الفكرة.
    pub fn validate(&self) -> Result<(), Error> {
        if self.title.trim().is_empty() {
            return Err(Error::InvalidIdeas("العنوان مطلوب".to_string()));
        }
        if self.hook.trim().is_empty() {
            return Err(Error::InvalidIdeas("الخطاف (أول 3 ثوان) مطلوب".to_string()));
        }
        if self.outline.is_empty() {
            return Err(Error::InvalidIdeas(
                "أضف نقطة واحدة على الأقل في النقاط".to_string(),
            ));
        }
        Ok(())
    }
}

/// قراءة مدة قد تصل رقماً أو نصاً.
fn duration<'de, D>(deserializer: D) -> Result<u32, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        Number(f64),
        Text(String),
    }

    let value = match Option::<Raw>::deserialize(deserializer)? {
        Some(Raw::Number(value)) => value,
        Some(Raw::Text(text)) => text.trim().parse::<f64>().unwrap_or_default(),
        None => 0.0,
    };
    if value.is_finite() && value > 0.0 {
        Ok(value.round() as u32)
    } else {
        Ok(0)
    }
}

/// فك تسلسل رد النموذج إلى قائمة أفكار صالحة.
///
/// يقبل `{"ideas": [...]}` أو مصفوفة مباشرة، ويتجاهل الأفكار بلا عنوان.
pub fn parse_ideas(raw: &str) -> Result<Vec<VideoIdea>, Error> {
    let object =
        extract_json(raw).ok_or_else(|| Error::InvalidIdeas("لم يُرجع النموذج JSON".to_string()))?;
    let value: serde_json::Value = serde_json::from_str(object)
        .map_err(|error| Error::InvalidIdeas(format!("JSON غير متوافق: {error}")))?;

    let items = value
        .get("ideas")
        .and_then(serde_json::Value::as_array)
        .or_else(|| value.as_array())
        .ok_or_else(|| Error::InvalidIdeas("الرد لا يحتوي قائمة أفكار".to_string()))?;

    let mut ideas: Vec<VideoIdea> = Vec::new();
    for item in items {
        let Ok(idea) = serde_json::from_value::<VideoIdea>(item.clone()) else {
            continue;
        };
        let idea = idea.normalized();
        if idea.title.is_empty() {
            continue;
        }
        if ideas
            .iter()
            .any(|existing| existing.title.eq_ignore_ascii_case(&idea.title))
        {
            continue;
        }
        ideas.push(idea);
        if ideas.len() == MAX_IDEAS {
            break;
        }
    }

    if ideas.is_empty() {
        return Err(Error::InvalidIdeas("لم تُرجع أي فكرة صالحة".to_string()));
    }
    for idea in &ideas {
        idea.validate()?;
    }
    Ok(ideas)
}

/// تعليمات النظام لتوليد الأفكار.
pub const IDEAS_SYSTEM: &str = "أنت كاتب أفكار لفيديوهات يوتيوب عربية قصيرة. المطلوب أفكار \
قابلة للتنفيذ الآن لقناة محددة، لا كلام عام.

أعد JSON فقط، بلا شرح ولا علامات ``` ولا أي نص قبله أو بعده:
{ \"ideas\": [ { \"title\": \"…\", \"hook\": \"…\", \"angle\": \"…\", \"outline\": [\"…\"], \
\"duration_sec\": 45, \"why\": \"…\" } ] }

القواعد:
- title: عنوان عربي جذاب لا يزيد عن 60 حرفاً.
- hook: أول ثلاث ثوان في جملة واحدة تخلق فضولاً.
- angle: الزاوية التي تميّز الفكرة عن غيرها.
- outline: من 3 إلى 6 نقاط للنص.
- duration_sec: عدد صحيح بين 30 و120 ثانية.
- why: جملة واحدة تشرح لماذا تناسب هذه القناة تحديداً.
- لا تكرر أي عنوان مذكور في «تجنّب»، ولا تخترع أرقاماً أو مصادر.";

/// بناء رسالة المستخدم لتوليد الأفكار.
pub fn ideas_prompt(
    brief: &ChannelBrief,
    identity: Option<&ChannelIdentity>,
    count: usize,
    avoid: &[String],
    language: &str,
) -> String {
    let count = count.clamp(1, MAX_IDEAS);
    let mut prompt = String::new();
    prompt.push_str("ملف القناة:\n");

    let summary = brief.summary.trim();
    prompt.push_str(&format!("- الملخص: {summary}\n"));
    let positioning = brief.positioning.trim();
    if !positioning.is_empty() {
        prompt.push_str(&format!("- التمركز: {positioning}\n"));
    }
    let audience = brief.audience.trim();
    if !audience.is_empty() {
        prompt.push_str(&format!("- الجمهور: {audience}\n"));
    }
    let tone = brief.tone.trim();
    if !tone.is_empty() {
        prompt.push_str(&format!("- النبرة: {tone}\n"));
    }
    if !brief.pillars.is_empty() {
        prompt.push_str("- المحاور:\n");
        for pillar in &brief.pillars {
            let pillar = pillar.trim();
            prompt.push_str(&format!("  - {pillar}\n"));
        }
    }

    if let Some(identity) = identity {
        let name = identity.display_name.trim();
        let visual = identity.visual_style.trim();
        if !visual.is_empty() {
            prompt.push_str(&format!("- الأسلوب البصري: {visual}\n"));
        }
        if !name.is_empty() {
            prompt.push_str(&format!("- اسم القناة: {name}\n"));
        }
    }

    prompt.push_str(&format!("- لغة المحتوى: {language}\n"));
    prompt.push_str(&format!("\nأعد {count} أفكار.\n"));

    let avoid: Vec<&str> = avoid
        .iter()
        .map(|title| title.trim())
        .filter(|title| !title.is_empty())
        .collect();
    if !avoid.is_empty() {
        prompt.push_str("تجنّب هذه العناوين:\n");
        for title in avoid {
            prompt.push_str(&format!("- {title}\n"));
        }
    }

    prompt.push_str("\nأعد JSON فقط.");
    prompt
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brief() -> ChannelBrief {
        ChannelBrief {
            summary: "قناة تقنية قصيرة".to_string(),
            positioning: "قناة أ هي ب لمن ج".to_string(),
            audience: "شباب".to_string(),
            tone: "ودود".to_string(),
            pillars: vec!["أسباب تقنية".to_string()],
            ..Default::default()
        }
    }

    #[test]
    fn parses_ideas_from_wrapper() {
        let raw = r#"{"ideas":[
            {"title":"عنوان أول","hook":"خطاف","angle":"زاوية","outline":["أ","ب"],"duration_sec":45,"why":"تناسب"},
            {"title":"عنوان ثانٍ","hook":"خطاف٢","outline":["أ"],"duration_sec":"60"}
        ]}"#;
        let ideas = parse_ideas(raw).expect("ideas");
        assert_eq!(ideas.len(), 2);
        assert_eq!(ideas[1].duration_sec, 60);
    }

    #[test]
    fn parses_bare_array_and_drops_invalid() {
        let raw = r#"[{"title":"أ","hook":"خ","outline":["ن"]},{"title":"","hook":"خ","outline":["ن"]},{"title":"أ","hook":"خ","outline":["ن"]}]"#;
        let ideas = parse_ideas(raw).expect("ideas");
        assert_eq!(ideas.len(), 1);
    }

    #[test]
    fn missing_duration_falls_back_to_default() {
        let raw = r#"{"ideas":[{"title":"أ","hook":"خ","outline":["ن"]}]}"#;
        let ideas = parse_ideas(raw).expect("ideas");
        assert_eq!(ideas[0].duration_sec, DEFAULT_DURATION_SEC);
    }

    #[test]
    fn rejects_empty_or_broken() {
        assert!(parse_ideas("لا شيء").is_err());
        assert!(parse_ideas("{\"ideas\":[]}").is_err());
        assert!(parse_ideas("{\"ideas\":[{\"hook\":\"خ\"}]}").is_err());
    }

    #[test]
    fn clamps_duration() {
        let mut idea = VideoIdea {
            title: "أ".into(),
            hook: "خ".into(),
            outline: vec!["ن".into()],
            duration_sec: 5000,
            ..Default::default()
        };
        idea = idea.normalized();
        assert_eq!(idea.duration_sec, MAX_DURATION_SEC);
    }

    #[test]
    fn prompt_lists_pillars_and_avoided_titles() {
        let prompt = ideas_prompt(&brief(), None, 3, &["عنوان قديم".to_string()], "ar");
        assert!(prompt.contains("أسباب تقنية"));
        assert!(prompt.contains("- عنوان قديم"));
        assert!(prompt.contains("أعد 3 أفكار"));
    }
}
