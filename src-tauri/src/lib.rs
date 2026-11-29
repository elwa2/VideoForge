//! غلاف Tauri رفيع: يفتح النافذة أو يشغّل وضع `--web`، ولا يحتوي أي منطق إنتاج.
//!
//! كل ما يتعلق بالـ pipeline والـ LLM والرندر يعيش في crates المحرك.

pub mod web;

/// تشغيل التطبيق. `--web` يشغّل خادم المتصفح فقط بدون نافذة Tauri.
pub fn run() -> anyhow::Result<()> {
    let web_mode = std::env::args().any(|arg| arg == "--web");
    if web_mode {
        return web::run();
    }

    tauri::Builder::default()
        .run(tauri::generate_context!())
        .map_err(|error| anyhow::anyhow!("فشل تشغيل واجهة Tauri: {error}"))
}
