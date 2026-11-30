//! شاشة الرندر: استقبال الإطارات من الـ sandbox، تشغيل ffmpeg، والصورة المصغّرة.
//!
//! الإطارات تُرسم في مستند التقاط معزول (`/api/render/capture`) ويصل كل إطار كـ PNG
//! بعد التحقق من توقيعه وأبعاده؛ ثم يجمعها ffmpeg مع WAV إلى MP4. الصورة المصغّرة
//! إطار مختار من نفس المسار، فتخرج بنص عربي صحيح بدل drawtext.

use crate::{code, voice, ApiError, AppState};
use axum::{
    extract::State,
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use videoforge_render::ffmpeg::{Ffmpeg, RenderRequest};
use videoforge_render::frames::{
    frame_count, frame_name, validate_frame, validate_thumbnail, DEFAULT_CRF, DEFAULT_FPS,
    FPS_OPTIONS, MAX_CRF, MIN_CRF,
};
use videoforge_render::{capture, FRAME_HEIGHT, FRAME_WIDTH};

/// تلميح يظهر في الواجهة عندما لا يوجد ffmpeg.
const FFMPEG_HINT: &str =
    "ثبّت ffmpeg وأضفه إلى PATH، أو ضع ffmpeg.exe بجانب التطبيق، أو اضبط VIDEOFORGE_FFMPEG";

/// معلومات ملف ناتج.
#[derive(Debug, Serialize)]
pub struct FileInfo {
    /// المسار الكامل.
    pub path: String,
    /// الحجم بالبايت.
    pub bytes: u64,
    /// وقت التعديل (ثواني unix).
    pub modified: u64,
}

/// حالة ffmpeg.
#[derive(Debug, Serialize)]
pub struct FfmpegInfo {
    /// هل هو متاح؟
    pub available: bool,
    /// البرنامج المستخدم.
    pub program: String,
    /// أول سطر من `-version`.
    pub version: Option<String>,
    /// تلميح التثبيت.
    pub hint: String,
}

/// بيانات المهمة الحالية.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobMeta {
    /// معرّف المهمة.
    pub id: String,
    /// معدّل الإطارات.
    pub fps: u32,
    /// عدد الإطارات المطلوب.
    pub count: usize,
    /// مدة الفيديو.
    pub duration_sec: f64,
    /// الجودة المطلوبة.
    #[serde(default = "default_crf")]
    pub crf: u8,
    /// عدد الإطارات المستلمة.
    pub received: usize,
    /// وقت الإنشاء.
    pub created_at: u64,
}

/// عرض المهمة في الواجهة.
#[derive(Debug, Serialize)]
pub struct JobView {
    /// المعرّف.
    pub id: String,
    /// الإطارات في الثانية.
    pub fps: u32,
    /// المطلوب.
    pub count: usize,
    /// المستلم.
    pub received: usize,
}

/// حالة شاشة الرندر.
#[derive(Debug, Serialize)]
pub struct RenderState {
    /// عرض الإطار.
    pub width: u32,
    /// ارتفاع الإطار.
    pub height: u32,
    /// معدّل الإطارات الحالي.
    pub fps: u32,
    /// الجودة الحالية.
    pub crf: u8,
    /// الخيارات المتاحة.
    pub fps_options: Vec<u32>,
    /// مدة الفيديو.
    pub duration_sec: f64,
    /// عدد الإطارات المتوقع.
    pub frame_count: usize,
    /// هل يوجد كود؟
    pub has_code: bool,
    /// هل يوجد صوت؟
    pub has_audio: bool,
    /// عدد مخالفات الكود.
    pub violations: usize,
    /// حالة ffmpeg.
    pub ffmpeg: FfmpegInfo,
    /// المهمة الجارية.
    pub job: Option<JobView>,
    /// الفيديو الناتج.
    pub output: Option<FileInfo>,
    /// الصورة المصغّرة.
    pub thumbnail: Option<FileInfo>,
    /// زمن الصورة المصغّرة.
    pub thumbnail_time: Option<f64>,
}

/// طلب بدء الرندر.
#[derive(Debug, Default, Deserialize)]
pub struct StartRequest {
    /// معدّل الإطارات (اختياري).
    #[serde(default)]
    pub fps: Option<u32>,
    /// الجودة (اختياري).
    #[serde(default)]
    pub crf: Option<u8>,
}

/// إطار واحد من الـ sandbox.
#[derive(Debug, Deserialize)]
pub struct FrameRequest {
    /// رقم الإطار.
    pub index: usize,
    /// PNG كـ data URL.
    pub png: String,
}

/// طلب صورة مصغّرة.
#[derive(Debug, Deserialize)]
pub struct ThumbnailRequest {
    /// PNG كـ data URL.
    pub png: String,
    /// زمن الإطار.
    #[serde(default)]
    pub time: Option<f64>,
}

/// بيانات الصورة المصغّرة.
#[derive(Debug, Serialize, Deserialize)]
struct ThumbnailMeta {
    time: f64,
}

fn bad_request(error: impl std::fmt::Display) -> ApiError {
    ApiError::bad_request(error.to_string())
}

fn default_crf() -> u8 {
    DEFAULT_CRF
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or_default()
}

fn render_dir() -> PathBuf {
    crate::media_dir().join("render")
}

fn frames_dir() -> PathBuf {
    render_dir().join("frames")
}

fn meta_path() -> PathBuf {
    render_dir().join("job.json")
}

fn output_path() -> PathBuf {
    render_dir().join("video.mp4")
}

fn thumbnail_path() -> PathBuf {
    render_dir().join("thumbnail.png")
}

fn thumbnail_meta_path() -> PathBuf {
    render_dir().join("thumbnail.json")
}

fn file_info(path: &Path) -> Option<FileInfo> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() == 0 {
        return None;
    }
    let modified = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or_default();
    Some(FileInfo {
        path: path.to_string_lossy().into_owned(),
        bytes: meta.len(),
        modified,
    })
}

async fn read_meta() -> Result<Option<JobMeta>, ApiError> {
    match tokio::fs::read_to_string(meta_path()).await {
        Ok(raw) => serde_json::from_str(&raw)
            .map(Some)
            .map_err(|error| ApiError::internal(format!("ملف المهمة تالف: {error}"))),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(ApiError::internal(error.to_string())),
    }
}

async fn write_meta(meta: &JobMeta) -> Result<(), ApiError> {
    let raw = serde_json::to_string(meta)
        .map_err(|error| ApiError::internal(format!("تعذّر تسلسل المهمة: {error}")))?;
    tokio::fs::create_dir_all(render_dir())
        .await
        .map_err(|error| ApiError::internal(error.to_string()))?;
    tokio::fs::write(meta_path(), raw)
        .await
        .map_err(|error| ApiError::internal(error.to_string()))
}

async fn read_thumbnail_time() -> Option<f64> {
    let raw = tokio::fs::read_to_string(thumbnail_meta_path())
        .await
        .ok()?;
    serde_json::from_str::<ThumbnailMeta>(&raw)
        .ok()
        .map(|meta| meta.time)
}

async fn ffmpeg_info() -> FfmpegInfo {
    match Ffmpeg::locate().await {
        Some(ffmpeg) => FfmpegInfo {
            available: true,
            program: ffmpeg.program().to_string_lossy().into_owned(),
            version: ffmpeg.version().await.ok(),
            hint: String::new(),
        },
        None => FfmpegInfo {
            available: false,
            program: String::new(),
            version: None,
            hint: FFMPEG_HINT.to_string(),
        },
    }
}

async fn build_state(state: &AppState, fps: u32, crf: u8) -> Result<RenderState, ApiError> {
    let code = code::load(state)?;
    let voice = voice::load(state)?;
    let data = code::preview_data(state)?;
    let job = read_meta().await?.map(|meta| JobView {
        id: meta.id,
        fps: meta.fps,
        count: meta.count,
        received: meta.received,
    });

    Ok(RenderState {
        width: FRAME_WIDTH,
        height: FRAME_HEIGHT,
        fps,
        crf,
        fps_options: FPS_OPTIONS.to_vec(),
        duration_sec: data.duration_sec,
        frame_count: frame_count(fps, data.duration_sec),
        has_code: code.scene.is_some(),
        has_audio: voice.audio.is_some(),
        violations: code.violations.len(),
        ffmpeg: ffmpeg_info().await,
        job,
        output: file_info(&output_path()),
        thumbnail: file_info(&thumbnail_path()),
        thumbnail_time: read_thumbnail_time().await,
    })
}

/// `GET /api/render`
pub async fn get_handler(State(state): State<AppState>) -> Result<Json<RenderState>, ApiError> {
    Ok(Json(build_state(&state, DEFAULT_FPS, DEFAULT_CRF).await?))
}

/// `POST /api/render/start` — تجهيز مجلد إطارات جديد.
pub async fn start_handler(
    State(state): State<AppState>,
    Json(request): Json<StartRequest>,
) -> Result<Json<RenderState>, ApiError> {
    let fps = request.fps.unwrap_or(DEFAULT_FPS);
    if !FPS_OPTIONS.contains(&fps) {
        return Err(ApiError::bad_request("معدّل إطارات غير مدعوم"));
    }
    let crf = request.crf.unwrap_or(DEFAULT_CRF);
    if !(MIN_CRF..=MAX_CRF).contains(&crf) {
        return Err(ApiError::bad_request("جودة غير مدعومة"));
    }

    let code = code::load(&state)?;
    if code.scene.is_none() {
        return Err(ApiError::bad_request("ولّد كود المشاهد أولاً"));
    }
    if let Some(first) = code.violations.first() {
        return Err(ApiError::bad_request(format!(
            "الكود مرفوض: {}",
            first.message
        )));
    }

    let data = code::preview_data(&state)?;
    let count = frame_count(fps, data.duration_sec);

    let _ = tokio::fs::remove_dir_all(frames_dir()).await;
    tokio::fs::create_dir_all(frames_dir())
        .await
        .map_err(|error| ApiError::internal(error.to_string()))?;

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let meta = JobMeta {
        id: format!("{}-{}", stamp.as_secs(), stamp.subsec_nanos()),
        fps,
        count,
        duration_sec: data.duration_sec,
        crf,
        received: 0,
        created_at: now_secs(),
    };
    write_meta(&meta).await?;
    Ok(Json(build_state(&state, fps, crf).await?))
}

/// `POST /api/render/frame` — استلام إطار واحد.
pub async fn frame_handler(Json(request): Json<FrameRequest>) -> Result<Json<JobView>, ApiError> {
    let mut meta = read_meta()
        .await?
        .ok_or_else(|| ApiError::bad_request("ابدأ مشروع الرندر أولاً"))?;
    if request.index >= meta.count {
        return Err(ApiError::bad_request("رقم الإطار خارج النطاق"));
    }

    let bytes = validate_frame(&request.png, (FRAME_WIDTH, FRAME_HEIGHT)).map_err(bad_request)?;
    let path = frames_dir().join(frame_name(request.index));
    tokio::fs::create_dir_all(frames_dir())
        .await
        .map_err(|error| ApiError::internal(error.to_string()))?;
    tokio::fs::write(&path, bytes)
        .await
        .map_err(|error| ApiError::internal(error.to_string()))?;

    meta.received = meta.received.max(request.index + 1);
    write_meta(&meta).await?;
    Ok(Json(JobView {
        id: meta.id,
        fps: meta.fps,
        count: meta.count,
        received: meta.received,
    }))
}

/// `POST /api/render/finish` — تجميع الإطارات مع الصوت عبر ffmpeg.
pub async fn finish_handler(State(state): State<AppState>) -> Result<Json<RenderState>, ApiError> {
    let meta = read_meta()
        .await?
        .ok_or_else(|| ApiError::bad_request("ابدأ مشروع الرندر أولاً"))?;

    let missing = (0..meta.count).find(|index| !frames_dir().join(frame_name(*index)).is_file());
    if let Some(index) = missing {
        return Err(ApiError::bad_request(format!(
            "الإطار {index} ناقص؛ أعد الرندر من البداية"
        )));
    }

    let ffmpeg = Ffmpeg::locate()
        .await
        .ok_or_else(|| ApiError::bad_request(FFMPEG_HINT))?;
    let audio = voice::load(&state)?
        .audio
        .map(|audio| PathBuf::from(audio.path))
        .filter(|path| path.is_file());

    tokio::fs::create_dir_all(render_dir())
        .await
        .map_err(|error| ApiError::internal(error.to_string()))?;

    ffmpeg
        .render(&RenderRequest {
            frames_dir: frames_dir(),
            audio,
            output: output_path(),
            fps: meta.fps,
            crf: meta.crf,
        })
        .await
        .map_err(bad_request)?;

    Ok(Json(build_state(&state, meta.fps, meta.crf).await?))
}

/// `POST /api/render/thumbnail` — حفظ الصورة المصغّرة من إطار مختار.
pub async fn thumbnail_handler(
    State(state): State<AppState>,
    Json(request): Json<ThumbnailRequest>,
) -> Result<Json<RenderState>, ApiError> {
    let bytes = validate_thumbnail(&request.png).map_err(bad_request)?;
    let time = request.time.unwrap_or_default().max(0.0);

    tokio::fs::create_dir_all(render_dir())
        .await
        .map_err(|error| ApiError::internal(error.to_string()))?;
    tokio::fs::write(thumbnail_path(), bytes)
        .await
        .map_err(|error| ApiError::internal(error.to_string()))?;

    let meta = serde_json::to_string(&ThumbnailMeta { time })
        .map_err(|error| ApiError::internal(error.to_string()))?;
    tokio::fs::write(thumbnail_meta_path(), meta)
        .await
        .map_err(|error| ApiError::internal(error.to_string()))?;

    Ok(Json(build_state(&state, DEFAULT_FPS, DEFAULT_CRF).await?))
}

/// `GET /api/render/capture` — مستند التقاط الإطارات داخل الـ sandbox.
pub async fn capture_handler(State(state): State<AppState>) -> Result<Response, ApiError> {
    let code = code::load(&state)?;
    let scene = code
        .scene
        .ok_or_else(|| ApiError::not_found("لا يوجد كود بعد"))?;
    if let Some(first) = code.violations.first() {
        return Err(ApiError::bad_request(first.message.clone()));
    }

    let data = code::preview_data(&state)?;
    let html = capture::document(&scene, &data).map_err(bad_request)?;

    let csp = HeaderValue::from_str(code::PREVIEW_CSP)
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

/// `GET /api/render/video` — ملف MP4 الناتج.
pub async fn video_handler() -> Result<Response, ApiError> {
    file_response(&output_path(), "video/mp4", "لا يوجد فيديو بعد").await
}

/// `GET /api/render/thumbnail` — الصورة المصغّرة.
pub async fn thumbnail_file_handler() -> Result<Response, ApiError> {
    file_response(&thumbnail_path(), "image/png", "لا توجد صورة مصغّرة").await
}

async fn file_response(
    path: &Path,
    content_type: &'static str,
    missing: &str,
) -> Result<Response, ApiError> {
    let bytes = tokio::fs::read(path).await.map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            ApiError::not_found(missing)
        } else {
            ApiError::internal(error.to_string())
        }
    })?;

    let mut response = (StatusCode::OK, bytes).into_response();
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    Ok(response)
}
