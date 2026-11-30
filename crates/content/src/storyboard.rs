//! الـ storyboard: مشاهد قابلة للتنفيذ، مدة كل مشهد، وفحص التطابق مع النص.

use crate::script::VideoScript;
use crate::Error;
use serde::{Deserialize, Deserializer, Serialize};
use videoforge_channel::json::{clean_text, extract_json};
use videoforge_channel::ChannelIdentity;

/// أقل وأكثر عدد مشاهد مقبول.
const MIN_SCENES: usize = 3;
const MAX_SCENES: usize = 40;

/// أطول مدة مقبولة لمشهد واحد (ثانية).
const MAX_SCENE_SEC: f64 = 60.0;

/// الانتقال الافتراضي بين المشاهد.
pub const DEFAULT_TRANSITION: &str = "cut";

/// مشهد واحد.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    /// ترتيب المشهد (يُعاد ترقيمه دائماً).
    #[serde(default)]
    pub index: usize,
    /// النص المنطوق في هذا المشهد.
    #[serde(default)]
    pub narration: String,
    /// الوصف البصري التنفيذي.
    #[serde(default)]
    pub visual: String,
    /// النص الظاهر على الشاشة.
    #[serde(default)]
    pub on_screen_text: String,
    /// مدة المشهد بالثواني (يقبل رقماً أو نصاً رقمياً).
    #[serde(default, deserialize_with = "seconds")]
    pub duration_sec: f64,
    /// نوع الانتقال.
    #[serde(default)]
    pub transition: String,
}

impl Scene {
    /// تنظيف الحقول وضبط المدة والانتقال.
    pub fn normalized(mut self, index: usize) -> Self {
        self.index = index;
        self.narration = clean_text(&self.narration);
        self.visual = clean_text(&self.visual);
        self.on_screen_text = clean_text(&self.on_screen_text);
        self.transition = clean_text(&self.transition);
        if self.transition.is_empty() {
            self.transition = DEFAULT_TRANSITION.to_string();
        }
        if !self.duration_sec.is_finite() || self.duration_sec <= 0.0 {
            self.duration_sec = 0.0;
        }
        if self.duration_sec > MAX_SCENE_SEC {
            self.duration_sec = MAX_SCENE_SEC;
        }
        self
    }

    /// تحقق من المشهد.
    pub fn validate(&self) -> Result<(), Error> {
        if self.narration.trim().is_empty() {
            return Err(Error::InvalidStoryboard(format!(
                "المشهد {} بلا نص منطوق",
                self.index
            )));
        }
        if self.visual.trim().is_empty() {
            return Err(Error::InvalidStoryboard(format!(
                "المشهد {} بلا وصف بصري",
                self.index
            )));
        }
        if self.duration_sec <= 0.0 {
            return Err(Error::InvalidStoryboard(format!(
                "المشهد {} بلا مدة صالحة",
                self.index
            )));
        }
        Ok(())
    }
}

/// الـ storyboard الكامل.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Storyboard {
    /// المشاهد بالترتيب.
    #[serde(default)]
    pub scenes: Vec<Scene>,
}

impl Storyboard {
    /// إعادة ترقيم المشاهد وتطبيعها.
    pub fn normalized(self) -> Self {
        Storyboard {
            scenes: self
                .scenes
                .into_iter()
                .take(MAX_SCENES)
                .enumerate()
                .map(|(index, scene)| scene.normalized(index + 1))
                .collect(),
        }
    }

    /// التحقق من الـ storyboard كاملاً.
    pub fn validate(&self) -> Result<(), Error> {
        if self.scenes.len() < MIN_SCENES {
            return Err(Error::InvalidStoryboard(format!(
                "يحتاج {MIN_SCENES} مشاهد على الأقل"
            )));
        }
        for scene in &self.scenes {
            scene.validate()?;
        }
        Ok(())
    }

    /// مجموع مدد المشاهد.
    pub fn total_seconds(&self) -> f64 {
        self.scenes.iter().map(|scene| scene.duration_sec).sum()
    }
}

/// قراءة مدة قد تصل رقماً أو نصاً.
fn seconds<'de, D>(deserializer: D) -> Result<f64, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        Number(f64),
        Text(String),
    }

    match Option::<Raw>::deserialize(deserializer)? {
        Some(Raw::Number(value)) => Ok(value),
        Some(Raw::Text(text)) => Ok(text.trim().parse::<f64>().unwrap_or_default()),
        None => Ok(0.0),
    }
}

/// فك تسلسل رد النموذج إلى storyboard صالح.
pub fn parse_storyboard(raw: &str) -> Result<Storyboard, Error> {
    let object = extract_json(raw)
        .ok_or_else(|| Error::InvalidStoryboard("لم يُرجع النموذج JSON".to_string()))?;
    let value: serde_json::Value = serde_json::from_str(object)
        .map_err(|error| Error::InvalidStoryboard(format!("JSON غير متوافق: {error}")))?;

    let storyboard = if value.get("scenes").is_some() {
        serde_json::from_value::<Storyboard>(value)
    } else {
        serde_json::from_value::<Vec<Scene>>(value).map(|scenes| Storyboard { scenes })
    }
    .map_err(|error| Error::InvalidStoryboard(format!("JSON غير متوافق: {error}")))?;

    let storyboard = storyboard.normalized();
    storyboard.validate()?;
    Ok(storyboard)
}

/// تعليمات النظام لبناء الـ storyboard.
pub const STORYBOARD_SYSTEM: &str = "أنت مخرج storyboard لفيديوهات يوتيوب عربية قصيرة. تحوّل النص \
المنطوق إلى مشاهد قابلة للتنفيذ في صفحة HTML/Canvas.

أعد JSON فقط، بلا شرح ولا علامات ``` ولا أي نص قبله أو بعده:
{ \"scenes\": [ { \"index\": 1, \"narration\": \"…\", \"visual\": \"…\", \"on_screen_text\": \"…\", \
\"duration_sec\": 4.5, \"transition\": \"cut\" } ] }

القواعد:
- كل جملة منطوقة تنتمي لمشهد واحد فقط، ولا يُعاد نص أي جملة في مشهد آخر.
- visual: تكوين تنفيذي (العناصر، التخطيط، الحركة، العمق، اللون المسيطر) لا كلاماً عاماً.
- on_screen_text: كلمة أو سطر قصير يظهر على الشاشة، ويمكن أن يكون فارغاً.
- duration_sec: بين 1.5 و12 ثانية، ومجموع المدد يجب أن يقارب المدة المستهدفة بتفاوت 5%.
- transition: واحدة من cut أو fade أو slide أو zoom.
- لا تكتب أي شيء خارج JSON.";

/// بناء رسالة المستخدم لبناء الـ storyboard من النص.
pub fn storyboard_prompt(
    script: &VideoScript,
    identity: Option<&ChannelIdentity>,
    target_seconds: u32,
    language: &str,
) -> String {
    let mut prompt = String::new();
    let title = script.title.trim();
    prompt.push_str(&format!("عنوان الفيديو: {title}\n"));
    prompt.push_str("النص المنطوق:\n");
    for section in &script.sections {
        let heading = section.heading.trim();
        let narration = section.narration.trim();
        prompt.push_str(&format!("- [{heading}] {narration}\n"));
    }
    let cta = script.cta.trim();
    if !cta.is_empty() {
        prompt.push_str(&format!("- [ختام] {cta}\n"));
    }

    if let Some(identity) = identity {
        let visual = identity.visual_style.trim();
        if !visual.is_empty() {
            prompt.push_str(&format!("\nالأسلوب البصري للقناة: {visual}\n"));
        }
        let thumbnail = identity.thumbnail_style.trim();
        if !thumbnail.is_empty() {
            prompt.push_str(&format!("أسلوب الصور المصغرة: {thumbnail}\n"));
        }
        let font = identity.font_family.trim();
        if !font.is_empty() {
            prompt.push_str(&format!("الخط: {font}\n"));
        }
        prompt.push_str(&format!(
            "الخلفية الأساسية: {} • التمييز: {} • النص: {}\n",
            identity.primary_color, identity.accent_color, identity.text_color
        ));
    }

    prompt.push_str(&format!(
        "\nالمدة المستهدفة للمجموع: {target_seconds} ثانية.\nلغة المحتوى: {language}\n"
    ));
    prompt.push_str("أعد الـ storyboard الآن بصيغة JSON فقط.");
    prompt
}

#[cfg(test)]
mod tests {
    use super::*;

    fn storyboard() -> Storyboard {
        Storyboard {
            scenes: vec![
                Scene {
                    index: 9,
                    narration: "أ".to_string(),
                    visual: "ب".to_string(),
                    duration_sec: 2.0,
                    ..Default::default()
                },
                Scene {
                    index: 9,
                    narration: "ج".to_string(),
                    visual: "د".to_string(),
                    duration_sec: 3.5,
                    ..Default::default()
                },
                Scene {
                    index: 9,
                    narration: "هـ".to_string(),
                    visual: "و".to_string(),
                    duration_sec: 1.5,
                    ..Default::default()
                },
            ],
        }
    }

    #[test]
    fn renumbers_and_totals() {
        let storyboard = storyboard().normalized();
        assert_eq!(storyboard.scenes[0].index, 1);
        assert_eq!(storyboard.scenes[2].index, 3);
        assert_eq!(storyboard.scenes[0].transition, DEFAULT_TRANSITION);
        assert!((storyboard.total_seconds() - 7.0).abs() < 0.001);
        assert!(storyboard.validate().is_ok());
    }

    #[test]
    fn parses_quoted_durations() {
        let raw = r#"{"scenes":[
            {"narration":"أ","visual":"ب","duration_sec":"2.5"},
            {"narration":"ج","visual":"د","duration_sec":3},
            {"narration":"هـ","visual":"و","duration_sec":"1.5"}
        ]}"#;
        let storyboard = parse_storyboard(raw).expect("storyboard");
        assert_eq!(storyboard.scenes.len(), 3);
        assert!((storyboard.total_seconds() - 7.0).abs() < 0.001);
    }

    #[test]
    fn accepts_bare_array() {
        let raw = r#"[{"narration":"أ","visual":"ب","duration_sec":2},
            {"narration":"ج","visual":"د","duration_sec":2},
            {"narration":"هـ","visual":"و","duration_sec":2}]"#;
        assert_eq!(parse_storyboard(raw).expect("storyboard").scenes.len(), 3);
    }

    #[test]
    fn rejects_too_few_or_incomplete() {
        let raw = r#"{"scenes":[{"narration":"أ","visual":"ب","duration_sec":2}]}"#;
        assert!(parse_storyboard(raw).is_err());
        let raw = r#"{"scenes":[
            {"narration":"","visual":"ب","duration_sec":2},
            {"narration":"ج","visual":"د","duration_sec":2},
            {"narration":"هـ","visual":"و","duration_sec":2}]}"#;
        assert!(parse_storyboard(raw).is_err());
    }

    #[test]
    fn clamps_absurd_duration() {
        let scene = Scene {
            narration: "أ".to_string(),
            visual: "ب".to_string(),
            duration_sec: 9999.0,
            ..Default::default()
        }
        .normalized(1);
        assert_eq!(scene.duration_sec, MAX_SCENE_SEC);
    }

    #[test]
    fn prompt_includes_style_and_duration() {
        let script = VideoScript {
            title: "ع".to_string(),
            sections: vec![crate::script::ScriptSection {
                heading: "خطاف".to_string(),
                narration: "نص".to_string(),
            }],
            cta: String::new(),
        };
        let identity = ChannelIdentity {
            visual_style: "داكن".to_string(),
            primary_color: "#111114".to_string(),
            accent_color: "#4caf50".to_string(),
            text_color: "#ececf1".to_string(),
            ..Default::default()
        };
        let prompt = storyboard_prompt(&script, Some(&identity), 60, "ar");
        assert!(prompt.contains("[خطاف] نص"));
        assert!(prompt.contains("60 ثانية"));
        assert!(prompt.contains("داكن"));
    }
}
