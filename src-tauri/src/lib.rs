//! غلاف Tauri الرفيع: يفتح النافذة أو يشغّل وضع `--web`، ولا يحتوي أي منطق إنتاج.
//!
//! كل ما يتعلق بالـ pipeline والـ LLM والرندر يعيش في crates المحرك.

pub mod update;
pub mod web;

/// تشغيل التطبيق. `--web` يشغّل خادم المتصفح فقط بدون نافذة Tauri.
pub fn run() -> anyhow::Result<()> {
    let web_mode = std::env::args().any(|arg| arg == "--web");
    if web_mode {
        return web::run();
    }

    // نفس الـ API المحلي يخدم نافذة Tauri، فلا تختلف الواجهة بين الوضعين.
    web::start_background();

    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            update::app_update_version,
            update::app_update_check,
            update::app_update_install,
        ])
        .run(tauri::generate_context!())
        .map_err(|error| anyhow::anyhow!("فشل تشغيل واجهة Tauri: {error}"))
}
