//! مزوّدو نماذج اللغة.
//!
//! البروتوكولات الثلاثة المدعومة: OpenAI Chat Completions، Anthropic Messages،
//! و Gemini native. كل مزوّد يُعرَّف بمعرّف صغير يُستخدم أيضاً اسماً للكريدنشال
//! في OS keychain، ولا يُخزَّن أي مفتاح في ملف نصي.

pub mod chat;
pub mod http;
pub mod protocol;
pub mod provider;

pub use protocol::Protocol;
pub use provider::{is_valid_id, ModelInfo, ProviderConfig, StageRole};

/// أخطاء طبقة النماذج برسائل عربية.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// معرّف المزوّد لا يطابق القواعد (lowercase، يبدأ بحرف).
    #[error("معرّف المزوّد غير صالح: استخدم حروفاً صغيرة وأرقاماً و«-» أو «_»، ويجب أن يبدأ بحرف")]
    InvalidProviderId,

    /// بروتوكول غير معروف.
    #[error("بروتوكول غير مدعوم: {0}")]
    UnsupportedProtocol(String),

    /// فشل الشبكة أو المصادقة مع المزوّد.
    #[error("فشل الاتصال بالمزوّد: {0}")]
    Transport(String),

    /// رد غير صالح من المزوّد.
    #[error("رد غير صالح من المزوّد: {0}")]
    InvalidResponse(String),
}
