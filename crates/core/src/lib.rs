//! محرّك VideoForge: آلة الحالة، المراحل، والطابور.
//!
//! هذا الـ crate لا يعرف شيئاً عن Tauri ولا عن الشبكة: كل منطق الإنتاج يعيش هنا
//! ويستهلكه `server` و `src-tauri` معاً.

pub mod pipeline;
pub mod stage;

pub use pipeline::{Pipeline, StageState};
pub use stage::{Stage, StageMode, StageStatus};

/// نتيجة عمليات المحرّك.
pub type Result<T> = std::result::Result<T, Error>;

/// أخطاء المحرّك برسائل عربية جاهزة للعرض في الواجهة.
#[derive(Debug, PartialEq, thiserror::Error)]
pub enum Error {
    /// مرحلة غير معروفة (مثلاً من صف قديم في قاعدة البيانات).
    #[error("مرحلة غير معروفة: {0}")]
    UnknownStage(String),

    /// انتقال حالة غير مسموح.
    #[error("انتقال غير مسموح للمرحلة {stage:?} من الحالة {status:?}")]
    InvalidTransition {
        /// المرحلة المستهدفة.
        stage: Stage,
        /// حالتها الحالية.
        status: StageStatus,
    },
}
