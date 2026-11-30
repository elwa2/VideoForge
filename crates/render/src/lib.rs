//! الرندر: الفحص الثابت للكود المولَّد، سحب الفريمات، ثم ffmpeg.
//!
//! الـ validator في `guard` هو الخط الأول قبل تشغيل أي HTML ولّده الـ LLM:
//! يمنع الوصول إلى الشبكة أو الملفات أو Tauri من داخل الـ sandbox.

pub mod capture;
pub mod ffmpeg;
pub mod frames;
pub mod guard;
pub mod html;

pub use guard::{scan, Violation, FORBIDDEN, SANDBOX_ALLOW, SANDBOX_CSP};
pub use html::{document, Brand, PreviewData, SceneSlot, WordSlot, FRAME_HEIGHT, FRAME_WIDTH};

/// أخطاء الرندر برسائل عربية.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// كود مولَّد مرفوض قبل التشغيل.
    #[error("كود مولَّد مرفوض: {0}")]
    GeneratedCodeRejected(String),

    /// فشل تشغيل ffmpeg أو فشل كتابة الفريمات.
    #[error("تعذّر إتمام الرندر: {0}")]
    Ffmpeg(String),

    /// فشل في الـ sandbox (استثناء أو فريم غير حتمي).
    #[error("فشل التحقق داخل الـ sandbox: {0}")]
    Sandbox(String),

    /// إطار أو صورة مصغّرة غير صالحة.
    #[error("إطار غير صالح: {0}")]
    Frame(String),
}
