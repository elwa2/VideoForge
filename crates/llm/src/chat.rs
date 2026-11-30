//! توليد نص واحد (بدون streaming) عبر البروتوكولات الثلاثة.
//!
//! يُستخدم في تحليل القناة وتوليد الهوية؛ الطلبات طويلة لذا المهلة أوسع بكثير من
//! طلب قائمة الموديلات.

use crate::http::{transport, truncate};
use crate::{Error, Protocol};
use std::time::Duration;

/// مهلة توليد طويل (نماذج بطيئة تحتاج وقتاً).
const TIMEOUT: Duration = Duration::from_secs(180);

/// نسخة Anthropic المطلوبة في كل طلب.
const ANTHROPIC_VERSION: &str = "2023-06-01";

/// طلب توليد نص واحد.
#[derive(Debug, Clone)]
pub struct ChatRequest {
    /// معرّف الموديل كما يقدّمه المزوّد.
    pub model: String,
    /// تعليمات النظام.
    pub system: String,
    /// رسالة المستخدم.
    pub user: String,
    /// سقف رموز الرد.
    pub max_tokens: u32,
    /// حرارة التوليد.
    pub temperature: f32,
}

impl ChatRequest {
    /// طلب بقيم افتراضية مناسبة للمحتوى (حرارة 0.4 وسقف 4000 رمز).
    pub fn new(
        model: impl Into<String>,
        system: impl Into<String>,
        user: impl Into<String>,
    ) -> Self {
        ChatRequest {
            model: model.into(),
            system: system.into(),
            user: user.into(),
            max_tokens: 4000,
            temperature: 0.4,
        }
    }
}

fn client() -> Result<reqwest::Client, Error> {
    reqwest::Client::builder()
        .timeout(TIMEOUT)
        .user_agent(concat!("VideoForge/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(transport)
}

/// توليد نص كامل من المزوّد.
pub async fn complete(
    protocol: Protocol,
    base_url: &str,
    api_key: &str,
    request: &ChatRequest,
) -> Result<String, Error> {
    let base = base_url.trim_end_matches('/');
    let client = client()?;
    let model = request.model.trim();
    let model = model.strip_prefix("models/").unwrap_or(model);

    let sent = match protocol {
        Protocol::OpenAiChatCompletions => {
            let body = serde_json::json!({
                "model": model,
                "messages": [
                    { "role": "system", "content": request.system },
                    { "role": "user", "content": request.user },
                ],
                "temperature": request.temperature,
                "max_tokens": request.max_tokens,
            });
            client
                .post(format!("{base}/chat/completions"))
                .bearer_auth(api_key)
                .json(&body)
                .send()
                .await
        }
        Protocol::AnthropicMessages => {
            let body = serde_json::json!({
                "model": model,
                "max_tokens": request.max_tokens,
                "temperature": request.temperature,
                "system": request.system,
                "messages": [{ "role": "user", "content": request.user }],
            });
            client
                .post(format!("{base}/messages"))
                .header("x-api-key", api_key)
                .header("anthropic-version", ANTHROPIC_VERSION)
                .json(&body)
                .send()
                .await
        }
        Protocol::GeminiNative => {
            let body = serde_json::json!({
                "systemInstruction": { "parts": [{ "text": request.system }] },
                "contents": [{ "role": "user", "parts": [{ "text": request.user }] }],
                "generationConfig": {
                    "temperature": request.temperature,
                    "maxOutputTokens": request.max_tokens,
                },
            });
            client
                .post(format!("{base}/models/{model}:generateContent"))
                .header("x-goog-api-key", api_key)
                .json(&body)
                .send()
                .await
        }
    };

    let response = sent.map_err(transport)?;
    let status = response.status();
    let body = response.text().await.map_err(transport)?;
    if !status.is_success() {
        return Err(Error::InvalidResponse(format!(
            "HTTP {status}: {}",
            truncate(&body)
        )));
    }
    parse_text(protocol, &body)
}

/// قراءة النص من رد المزوّد.
pub fn parse_text(protocol: Protocol, body: &str) -> Result<String, Error> {
    let value: serde_json::Value = serde_json::from_str(body)
        .map_err(|error| Error::InvalidResponse(format!("رد غير صالح (JSON): {error}")))?;

    let text = match protocol {
        Protocol::OpenAiChatCompletions => value
            .pointer("/choices/0/message/content")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string),
        Protocol::AnthropicMessages => value
            .pointer("/content/0/text")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string),
        Protocol::GeminiNative => value
            .pointer("/candidates/0/content/parts")
            .and_then(serde_json::Value::as_array)
            .map(|parts| {
                parts
                    .iter()
                    .filter_map(|part| part.get("text").and_then(serde_json::Value::as_str))
                    .collect::<String>()
            }),
    };

    let text = text.unwrap_or_default();
    let text = text.trim();
    if text.is_empty() {
        return Err(Error::InvalidResponse(
            "رد فارغ من المزوّد (ربما حجب المحتوى أو نفدت الحصة)".to_string(),
        ));
    }
    Ok(text.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_openai_text() {
        let body = r#"{"choices":[{"message":{"role":"assistant","content":"مرحباً"}}]}"#;
        assert_eq!(
            parse_text(Protocol::OpenAiChatCompletions, body).expect("text"),
            "مرحباً"
        );
    }

    #[test]
    fn reads_anthropic_text() {
        let body = r#"{"content":[{"type":"text","text":"نص"}]}"#;
        assert_eq!(
            parse_text(Protocol::AnthropicMessages, body).expect("text"),
            "نص"
        );
    }

    #[test]
    fn joins_gemini_parts() {
        let body = r#"{"candidates":[{"content":{"parts":[{"text":"أهلاً "},{"text":"بك"}]}}]}"#;
        assert_eq!(
            parse_text(Protocol::GeminiNative, body).expect("text"),
            "أهلاً بك"
        );
    }

    #[test]
    fn rejects_empty_or_blocked() {
        assert!(parse_text(Protocol::OpenAiChatCompletions, r#"{"choices":[]}"#).is_err());
        assert!(parse_text(
            Protocol::GeminiNative,
            r#"{"candidates":[{"content":{"parts":[]}}]}"#
        )
        .is_err());
        assert!(parse_text(Protocol::AnthropicMessages, "not json").is_err());
    }
}
