//! يوتيوب: قراءة القناة بمفتاح API (بدون `search.list`)، الرفع عبر
//! `videos.insert` القابل للاستئناف، ثم `thumbnails.set`، مع تتبع الحصة.

pub mod oauth;
pub mod queue;
pub mod quota;
pub mod time;
pub mod upload;

pub use oauth::{authorize_url, exchange_code, Pkce, Tokens, AUTH_URL, SCOPES};
pub use queue::{
    publish_cost, retry_delay_secs, should_retry, DailyUsage, QueueStatus, MAX_ATTEMPTS,
};
pub use quota::{QuotaTracker, COST_VIDEOS_INSERT, DEFAULT_DAILY_QUOTA};
pub use time::{now_secs, parse_rfc3339, to_rfc3339, validate_schedule};
pub use upload::{
    channel_title, resumable_upload, set_thumbnail, watch_url, Privacy, VideoMeta, WATCH_URL,
};

/// أخطاء طبقة يوتيوب برسائل عربية.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// انتهت الحصة اليومية أو لا تكفي العملية الحالية.
    #[error("حصة يوتيوب غير كافية: المطلوب {cost} والمتبقي {remaining}")]
    QuotaExceeded {
        /// تكلفة العملية.
        cost: i64,
        /// المتبقي من الحصة.
        remaining: i64,
    },

    /// رفض الـ API الطلب.
    #[error("رفض يوتيوب الطلب ({status}): {message}")]
    Api {
        /// كود HTTP.
        status: u16,
        /// رسالة الخطأ من الـ API.
        message: String,
    },

    /// رمز وصول منتهٍ أو غير صالح.
    #[error("انتهت صلاحية الوصول إلى يوتيوب، أعد ربط القناة")]
    Unauthorized,

    /// فشل في نداء HTTP.
    #[error("تعذّر الوصول إلى يوتيوب: {0}")]
    Http(String),

    /// خطأ في تدفّق OAuth.
    #[error("فشل ربط الحساب: {0}")]
    OAuth(String),

    /// مدخل غير صالح من المستخدم.
    #[error("بيانات غير صالحة: {0}")]
    InvalidInput(String),

    /// تعذّر توليد قيمة عشوائية آمنة.
    #[error("تعذّر توليد قيمة عشوائية: {0}")]
    Random(String),
}
