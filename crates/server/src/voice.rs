//! شاشة الصوت: إعدادات الصوت، التوليد أو الرفع، وبناء توقيتات الكلمات.

use crate::{channel, ApiError, AppState};
use axum::{
    extract::{Path, State},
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

/// مفتاح البروفايل النشط في جدول meta.
const ACTIVE_PRESET_KEY: &str = "voice_preset_active";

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

/// بروفايل صوت محفوظ كما تعرضه الواجهة.
#[derive(Debug, Clone, Serialize)]
pub struct PresetSummary {
    /// المعرّف.
    pub id: i64,
    /// الاسم الظاهر في القائمة.
    pub name: String,
    /// إعدادات الصوت.
    pub profile: VoiceProfile,
}

/// قائمة البروفايلات مع البروفايل النشط.
#[derive(Debug, Serialize)]
pub struct PresetList {
    /// معرّف البروفايل النشط، إن وُجد.
    pub active: Option<i64>,
    /// كل البروفايلات بترتيب الإضافة.
    pub presets: Vec<PresetSummary>,
}

/// طلب إضافة بروفايل أو إعادة تسميته.
#[derive(Debug, Deserialize)]
pub struct PresetRequest {
    /// اسم البروفايل.
    pub name: String,
    /// إعدادات الصوت المطلوب حفظها؛ إن غابت يُستخدم المحفوظ حالياً.
    #[serde(default)]
    pub profile: Option<VoiceProfile>,
}

/// نتيجة إضافة/تعديل/تطبيق بروفايل: القائمة والحالة معاً.
#[derive(Debug, Serialize)]
pub struct PresetUpdate {
    /// كل البروفايلات والبروفايل النشط.
    pub presets: PresetList,
    /// حالة الصوت الحالية (لتطبيقها في الواجهة فوراً).
    pub voice: VoiceState,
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

    let (engine, voice, model) = if language == "en" {
        (Engine::TinyVoca, "M2".to_string(), String::new())
    } else {
        (
            Engine::Provider,
            "alloy".to_string(),
            "gpt-4o-mini-tts".to_string(),
        )
    };
    VoiceProfile {
        engine,
        voice,
        language,
        rate: 1.0,
        provider_id: None,
        model,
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

/// البروفايل النشط، بعد التحقق من أنه ما زال موجوداً.
fn active_preset(state: &AppState) -> Result<Option<i64>, ApiError> {
    let Some(raw) = state.with_store(|store| store.meta(ACTIVE_PRESET_KEY))? else {
        return Ok(None);
    };
    let Ok(id) = raw.parse::<i64>() else {
        return Ok(None);
    };
    let exists = state.with_store(|store| store.voice_preset(id))?.is_some();
    Ok(exists.then_some(id))
}

fn set_active_preset(state: &AppState, id: i64) -> Result<(), ApiError> {
    state.with_store(|store| store.set_meta(ACTIVE_PRESET_KEY, &id.to_string()))
}

/// تحديث البروفايل النشط ليطابق إعدادات الصوت الحالية (تعديل ضمني عند الحفظ).
fn sync_active_preset(state: &AppState, profile: &VoiceProfile) -> Result<(), ApiError> {
    let Some(id) = active_preset(state)? else {
        return Ok(());
    };
    let Some(preset) = state.with_store(|store| store.voice_preset(id))? else {
        return Ok(());
    };
    let json = serde_json::to_string(profile).map_err(internal)?;
    state.with_store(|store| store.update_voice_preset(id, &preset.name, &json))?;
    Ok(())
}

fn preset_list(state: &AppState) -> Result<PresetList, ApiError> {
    let rows = state.with_store(|store| store.voice_presets())?;
    let presets: Vec<PresetSummary> = rows
        .into_iter()
        .filter_map(|row| {
            let profile = serde_json::from_str::<VoiceProfile>(&row.json).ok()?;
            Some(PresetSummary {
                id: row.id,
                name: row.name,
                profile,
            })
        })
        .collect();
    Ok(PresetList {
        active: active_preset(state)?,
        presets,
    })
}

/// تطبيق بروفايل على إعدادات الصوت الحالية.
fn use_preset(state: &AppState, id: i64) -> Result<(), ApiError> {
    let raw = state
        .with_store(|store| store.voice_preset(id))?
        .ok_or_else(|| ApiError::not_found("البروفايل غير موجود"))?;
    let profile: VoiceProfile = serde_json::from_str(&raw.json)
        .map_err(|error| ApiError::internal(format!("بروفايل الصوت تالف: {error}")))?;
    let profile = normalize_profile(profile, state);
    save(state, VideoField::Voice, &profile)?;
    set_active_preset(state, id)
}

fn preset_update(state: &AppState) -> Result<PresetUpdate, ApiError> {
    Ok(PresetUpdate {
        presets: preset_list(state)?,
        voice: load(state)?,
    })
}

/// الإعدادات التي سيُحفظ بها البروفايل: من الواجهة إن أرسلتها، وإلّا المحفوظة.
fn preset_profile(
    state: &AppState,
    candidate: Option<VoiceProfile>,
) -> Result<VoiceProfile, ApiError> {
    match candidate {
        Some(profile) => Ok(normalize_profile(profile, state)),
        None => Ok(load(state)?.profile),
    }
}

fn clean_preset_name(name: &str) -> Result<String, ApiError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(ApiError::bad_request("اسم البروفايل مطلوب"));
    }
    if name.chars().count() > 40 {
        return Err(ApiError::bad_request(
            "اسم البروفايل طويل: 40 حرفاً كحد أقصى",
        ));
    }
    Ok(name.to_string())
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
    sync_active_preset(&state, &profile)?;
    Ok(Json(load(&state)?))
}

/// قائمة بروفايلات الصوت المحفوظة.
pub(crate) async fn presets_handler(
    State(state): State<AppState>,
) -> Result<Json<PresetList>, ApiError> {
    Ok(Json(preset_list(&state)?))
}

/// حفظ إعدادات الصوت الحالية كبروفايل جديد وتنشيطه.
pub(crate) async fn create_preset_handler(
    State(state): State<AppState>,
    Json(body): Json<PresetRequest>,
) -> Result<Json<PresetUpdate>, ApiError> {
    let name = clean_preset_name(&body.name)?;
    let profile = preset_profile(&state, body.profile)?;
    save(&state, VideoField::Voice, &profile)?;
    let json = serde_json::to_string(&profile).map_err(internal)?;
    let id = state.with_store(|store| store.add_voice_preset(&name, &json))?;
    set_active_preset(&state, id)?;
    Ok(Json(preset_update(&state)?))
}

/// إعادة تسمية بروفايل مع حفظ إعدادات الصوت الحالية داخله.
pub(crate) async fn update_preset_handler(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<PresetRequest>,
) -> Result<Json<PresetUpdate>, ApiError> {
    let name = clean_preset_name(&body.name)?;
    let profile = preset_profile(&state, body.profile)?;
    save(&state, VideoField::Voice, &profile)?;
    let json = serde_json::to_string(&profile).map_err(internal)?;
    let updated = state.with_store(|store| store.update_voice_preset(id, &name, &json))?;
    if !updated {
        return Err(ApiError::not_found("البروفايل غير موجود"));
    }
    Ok(Json(preset_update(&state)?))
}

/// تطبيق بروفايل على إعدادات الصوت الحالية.
pub(crate) async fn apply_preset_handler(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<PresetUpdate>, ApiError> {
    use_preset(&state, id)?;
    Ok(Json(preset_update(&state)?))
}

/// توليد الصوت من النص عبر المزوّد.
pub(crate) async fn synthesize_handler(
    State(state): State<AppState>,
) -> Result<Json<VoiceState>, ApiError> {
    let text = narration(&state)?;
    let profile = load(&state)?.profile;

    match profile.engine {
        Engine::Provider => {}
        Engine::TinyVoca => {}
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

    if profile.engine == Engine::TinyVoca {
        // التوليد محلي وثقيل على المعالج: نفّذه خارج خيط الـ async.
        let (tts_text, tts_voice, tts_rate) = (text.clone(), profile.voice.clone(), profile.rate);
        let bytes = tokio::task::spawn_blocking(move || {
            videoforge_tts::tinyvoca::synthesize_to_bytes(&tts_text, &tts_voice, tts_rate)
        })
        .await
        .map_err(internal)?
        .map_err(bad_request)?;
        let audio = write_audio(&state, &bytes, "tts")?;
        let timings = build_timings(&text, audio.duration_sec, None);
        save_timings(&state, &timings)?;
        return Ok(Json(load(&state)?));
    }

    let provider_id = profile
        .provider_id
        .as_deref()
        .ok_or_else(|| ApiError::bad_request("اختر المزوّد في إعدادات الصوت"))?;
    let (base_url, api_keys) = crate::providers::resolve_credentials(&state, provider_id)?;

    let request = SpeechRequest {
        model: profile.model.clone(),
        voice: profile.voice.clone(),
        input: text.clone(),
        speed: profile.rate,
    };

    // تدوير المفاتيح حتى نجاح التوليد أو استنفادها.
    let mut last_error = None;
    let mut bytes = None;
    for key in &api_keys {
        match synthesize_wav(&base_url, key, &request).await {
            Ok(result) => {
                bytes = Some(result);
                break;
            }
            Err(error) => last_error = Some(error),
        }
    }
    let bytes = bytes.ok_or_else(|| {
        bad_request(
            last_error
                .map(|error| error.to_string())
                .unwrap_or_else(|| "لا يوجد مفتاح API متاح".to_string()),
        )
    })?;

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
