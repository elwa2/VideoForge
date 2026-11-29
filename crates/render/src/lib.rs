//! الرندر: الفحص الثابت للكود المولَّد، سحب الفريمات، ثم ffmpeg.
//!
//! الـ validator في `guard` هو الخط الأول قبل تشغيل أي HTML ولّده الـ LLM:
//! يمنع الوصول إلى الشبكة أو الملفات أو Tauri من داخل الـ sandbox.

pub mod guard;

pub use guard::{scan, Violation, FORBIDDEN, SANDBOX_ALLOW, SANDBOX_CSP};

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
}
