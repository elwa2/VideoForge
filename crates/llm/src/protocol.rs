//! بروتوكولات الـ API المدعومة وأسماء مساراتها.

use serde::{Deserialize, Serialize};

/// بروتوكول التخاطب مع المزوّد.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Protocol {
    /// OpenAI Chat Completions (متوافق مع معظم المزوّدين).
    #[serde(rename = "openai-chat-completions")]
    OpenAiChatCompletions,
    /// Anthropic Messages.
    #[serde(rename = "anthropic-messages")]
    AnthropicMessages,
    /// Gemini native (غير المتوافق مع OpenAI).
    #[serde(rename = "gemini-native")]
    GeminiNative,
}

impl Protocol {
    /// كل البروتوكولات.
    pub const ALL: [Protocol; 3] = [
        Protocol::OpenAiChatCompletions,
        Protocol::AnthropicMessages,
        Protocol::GeminiNative,
    ];

    /// المسار المستخدم لجلب قائمة الموديلات.
    pub fn models_path(self) -> &'static str {
        match self {
            Protocol::OpenAiChatCompletions | Protocol::AnthropicMessages => "models",
            Protocol::GeminiNative => "models",
        }
    }

    /// المسار المستخدم للدردشة/التوليد.
    pub fn chat_path(self) -> &'static str {
        match self {
            Protocol::OpenAiChatCompletions => "chat/completions",
            Protocol::AnthropicMessages => "messages",
            Protocol::GeminiNative => "models",
        }
    }

    /// اسم عربي للعرض في الإعدادات.
    pub fn label_ar(self) -> &'static str {
        match self {
            Protocol::OpenAiChatCompletions => "OpenAI Chat Completions",
            Protocol::AnthropicMessages => "Anthropic Messages",
            Protocol::GeminiNative => "Gemini (native)",
        }
    }

    /// رابط أساسي مقترح عند اختيار القالب الجاهز.
    pub fn default_base_url(self) -> &'static str {
        match self {
            Protocol::OpenAiChatCompletions => "https://api.openai.com/v1",
            Protocol::AnthropicMessages => "https://api.anthropic.com/v1",
            Protocol::GeminiNative => "https://generativelanguage.googleapis.com/v1beta",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serde_names_are_stable() {
        let json = serde_json::to_string(&Protocol::OpenAiChatCompletions)
            .unwrap_or_else(|_| String::from("\"\""));
        assert_eq!(json, "\"openai-chat-completions\"");
    }

    #[test]
    fn every_protocol_has_endpoints() {
        for protocol in Protocol::ALL {
            assert!(!protocol.models_path().is_empty());
            assert!(!protocol.chat_path().is_empty());
            assert!(!protocol.label_ar().is_empty());
        }
    }
}
