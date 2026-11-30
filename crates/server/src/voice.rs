//! شاشة الصوت: إعدادات الصوت، التوليد أو الرفع، وبناء توقيتات الكلمات.

use crate::{channel, ApiError, AppState};
use axum::{
    extract::State,
    http::{header, HeaderValue},
    response::IntoResponse,
    Json,
};
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use videoforge_store::VideoField;
use videoforge_tts::{
    build_timings, duration_secs, synthesize_wav, Engine, SpeechRequest, VoiceProfile, WordTiming,
};

/// ملف الصوت الوحيد للمسودة الحالية.
const AUDIO_FILE: &str = "voice.wav";

/// معلومات الملف الصوتي المحفوظ.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AudioInfo {
    /// المسار الكامل على القرص.
    pub path: String,
    /// المدة بالثواني.
    pub duration_sec: f64,
    /// الحجم بالبايت.
    pub bytes: u64,
    /// مصدر الصوت: `tts` أو `upload`.
    pub source: String,
}

/// حالة الصوت كما تعرضها الواجهة.
#[derive(Debug, Serialize)]
pub struct VoiceState {
    /// إعدادات الصوت.
    pub profile: VoiceProfile,
    /// الملف الصوتي إن وُجد.
    pub audio: Option<AudioInfo>,
    /// توقيتات الكلمات.
    pub timings: Vec<WordTiming>,
    /// هل يوجد نص منطوق جاهز للتوليد؟
    pub has_script: bool,
}

/// طلب رفع ملف صوتي (base64 لتجنّب multipart).
#[derive(Debug, Deserialize)]
pub struct UploadRequest {
    /// اسم الملف كما اختاره المستخدم (للتشخيص فقط).
    #[serde(default)]
    pub filename: String,
    /// محتوى الملف بترميز base64.
    pub data_base64: String,
}

/// طلب إعادة بناء التوقيتات.
#[derive(Debug, Default, Deserialize)]
pub struct TimingsRequest {
    /// نص منطوق بديل لمطابقة LCS (اختياري).
    #[serde(default)]
    pub transcript: Option<String>,
}

fn internal(error: impl std::fmt::Display) -> ApiError {
    ApiError::internal(error.to_string())
}

fn bad_request(error: impl std::fmt::Display) -> ApiError {
    ApiError::bad_request(error.to_string())
}

fn default_profile(state: &AppState) -> VoiceProfile {
    let language = channel::load(state)
        .ok()
        .and_then(|channel| channel.inputs)
        .map(|inputs| inputs.language().to_string())
        .unwrap_or_else(|| "ar".to_string());

    VoiceProfile {
        engine: Engine::Provider,
        voice: "alloy".to_string(),
        language,
        rate: 1.0,
        provider_id: None,
        model: "gpt-4o-mini-tts".to_string(),
    }
}

fn normalize_profile(mut profile: VoiceProfile, state: &AppState) -> VoiceProfile {
    let fallback = default_profile(state);
    profile.voice = profile.voice.trim().to_string();
    profile.model = profile.model.trim().to_string();
    profile.language = match profile.language.trim() {
        "" => fallback.language,
        language => language.to_string(),
    };
    if profile.voice.is_empty() {
        profile.voice = fallback.voice;
    }
    if profile.model.is_empty() {
        profile.model = fallback.model;
    }
    if !profile.rate.is_finite() {
        profile.rate = 1.0;
    }
    profile.rate = profile.rate.clamp(0.5, 2.0);
    profile.provider_id = profile
        .provider_id
        .map(|id| id.trim().to_string())
        .filter(|id| !id.is_empty());
    profile
}

/// قراءة الحالة كاملة من التخزين.
pub(crate) fn load(state: &AppState) -> Result<VoiceState, ApiError> {
    let draft = state.with_store(|store| store.video_draft())?;
    let profile = draft
        .voice
        .as_deref()
        .and_then(|raw| serde_json::from_str::<VoiceProfile>(raw).ok())
        .map(|profile| normalize_profile(profile, state))
        .unwrap_or_else(|| default_profile(state));
    let audio = draft
        .audio
        .as_deref()
        .and_then(|raw| serde_json::from_str::<AudioInfo>(raw).ok())
        .filter(|audio| std::path::Path::new(&audio.path).is_file());
    let timings = draft
        .timings
        .as_deref()
        .and_then(|raw| serde_json::from_str::<Vec<WordTiming>>(raw).ok())
        .unwrap_or_default();

    let has_script = crate::video::load(state)
        .ok()
        .and_then(|video| video.script)
        .is_some();

    Ok(VoiceState {
        profile,
        audio,
        timings,
        has_script,
    })
}

fn save<T: Serialize>(state: &AppState, field: VideoField, value: &T) -> Result<(), ApiError> {
    let json = serde_json::to_string(value).map_err(internal)?;
    state.with_store(|store| store.save_video(field, &json))?;
    Ok(())
}

fn save_timings(state: &AppState, timings: &[WordTiming]) -> Result<(), ApiError> {
    save(state, VideoField::Timings, &timings)
}

/// نص الفيديو المنطوق (المقاطع + الختام).
fn narration(state: &AppState) -> Result<String, ApiError> {
    let script = crate::video::load(state)?
        .script
        .ok_or_else(|| ApiError::bad_request("ولّد النص أولاً من شاشة المحتوى"))?;
    let text = script.narration();
    if text.trim().is_empty() {
        return Err(ApiError::bad_request("النص المنطوق فارغ"));
    }
    Ok(text)
}

fn write_audio(state: &AppState, bytes: &[u8], source: &str) -> Result<AudioInfo, ApiError> {
    let duration = duration_secs(bytes).map_err(bad_request)?;
    let dir = crate::media_dir();
    std::fs::create_dir_all(&dir).map_err(internal)?;
    let path = dir.join(AUDIO_FILE);
    std::fs::write(&path, bytes).map_err(internal)?;

    let info = AudioInfo {
        path: path.to_string_lossy().to_string(),
        duration_sec: duration,
        bytes: bytes.len() as u64,
        source: source.to_string(),
    };
    save(state, VideoField::Audio, &info)?;
    Ok(info)
}

/// إعدادات الصوت والحالة.
pub(crate) async fn get_handler(
    State(state): State<AppState>,
) -> Result<Json<VoiceState>, ApiError> {
    Ok(Json(load(&state)?))
}

/// حفظ إعدادات الصوت.
pub(crate) async fn save_profile_handler(
    State(state): State<AppState>,
    Json(profile): Json<VoiceProfile>,
) -> Result<Json<VoiceState>, ApiError> {
    let profile = normalize_profile(profile, &state);
    if profile.engine == Engine::Provider && profile.provider_id.is_none() {
        return Err(ApiError::bad_request(
            "اختر المزوّد الذي يوفّر خدمة الصوت (OpenAI-compatible)",
        ));
    }
    save(&state, VideoField::Voice, &profile)?;
    Ok(Json(load(&state)?))
}

/// توليد الصوت من النص عبر المزوّد.
pub(crate) async fn synthesize_handler(
    State(state): State<AppState>,
) -> Result<Json<VoiceState>, ApiError> {
    let text = narration(&state)?;
    let profile = load(&state)?.profile;

    match profile.engine {
        Engine::Provider => {}
        Engine::CustomFile => {
            return Err(ApiError::bad_request(
                "المحرّك الحالي «ملف مرفوع»؛ ارفع ملف WAV أو اختر المزوّد",
            ))
        }
        other => {
            return Err(ApiError::bad_request(format!(
                "محرّك الصوت {other:?} غير موصول بعد؛ استخدم مزوّداً متوافقاً مع OpenAI أو ارفع ملف WAV"
            )))
        }
    }

    let provider_id = profile
        .provider_id
        .as_deref()
        .ok_or_else(|| ApiError::bad_request("اختر المزوّد في إعدادات الصوت"))?;
    let (base_url, api_key) = crate::providers::resolve_credentials(&state, provider_id)?;

    let request = SpeechRequest {
        model: profile.model.clone(),
        voice: profile.voice.clone(),
        input: text.clone(),
        speed: profile.rate,
    };
    let bytes = synthesize_wav(&base_url, &api_key, &request)
        .await
        .map_err(bad_request)?;

    let audio = write_audio(&state, &bytes, "tts")?;
    let timings = build_timings(&text, audio.duration_sec, None);
    save_timings(&state, &timings)?;

    Ok(Json(load(&state)?))
}

/// رفع ملف WAV جاهز بدل التوليد.
pub(crate) async fn upload_handler(
    State(state): State<AppState>,
    Json(request): Json<UploadRequest>,
) -> Result<Json<VoiceState>, ApiError> {
    let clean = request.data_base64.rsplit(',').next().unwrap_or_default();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(clean.trim())
        .map_err(|error| ApiError::bad_request(format!("ملف base64 غير صالح: {error}")))?;

    let audio = write_audio(&state, &bytes, "upload")?;

    let mut profile = load(&state)?.profile;
    profile.engine = Engine::CustomFile;
    save(&state, VideoField::Voice, &profile)?;

    if let Ok(text) = narration(&state) {
        let timings = build_timings(&text, audio.duration_sec, None);
        save_timings(&state, &timings)?;
    }

    Ok(Json(load(&state)?))
}

/// إعادة بناء التوقيتات بعد تعديل النص أو المدة.
pub(crate) async fn timings_handler(
    State(state): State<AppState>,
    Json(request): Json<TimingsRequest>,
) -> Result<Json<VoiceState>, ApiError> {
    let text = narration(&state)?;
    let audio = load(&state)?
        .audio
        .ok_or_else(|| ApiError::bad_request("لا يوجد صوت بعد"))?;
    let timings = build_timings(&text, audio.duration_sec, request.transcript.as_deref());
    if timings.is_empty() {
        return Err(ApiError::bad_request("تعذّر بناء التوقيتات"));
    }
    save_timings(&state, &timings)?;
    Ok(Json(load(&state)?))
}

/// ملف الصوت للتشغيل في الواجهة.
pub(crate) async fn audio_handler(
    State(state): State<AppState>,
) -> Result<impl IntoResponse, ApiError> {
    let audio = load(&state)
        .ok()
        .and_then(|voice| voice.audio)
        .ok_or_else(|| ApiError::not_found("لا يوجد ملف صوت"))?;
    let bytes = tokio::fs::read(&audio.path)
        .await
        .map_err(|error| ApiError::not_found(format!("تعذّر قراءة الصوت: {error}")))?;

    let mut response = bytes.into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("audio/wav"));
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}
