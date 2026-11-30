//! الـ brief: مدخلات القناة، ملخصها الاستراتيجي، وبناء الـ prompt والتحقق من الرد.

use crate::json::{clean_list, clean_text, extract_json};
use crate::Error;
use serde::{Deserialize, Serialize};

/// الحد الأقصى لعدد العناوين التي تُرسل للنموذج.
pub const MAX_SAMPLE_TITLES: usize = 40;

/// أقصى طول لعنوان واحد.
const MAX_TITLE_CHARS: usize = 160;

/// أقصى طول لوصف القناة.
const MAX_DESCRIPTION_CHARS: usize = 1200;

/// مدخلات المستخدم لتحليل القناة.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ChannelInputs {
    /// اسم القناة.
    pub channel_name: String,
    /// المجال/النيش.
    #[serde(default)]
    pub niche: String,
    /// الجمهور المستهدف.
    #[serde(default)]
    pub audience: String,
    /// وصف القناة كما هو على يوتيوب.
    #[serde(default)]
    pub description: String,
    /// عناوين فيديوهات سابقة (تساعد النموذج على فهم الأسلوب).
    #[serde(default)]
    pub sample_titles: Vec<String>,
    /// لغة المحتوى (`ar` هي الافتراضية).
    #[serde(default)]
    pub language: String,
    /// مزوّد الـ LLM المستخدم في التحليل والهوية.
    #[serde(default)]
    pub provider_id: Option<String>,
    /// الموديل المستخدم.
    #[serde(default)]
    pub model: Option<String>,
}

impl ChannelInputs {
    /// لغة المحتوى، مع الافتراضي العربي.
    pub fn language(&self) -> &str {
        match self.language.trim() {
            "" => "ar",
            other => other,
        }
    }

    /// تنظيف المدخلات وتقصير الحقول الطويلة (يُستدعى قبل الحفظ).
    pub fn normalized(mut self) -> Self {
        self.channel_name = clean_text(&self.channel_name);
        self.niche = clean_text(&self.niche);
        self.audience = clean_text(&self.audience);
        self.description = truncate_chars(&clean_text(&self.description), MAX_DESCRIPTION_CHARS);
        self.language = clean_text(&self.language);
        self.sample_titles = clean_list(self.sample_titles, MAX_SAMPLE_TITLES)
            .into_iter()
            .map(|title| truncate_chars(&title, MAX_TITLE_CHARS))
            .collect();
        self.provider_id = clean_optional(self.provider_id);
        self.model = clean_optional(self.model);
        self
    }

    /// التحقق من اكتمال ما يكفي للتحليل.
    pub fn validate(&self) -> Result<(), Error> {
        if self.channel_name.trim().is_empty() {
            return Err(Error::InvalidBrief("اسم القناة مطلوب".to_string()));
        }
        if self.niche.trim().is_empty() && self.description.trim().is_empty() {
            return Err(Error::InvalidBrief(
                "أضف مجال القناة أو وصفها على الأقل".to_string(),
            ));
        }
        if self.channel_name.chars().count() > 120 {
            return Err(Error::InvalidBrief("اسم القناة طويل جداً".to_string()));
        }
        Ok(())
    }
}

fn clean_optional(value: Option<String>) -> Option<String> {
    value
        .map(|inner| inner.trim().to_string())
        .filter(|inner| !inner.is_empty())
}

fn truncate_chars(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        return value.to_string();
    }
    value.chars().take(max).collect()
}

/// الـ brief الاستراتيجي للقناة.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ChannelBrief {
    /// ملخص القناة.
    pub summary: String,
    /// الجمهور.
    pub audience: String,
    /// النبرة.
    pub tone: String,
    /// جملة التمركز.
    pub positioning: String,
    /// محاور المحتوى.
    #[serde(default)]
    pub pillars: Vec<String>,
    /// نقاط القوة.
    #[serde(default)]
    pub strengths: Vec<String>,
    /// الفرص/الفجوات.
    #[serde(default)]
    pub gaps: Vec<String>,
    /// كلمات مفتاحية.
    #[serde(default)]
    pub keywords: Vec<String>,
}

impl ChannelBrief {
    /// تنظيف وتقصير القوائم قبل العرض أو الحفظ.
    pub fn normalized(mut self) -> Self {
        self.summary = clean_text(&self.summary);
        self.audience = clean_text(&self.audience);
        self.tone = clean_text(&self.tone);
        self.positioning = clean_text(&self.positioning);
        self.pillars = clean_list(self.pillars, 6);
        self.strengths = clean_list(self.strengths, 5);
        self.gaps = clean_list(self.gaps, 5);
        self.keywords = clean_list(self.keywords, 12);
        self
    }

    /// التحقق من الحد الأدنى المقبول للمراجعة.
    pub fn validate(&self) -> Result<(), Error> {
        if self.summary.trim().is_empty() {
            return Err(Error::InvalidBrief("ملخص القناة مطلوب".to_string()));
        }
        if self.positioning.trim().is_empty() {
            return Err(Error::InvalidBrief("جملة التمركز مطلوبة".to_string()));
        }
        if self.pillars.is_empty() {
            return Err(Error::InvalidBrief(
                "أضف محور محتوى واحداً على الأقل".to_string(),
            ));
        }
        Ok(())
    }
}

/// فك تسلسل رد النموذج إلى brief صالح.
pub fn parse_brief(raw: &str) -> Result<ChannelBrief, Error> {
    let object = extract_json(raw)
        .ok_or_else(|| Error::InvalidBrief("لم يُرجع النموذج كائن JSON".to_string()))?;
    let brief: ChannelBrief = serde_json::from_str(object)
        .map_err(|error| Error::InvalidBrief(format!("JSON غير متوافق: {error}")))?;
    let brief = brief.normalized();
    brief.validate()?;
    Ok(brief)
}

/// تعليمات النظام لتوليد الـ brief.
pub const BRIEF_SYSTEM: &str = "أنت استراتيجي محتوى لقنوات يوتيوب عربية. مهمتك إنتاج brief موجز \
ودقيق يصلح أساساً لهوية بصرية وسلسلة فيديوهات.

أعد JSON فقط، بلا شرح ولا علامات ``` ولا أي نص قبله أو بعده، بهذه المفاتيح:
{
  \"summary\": \"…\",
  \"audience\": \"…\",
  \"tone\": \"…\",
  \"positioning\": \"…\",
  \"pillars\": [\"…\"],
  \"strengths\": [\"…\"],
  \"gaps\": [\"…\"],
  \"keywords\": [\"…\"]
}

القواعد:
- summary: جملتان إلى ثلاث تلخّصان مجال القناة وما يميّزها.
- audience: الجمهور (الاهتمام والمشكلة) في جملة أو جملتين.
- tone: نبرة الحديث المناسبة، بلا مبالغة.
- positioning: جملة تمركز واحدة على صيغة «قناة … هي … لمن …».
- pillars: من 3 إلى 5 محاور محتوى.
- strengths: من 2 إلى 4 نقاط قوة مستخلصة من المعطيات فقط.
- gaps: من 2 إلى 4 فرص تحسين واقعية.
- keywords: من 5 إلى 10 كلمات مفتاحية عربية للبحث.
- لا تخترع أرقاماً أو إحصاءات، ولا تكتب أي شيء خارج JSON.";

/// بناء رسالة المستخدم من مدخلات القناة.
pub fn brief_prompt(inputs: &ChannelInputs) -> String {
    let mut prompt = String::new();
    prompt.push_str("بيانات القناة:\n");
    let name = inputs.channel_name.trim();
    prompt.push_str(&format!("اسم القناة: {name}\n"));
    let niche = inputs.niche.trim();
    if !niche.is_empty() {
        prompt.push_str(&format!("المجال: {niche}\n"));
    }
    let audience = inputs.audience.trim();
    if !audience.is_empty() {
        prompt.push_str(&format!("الجمهور المستهدف: {audience}\n"));
    }
    let description = inputs.description.trim();
    if !description.is_empty() {
        prompt.push_str(&format!("وصف القناة: {description}\n"));
    }
    let language = inputs.language();
    prompt.push_str(&format!("لغة المحتوى: {language}\n"));

    if inputs.sample_titles.is_empty() {
        prompt.push_str("\nلا توجد عناوين سابقة.\n");
    } else {
        prompt.push_str("\nعناوين فيديوهات سابقة:\n");
        for title in &inputs.sample_titles {
            let title = title.trim();
            prompt.push_str(&format!("- {title}\n"));
        }
    }
    prompt.push_str("\nأعد الـ brief الآن بصيغة JSON فقط.");
    prompt
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inputs() -> ChannelInputs {
        ChannelInputs {
            channel_name: "  عارف ليه  ".to_string(),
            niche: "تبسيط التقنية".to_string(),
            description: "فيديوهات قصيرة تشرح كيف تعمل الأشياء.".to_string(),
            sample_titles: vec![
                "عارف ليه الشاشة بتلمع؟".to_string(),
                "  ".to_string(),
                "عارف ليه الشاشة بتلمع؟".to_string(),
            ],
            ..Default::default()
        }
        .normalized()
    }

    #[test]
    fn normalizes_and_validates_inputs() {
        let inputs = inputs();
        assert_eq!(inputs.channel_name, "عارف ليه");
        assert_eq!(inputs.sample_titles.len(), 1);
        assert_eq!(inputs.language(), "ar");
        assert!(inputs.validate().is_ok());
    }

    #[test]
    fn rejects_empty_inputs() {
        let empty = ChannelInputs::default();
        assert!(empty.validate().is_err());
        let named_only = ChannelInputs {
            channel_name: "قناة".to_string(),
            ..Default::default()
        };
        assert!(named_only.validate().is_err());
    }

    #[test]
    fn parses_fenced_brief() {
        let raw = "إليك:\n```json\n{\"summary\":\"ملخص\",\"positioning\":\"قناة أ هي ب لمن ج\",\
\"pillars\":[\"محور\"],\"strengths\":[],\"gaps\":[],\"keywords\":[],\"audience\":\"شباب\",\
\"tone\":\"ودود\"}\n```";
        let brief = parse_brief(raw).expect("brief");
        assert_eq!(brief.summary, "ملخص");
        assert_eq!(brief.pillars.len(), 1);
    }

    #[test]
    fn rejects_incomplete_brief() {
        assert!(parse_brief("لا JSON").is_err());
        assert!(parse_brief("{\"summary\":\"x\"}").is_err());
        assert!(parse_brief("{\"positioning\":\"x\",\"pillars\":[\"y\"]}").is_err());
    }

    #[test]
    fn prompt_contains_channel_data() {
        let prompt = brief_prompt(&inputs());
        assert!(prompt.contains("عارف ليه"));
        assert!(prompt.contains("تبسيط التقنية"));
        assert!(prompt.contains("- عارف ليه الشاشة بتلمع؟"));
    }
}
