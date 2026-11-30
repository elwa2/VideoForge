//! الصوت: اختيار المحرّك، بروفايل الصوت، وتوقيتات الكلمات.
//!
//! الصوت يُولَّد قبل الـ HTML، والـ HTML المولَّد لا يستخدم أي صوت خاص به.

pub mod speech;
pub mod timing;
pub mod tinyvoca;
pub mod wav;

pub use speech::{synthesize_wav, SpeechRequest};
pub use timing::{build_timings, proportional_split, WordTiming};
pub use wav::duration_secs;

/// محرّك الصوت المستخدم لبروفايل قناة.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Engine {
    /// نماذج oddadmix العربية (tiny-voca-arabic-v2.1 أساساً).
    Oddadmix,
    /// Microsoft Edge TTS (غير رسمي، وله بديل احتياطي).
    Edge,
    /// ElevenLabs مع timestamps.
    ElevenLabs,
    /// Deepgram nova-3 مع punctuate.
    Deepgram,
    /// ملف صوتي يرفعه المستخدم بدل TTS.
    CustomFile,
    /// مزوّد متوافق مع OpenAI (`POST /audio/speech`) ينتج WAV.
    Provider,
    /// tiny-voca (إنجليزي فقط): F2 (أنثى) و M2 (ذكر)، 24 kHz، بدون شبكة.
    TinyVoca,
}

impl Engine {
    /// هل المحرّك يعمل بدون شبكة؟
    pub fn is_local(self) -> bool {
        matches!(
            self,
            Engine::Oddadmix | Engine::CustomFile | Engine::TinyVoca
        )
    }

    /// هل يعيد توقيتات على مستوى الكلمة من المزوّد؟
    pub fn returns_word_timings(self) -> bool {
        matches!(self, Engine::Edge | Engine::ElevenLabs | Engine::Deepgram)
    }
}

/// بروفايل صوت لقناة.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct VoiceProfile {
    /// المحرّك.
    pub engine: Engine,
    /// معرّف الصوت لدى المحرّك (مثل `ar-EG-SalmaNeural`).
    pub voice: String,
    /// لغة الصوت (`ar` أو `en`).
    pub language: String,
    /// سرعة النطق (1.0 = طبيعي).
    #[serde(default = "default_rate")]
    pub rate: f32,
    /// مزوّد الـ LLM/الصوت المحفوظ (لازم مع `Engine::Provider`).
    #[serde(default)]
    pub provider_id: Option<String>,
    /// موديل الصوت لدى المزوّد (مثل `gpt-4o-mini-tts`).
    #[serde(default)]
    pub model: String,
}

fn default_rate() -> f32 {
    1.0
}

/// أخطاء طبقة الصوت.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// محرّك غير متاح على هذه النسخة.
    #[error("محرّك الصوت غير متاح: {0}")]
    EngineUnavailable(String),

    /// فشل توليد الصوت.
    #[error("تعذّر توليد الصوت: {0}")]
    Synthesis(String),

    /// ملف صوت غير صالح.
    #[error("ملف صوت غير صالح: {0}")]
    InvalidAudio(String),

    /// فشل قراءة/كتابة ملف الصوت.
    #[error("خطأ في ملف الصوت: {0}")]
    Io(#[from] std::io::Error),
}
