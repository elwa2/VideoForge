//! المراحل وحالاتها وأوضاع التشغيل.

use serde::{Deserialize, Serialize};

/// مراحل إنتاج الفيديو بالترتيب التنفيذي.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Stage {
    /// توليد النص من العنوان.
    Script,
    /// توليد الصوت (TTS أو ملف مرفوع).
    Voice,
    /// التوقيتات على مستوى الكلمة.
    Timing,
    /// الـ storyboard وتصحيحه.
    Storyboard,
    /// توليد كود المشاهد وتركيب video.html.
    Code,
    /// الرندر عبر ffmpeg.
    Render,
    /// النشر على يوتيوب.
    Publish,
}

impl Stage {
    /// كل المراحل بالترتيب.
    pub const ALL: [Stage; 7] = [
        Stage::Script,
        Stage::Voice,
        Stage::Timing,
        Stage::Storyboard,
        Stage::Code,
        Stage::Render,
        Stage::Publish,
    ];

    /// رتبة المرحلة داخل الـ pipeline.
    pub fn index(self) -> usize {
        match self {
            Stage::Script => 0,
            Stage::Voice => 1,
            Stage::Timing => 2,
            Stage::Storyboard => 3,
            Stage::Code => 4,
            Stage::Render => 5,
            Stage::Publish => 6,
        }
    }

    /// الاسم المستخدم في الـ API وأسماء الملفات.
    pub fn slug(self) -> &'static str {
        match self {
            Stage::Script => "script",
            Stage::Voice => "voice",
            Stage::Timing => "timing",
            Stage::Storyboard => "storyboard",
            Stage::Code => "code",
            Stage::Render => "render",
            Stage::Publish => "publish",
        }
    }

    /// الاسم العربي الظاهر في الواجهة.
    pub fn label_ar(self) -> &'static str {
        match self {
            Stage::Script => "النص",
            Stage::Voice => "الصوت",
            Stage::Timing => "التوقيتات",
            Stage::Storyboard => "الـ storyboard",
            Stage::Code => "كود المشاهد",
            Stage::Render => "الرندر",
            Stage::Publish => "النشر",
        }
    }

    /// المرحلة التالية، أو `None` لو كانت الأخيرة.
    pub fn next(self) -> Option<Stage> {
        Stage::ALL.get(self.index() + 1).copied()
    }

    /// تحويل اسم المرحلة إلى قيمة.
    pub fn from_slug(slug: &str) -> Option<Stage> {
        Stage::ALL.into_iter().find(|stage| stage.slug() == slug)
    }
}

/// حالة المرحلة كما تظهر في الواجهة.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StageStatus {
    /// لم تبدأ بعد.
    #[default]
    Idle,
    /// جارية الآن.
    Running,
    /// انتهت وبانتظار موافقة المستخدم.
    AwaitingReview,
    /// انتهت بنجاح.
    Done,
    /// فشلت.
    Error,
}

/// وضع تشغيل المرحلة: تلقائي أو بانتظار الموافقة.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StageMode {
    /// تابع تلقائياً إلى المرحلة التالية.
    #[default]
    Auto,
    /// توقّف وانتظر موافقة المستخدم.
    Review,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stages_are_ordered() {
        assert_eq!(Stage::Script.next(), Some(Stage::Voice));
        assert_eq!(Stage::Publish.next(), None);
        assert_eq!(Stage::ALL.len(), 7);
        for (index, stage) in Stage::ALL.iter().enumerate() {
            assert_eq!(stage.index(), index);
        }
    }

    #[test]
    fn every_stage_has_an_arabic_label() {
        for stage in Stage::ALL {
            assert!(!stage.label_ar().is_empty());
        }
    }

    #[test]
    fn slugs_round_trip() {
        for stage in Stage::ALL {
            assert_eq!(Stage::from_slug(stage.slug()), Some(stage));
        }
        assert_eq!(Stage::from_slug("unknown"), None);
    }
}
