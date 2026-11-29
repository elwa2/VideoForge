//! نقطة الدخول: كل المنطق في `videoforge_app` (وهو بدوره يستدعي المحرك).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> anyhow::Result<()> {
    videoforge_app::run()
}
