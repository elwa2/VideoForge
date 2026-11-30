//! مستند الالتقاط: كانفس بلا حلقة زمنية، يستجيب لرسائل الغلاف الموثوق.
//!
//! الرندر الحتمي يحتاج إطاراً محدداً بزمنه، لا حلقة تشغيل حر. الغلاف (كودنا)
//! يرسل `vf:frame` بالزمن، والمستند يرسم إطاراً واحداً ويردّ بـ PNG. الكود المولَّد
//! لا يعرف عن الرندر شيئاً، ولا يصل إلى الملفات أو الشبكة.

use crate::guard::SANDBOX_CSP;
use crate::html::{PreviewData, BASE_CSS};
use crate::Error;
use std::fmt::Write as _;

/// تركيب مستند الالتقاط لكود وشروط عرض معيّنة.
pub fn document(scene: &str, data: &PreviewData) -> Result<String, Error> {
    if scene.trim().is_empty() {
        return Err(Error::GeneratedCodeRejected(
            "لا يوجد كود للرندر".to_string(),
        ));
    }
    let lowered = scene.to_ascii_lowercase();
    if lowered.contains("<script") || lowered.contains("</script") {
        return Err(Error::GeneratedCodeRejected(
            "الكود يحتوي على وسم script".to_string(),
        ));
    }

    let json = serde_json::to_string(data)
        .map_err(|error| Error::Sandbox(format!("تعذّر تجهيز بيانات الرندر: {error}")))?
        .replace("</", "<\\/");

    let mut html = String::with_capacity(scene.len() + json.len() + SHELL.len() + 2048);
    html.push_str(
        "<!doctype html>\n<html lang=\"ar\" dir=\"rtl\">\n<head>\n<meta charset=\"utf-8\">\n",
    );
    html.push_str("<meta http-equiv=\"Content-Security-Policy\" content=\"");
    html.push_str(SANDBOX_CSP);
    html.push_str("\">\n<title>VideoForge capture</title>\n<style>");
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

/// غلاف الالتقاط: رسالة واحدة → إطار واحد → PNG.
const SHELL: &str = r##"(function () {
  var canvas = document.getElementById('vf-canvas');
  var ctx = canvas.getContext('2d');
  var data = window.VF_DATA || {};
  var brand = data.brand || {};
  var words = data.words || [];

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

  window.addEventListener('message', function (event) {
    var message = event.data || {};
    if (message.type !== 'vf:frame') {
      return;
    }
    var t = Number(message.t) || 0;
    try {
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.globalAlpha = 1;
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      if (typeof window.renderFrame === 'function') {
        window.renderFrame(ctx, t, data);
      }
      caption(t);
      window.parent.postMessage(
        { type: 'vf:frame', index: message.index, png: canvas.toDataURL('image/png') },
        '*'
      );
    } catch (error) {
      window.parent.postMessage(
        {
          type: 'vf:error',
          index: message.index,
          message: String((error && error.message) || error)
        },
        '*'
      );
    }
  });

  window.parent.postMessage({ type: 'vf:ready' }, '*');
}());"##;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Brand;

    fn data() -> PreviewData {
        PreviewData {
            duration_sec: 2.0,
            brand: Brand::default(),
            ..PreviewData::default()
        }
    }

    #[test]
    fn capture_document_waits_for_frames() {
        let html = document("function renderFrame(ctx, t, data) {}", &data()).expect("document");
        assert!(html.contains(SANDBOX_CSP));
        assert!(html.contains("vf:frame"));
        assert!(html.contains("toDataURL('image/png')"));
        assert!(html.contains("id=\"vf-canvas\" width=\"720\" height=\"1280\""));
        assert!(!html.contains("requestAnimationFrame"));
        assert!(!html.contains("https://"));
    }

    #[test]
    fn rejects_script_escapes() {
        assert!(document("", &data()).is_err());
        assert!(document("function renderFrame() {}</script>", &data()).is_err());
    }
}
