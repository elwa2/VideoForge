//! تركيب مستند المعاينة: كانفس + غلاف موثوق + الكود المولَّد داخل CSP صارم.
//!
//! الغلاف هو الكود الموثوق الوحيد: هو من يشغّل حلقة الرسم ويرسم الكابشن من
//! التوقيتات، بينما الكود المولَّد يرسم إطاراً واحداً فقط بدلالة الزمن. لذلك لا
//! يحتاج الكود المولَّد إلى أي مؤقت أو عشوائية، ويبقى الرندر حتمياً.

use crate::guard::SANDBOX_CSP;
use crate::Error;
use serde::Serialize;
use std::fmt::Write as _;

/// عرض إطار الفيديو (9:16 رأسي).
pub const FRAME_WIDTH: u32 = 720;

/// ارتفاع إطار الفيديو.
pub const FRAME_HEIGHT: u32 = 1280;

/// لوحة ألوان المعاينة.
#[derive(Debug, Clone, Serialize)]
pub struct Brand {
    /// لون الخلفية.
    pub primary: String,
    /// لون التمييز.
    pub accent: String,
    /// لون النص.
    pub text: String,
    /// الخط.
    pub font: String,
}

impl Default for Brand {
    fn default() -> Self {
        Brand {
            primary: "#111114".to_string(),
            accent: "#4caf50".to_string(),
            text: "#ececf1".to_string(),
            font: "Tahoma".to_string(),
        }
    }
}

/// مشهد بزمنه المطلق بعد مطابقته لمدة الصوت.
#[derive(Debug, Clone, Serialize)]
pub struct SceneSlot {
    /// ترتيب المشهد.
    pub index: usize,
    /// بداية المشهد بالثواني.
    pub start: f64,
    /// نهاية المشهد بالثواني.
    pub end: f64,
    /// الوصف البصري.
    pub visual: String,
    /// النص الظاهر على الشاشة.
    pub on_screen_text: String,
    /// النص المنطوق.
    pub narration: String,
}

/// كلمة بتوقيتها.
#[derive(Debug, Clone, Serialize)]
pub struct WordSlot {
    /// الكلمة.
    pub w: String,
    /// البداية.
    pub s: f64,
    /// النهاية.
    pub e: f64,
    /// توقيت تقديري (بلا مطابقة).
    pub weak: bool,
}

/// كل ما يحتاجه مستند المعاينة.
#[derive(Debug, Clone, Serialize)]
pub struct PreviewData {
    /// مدة الصوت أو مجموع المشاهد.
    pub duration_sec: f64,
    /// عرض الكانفس.
    pub width: u32,
    /// ارتفاع الكانفس.
    pub height: u32,
    /// اللوحة.
    pub brand: Brand,
    /// المشاهد بالترتيب.
    pub scenes: Vec<SceneSlot>,
    /// توقيتات الكلمات.
    pub words: Vec<WordSlot>,
}

impl Default for PreviewData {
    fn default() -> Self {
        PreviewData {
            duration_sec: 5.0,
            width: FRAME_WIDTH,
            height: FRAME_HEIGHT,
            brand: Brand::default(),
            scenes: Vec::new(),
            words: Vec::new(),
        }
    }
}

/// يرفض الكود الذي يحاول إغلاق وسم السكربت أو حقن HTML.
fn has_script_escape(source: &str) -> bool {
    let lowered = source.to_ascii_lowercase();
    lowered.contains("<script") || lowered.contains("</script")
}

/// تركيب مستند HTML كامل للمعاينة داخل الـ sandbox.
pub fn document(scene: &str, data: &PreviewData) -> Result<String, Error> {
    if scene.trim().is_empty() {
        return Err(Error::GeneratedCodeRejected(
            "لا يوجد كود للمعاينة".to_string(),
        ));
    }
    if has_script_escape(scene) {
        return Err(Error::GeneratedCodeRejected(
            "الكود يحتوي على وسم script".to_string(),
        ));
    }

    let json = serde_json::to_string(data)
        .map_err(|error| Error::Sandbox(format!("تعذّر تجهيز بيانات المعاينة: {error}")))?
        // منع إغلاق وسم السكربت من داخل البيانات.
        .replace("</", "<\\/");

    let mut html = String::with_capacity(scene.len() + json.len() + SHELL.len() + 2048);
    html.push_str(
        "<!doctype html>\n<html lang=\"ar\" dir=\"rtl\">\n<head>\n<meta charset=\"utf-8\">\n",
    );
    html.push_str("<meta name=\"viewport\" content=\"width=");
    let _ = writeln!(html, "{}, initial-scale=1\">", data.width);
    html.push_str("<meta http-equiv=\"Content-Security-Policy\" content=\"");
    html.push_str(SANDBOX_CSP);
    html.push_str("\">\n<title>VideoForge preview</title>\n<style>");
    html.push_str(BASE_CSS);
    html.push_str("</style>\n</head>\n<body>\n<canvas id=\"vf-canvas\" width=\"");
    let _ = write!(html, "{}\" height=\"{}\">", data.width, data.height);
    html.push_str("</canvas>\n<script>window.VF_DATA = ");
    html.push_str(&json);
    html.push_str(";</script>\n<script>\n");
    html.push_str(scene);
    html.push_str("\n</script>\n<script>\n");
    html.push_str(SHELL);
    html.push_str("\n</script>\n</body>\n</html>\n");
    Ok(html)
}

/// تنسيق الصفحة: كانفس وحده في المنتصف بلا تمرير.
pub(crate) const BASE_CSS: &str = r##"html,body{margin:0;height:100%;background:#000;overflow:hidden}
body{display:flex;align-items:center;justify-content:center}
canvas{height:100%;width:auto;max-width:100%;display:block;background:#000}"##;

/// الغلاف الموثوق: حلقة الرسم + الكابشن + شريط الأخطاء.
const SHELL: &str = r##"(function () {
  var canvas = document.getElementById('vf-canvas');
  var ctx = canvas.getContext('2d');
  var data = window.VF_DATA || {};
  var brand = data.brand || {};
  var words = data.words || [];
  var duration = Number(data.duration_sec) > 0 ? Number(data.duration_sec) : 5;
  var origin = null;
  var failure = '';

  function currentWord(t) {
    var found = null;
    for (var i = 0; i < words.length; i += 1) {
      if (t >= words[i].s && t < words[i].e) {
        found = words[i];
      }
    }
    return found;
  }

  function caption(t) {
    var word = currentWord(t);
    if (!word) {
      return;
    }
    ctx.save();
    ctx.direction = 'rtl';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.font = '600 56px "' + (brand.font || 'Tahoma') + '", Tahoma, sans-serif';
    var boxWidth = Math.min(canvas.width - 96, ctx.measureText(word.w).width + 64);
    var x = (canvas.width - boxWidth) / 2;
    var y = canvas.height - 200;
    ctx.fillStyle = 'rgba(0,0,0,0.62)';
    ctx.fillRect(x, y, boxWidth, 96);
    ctx.fillStyle = word.weak ? (brand.accent || '#f5a524') : (brand.text || '#ffffff');
    ctx.fillText(word.w, canvas.width / 2, y + 50, boxWidth - 32);
    ctx.restore();
  }

  function banner() {
    ctx.save();
    ctx.fillStyle = 'rgba(220,38,38,0.92)';
    ctx.fillRect(0, 0, canvas.width, 96);
    ctx.fillStyle = '#ffffff';
    ctx.direction = 'ltr';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.font = '500 24px monospace';
    ctx.fillText('renderFrame: ' + failure.slice(0, 52), canvas.width / 2, 50);
    ctx.restore();
  }

  function paint(ts) {
    if (origin === null) {
      origin = ts;
    }
    var t = ((ts - origin) / 1000) % duration;
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    try {
      if (typeof window.renderFrame === 'function') {
        window.renderFrame(ctx, t, data);
      }
    } catch (error) {
      failure = String((error && error.message) || error);
    }
    caption(t);
    if (failure) {
      banner();
    }
    window.requestAnimationFrame(paint);
  }

  window.requestAnimationFrame(paint);
}());"##;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan;

    fn sample() -> PreviewData {
        PreviewData {
            duration_sec: 6.0,
            brand: Brand::default(),
            scenes: vec![SceneSlot {
                index: 1,
                start: 0.0,
                end: 6.0,
                visual: "شاشة داكنة".to_string(),
                on_screen_text: "مراية؟".to_string(),
                narration: "كل مرة".to_string(),
            }],
            words: vec![WordSlot {
                w: "مراية".to_string(),
                s: 0.0,
                e: 1.2,
                weak: false,
            }],
            ..PreviewData::default()
        }
    }

    #[test]
    fn document_is_locked_down_and_self_contained() {
        let html = document(
            "function renderFrame(ctx, t, data) { ctx.fillRect(0,0,720,1280); }",
            &sample(),
        )
        .expect("document");
        assert!(html.starts_with("<!doctype html>"));
        assert!(html.contains(SANDBOX_CSP));
        assert!(html.contains("id=\"vf-canvas\" width=\"720\" height=\"1280\""));
        assert!(html.contains("window.VF_DATA = {"));
        assert!(html.contains("function renderFrame"));
        assert!(html.contains("window.requestAnimationFrame(paint)"));
        assert!(!html.contains("https://"));
    }

    #[test]
    fn rejects_script_escapes_and_empty_code() {
        assert!(document("", &sample()).is_err());
        assert!(document("function renderFrame() {}</script>", &sample()).is_err());
        assert!(document("function renderFrame() {}<script src=x>", &sample()).is_err());
    }

    #[test]
    fn escapes_closing_tags_inside_embedded_data() {
        let mut data = sample();
        data.scenes[0].narration = "</script><b>x".to_string();
        let html = document("function renderFrame() {}", &data).expect("document");
        assert!(!html.contains("</script><b>"));
        assert!(html.contains("<\\/script>"));
    }

    #[test]
    fn shell_itself_passes_the_guard() {
        // الغلاف موثوق، لكنه مكتوب بمنطق زمني عبر الحلقة فقط: الاستثناء الوحيد
        // المسموح له هو حلقة `requestAnimationFrame` التي تشغّل المعاينة.
        let violations = scan(SHELL);
        assert!(
            violations
                .iter()
                .all(|violation| violation.pattern == "requestAnimationFrame"),
            "الغلاف يحتوي أنماطاً ممنوعة: {violations:?}"
        );
    }
}
