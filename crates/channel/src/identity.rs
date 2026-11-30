//! الهوية البصرية للقناة: لوحة ألوان، خط، أسلوب بصري، وستايل الصور المصغرة.
//!
//! كل هوية تمر بفحص تباين WCAG قبل القبول، فلا تصل لوحة ألوان غير مقروءة إلى
//! مرحلة الرندر.

use crate::brief::ChannelBrief;
use crate::contrast::{contrast_ratio, Rgb, MIN_TEXT_CONTRAST};
use crate::json::{clean_list, clean_text, extract_json};
use crate::Error;
use serde::{Deserialize, Serialize};

/// حد التباين الأدنى للعناصر غير النصية (WCAG AA).
pub const MIN_ACCENT_CONTRAST: f64 = 3.0;

/// أقصى طول لشعار نصي.
const MAX_LOGO_CHARS: usize = 16;

/// هوية القناة.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ChannelIdentity {
    /// الاسم الظاهر للقناة.
    pub display_name: String,
    /// الشعار اللفظي القصير.
    pub tagline: String,
    /// وصف القناة (bio) الجاهز للصق في يوتيوب.
    pub bio: String,
    /// لون الخلفية الأساسي `#rrggbb`.
    pub primary_color: String,
    /// لون ثانوي `#rrggbb`.
    pub secondary_color: String,
    /// لون التمييز `#rrggbb`.
    pub accent_color: String,
    /// لون النص على الخلفية `#rrggbb`.
    pub text_color: String,
    /// الخط المقترح (متاح على ويندوز).
    pub font_family: String,
    /// وصف الأسلوب البصري للفيديو.
    pub visual_style: String,
    /// وصف ستايل الصور المصغرة.
    pub thumbnail_style: String,
    /// كلمات/حروف الشعار.
    pub logo_text: String,
    /// كلمات مفتاحية مساندة.
    #[serde(default)]
    pub keywords: Vec<String>,
}

impl ChannelIdentity {
    /// توحيد الألوان إلى `#rrggbb` الصغيرة وتقليم النصوص.
    pub fn normalized(mut self) -> Self {
        self.display_name = clean_text(&self.display_name);
        self.tagline = clean_text(&self.tagline);
        self.bio = clean_text(&self.bio);
        self.font_family = clean_text(&self.font_family);
        self.visual_style = clean_text(&self.visual_style);
        self.thumbnail_style = clean_text(&self.thumbnail_style);
        self.logo_text = clean_text(&self.logo_text);
        self.primary_color = normalize_hex(&self.primary_color);
        self.secondary_color = normalize_hex(&self.secondary_color);
        self.accent_color = normalize_hex(&self.accent_color);
        self.text_color = normalize_hex(&self.text_color);
        self.keywords = clean_list(self.keywords, 12);
        self
    }

    /// التحقق من اكتمال الهوية وقابلية قراءتها.
    pub fn validate(&self) -> Result<(), Error> {
        for (label, value) in [
            ("الاسم الظاهر", &self.display_name),
            ("الشعار اللفظي", &self.tagline),
            ("الوصف", &self.bio),
            ("الخط", &self.font_family),
            ("الأسلوب البصري", &self.visual_style),
            ("ستايل الصور المصغرة", &self.thumbnail_style),
            ("نص الشعار", &self.logo_text),
        ] {
            if value.trim().is_empty() {
                return Err(Error::InvalidIdentity(format!("{label} مطلوب")));
            }
        }

        if self.logo_text.chars().count() > MAX_LOGO_CHARS {
            return Err(Error::InvalidIdentity(
                "نص الشعار طويل: اجعله كلمة أو كلمتين".to_string(),
            ));
        }

        let primary = parse_hex(&self.primary_color)?;
        let secondary = parse_hex(&self.secondary_color)?;
        let accent = parse_hex(&self.accent_color)?;
        let text = parse_hex(&self.text_color)?;

        let text_ratio = contrast_ratio(text, primary);
        if text_ratio < MIN_TEXT_CONTRAST {
            return Err(Error::InvalidIdentity(format!(
                "تباين النص على الخلفية {text_ratio:.2} أقل من {MIN_TEXT_CONTRAST}"
            )));
        }

        let accent_ratio = contrast_ratio(accent, primary);
        if accent_ratio < MIN_ACCENT_CONTRAST {
            return Err(Error::InvalidIdentity(format!(
                "تباين لون التمييز على الخلفية {accent_ratio:.2} أقل من {MIN_ACCENT_CONTRAST}"
            )));
        }

        // اللون الثانوي يُستخدم في التدرجات؛ يكفي أن يكون لوناً صالحاً ومختلفاً.
        if secondary == primary {
            return Err(Error::InvalidIdentity(
                "اللون الثانوي مطابق للخلفية".to_string(),
            ));
        }

        Ok(())
    }
}

fn parse_hex(value: &str) -> Result<Rgb, Error> {
    Rgb::from_hex(value).map_err(|_| Error::InvalidIdentity(format!("لون غير صالح: {value}")))
}

/// تحويل أي صيغة مقبولة إلى `#rrggbb` صغيرة، وإبقاء غير الصالح كما هو ليرفضه الفحص.
fn normalize_hex(value: &str) -> String {
    match Rgb::from_hex(value) {
        Ok(rgb) => format!("#{:02x}{:02x}{:02x}", rgb.r, rgb.g, rgb.b),
        Err(_) => value.trim().to_string(),
    }
}

/// فك تسلسل رد النموذج إلى هوية صالحة.
pub fn parse_identity(raw: &str) -> Result<ChannelIdentity, Error> {
    let object = extract_json(raw)
        .ok_or_else(|| Error::InvalidIdentity("لم يُرجع النموذج كائن JSON".to_string()))?;
    let identity: ChannelIdentity = serde_json::from_str(object)
        .map_err(|error| Error::InvalidIdentity(format!("JSON غير متوافق: {error}")))?;
    let identity = identity.normalized();
    identity.validate()?;
    Ok(identity)
}

/// تعليمات النظام لتوليد الهوية.
pub const IDENTITY_SYSTEM: &str = "أنت مدير فني (art director) لقنوات يوتيوب عربية. مهمتك تحويل \
brief قناة إلى هوية بصرية قابلة للتنفيذ في فيديو رأسي/أفقي وصور مصغرة.

أعد JSON فقط، بلا شرح ولا علامات ``` ولا أي نص قبله أو بعده، بهذه المفاتيح:
{
  \"display_name\": \"…\",
  \"tagline\": \"…\",
  \"bio\": \"…\",
  \"primary_color\": \"#rrggbb\",
  \"secondary_color\": \"#rrggbb\",
  \"accent_color\": \"#rrggbb\",
  \"text_color\": \"#rrggbb\",
  \"font_family\": \"…\",
  \"visual_style\": \"…\",
  \"thumbnail_style\": \"…\",
  \"logo_text\": \"…\",
  \"keywords\": [\"…\"]
}

القواعد:
- الخلفية الأساسية داكنة (primary_color)، والنص فاتح، بتباين لا يقل عن 4.5:1.
- accent_color لامع وواضح على الخلفية، بتباين لا يقل عن 3:1.
- secondary_color مختلف عن الخلفية ويصلح للتدرجات.
- font_family خط عربي متاح على ويندوز (مثل Tahoma أو Segoe UI أو Cairo).
- tagline قصير (حتى 60 حرفاً)، وlogo_text كلمة أو كلمتان كحد أقصى.
- bio بين 200 و400 حرف، جاهز للصق في صفحة القناة.
- visual_style وthumbnail_style وصفان تنفيذيان (تكوين، حركة، نوع الخط، موضع النص) لا كلام عام.
- لا تكتب أي شيء خارج JSON.";

/// بناء رسالة المستخدم لتوليد الهوية من الـ brief.
pub fn identity_prompt(brief: &ChannelBrief, language: &str) -> String {
    let mut prompt = String::new();
    prompt.push_str("الـ brief المعتمد للقناة:\n");
    let summary = brief.summary.trim();
    prompt.push_str(&format!("الملخص: {summary}\n"));
    let audience = brief.audience.trim();
    if !audience.is_empty() {
        prompt.push_str(&format!("الجمهور: {audience}\n"));
    }
    let tone = brief.tone.trim();
    if !tone.is_empty() {
        prompt.push_str(&format!("النبرة: {tone}\n"));
    }
    let positioning = brief.positioning.trim();
    prompt.push_str(&format!("التمركز: {positioning}\n"));
    if !brief.pillars.is_empty() {
        prompt.push_str("المحاور:\n");
        for pillar in &brief.pillars {
            let pillar = pillar.trim();
            prompt.push_str(&format!("- {pillar}\n"));
        }
    }
    if !brief.keywords.is_empty() {
        let keywords = brief.keywords.join("، ");
        prompt.push_str(&format!("كلمات مفتاحية: {keywords}\n"));
    }
    prompt.push_str(&format!("لغة المحتوى: {language}\n"));
    prompt.push_str("\nأعد الهوية الآن بصيغة JSON فقط.");
    prompt
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brief::ChannelBrief;

    fn valid_identity() -> ChannelIdentity {
        ChannelIdentity {
            display_name: "عارف ليه".to_string(),
            tagline: "كل شيء له سبب".to_string(),
            bio: "قناة قصيرة تشرح كيف تعمل الأشياء حولنا بلغة بسيطة.".repeat(6),
            primary_color: "#111114".to_string(),
            secondary_color: "#2b2b34".to_string(),
            accent_color: "#4caf50".to_string(),
            text_color: "#ececf1".to_string(),
            font_family: "Tahoma".to_string(),
            visual_style: "خلفية داكنة، تدرجات خفيفة، حركة كاميرا بطيئة.".to_string(),
            thumbnail_style: "نصف الشاشة صورة مكبرة ونصفها نص عريض.".to_string(),
            logo_text: "V".to_string(),
            keywords: vec!["تقنية".to_string()],
        }
    }

    #[test]
    fn accepts_readable_palette() {
        let identity = valid_identity().normalized();
        assert_eq!(identity.primary_color, "#111114");
        assert!(identity.validate().is_ok());
    }

    #[test]
    fn rejects_low_contrast_text() {
        let mut identity = valid_identity();
        identity.text_color = "#1a1a1a".to_string();
        let error = identity.validate().expect_err("low contrast");
        assert!(error.to_string().contains("تباين"));
    }

    #[test]
    fn rejects_invisible_accent() {
        let mut identity = valid_identity();
        identity.accent_color = "#151518".to_string();
        assert!(identity.validate().is_err());
    }

    #[test]
    fn rejects_bad_colors_and_empty_fields() {
        let mut identity = valid_identity();
        identity.primary_color = "أزرق".to_string();
        assert!(identity.validate().is_err());

        let mut identity = valid_identity();
        identity.font_family = "  ".to_string();
        assert!(identity.validate().is_err());
    }

    #[test]
    fn parses_and_normalizes_model_output() {
        let raw = r##"{"display_name":"قناة","tagline":"شعار","bio":"وصف","primary_color":"#111",
"secondary_color":"#222","accent_color":"#4caf50","text_color":"#eee",
"font_family":"Tahoma","visual_style":"بسيط","thumbnail_style":"نص كبير","logo_text":"ق",
"keywords":["أ"]}"##;
        let identity = parse_identity(raw).expect("identity");
        assert_eq!(identity.primary_color, "#111111");
        assert_eq!(identity.text_color, "#eeeeee");
    }

    #[test]
    fn prompt_uses_brief() {
        let brief = ChannelBrief {
            summary: "ملخص".to_string(),
            positioning: "قناة أ هي ب لمن ج".to_string(),
            pillars: vec!["محور".to_string()],
            ..Default::default()
        };
        let prompt = identity_prompt(&brief, "ar");
        assert!(prompt.contains("ملخص"));
        assert!(prompt.contains("- محور"));
        assert!(prompt.contains("ar"));
    }
}
