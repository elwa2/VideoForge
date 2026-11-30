//! طبقة HTTP محلية فوق المحرك: REST + SSE للأحداث، وتقديم مجلد `ui/`.
//!
//! الخادم يستمع على 127.0.0.1 فقط، ويُستخدم في وضع `--web` داخل المتصفح وفي نافذة
//! Tauri معاً: نفس الواجهة ونفس المحرك بدون أي مسارين مختلفين.

pub mod channel;
pub mod code;
pub mod providers;
pub mod publish;
pub mod render;
pub mod video;
pub mod voice;
pub mod youtube;

use axum::{
    extract::DefaultBodyLimit,
    http::{header, HeaderValue, Method, StatusCode},
    response::IntoResponse,
    routing::{delete, get, post, put},
    Json, Router,
};
use serde::Serialize;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tower_http::{
    cors::{AllowOrigin, CorsLayer},
    services::{ServeDir, ServeFile},
};
use videoforge_core::Stage;
use videoforge_store::Store;

/// المنفذ الافتراضي في وضع المتصفح.
pub const DEFAULT_PORT: u16 = 8741;

/// الخادم لا يستمع إلا على loopback.
pub const BIND_ADDR: Ipv4Addr = Ipv4Addr::LOCALHOST;

/// أخطاء الخادم.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// فشل فتح المنفذ أو الشبكة.
    #[error("تعذّر تشغيل الخادم المحلي: {0}")]
    Io(#[from] std::io::Error),

    /// فشل فتح قاعدة البيانات.
    #[error(transparent)]
    Store(#[from] videoforge_store::Error),
}

/// حالة الخادم المشتركة بين كل الطلبات.
#[derive(Clone)]
pub struct AppState {
    store: Arc<Mutex<Store>>,
    publishing: Arc<AtomicBool>,
}

impl AppState {
    /// فتح الحالة في مجلد بيانات التطبيق.
    pub fn open() -> Result<Self, Error> {
        Self::open_at(default_db_path())
    }

    /// فتح الحالة في مسار قاعدة بيانات محدد (للاختبارات والتشغيل المعزول).
    pub fn open_at(path: impl AsRef<Path>) -> Result<Self, Error> {
        Ok(AppState {
            store: Arc::new(Mutex::new(Store::open(path)?)),
            publishing: Arc::new(AtomicBool::new(false)),
        })
    }

    /// يبدأ تشغيل طابور النشر إن لم يكن يعمل؛ `false` تعني أنه يعمل بالفعل.
    pub fn start_publish(&self) -> bool {
        self.publishing
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    }

    /// هل طابور النشر يعمل الآن؟
    pub fn publish_running(&self) -> bool {
        self.publishing.load(Ordering::SeqCst)
    }

    /// إنهاء حالة التشغيل (تُنادى دائماً في نهاية عامل الطابور).
    pub fn finish_publish(&self) {
        self.publishing.store(false, Ordering::SeqCst);
    }

    /// تنفيذ عملية متزامنة قصيرة على قاعدة البيانات.
    ///
    /// لا يُحتفظ بالقفل عبر `await`، لأن كل نداء يُنفَّذ ويُغلق فوراً.
    pub fn with_store<T>(
        &self,
        run: impl FnOnce(&Store) -> videoforge_store::Result<T>,
    ) -> Result<T, ApiError> {
        let guard = self
            .store
            .lock()
            .map_err(|_| ApiError::internal("قفل قاعدة البيانات تالف"))?;
        run(&guard).map_err(|error| ApiError::internal(error.to_string()))
    }
}

/// خطأ API يُعرض في الواجهة بصيغة `{ "error": "..." }`.
#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    /// طلب غير صالح (بيانات المستخدم).
    pub fn bad_request(message: impl Into<String>) -> Self {
        ApiError {
            status: StatusCode::BAD_REQUEST,
            message: message.into(),
        }
    }

    /// عنصر غير موجود.
    pub fn not_found(message: impl Into<String>) -> Self {
        ApiError {
            status: StatusCode::NOT_FOUND,
            message: message.into(),
        }
    }

    /// خطأ داخلي (تخزين أو تسلسل).
    pub fn internal(message: impl Into<String>) -> Self {
        ApiError {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: message.into(),
        }
    }

    /// الرسالة العربية الجاهزة للعرض.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// هل الفشل مؤقت (شبكة أو خطأ داخلي) فتجدر إعادة المحاولة؟
    pub fn is_transient(&self) -> bool {
        self.status.is_server_error()
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> axum::response::Response {
        (
            self.status,
            Json(serde_json::json!({ "error": self.message })),
        )
            .into_response()
    }
}

/// مجلد الوسائط (الصوت) بجانب قاعدة البيانات.
pub fn media_dir() -> PathBuf {
    default_db_path()
        .parent()
        .map(|dir| dir.join("media"))
        .unwrap_or_else(|| PathBuf::from("videoforge-media"))
}

/// مسار قاعدة البيانات الافتراضي: مجلد بيانات التطبيق في Windows.
pub fn default_db_path() -> PathBuf {
    if let Ok(dir) = std::env::var("VIDEOFORGE_DATA_DIR") {
        return PathBuf::from(dir).join("videoforge.db");
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata)
            .join("VideoForge")
            .join("videoforge.db");
    }
    PathBuf::from("videoforge-data").join("videoforge.db")
}

#[derive(Debug, Serialize)]
struct Health {
    status: &'static str,
    app: &'static str,
    version: &'static str,
}

async fn health() -> Json<Health> {
    Json(Health {
        status: "ok",
        app: "videoforge",
        version: env!("CARGO_PKG_VERSION"),
    })
}

#[derive(Debug, Serialize)]
struct StageMeta {
    slug: &'static str,
    label: &'static str,
    index: usize,
}

#[derive(Debug, Serialize)]
struct Meta {
    app: &'static str,
    version: &'static str,
    stages: Vec<StageMeta>,
}

async fn meta() -> Json<Meta> {
    Json(Meta {
        app: "videoforge",
        version: env!("CARGO_PKG_VERSION"),
        stages: Stage::ALL
            .into_iter()
            .map(|stage| StageMeta {
                slug: stage.slug(),
                label: stage.label_ar(),
                index: stage.index(),
            })
            .collect(),
    })
}

/// أصول الطلبات المسموح بها: نافذة Tauri (أصل محلي) ووضع المتصفح على loopback.
fn cors() -> CorsLayer {
    const ORIGINS: [&str; 5] = [
        "tauri://localhost",
        "http://tauri.localhost",
        "https://tauri.localhost",
        "http://127.0.0.1:8741",
        "http://localhost:8741",
    ];
    CorsLayer::new()
        .allow_origin(AllowOrigin::list(ORIGINS.map(HeaderValue::from_static)))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([header::CONTENT_TYPE])
}

/// بناء الـ router: الواجهة الثابتة من `ui_dir` + نقاط الـ API.
pub fn router(ui_dir: impl AsRef<Path>, state: AppState) -> Router {
    let index = ui_dir.as_ref().join("index.html");
    Router::new()
        .route("/api/health", get(health))
        .route("/api/meta", get(meta))
        .route("/api/providers", get(providers::list_handler))
        .route(
            "/api/providers/{id}",
            put(providers::save_handler).delete(providers::delete_handler),
        )
        .route(
            "/api/providers/{id}/models",
            post(providers::models_handler),
        )
        .route("/api/providers/{id}/test", post(providers::test_handler))
        .route("/api/channel", get(channel::get_handler))
        .route("/api/channel/inputs", put(channel::save_inputs_handler))
        .route("/api/channel/brief", put(channel::save_brief_handler))
        .route("/api/channel/analyze", post(channel::analyze_handler))
        .route(
            "/api/channel/identity",
            post(channel::identity_handler).put(channel::save_identity_handler),
        )
        .route("/api/channel/approve", post(channel::approve_handler))
        .route("/api/video", get(video::get_handler))
        .route("/api/video/ideas", post(video::ideas_handler))
        .route("/api/video/idea", put(video::select_idea_handler))
        .route(
            "/api/video/script",
            post(video::script_handler).put(video::save_script_handler),
        )
        .route(
            "/api/video/storyboard",
            post(video::storyboard_handler).put(video::save_storyboard_handler),
        )
        .route(
            "/api/voice",
            get(voice::get_handler).put(voice::save_profile_handler),
        )
        .route(
            "/api/voice/presets",
            get(voice::presets_handler).post(voice::create_preset_handler),
        )
        .route("/api/voice/presets/{id}", put(voice::update_preset_handler))
        .route(
            "/api/voice/presets/{id}/apply",
            post(voice::apply_preset_handler),
        )
        .route("/api/voice/synthesize", post(voice::synthesize_handler))
        .route("/api/voice/upload", post(voice::upload_handler))
        .route("/api/voice/timings", post(voice::timings_handler))
        .route("/api/voice/audio", get(voice::audio_handler))
        .route("/api/code", get(code::get_handler).put(code::save_handler))
        .route("/api/code/generate", post(code::generate_handler))
        .route("/api/code/preview", get(code::preview_handler))
        .route("/api/render", get(render::get_handler))
        .route("/api/render/start", post(render::start_handler))
        .route("/api/render/frame", post(render::frame_handler))
        .route("/api/render/finish", post(render::finish_handler))
        .route(
            "/api/render/thumbnail",
            get(render::thumbnail_file_handler).post(render::thumbnail_handler),
        )
        .route("/api/render/capture", get(render::capture_handler))
        .route("/api/render/video", get(render::video_handler))
        .route("/api/youtube", get(youtube::get_handler))
        .route("/api/youtube/settings", post(youtube::settings_handler))
        .route("/api/youtube/auth/start", post(youtube::auth_start_handler))
        .route("/api/youtube/auth/callback", get(youtube::callback_handler))
        .route("/api/youtube/disconnect", post(youtube::disconnect_handler))
        .route("/api/youtube/upload", post(youtube::upload_handler))
        .route("/api/publish", get(publish::get_handler))
        .route("/api/publish/enqueue", post(publish::enqueue_handler))
        .route("/api/publish/run", post(publish::run_handler))
        .route("/api/publish/{id}/retry", post(publish::retry_handler))
        .route("/api/publish/{id}", delete(publish::delete_handler))
        .route("/api/system/open", post(youtube::open_handler))
        .fallback_service(ServeDir::new(ui_dir).not_found_service(ServeFile::new(index)))
        // رفع ملف WAV كـ base64 يمرّ كـ JSON، فيحتاج سقفاً أكبر من الافتراضي.
        .layer(DefaultBodyLimit::max(40 * 1024 * 1024))
        .layer(cors())
        .with_state(state)
}

/// تشغيل الخادم على `127.0.0.1:port` بحالة جديدة.
pub async fn serve(ui_dir: PathBuf, port: u16) -> Result<(), Error> {
    serve_state(AppState::open()?, ui_dir, port).await
}

/// تشغيل الخادم على `127.0.0.1:port` باستخدام حالة جاهزة.
pub async fn serve_state(
    state: AppState,
    ui_dir: impl AsRef<Path>,
    port: u16,
) -> Result<(), Error> {
    let addr = SocketAddr::from((BIND_ADDR, port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    println!("VideoForge: http://{addr}/");
    axum::serve(listener, router(ui_dir, state)).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_loopback_is_used() {
        assert!(BIND_ADDR.is_loopback());
        assert_eq!(DEFAULT_PORT, 8741);
    }

    #[test]
    fn db_lives_in_a_videoforge_folder() {
        let path = default_db_path();
        assert!(path.ends_with("videoforge.db"));
    }
}
