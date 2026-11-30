//! توليد الصوت عبر مزوّد متوافق مع OpenAI (`POST /audio/speech`).
//!
//! نطلب WAV دائماً حتى نستطيع حساب المدة بدقة من الترويسة وتوزيع التوقيتات،
//! بدون أي فك ترميز صوتي.

use crate::Error;
use std::time::Duration;

/// مهلة توليد الصوت (نماذج الصوت أبطأ من النص).
const TIMEOUT: Duration = Duration::from_secs(240);

/// أقصى طول لجسم خطأ يظهر في الرسالة.
const MAX_ERROR_BODY: usize = 300;

/// طلب توليد صوت.
#[derive(Debug, Clone)]
pub struct SpeechRequest {
    /// معرّف الموديل (مثل `gpt-4o-mini-tts`).
    pub model: String,
    /// اسم الصوت (مثل `alloy`).
    pub voice: String,
    /// النص المنطوق.
    pub input: String,
    /// سرعة النطق (1.0 = طبيعي).
    pub speed: f32,
}

impl SpeechRequest {
    /// طلب بسرعة طبيعية.
    pub fn new(
        model: impl Into<String>,
        voice: impl Into<String>,
        input: impl Into<String>,
    ) -> Self {
        SpeechRequest {
            model: model.into(),
            voice: voice.into(),
            input: input.into(),
            speed: 1.0,
        }
    }
}

fn transport(error: reqwest::Error) -> Error {
    Error::Synthesis(error.without_url().to_string())
}

/// توليد WAV كامل من المزوّد.
pub async fn synthesize_wav(
    base_url: &str,
    api_key: &str,
    request: &SpeechRequest,
) -> Result<Vec<u8>, Error> {
    if request.input.trim().is_empty() {
        return Err(Error::Synthesis("النص المنطوق فارغ".to_string()));
    }
    if request.model.trim().is_empty() {
        return Err(Error::Synthesis("موديل الصوت مطلوب".to_string()));
    }
    if request.voice.trim().is_empty() {
        return Err(Error::Synthesis("اسم الصوت مطلوب".to_string()));
    }

    let client = reqwest::Client::builder()
        .timeout(TIMEOUT)
        .user_agent(concat!("VideoForge/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(transport)?;

    let body = serde_json::json!({
        "model": request.model,
        "voice": request.voice,
        "input": request.input,
        "response_format": "wav",
        "speed": request.speed,
    });

    let response = client
        .post(format!("{}/audio/speech", base_url.trim_end_matches('/')))
        .bearer_auth(api_key)
        .json(&body)
        .send()
        .await
        .map_err(transport)?;

    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        let short: String = body.chars().take(MAX_ERROR_BODY).collect();
        return Err(Error::Synthesis(format!("HTTP {status}: {}", short.trim())));
    }

    let bytes = response.bytes().await.map_err(transport)?.to_vec();
    if bytes.is_empty() {
        return Err(Error::Synthesis("المزوّد أعاد ملفاً فارغاً".to_string()));
    }
    Ok(bytes)
}
