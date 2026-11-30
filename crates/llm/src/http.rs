//! الاتصال بمزوّدي النماذج: جلب قائمة الموديلات والتحقق من صلاحية المفتاح.
//!
//! المفتاح يُرسل في ترويسة دائماً (حتى Gemini عبر `x-goog-api-key`)، حتى لا يظهر
//! في أي عنوان URL أو في رسالة خطأ.

use crate::{Error, ModelInfo, Protocol};

/// مهلة الطلب الواحد إلى المزوّد.
const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(20);

/// أقصى عدد أحرف من جسم الرد يظهر في رسالة الخطأ.
const MAX_ERROR_BODY: usize = 300;

/// نسخة Anthropic المطلوبة في كل طلب.
const ANTHROPIC_VERSION: &str = "2023-06-01";

/// كلمات تدل على أن الموديل يقبل الصور (تحليل ستايل القناة).
const VISION_HINTS: [&str; 8] = [
    "vision", "gpt-4o", "gpt-4.1", "claude", "gemini", "llava", "pixtral", "-vl",
];

pub(crate) fn transport(error: reqwest::Error) -> Error {
    // بدون URL: حتى لا يظهر أي مفتاح موجود في الرابط داخل رسالة الخطأ.
    Error::Transport(error.without_url().to_string())
}

fn client() -> Result<reqwest::Client, Error> {
    reqwest::Client::builder()
        .timeout(TIMEOUT)
        .user_agent(concat!("VideoForge/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(transport)
}

/// طلب قائمة الموديلات مع الترويسات الخاصة بكل بروتوكول.
fn request(
    client: &reqwest::Client,
    protocol: Protocol,
    base_url: &str,
    api_key: &str,
) -> reqwest::RequestBuilder {
    let url = format!(
        "{}/{}",
        base_url.trim_end_matches('/'),
        protocol.models_path()
    );
    let request = client.get(url);
    match protocol {
        Protocol::OpenAiChatCompletions => request.bearer_auth(api_key),
        Protocol::AnthropicMessages => request
            .header("x-api-key", api_key)
            .header("anthropic-version", ANTHROPIC_VERSION),
        Protocol::GeminiNative => request.header("x-goog-api-key", api_key),
    }
}

/// جلب قائمة الموديلات المتاحة لدى المزوّد.
///
/// نفس الطلب هو اختبار الاتصال: نجاحه يعني أن العنوان والمفتاح صحيحان.
pub async fn fetch_models(
    protocol: Protocol,
    base_url: &str,
    api_key: &str,
) -> Result<Vec<ModelInfo>, Error> {
    let response = request(&client()?, protocol, base_url, api_key)
        .send()
        .await
        .map_err(transport)?;
    let status = response.status();
    let body = response.text().await.map_err(transport)?;
    if !status.is_success() {
        return Err(Error::InvalidResponse(format!(
            "HTTP {status}: {}",
            truncate(&body)
        )));
    }
    parse_models(protocol, &body)
}

pub(crate) fn truncate(body: &str) -> String {
    let mut short: String = body.chars().take(MAX_ERROR_BODY).collect();
    if short.chars().count() < body.chars().count() {
        short.push('…');
    }
    short.trim().to_string()
}

/// قراءة قائمة الموديلات من رد المزوّد.
///
/// يدعم شكل OpenAI/Anthropic (`data[].id`) وشكل Gemini (`models[].name` مع
/// بادئة `models/` تُحذف)، ويتجاهل التكرار.
pub fn parse_models(protocol: Protocol, body: &str) -> Result<Vec<ModelInfo>, Error> {
    let value: serde_json::Value = serde_json::from_str(body)
        .map_err(|error| Error::InvalidResponse(format!("رد غير صالح (JSON): {error}")))?;

    let items = match protocol {
        Protocol::GeminiNative => value.get("models").and_then(serde_json::Value::as_array),
        Protocol::OpenAiChatCompletions | Protocol::AnthropicMessages => value
            .get("data")
            .and_then(serde_json::Value::as_array)
            .or_else(|| value.as_array()),
    }
    .ok_or_else(|| Error::InvalidResponse("الرد لا يحتوي قائمة موديلات".to_string()))?;

    let mut models: Vec<ModelInfo> = Vec::new();
    for item in items {
        let Some(raw) = item
            .get("id")
            .or_else(|| item.get("name"))
            .and_then(serde_json::Value::as_str)
        else {
            continue;
        };
        let id = raw.strip_prefix("models/").unwrap_or(raw).trim();
        if id.is_empty() || models.iter().any(|model| model.id == id) {
            continue;
        }
        models.push(ModelInfo {
            id: id.to_string(),
            supports_vision: supports_vision(id),
        });
    }

    if models.is_empty() {
        return Err(Error::InvalidResponse(
            "لم يُرجع المزوّد أي موديل".to_string(),
        ));
    }
    Ok(models)
}

/// هل الموديل يبدو قادراً على قراءة الصور؟ (تقدير بالاسم، ويمكن للمستخدم تجاوزه).
fn supports_vision(id: &str) -> bool {
    let id = id.to_ascii_lowercase();
    VISION_HINTS.iter().any(|hint| id.contains(hint))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_openai_style_list() {
        let body = r#"{"object":"list","data":[{"id":"gpt-4o-mini"},{"id":"text-embedding-3"}]}"#;
        let models = parse_models(Protocol::OpenAiChatCompletions, body).expect("models");
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].id, "gpt-4o-mini");
        assert!(models[0].supports_vision);
        assert!(!models[1].supports_vision);
    }

    #[test]
    fn parses_bare_array_and_deduplicates() {
        let body = r#"[{"id":"a"},{"id":"a"},{}]"#;
        let models = parse_models(Protocol::AnthropicMessages, body).expect("models");
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].id, "a");
    }

    #[test]
    fn parses_gemini_names_without_prefix() {
        let body =
            r#"{"models":[{"name":"models/gemini-2.5-pro"},{"name":"models/gemini-2.5-flash"}]}"#;
        let models = parse_models(Protocol::GeminiNative, body).expect("models");
        assert_eq!(models[0].id, "gemini-2.5-pro");
        assert!(models[1].supports_vision);
    }

    #[test]
    fn rejects_unexpected_shapes() {
        assert!(parse_models(Protocol::OpenAiChatCompletions, "not json").is_err());
        assert!(parse_models(Protocol::OpenAiChatCompletions, r#"{"data":[]}"#).is_err());
        assert!(parse_models(
            Protocol::GeminiNative,
            r#"{"error":{"message":"invalid key"}}"#
        )
        .is_err());
    }
}
