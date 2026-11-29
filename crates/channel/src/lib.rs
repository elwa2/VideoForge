//! القناة: القراءة من YouTube Data API، تحديد اللغة واللهجة، الـ brief،
//! وتوليد الهوية (Brand Kit) مع الفحوص التلقائية.

pub mod contrast;
pub mod svg;

pub use contrast::{contrast_ratio, Rgb};
pub use svg::sanitize;

/// أخطاء طبقة القناة برسائل عربية.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// شعار فارغ.
    #[error("الشعار فارغ")]
    EmptySvg,

    /// الشعار لا يبدأ بوسم svg.
    #[error("الشعار يجب أن يبدأ بـ <svg")]
    NotSvg,

    /// وسم غير موجود في قائمة السماح.
    #[error("وسم غير مسموح في الشعار: <{0}>")]
    ForbiddenSvgElement(String),

    /// محتوى أو خاصية ممنوعة.
    #[error("محتوى غير مسموح في الشعار: {0}")]
    ForbiddenSvgToken(String),

    /// لون ليس بصيغة hex صحيحة.
    #[error("لون غير صالح: {0}")]
    InvalidColor(String),
}
