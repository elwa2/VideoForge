//! يوتيوب: قراءة القناة بمفتاح API (بدون `search.list`)، الرفع عبر
//! `videos.insert` القابل للاستئناف، ثم `thumbnails.set`، مع تتبع الحصة.

pub mod quota;

pub use quota::{QuotaTracker, COST_VIDEOS_INSERT, DEFAULT_DAILY_QUOTA};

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
}
