//! إعدادات المزوّدين والموديلات.

use serde::{Deserialize, Serialize};

/// موديل متاح لدى المزوّد.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelInfo {
    /// معرّف الموديل كما يقدّمه المزوّد (يُقبل أي معرّف غير موجود في القائمة).
    pub id: String,
    /// هل يقبل صوراً؟ يُستخدم في تحليل ستايل القناة؛ لو غير مفعّل يُستخدم
    /// تحليل الألوان بالكود فقط.
    #[serde(default)]
    pub supports_vision: bool,
}

impl ModelInfo {
    /// موديل بلا صور.
    pub fn text(id: impl Into<String>) -> Self {
        ModelInfo {
            id: id.into(),
            supports_vision: false,
        }
    }
}

/// مزوّد LLM كما يحفظه المستخدم.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    /// معرّف صغير (يُستخدم اسم كريدنشال في الـ keychain).
    pub id: String,
    /// الاسم الظاهر في الواجهة.
    pub display_name: String,
    /// عنوان الـ API الأساسي.
    pub base_url: String,
    /// البروتوكول.
    pub protocol: crate::Protocol,
    /// الموديلات المعروفة (قابلة للزيادة يدوياً).
    #[serde(default)]
    pub models: Vec<ModelInfo>,
}

/// المراحل التي يمكن تعيين مزوّد/موديل مختلف لكل منها.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StageRole {
    /// تحليل القناة وكتابة الـ brief.
    ChannelAnalysis,
    /// توليد هوية القناة.
    Identity,
    /// أفكار وعناوين الفيديوهات.
    Ideas,
    /// كتابة النص.
    Script,
    /// الـ storyboard.
    Storyboard,
    /// كود المشاهد.
    SceneCode,
    /// وصف وتاجات يوتيوب.
    YoutubeMetadata,
}

impl StageRole {
    /// كل الأدوار.
    pub const ALL: [StageRole; 7] = [
        StageRole::ChannelAnalysis,
        StageRole::Identity,
        StageRole::Ideas,
        StageRole::Script,
        StageRole::Storyboard,
        StageRole::SceneCode,
        StageRole::YoutubeMetadata,
    ];
}

/// تحقّق من معرّف المزوّد: lowercase، يبدأ بحرف، وأحرف/أرقام/`-`/`_` فقط.
///
/// المعرّف يُستخدم اسماً للكريدنشال، لذا نمنع المسافات والأحرف الكبيرة.
pub fn is_valid_id(id: &str) -> bool {
    let mut chars = id.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_lowercase()
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_normal_ids() {
        for id in ["gemini", "openrouter-free", "freellmapi", "a1"] {
            assert!(is_valid_id(id), "{id}");
        }
    }

    #[test]
    fn rejects_bad_ids() {
        for id in ["", "Gemini", "1gemini", "gem ini", "gemini.api", "gem-ini!"] {
            assert!(!is_valid_id(id), "{id}");
        }
    }

    #[test]
    fn model_defaults_to_text_only() {
        let model = ModelInfo::text("gpt-x");
        assert!(!model.supports_vision);
        assert_eq!(model.id, "gpt-x");
    }
}
