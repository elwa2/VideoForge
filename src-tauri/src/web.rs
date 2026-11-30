//! وضع المتصفح (`--web`): نفس الواجهة ونفس المحرك على 127.0.0.1:8741.
//!
//! في وضع Tauri يعمل نفس الخادم في الخلفية، ونافذة Tauri تتصل به، حتى تبقى طبقة
//! الواجهة واحدة (`ui/api.js`) في الوضعين.

use std::path::PathBuf;

/// بحث مجلد الواجهة `ui/` بجانب التطبيق ثم في المشروع (وضع التطوير).
fn ui_dir() -> anyhow::Result<PathBuf> {
    if let Ok(dir) = std::env::var("VIDEOFORGE_UI_DIR") {
        let path = PathBuf::from(dir);
        if path.join("index.html").is_file() {
            return Ok(path);
        }
    }

    let mut candidates: Vec<PathBuf> = Vec::new();
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(std::path::Path::to_path_buf));
    if let Some(dir) = exe_dir {
        candidates.push(dir.join("ui"));
        candidates.push(dir.join("resources").join("ui"));
    }
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("ui"),
    );

    for candidate in candidates {
        if candidate.join("index.html").is_file() {
            return Ok(candidate);
        }
    }

    anyhow::bail!("لم يتم العثور على مجلد الواجهة ui/ بجانب التطبيق")
}

#[cfg(windows)]
fn open_browser(url: &str) {
    // `start` في cmd هو الطريقة المتاحة بدون أي dependency إضافية.
    let spawned = std::process::Command::new("cmd")
        .args(["/C", "start", "", url])
        .spawn();
    if spawned.is_err() {
        println!("افتح المتصفح على: {url}");
    }
}

#[cfg(not(windows))]
fn open_browser(url: &str) {
    println!("افتح المتصفح على: {url}");
}

/// تشغيل خادم المتصفح حتى إغلاق التطبيق.
pub fn run() -> anyhow::Result<()> {
    let ui_dir = ui_dir()?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;

    runtime.block_on(async move {
        let url = format!("http://127.0.0.1:{}/", videoforge_server::DEFAULT_PORT);
        println!("VideoForge (وضع المتصفح): {url}");
        open_browser(&url);
        videoforge_server::serve(ui_dir, videoforge_server::DEFAULT_PORT).await?;
        Ok::<(), anyhow::Error>(())
    })
}

/// تشغيل الخادم المحلي في خيط منفصل لنافذة Tauri.
///
/// فشل التشغيل (مثلاً نسخة أخرى تعمل على نفس المنفذ) لا يُغلق التطبيق: الواجهة
/// تعرض حالة «المحرك غير متصل» بدل الانهيار.
pub fn start_background() {
    let ui_dir = match ui_dir() {
        Ok(dir) => dir,
        Err(error) => {
            eprintln!("{error}");
            return;
        }
    };

    std::thread::spawn(move || {
        let runtime = match tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime,
            Err(error) => {
                eprintln!("تعذّر تجهيز وقت تشغيل الخادم المحلي: {error}");
                return;
            }
        };
        let served = runtime.block_on(videoforge_server::serve(
            ui_dir,
            videoforge_server::DEFAULT_PORT,
        ));
        if let Err(error) = served {
            eprintln!("{error}");
        }
    });
}
