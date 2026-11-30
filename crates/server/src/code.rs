//! شاشة الكود: توليد كود المشاهد، فحصه، ومعاينته داخل sandbox.
//!
//! الكود المولَّد لا يُشغَّل أبداً في نافذة التطبيق: المعاينة تُخدَم كمستند مستقل
//! يُعرض في `iframe` بـ `sandbox="allow-scripts"` وبـ CSP صارم، والفحص الثابت في
//! `videoforge_render::guard` يرفض الأنماط الممنوعة قبل العرض.

use crate::{channel, video, voice, ApiError, AppState};
use axum::{
    extract::State,
    http::{header, HeaderValue},
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};
use videoforge_content::{extract_scene, scene_prompt, BrandHint, MAX_SCENE_CHARS, SCENE_SYSTEM};
use videoforge_render::{document, scan, Brand, PreviewData, SceneSlot, WordSlot};
use videoforge_store::VideoField;

/// سياسة CSP لاستجابة المعاينة (نفس قيود المستند + منع التأطير من خارج التطبيق).
pub(crate) const PREVIEW_CSP: &str = "default-src 'none'; script-src 'unsafe-inline'; \
style-src 'unsafe-inline'; img-src data:; font-src data:; media-src data: blob:; \
frame-ancestors 'self'";

/// مخالفة واحدة كما تعرضها الواجهة.
#[derive(Debug, Serialize)]
pub struct ViolationView {
    /// رقم السطر.
    pub line: usize,
    /// النمط الممنوع.
    pub pattern: String,
    /// رسالة عربية.
    pub message: String,
}

/// حالة شاشة الكود.
#[derive(Debug, Serialize)]
pub struct CodeState {
    /// كود المشاهد المحفوظ.
    pub scene: Option<String>,
    /// مخالفات الفحص الثابت (فارغة = جاهز للمعاينة).
    pub violations: Vec<ViolationView>,
    /// هل يوجد storyboard؟
    pub has_storyboard: bool,
    /// هل توجد توقيتات كلمات؟
    pub has_timings: bool,
}

/// طلب حفظ كود المشاهد.
#[derive(Debug, Deserialize)]
pub struct SceneRequest {
    /// الكود كما عدّله المستخدم.
    pub scene: String,
}

fn bad_request(error: impl std::fmt::Display) -> ApiError {
    ApiError::bad_request(error.to_string())
}

/// قراءة الحالة الحالية وفحص الكود المحفوظ.
pub(crate) fn load(state: &AppState) -> Result<CodeState, ApiError> {
    let draft = state.with_store(|store| store.video_draft())?;
    let scene = draft.code.filter(|code| !code.trim().is_empty());
    let violations = scene
        .as_deref()
        .map(scan)
        .unwrap_or_default()
        .into_iter()
        .map(|violation| ViolationView {
            line: violation.line,
            pattern: violation.pattern.to_string(),
            message: violation.message_ar(),
        })
        .collect();

    Ok(CodeState {
        scene,
        violations,
        has_storyboard: video::load(state)?.storyboard.is_some(),
        has_timings: !voice::load(state)?.timings.is_empty(),
    })
}

/// حفظ الكود بعد التحقق من طوله وسلامة تركيبه.
fn save_scene(state: &AppState, scene: &str) -> Result<(), ApiError> {
    let code = scene.trim();
    if code.is_empty() {
        return Err(ApiError::bad_request("الكود فارغ"));
    }
    if code.chars().count() > MAX_SCENE_CHARS {
        return Err(ApiError::bad_request("الكود أطول من الحد المسموح"));
    }
    let lowered = code.to_ascii_lowercase();
    if lowered.contains("<script") || lowered.contains("</script") {
        return Err(ApiError::bad_request(
            "احذف وسوم script؛ المطلوب دالة renderFrame وحدها",
        ));
    }
    state.with_store(|store| store.save_video(VideoField::Code, code))?;
    Ok(())
}

/// بناء بيانات المعاينة من الـ storyboard والصوت والهوية.
pub(crate) fn preview_data(state: &AppState) -> Result<PreviewData, ApiError> {
    let storyboard = video::load(state)?.storyboard;
    let voice_state = voice::load(state).ok();
    let identity = channel::load(state).ok().and_then(|loaded| loaded.identity);
    let hint = BrandHint::from_identity(identity.as_ref());

    let scenes_total = storyboard
        .as_ref()
        .map(|storyboard| storyboard.total_seconds())
        .unwrap_or(0.0);
    let audio_duration = voice_state
        .as_ref()
        .and_then(|voice| voice.audio.as_ref())
        .map(|audio| audio.duration_sec)
        .filter(|duration| *duration > 0.0);
    let duration = audio_duration
        .or(Some(scenes_total).filter(|total| *total > 0.0))
        .unwrap_or(5.0);

    // مطابقة المشاهد لمدة الصوت حتى لا تتأخر الكابشن عن الصورة.
    let scale = if scenes_total > 0.0 {
        duration / scenes_total
    } else {
        1.0
    };
    let mut scenes = Vec::new();
    let mut start = 0.0;
    for scene in storyboard
        .map(|storyboard| storyboard.scenes)
        .unwrap_or_default()
    {
        let end = start + scene.duration_sec * scale;
        scenes.push(SceneSlot {
            index: scene.index,
            start,
            end,
            visual: scene.visual,
            on_screen_text: scene.on_screen_text,
            narration: scene.narration,
        });
        start = end;
    }

    let words = voice_state
        .map(|voice| voice.timings)
        .unwrap_or_default()
        .into_iter()
        .map(|word| WordSlot {
            w: word.w,
            s: word.s,
            e: word.e,
            weak: word.weak,
        })
        .collect();

    Ok(PreviewData {
        duration_sec: duration,
        brand: Brand {
            primary: hint.primary,
            accent: hint.accent,
            text: hint.text,
            font: hint.font,
        },
        scenes,
        words,
        ..PreviewData::default()
    })
}

/// `GET /api/code`
pub async fn get_handler(State(state): State<AppState>) -> Result<Json<CodeState>, ApiError> {
    Ok(Json(load(&state)?))
}

/// `PUT /api/code`
pub async fn save_handler(
    State(state): State<AppState>,
    Json(request): Json<SceneRequest>,
) -> Result<Json<CodeState>, ApiError> {
    save_scene(&state, &request.scene)?;
    Ok(Json(load(&state)?))
}

/// `POST /api/code/generate`
pub async fn generate_handler(State(state): State<AppState>) -> Result<Json<CodeState>, ApiError> {
    let storyboard = video::load(&state)?
        .storyboard
        .ok_or_else(|| ApiError::bad_request("ولّد الـ storyboard أولاً"))?;
    let identity = channel::load(&state)
        .ok()
        .and_then(|loaded| loaded.identity);
    let duration = preview_data(&state)?.duration_sec;
    let prompt = scene_prompt(&storyboard, identity.as_ref(), duration);

    let raw = channel::generate(&state, SCENE_SYSTEM, prompt, 4000).await?;
    let scene = extract_scene(&raw).map_err(bad_request)?;
    save_scene(&state, &scene)?;
    Ok(Json(load(&state)?))
}

/// `GET /api/code/preview` — مستند المعاينة داخل الـ sandbox.
pub async fn preview_handler(State(state): State<AppState>) -> Result<Response, ApiError> {
    let loaded = load(&state)?;
    let code = loaded
        .scene
        .ok_or_else(|| ApiError::not_found("لا يوجد كود بعد"))?;
    if let Some(first) = loaded.violations.first() {
        return Err(ApiError::bad_request(format!(
            "الكود مرفوض: {} (وتوجد {} مخالفة)",
            first.message,
            loaded.violations.len()
        )));
    }

    let data = preview_data(&state)?;
    let html = document(&code, &data).map_err(bad_request)?;

    let csp = HeaderValue::from_str(PREVIEW_CSP)
        .map_err(|error| ApiError::internal(format!("سياسة CSP غير صالحة: {error}")))?;
    let mut response = html.into_response();
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    headers.insert(header::CONTENT_SECURITY_POLICY, csp);
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}
