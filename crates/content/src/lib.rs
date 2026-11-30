//! محتوى الفيديو: الأفكار، النص المنطوق، والـ storyboard.
//!
//! كل نوع هنا نموذج نقي (serde) + بناء prompt + تحقّق، بلا شبكة ولا Tauri، حتى
//! يُختبر منطق التوليد والتحقق منفصلاً عن المزوّد.

pub mod code;
pub mod ideas;
pub mod script;
pub mod storyboard;

pub use code::{extract_scene, scene_prompt, BrandHint, MAX_SCENE_CHARS, SCENE_SYSTEM};

pub use ideas::{ideas_prompt, parse_ideas, VideoIdea, IDEAS_SYSTEM};
pub use script::{
    parse_script, script_prompt, ScriptSection, VideoScript, SCRIPT_SYSTEM, WORDS_PER_MINUTE,
};
pub use storyboard::{parse_storyboard, storyboard_prompt, Scene, Storyboard, STORYBOARD_SYSTEM};

/// أخطاء طبقة المحتوى برسائل عربية.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// أفكار غير صالحة.
    #[error("أفكار غير صالحة: {0}")]
    InvalidIdeas(String),

    /// نص غير صالح.
    #[error("نص غير صالح: {0}")]
    InvalidScript(String),

    /// storyboard غير صالح.
    #[error("storyboard غير صالح: {0}")]
    InvalidStoryboard(String),

    /// كود مشاهد غير صالح.
    #[error("كود غير صالح: {0}")]
    InvalidCode(String),
}
