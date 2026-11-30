//! توليد كود المشاهد: عقد رسم حتمي، prompt، واستخراج الكود من رد النموذج.
//!
//! الكود المولَّد دالة واحدة `renderFrame(ctx, t, data)` ترسم إطاراً واحداً. الغلاف
//! الموثوق (في `videoforge_render`) هو من يشغّل الحلقة ويرسم الكابشن، فلا يحتاج
//! الكود المولَّد إلى ساعة أو مؤقتات — وهذا ما يجعل الرندر حتمياً.

use crate::{Error, Storyboard};
use serde::{Deserialize, Serialize};
use videoforge_channel::ChannelIdentity;

/// أقصى طول مقبول لكود المشاهد.
pub const MAX_SCENE_CHARS: usize = 200_000;

/// تعليمات النظام لكتابة كود المشاهد.
pub const SCENE_SYSTEM: &str = "أنت مبرمج رسومات Canvas. تكتب دالة JavaScript واحدة ترسم مشهد \
فيديو رأسي 9:16 بمقاس 720×1280.

أعد الكود فقط، بلا HTML وبلا CSS وبلا شرح وبلا علامات ```.

العقد المطلوب:
function renderFrame(ctx, t, data) { … }

- ctx: CanvasRenderingContext2D للوحة 720×1280.
- t: الزمن بالثواني من بداية الفيديو.
- data: { duration_sec, brand:{primary,accent,text,font}, scenes:[{index,start,end,visual,on_screen_text,narration}], words:[{w,s,e,weak}] }.

قواعد صارمة:
- ارسم عبر ctx فقط. ممنوع: fetch أو XMLHttpRequest أو WebSocket أو eval أو new Function أو import أو localStorage
  أو document أو window أو __TAURI__ أو speechSynthesis أو Date.now أو performance.now أو Math.random أو requestAnimationFrame.
- لا تحمّل صوراً أو خطوطاً خارجية؛ أشكال ونصوص فقط (fillRect، arc، النصوص).
- الحتمية: نفس t يجب أن يعطي نفس الرسم.
- املأ الخلفية بلون brand.primary في كل إطار، واستخدم brand.accent وbrand.text في العناصر.
- اقرأ المشهد الحالي من data.scenes بحسب t واعرض on_screen_text إن وُجد.
- اضبط ctx.direction = 'rtl' قبل النص العربي، وحجم الخط 48px أو أكبر، واترك 96px هامشاً عن الحواف.
- الكود يجب أن يعمل حتى لو كانت words أو scenes فارغة، وألا يطبع شيئاً في console.";

/// ألوان وأسلوب مختصران يُمرَّران في الـ prompt.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrandHint {
    /// لون الخلفية.
    pub primary: String,
    /// لون التمييز.
    pub accent: String,
    /// لون النص.
    pub text: String,
    /// الخط.
    pub font: String,
}

impl Default for BrandHint {
    fn default() -> Self {
        BrandHint {
            primary: "#111114".to_string(),
            accent: "#4caf50".to_string(),
            text: "#ececf1".to_string(),
            font: "Tahoma".to_string(),
        }
    }
}

impl BrandHint {
    /// أخذ الألوان من هوية القناة إن وُجدت.
    pub fn from_identity(identity: Option<&ChannelIdentity>) -> Self {
        let defaults = BrandHint::default();
        let Some(identity) = identity else {
            return defaults;
        };
        BrandHint {
            primary: pick(&identity.primary_color, &defaults.primary),
            accent: pick(&identity.accent_color, &defaults.accent),
            text: pick(&identity.text_color, &defaults.text),
            font: pick(&identity.font_family, &defaults.font),
        }
    }
}

fn pick(value: &str, fallback: &str) -> String {
    let value = value.trim();
    if value.is_empty() {
        fallback.to_string()
    } else {
        value.to_string()
    }
}

/// بناء رسالة المستخدم لكتابة كود المشاهد.
pub fn scene_prompt(
    storyboard: &Storyboard,
    identity: Option<&ChannelIdentity>,
    duration_sec: f64,
) -> String {
    let brand = BrandHint::from_identity(identity);
    let mut prompt = String::new();
    prompt.push_str("المشاهد المطلوب رسمها:\n");

    let mut start = 0.0_f64;
    for scene in &storyboard.scenes {
        let end = start + scene.duration_sec;
        let on_screen = scene.on_screen_text.trim();
        let visual = scene.visual.trim();
        prompt.push_str(&format!(
            "- مشهد {}: من {start:.1} إلى {end:.1} ثانية\n",
            scene.index
        ));
        if !on_screen.is_empty() {
            prompt.push_str(&format!("  نص الشاشة: {on_screen}\n"));
        }
        if !visual.is_empty() {
            prompt.push_str(&format!("  الوصف البصري: {visual}\n"));
        }
        start = end;
    }

    prompt.push_str(&format!(
        "\nالمدة الكلية: {duration_sec:.1} ثانية.\nألوان الهوية: الخلفية {} • التمييز {} • النص {} • الخط {}.\n",
        brand.primary, brand.accent, brand.text, brand.font
    ));
    prompt.push_str("اكتب الآن دالة renderFrame فقط.");
    prompt
}

/// استخراج الكود من رد النموذج والتحقق من العقد الأساسي.
///
/// يقبل رداً محاطاً بعلامات ``` أو نصاً قبله، ويرفض ما لا يعرّف `renderFrame`
/// أو ما يحاول إغلاق وسم السكربت.
pub fn extract_scene(raw: &str) -> Result<String, Error> {
    let mut text = raw.trim();

    if let Some(fence) = text.find("```") {
        let after = &text[fence + 3..];
        let after = after.trim_start_matches(|character: char| character.is_alphabetic());
        let after = after.trim_start_matches('\n');
        if let Some(end) = after.find("```") {
            text = &after[..end];
        } else {
            text = after;
        }
    }

    let code = text.trim();
    if code.is_empty() {
        return Err(Error::InvalidCode("رد النموذج فارغ".to_string()));
    }
    if code.chars().count() > MAX_SCENE_CHARS {
        return Err(Error::InvalidCode("الكود أطول من الحد المسموح".to_string()));
    }
    if !code.contains("renderFrame") {
        return Err(Error::InvalidCode(
            "الكود لا يعرّف الدالة renderFrame".to_string(),
        ));
    }

    let lowered = code.to_ascii_lowercase();
    if lowered.contains("<script") || lowered.contains("</script") {
        return Err(Error::InvalidCode(
            "الكود يحتوي على وسم script؛ أعد الدالة وحدها".to_string(),
        ));
    }

    Ok(code.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Scene;

    fn storyboard() -> Storyboard {
        Storyboard {
            scenes: vec![
                Scene {
                    index: 1,
                    narration: "أ".to_string(),
                    visual: "شاشة داكنة".to_string(),
                    on_screen_text: "مراية؟".to_string(),
                    duration_sec: 4.0,
                    transition: "cut".to_string(),
                },
                Scene {
                    index: 2,
                    narration: "ب".to_string(),
                    visual: "رسم تخطيطي".to_string(),
                    on_screen_text: "ب".to_string(),
                    duration_sec: 6.0,
                    transition: "fade".to_string(),
                },
            ],
        }
    }

    #[test]
    fn prompt_lists_scene_times_and_brand() {
        let prompt = scene_prompt(&storyboard(), None, 10.0);
        assert!(prompt.contains("من 0.0 إلى 4.0"));
        assert!(prompt.contains("من 4.0 إلى 10.0"));
        assert!(prompt.contains("نص الشاشة: مراية؟"));
        assert!(prompt.contains("#4caf50"));
    }

    #[test]
    fn extracts_fenced_code() {
        let raw = "هذا الكود:\n```js\nfunction renderFrame(ctx, t, data) {\n  ctx.fillRect(0,0,720,1280);\n}\n```\nبالتوفيق";
        let code = extract_scene(raw).expect("code");
        assert!(code.starts_with("function renderFrame"));
        assert!(code.ends_with('}'));
    }

    #[test]
    fn extracts_plain_code() {
        let raw = "function renderFrame(ctx, t, data) { return null; }";
        assert_eq!(extract_scene(raw).expect("code"), raw);
    }

    #[test]
    fn rejects_incomplete_or_unsafe_output() {
        assert!(extract_scene("").is_err());
        assert!(extract_scene("const a = 1;").is_err());
        assert!(extract_scene("function renderFrame(){}</script><script>alert(1)").is_err());
    }

    #[test]
    fn brand_defaults_and_identity() {
        let defaults = BrandHint::from_identity(None);
        assert_eq!(defaults.primary, "#111114");
        let identity = ChannelIdentity {
            primary_color: "#000000".to_string(),
            accent_color: "#ff0000".to_string(),
            text_color: String::new(),
            font_family: "Cairo".to_string(),
            ..Default::default()
        };
        let brand = BrandHint::from_identity(Some(&identity));
        assert_eq!(brand.primary, "#000000");
        assert_eq!(brand.text, "#ececf1");
        assert_eq!(brand.font, "Cairo");
    }
}
