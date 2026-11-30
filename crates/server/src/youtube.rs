//! شاشة النشر: ربط حساب Google (OAuth + PKCE)، رفع الفيديو، والجدولة.
//!
//! الأسرار (client secret والرموز) في keychain فقط، ولا تُعاد إلى الواجهة أبداً.
//! تدفّق OAuth يمرّ على الخادم المحلي: Google تعيد التوجيه إلى
//! `http://127.0.0.1:8741/api/youtube/auth/callback`، فيُبدَّل الرمز ويُحفظ.

use crate::{ApiError, AppState};
use axum::{
    extract::{Query, State},
    http::{header, HeaderValue},
    response::{Html, IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use videoforge_store::secrets;
use videoforge_youtube::oauth::{self, Pkce, Tokens};
use videoforge_youtube::time::{now_secs, to_rfc3339};
use videoforge_youtube::upload::{self, Privacy, VideoMeta};
use videoforge_youtube::Error as YouTubeError;

/// مفتاح client id في الـ keychain.
const KEY_CLIENT_ID: &str = "youtube_client_id";
/// مفتاح client secret في الـ keychain.
const KEY_CLIENT_SECRET: &str = "youtube_client_secret";
/// مفتاح الرموز في الـ keychain.
const KEY_TOKENS: &str = "youtube_tokens";
/// مفتاح meta لآخر رفع.
const META_LAST_UPLOAD: &str = "youtube_last_upload";
/// مفتاح meta لاسم القناة المرتبطة.
const META_CHANNEL_TITLE: &str = "youtube_channel_title";

/// مدّة صلاحية حالة OAuth المعلّقة (5 دقائق).
const PENDING_TTL: i64 = 300;

/// ملف الفيديو الجاهز للرفع.
const VIDEO_FILE: &str = "video.mp4";

fn pending() -> &'static Mutex<Option<PendingAuth>> {
    static PENDING: Mutex<Option<PendingAuth>> = Mutex::new(None);
    &PENDING
}

/// يسحب طلب الربط المعلّق؛ `None` تعني أن القفل تالف.
///
/// القفل لا يعيش عبر أي `.await`، وإلا صار مستقبل المعالج غير `Send`.
fn take_pending() -> Option<Option<PendingAuth>> {
    let mut guard = pending().lock().ok()?;
    Some(guard.take())
}

#[derive(Debug, Clone)]
struct PendingAuth {
    state: String,
    verifier: String,
    created_at: i64,
}

/// آخر رفع ناجح.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LastUpload {
    /// معرّف الفيديو.
    pub id: String,
    /// رابط المشاهدة.
    pub url: String,
    /// وقت الرفع.
    pub at: i64,
    /// وقت النشر المجدول (إن وُجد).
    #[serde(default)]
    pub publish_at: Option<String>,
}

/// حالة شاشة النشر.
#[derive(Debug, Serialize)]
pub struct YouTubeState {
    /// هل الإعدادات محفوظة؟
    pub client_configured: bool,
    /// هل الحساب مربوط؟
    pub connected: bool,
    /// اسم القناة المرتبطة.
    pub channel_title: Option<String>,
    /// وقت انتهاء رمز الوصول.
    pub expires_at: Option<i64>,
    /// رابط إعادة التوجيه المطلوب تسجيله في Google Cloud.
    pub redirect_uri: String,
    /// هل الفيديو الناتج موجود؟
    pub video_ready: bool,
    /// هل الصورة المصغّرة موجودة؟
    pub thumbnail_ready: bool,
    /// آخر رفع.
    pub last_upload: Option<LastUpload>,
    /// رسالة توضيحية.
    pub note: String,
}

/// إعدادات العميل.
#[derive(Debug, Deserialize)]
pub struct SettingsRequest {
    /// معرّف العميل.
    pub client_id: String,
    /// السرّ (اتركه فارغاً للإبقاء على المحفوظ).
    #[serde(default)]
    pub client_secret: String,
}

/// نتيجة بدء الربط.
#[derive(Debug, Serialize)]
pub struct AuthStart {
    /// رابط التفويض.
    pub url: String,
}

/// استعلام العودة من Google.
#[derive(Debug, Deserialize)]
pub struct CallbackQuery {
    /// رمز التفويض.
    #[serde(default)]
    pub code: Option<String>,
    /// الحالة.
    #[serde(default)]
    pub state: Option<String>,
    /// خطأ Google.
    #[serde(default)]
    pub error: Option<String>,
}

/// طلب الرفع.
#[derive(Debug, Deserialize)]
pub struct UploadRequest {
    /// العنوان.
    pub title: String,
    /// الوصف.
    #[serde(default)]
    pub description: String,
    /// الوسوم.
    #[serde(default)]
    pub tags: Vec<String>,
    /// الخصوصية.
    #[serde(default)]
    pub privacy: Privacy,
    /// وقت النشر المجدول.
    #[serde(default)]
    pub publish_at: Option<String>,
    /// رفع الصورة المصغّرة بعده؟
    #[serde(default)]
    pub thumbnail: bool,
}

/// نتيجة الرفع.
#[derive(Debug, Serialize)]
pub struct UploadResult {
    /// معرّف الفيديو.
    pub id: String,
    /// رابط المشاهدة.
    pub url: String,
    /// هل رُفعت الصورة المصغّرة؟
    pub thumbnail_uploaded: bool,
}

/// طلب فتح رابط خارجي.
#[derive(Debug, Deserialize)]
pub struct OpenRequest {
    /// الرابط (يُقبل مضيف Google فقط).
    pub url: String,
}

fn internal(error: impl std::fmt::Display) -> ApiError {
    ApiError::internal(error.to_string())
}

fn secrets_error(error: videoforge_store::Error) -> ApiError {
    ApiError::internal(error.to_string())
}

/// رابط إعادة التوجيه الثابت (يجب تسجيله في Google Cloud Console).
pub fn redirect_uri() -> String {
    "http://127.0.0.1:8741/api/youtube/auth/callback".to_string()
}

fn stored_client() -> Result<Option<(String, String)>, ApiError> {
    let client_id = secrets::secret(KEY_CLIENT_ID).map_err(secrets_error)?;
    let client_secret = secrets::secret(KEY_CLIENT_SECRET).map_err(secrets_error)?;
    match (client_id, client_secret) {
        (Some(client_id), Some(client_secret))
            if !client_id.trim().is_empty() && !client_secret.trim().is_empty() =>
        {
            Ok(Some((client_id, client_secret)))
        }
        _ => Ok(None),
    }
}

fn stored_tokens() -> Result<Option<Tokens>, ApiError> {
    let raw = secrets::secret(KEY_TOKENS).map_err(secrets_error)?;
    Ok(raw.and_then(|raw| serde_json::from_str::<Tokens>(&raw).ok()))
}

fn save_tokens(tokens: &Tokens) -> Result<(), ApiError> {
    let raw = serde_json::to_string(tokens).map_err(internal)?;
    secrets::set_secret(KEY_TOKENS, &raw).map_err(secrets_error)
}

fn http_client() -> Result<reqwest::Client, ApiError> {
    reqwest::Client::builder()
        .user_agent("VideoForge/0.1")
        .build()
        .map_err(internal)
}

/// مسار الفيديو الناتج من الرندر.
pub(crate) fn video_path() -> std::path::PathBuf {
    crate::media_dir().join("render").join(VIDEO_FILE)
}

fn thumbnail_path() -> std::path::PathBuf {
    crate::media_dir().join("render").join("thumbnail.png")
}

/// تحويل أخطاء طبقة يوتيوب إلى أخطاء API برسائل عربية.
pub(crate) fn map_youtube_error(error: YouTubeError) -> ApiError {
    let message = error.to_string();
    match error {
        YouTubeError::Unauthorized | YouTubeError::InvalidInput(_) => {
            ApiError::bad_request(message)
        }
        YouTubeError::Api {
            status,
            message: api_message,
        } if status == 403 => {
            ApiError::bad_request(format!("رفض يوتيوب الرفع (403): {api_message}"))
        }
        _ => ApiError::internal(message),
    }
}

/// رمز وصول صالح، مع تجديد تلقائي وحفظ الرموز إن تغيّرت.
async fn access_token(_state: &AppState) -> Result<String, ApiError> {
    let Some((client_id, client_secret)) = stored_client()? else {
        return Err(ApiError::bad_request("احفظ معرّف العميل وسرّه أولاً"));
    };
    let Some(tokens) = stored_tokens()? else {
        return Err(ApiError::bad_request("اربط حساب يوتيوب أولاً"));
    };
    if tokens.refresh_token.is_none() {
        return Err(ApiError::bad_request("رمز التجديد مفقود؛ أعد ربط الحساب"));
    }
    if !tokens.is_expired(now_secs()) {
        return Ok(tokens.access_token);
    }

    let Some(refresh_token) = tokens.refresh_token.clone() else {
        return Err(ApiError::bad_request("رمز التجديد مفقود؛ أعد ربط الحساب"));
    };
    let client = http_client()?;
    let refreshed = oauth::refresh(&client, &client_id, &client_secret, &refresh_token)
        .await
        .map_err(map_youtube_error)?;
    save_tokens(&refreshed)?;
    Ok(refreshed.access_token)
}

async fn build_state(state: &AppState) -> Result<YouTubeState, ApiError> {
    let configured = stored_client()?.is_some();
    let tokens = stored_tokens()?;
    let channel_title = state
        .with_store(|store| store.meta(META_CHANNEL_TITLE))?
        .filter(|title| !title.is_empty());
    let last_upload = state
        .with_store(|store| store.meta(META_LAST_UPLOAD))?
        .and_then(|raw| serde_json::from_str::<LastUpload>(&raw).ok());

    Ok(YouTubeState {
        client_configured: configured,
        connected: tokens.is_some(),
        channel_title,
        expires_at: tokens.as_ref().map(|tokens| tokens.expires_at),
        redirect_uri: redirect_uri(),
        video_ready: video_path().is_file(),
        thumbnail_ready: thumbnail_path().is_file(),
        last_upload,
        note: if configured {
            String::new()
        } else {
            "احفظ معرّف عميل Google وسرّه، وسجّل رابط إعادة التوجيه في Google Cloud Console."
                .to_string()
        },
    })
}

/// `GET /api/youtube`
pub async fn get_handler(State(state): State<AppState>) -> Result<Json<YouTubeState>, ApiError> {
    Ok(Json(build_state(&state).await?))
}

/// `POST /api/youtube/settings`
pub async fn settings_handler(
    State(state): State<AppState>,
    Json(request): Json<SettingsRequest>,
) -> Result<Json<YouTubeState>, ApiError> {
    let client_id = request.client_id.trim();
    if client_id.is_empty() {
        return Err(ApiError::bad_request("معرّف العميل مطلوب"));
    }
    if !client_id.ends_with(".apps.googleusercontent.com") {
        return Err(ApiError::bad_request(
            "معرّف العميل يجب أن ينتهي بـ .apps.googleusercontent.com",
        ));
    }
    secrets::set_secret(KEY_CLIENT_ID, client_id).map_err(secrets_error)?;

    let secret = request.client_secret.trim();
    if !secret.is_empty() {
        secrets::set_secret(KEY_CLIENT_SECRET, secret).map_err(secrets_error)?;
    }
    if stored_client()?.is_none() {
        return Err(ApiError::bad_request("أضف سرّ العميل (client secret)"));
    }
    Ok(Json(build_state(&state).await?))
}

/// `POST /api/youtube/auth/start` — يبدأ PKCE ويعيد رابط Google.
pub async fn auth_start_handler(
    State(_state): State<AppState>,
) -> Result<Json<AuthStart>, ApiError> {
    let Some((client_id, _)) = stored_client()? else {
        return Err(ApiError::bad_request("احفظ معرّف العميل وسرّه قبل الربط"));
    };

    let pending_auth = Pkce::generate().map_err(map_youtube_error)?;
    let oauth_state = oauth::random_state().map_err(map_youtube_error)?;

    let url = oauth::authorize_url(
        &client_id,
        &redirect_uri(),
        &oauth_state,
        &pending_auth.challenge,
    );
    let mut guard = pending()
        .lock()
        .map_err(|_| ApiError::internal("حالة الربط تالفة"))?;
    *guard = Some(PendingAuth {
        state: oauth_state,
        verifier: pending_auth.verifier,
        created_at: now_secs(),
    });

    Ok(Json(AuthStart { url }))
}

/// صفحة العودة من Google (تعرض رسالة للمستخدم في المتصفح).
async fn callback_page(ok: bool, message: &str) -> Response {
    let color = if ok { "#4caf50" } else { "#e5484d" };
    let title = if ok {
        "تم ربط الحساب"
    } else {
        "تعذّر الربط"
    };
    let html = format!(
        "<!doctype html><html lang=\"ar\" dir=\"rtl\"><head><meta charset=\"utf-8\">\
<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'\">\
<title>VideoForge</title><style>body{{margin:0;height:100vh;display:flex;align-items:center;\
justify-content:center;background:#111114;color:#ececf1;font-family:Tahoma,sans-serif}}\
.card{{padding:32px 40px;border:1px solid #2b2b34;border-radius:14px;background:#17171c;text-align:center}}\
h1{{margin:0 0 12px;font-size:20px;color:{color}}}p{{margin:0;color:#a0a0ad;line-height:1.7}}\
</style></head><body><div class=\"card\"><h1>{title}</h1><p>{message}</p></div></body></html>"
    );
    let mut response = Html(html).into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// `GET /api/youtube/auth/callback` — تبديل الرمز وحفظه.
pub async fn callback_handler(
    State(state): State<AppState>,
    Query(query): Query<CallbackQuery>,
) -> Response {
    if let Some(error) = query.error.as_deref() {
        return callback_page(false, &format!("رفضت Google الربط: {error}")).await;
    }
    let (Some(code), Some(returned_state)) = (query.code, query.state) else {
        return callback_page(false, "العودة من Google بلا رمز تفويض").await;
    };

    let pending_auth = match take_pending() {
        Some(Some(auth)) => auth,
        Some(None) => return callback_page(false, "ابدأ الربط من التطبيق أولاً").await,
        None => return callback_page(false, "حالة الربط تالفة").await,
    };
    if pending_auth.state != returned_state {
        return callback_page(false, "حالة الربط غير مطابقة").await;
    }
    if now_secs() - pending_auth.created_at > PENDING_TTL {
        return callback_page(false, "انتهت مهلة الربط؛ أعد المحاولة").await;
    }

    let (client_id, client_secret) = match stored_client() {
        Ok(Some(pair)) => pair,
        Ok(None) => return callback_page(false, "إعدادات العميل غير محفوظة").await,
        Err(_) => return callback_page(false, "تعذّر قراءة الإعدادات من المخزن").await,
    };
    let client = match http_client() {
        Ok(client) => client,
        Err(_) => return callback_page(false, "تعذّر تجهيز عميل HTTP").await,
    };

    let tokens = match oauth::exchange_code(
        &client,
        &client_id,
        &client_secret,
        &code,
        &pending_auth.verifier,
        &redirect_uri(),
    )
    .await
    {
        Ok(tokens) => tokens,
        Err(error) => return callback_page(false, &error.to_string()).await,
    };
    if save_tokens(&tokens).is_err() {
        return callback_page(false, "تعذّر حفظ الرموز في مخزن النظام").await;
    }

    let title = upload::channel_title(&client, &tokens.access_token)
        .await
        .unwrap_or_default();
    let _ = state.with_store(|store| store.set_meta(META_CHANNEL_TITLE, &title));

    callback_page(
        true,
        "يمكنك العودة إلى VideoForge الآن؛ الحساب مربوط والرفع جاهز.",
    )
    .await
}

/// `POST /api/youtube/disconnect`
pub async fn disconnect_handler(
    State(state): State<AppState>,
) -> Result<Json<YouTubeState>, ApiError> {
    secrets::delete_secret(KEY_TOKENS).map_err(secrets_error)?;
    let _ = state.with_store(|store| store.set_meta(META_CHANNEL_TITLE, ""));
    Ok(Json(build_state(&state).await?))
}

/// رفع الفيديو الجاهز (يستخدمه الرفع المباشر وطابور النشر).
///
/// يعيد `(معرّف الفيديو، هل رُفعت الصورة المصغّرة)` ويسجّل آخر رفع في الـ meta.
pub(crate) async fn perform_upload(
    state: &AppState,
    meta: VideoMeta,
    with_thumbnail: bool,
) -> Result<(String, bool), ApiError> {
    let path = video_path();
    if !path.is_file() {
        return Err(ApiError::bad_request("لا يوجد فيديو مُصدَّر؛ نفّذ الرندر أولاً"));
    }

    let token = access_token(state).await?;
    let bytes = tokio::fs::read(&path).await.map_err(internal)?;
    let client = http_client()?;

    let id = upload::resumable_upload(&client, &token, &meta, bytes, "video/mp4")
        .await
        .map_err(map_youtube_error)?;

    let mut thumbnail_uploaded = false;
    if with_thumbnail {
        if let Ok(png) = tokio::fs::read(thumbnail_path()).await {
            if upload::set_thumbnail(&client, &token, &id, png)
                .await
                .is_ok()
            {
                thumbnail_uploaded = true;
            }
        }
    }

    let last = LastUpload {
        url: upload::watch_url(&id),
        id: id.clone(),
        at: now_secs(),
        publish_at: meta.publish_at.clone(),
    };
    let raw = serde_json::to_string(&last).map_err(internal)?;
    state.with_store(|store| store.set_meta(META_LAST_UPLOAD, &raw))?;
    Ok((id, thumbnail_uploaded))
}

/// `POST /api/youtube/upload`
pub async fn upload_handler(
    State(state): State<AppState>,
    Json(request): Json<UploadRequest>,
) -> Result<Json<UploadResult>, ApiError> {
    let meta = VideoMeta {
        title: request.title,
        description: request.description,
        tags: request.tags,
        privacy: request.privacy,
        publish_at: request.publish_at,
        category_id: upload::DEFAULT_CATEGORY.to_string(),
        made_for_kids: false,
    }
    .normalized();
    meta.validate(now_secs()).map_err(map_youtube_error)?;

    let (id, thumbnail_uploaded) = perform_upload(&state, meta, request.thumbnail).await?;
    Ok(Json(UploadResult {
        url: upload::watch_url(&id),
        id,
        thumbnail_uploaded,
    }))
}

/// `POST /api/system/open` — يفتح رابط Google في المتصفح الافتراضي فقط.
pub async fn open_handler(
    Json(request): Json<OpenRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let url = request.url.trim();
    if !url.starts_with("https://accounts.google.com/") {
        return Err(ApiError::bad_request("يُسمح بفتح روابط Google للتفويض فقط"));
    }
    if url.contains('"') || url.contains('\n') || url.contains('\r') {
        return Err(ApiError::bad_request("رابط غير صالح"));
    }

    #[cfg(target_os = "windows")]
    let mut command = {
        let mut command = tokio::process::Command::new("cmd");
        command.args(["/C", "start", "", url]);
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = tokio::process::Command::new("open");
        command.arg(url);
        command
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = {
        let mut command = tokio::process::Command::new("xdg-open");
        command.arg(url);
        command
    };

    command
        .spawn()
        .map_err(|error| internal(format!("تعذّر فتح المتصفح: {error}")))?;
    Ok(Json(serde_json::json!({ "opened": true })))
}

/// تنسيق الوقت للعرض في الواجهة (اختبار سريع للساعة).
pub fn formatted_now() -> String {
    to_rfc3339(now_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redirect_uri_is_the_local_callback() {
        assert_eq!(
            redirect_uri(),
            "http://127.0.0.1:8741/api/youtube/auth/callback"
        );
    }

    #[test]
    fn formatted_now_looks_like_rfc3339() {
        let text = formatted_now();
        assert_eq!(text.len(), 20);
        assert!(text.ends_with('Z'));
        assert!(videoforge_youtube::parse_rfc3339(&text).is_some());
    }
}
