//! OAuth 2.0 + PKCE مع Google، والوصول إلى YouTube Data API.
//!
//! لا يُخزَّن أي سرّ في هذا الملف: النداءات تستقبل المفاتيح كوسائط، والتخزين في
//! keychain على مستوى الخادم. الرموز تُجدَّد قبل انتهائها بهامش دقيقة.

use crate::Error;
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// نقطة تفويض Google.
pub const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";

/// نقطة تبديل الرموز.
pub const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";

/// الصلاحيات المطلوبة: الرفع + قراءة بيانات القناة.
pub const SCOPES: [&str; 2] = [
    "https://www.googleapis.com/auth/youtube.upload",
    "https://www.googleapis.com/auth/youtube.readonly",
];

/// هامش التجديد قبل انتهاء الرمز (ثانية).
const EXPIRY_MARGIN: i64 = 60;

/// زوج PKCE.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pkce {
    /// القيمة السرّية التي تبقى في التطبيق.
    pub verifier: String,
    /// التحدّي المرسل إلى Google.
    pub challenge: String,
}

impl Pkce {
    /// توليد زوج جديد من مولّد عشوائية النظام.
    pub fn generate() -> Result<Self, Error> {
        let mut bytes = [0u8; 64];
        getrandom::getrandom(&mut bytes)
            .map_err(|error| Error::Random(format!("تعذّر توليد قيمة عشوائية: {error}")))?;
        let verifier = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes);
        Ok(Self::from_verifier(&verifier))
    }

    /// حساب التحدّي من verifier معروف (للاختبار أيضاً).
    pub fn from_verifier(verifier: &str) -> Self {
        let digest = Sha256::digest(verifier.as_bytes());
        let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest);
        Pkce {
            verifier: verifier.to_string(),
            challenge,
        }
    }
}

/// قيمة `state` عشوائية لربط الطلب بالعودة.
pub fn random_state() -> Result<String, Error> {
    let mut bytes = [0u8; 24];
    getrandom::getrandom(&mut bytes)
        .map_err(|error| Error::Random(format!("تعذّر توليد حالة الربط: {error}")))?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes))
}

/// ترميز RFC 3986 لمكوّنات الاستعلام.
pub fn encode_component(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => {
                out.push('%');
                out.push_str(&format!("{byte:02X}"));
            }
        }
    }
    out
}

/// بناء رابط التفويض.
pub fn authorize_url(client_id: &str, redirect_uri: &str, state: &str, challenge: &str) -> String {
    let scope = SCOPES.join(" ");
    format!(
        "{AUTH_URL}?client_id={}&redirect_uri={}&response_type=code&scope={}\
&access_type=offline&prompt=consent&include_granted_scopes=true\
&code_challenge={}&code_challenge_method=S256&state={}",
        encode_component(client_id),
        encode_component(redirect_uri),
        encode_component(&scope),
        encode_component(challenge),
        encode_component(state),
    )
}

/// رموز وصول محفوظة.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Tokens {
    /// رمز الوصول.
    pub access_token: String,
    /// رمز التجديد (يأتي مرة واحدة مع الموافقة).
    pub refresh_token: Option<String>,
    /// وقت الانتهاء (ثواني unix).
    pub expires_at: i64,
    /// الصلاحيات الممنوحة.
    #[serde(default)]
    pub scope: String,
    /// نوع الرمز.
    #[serde(default = "default_token_type")]
    pub token_type: String,
}

fn default_token_type() -> String {
    "Bearer".to_string()
}

impl Tokens {
    /// هل يحتاج الرمز تجديداً؟
    pub fn is_expired(&self, now: i64) -> bool {
        self.expires_at - EXPIRY_MARGIN <= now
    }
}

/// رد نقطة الرموز.
#[derive(Debug, Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    expires_in: Option<i64>,
    #[serde(default)]
    scope: String,
    #[serde(default)]
    token_type: Option<String>,
}

fn to_tokens(response: TokenResponse, previous_refresh: Option<String>, now: i64) -> Tokens {
    Tokens {
        access_token: response.access_token,
        refresh_token: response.refresh_token.or(previous_refresh),
        expires_at: now + response.expires_in.unwrap_or(3600).max(60),
        scope: response.scope,
        token_type: response.token_type.unwrap_or_else(default_token_type),
    }
}

fn http_error(error: reqwest::Error) -> Error {
    Error::Http(format!("تعذّر الوصول إلى Google: {error}"))
}

/// استجابة خطأ من نقطة الرموز.
fn token_error(status: reqwest::StatusCode, body: &str) -> Error {
    if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::BAD_REQUEST {
        Error::OAuth(format!(
            "رفض Google طلب الرمز ({status}): {}",
            summarize(body)
        ))
    } else {
        Error::Http(format!("خطأ من Google ({status}): {}", summarize(body)))
    }
}

fn summarize(body: &str) -> String {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return "بلا تفاصيل".to_string();
    }
    trimmed.chars().take(200).collect()
}

/// تبديل رمز التفويض برموز وصول (مع PKCE).
pub async fn exchange_code(
    client: &reqwest::Client,
    client_id: &str,
    client_secret: &str,
    code: &str,
    verifier: &str,
    redirect_uri: &str,
) -> Result<Tokens, Error> {
    let form = [
        ("client_id", client_id),
        ("client_secret", client_secret),
        ("code", code),
        ("code_verifier", verifier),
        ("grant_type", "authorization_code"),
        ("redirect_uri", redirect_uri),
    ];
    let response = client
        .post(TOKEN_URL)
        .form(&form)
        .send()
        .await
        .map_err(http_error)?;

    let status = response.status();
    let body = response.text().await.map_err(http_error)?;
    if !status.is_success() {
        return Err(token_error(status, &body));
    }
    let parsed: TokenResponse = serde_json::from_str(&body)
        .map_err(|error| Error::OAuth(format!("رد الرمز غير مفهوم: {error}")))?;
    Ok(to_tokens(parsed, None, crate::time::now_secs()))
}

/// تجديد رمز الوصول باستخدام رمز التجديد.
pub async fn refresh(
    client: &reqwest::Client,
    client_id: &str,
    client_secret: &str,
    refresh_token: &str,
) -> Result<Tokens, Error> {
    let form = [
        ("client_id", client_id),
        ("client_secret", client_secret),
        ("refresh_token", refresh_token),
        ("grant_type", "refresh_token"),
    ];
    let response = client
        .post(TOKEN_URL)
        .form(&form)
        .send()
        .await
        .map_err(http_error)?;

    let status = response.status();
    let body = response.text().await.map_err(http_error)?;
    if !status.is_success() {
        return Err(token_error(status, &body));
    }
    let parsed: TokenResponse = serde_json::from_str(&body)
        .map_err(|error| Error::OAuth(format!("رد التجديد غير مفهوم: {error}")))?;
    Ok(to_tokens(
        parsed,
        Some(refresh_token.to_string()),
        crate::time::now_secs(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_matches_the_rfc_vector() {
        // RFC 7636 Appendix B.
        let pkce = Pkce::from_verifier("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk");
        assert_eq!(
            pkce.challenge,
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn generated_verifier_is_long_and_unpadded() {
        let pkce = Pkce::generate().expect("pkce");
        assert!(pkce.verifier.len() >= 43);
        assert!(!pkce.verifier.contains('='));
        assert!(!pkce.challenge.contains('='));
        assert_ne!(pkce.verifier, Pkce::generate().expect("pkce").verifier);
    }

    #[test]
    fn authorize_url_encodes_everything() {
        let url = authorize_url(
            "client.apps.googleusercontent.com",
            "http://127.0.0.1:8741/api/youtube/auth/callback",
            "state-123",
            "challenge",
        );
        assert!(url.starts_with(AUTH_URL));
        assert!(url.contains("client_id=client.apps.googleusercontent.com"));
        assert!(url.contains(
            "redirect_uri=http%3A%2F%2F127.0.0.1%3A8741%2Fapi%2Fyoutube%2Fauth%2Fcallback"
        ));
        assert!(url.contains("scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fyoutube.upload%20"));
        assert!(url.contains("code_challenge_method=S256"));
        assert!(url.contains("access_type=offline"));
        assert!(url.contains("state=state-123"));
    }

    #[test]
    fn tokens_expire_with_a_margin() {
        let tokens = Tokens {
            access_token: "a".to_string(),
            refresh_token: None,
            expires_at: 1000,
            scope: String::new(),
            token_type: "Bearer".to_string(),
        };
        assert!(!tokens.is_expired(900));
        assert!(tokens.is_expired(940));
        assert!(tokens.is_expired(2000));
    }

    #[test]
    fn summarize_truncates_errors() {
        assert_eq!(summarize("  "), "بلا تفاصيل");
        assert_eq!(summarize(&"x".repeat(500)).len(), 200);
    }
}
