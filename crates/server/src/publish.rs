//! طابور النشر: مهام تُرفع واحدة في كل مرة، مع إعادة محاولة محدودة وتتبّع
//! للحصة اليومية.
//!
//! الحصة تُحجز **قبل** كل رفع (1600 وحدة + 50 للصورة المصغّرة)؛ إذا لم تكفِ
//! تتوقف المهمة والطابور معاً لأن بقية المهام ستستهلك نفس الحصة الناقصة.

use crate::{youtube, ApiError, AppState};
use axum::{
    extract::{Path, State},
    Json,
};
use serde::{Deserialize, Serialize};
use videoforge_store::{NewQueueItem, QueueItem};
use videoforge_youtube::queue::{self, DailyUsage};
use videoforge_youtube::quota::DEFAULT_DAILY_QUOTA;
use videoforge_youtube::time::now_secs;
use videoforge_youtube::upload::{self, Privacy, VideoMeta};

/// مفتاح استهلاك الحصة اليومية في جدول meta.
const META_QUOTA: &str = "youtube_quota";

/// مفتاح سبب توقف الطابور في جدول meta.
const META_LAST_ERROR: &str = "publish_last_error";

/// حدّ الحصة اليومي الافتراضي لواجهة YouTube Data API.
const DAILY_LIMIT: i64 = DEFAULT_DAILY_QUOTA;

/// مهمة كما تعرضها الواجهة (الوسوم مُفسَّرة).
#[derive(Debug, Serialize)]
pub struct QueueJob {
    /// المعرّف.
    pub id: i64,
    /// العنوان.
    pub title: String,
    /// الوسوم.
    pub tags: Vec<String>,
    /// الحالة.
    pub status: String,
    /// عدد المحاولات.
    pub attempts: i64,
    /// رفع صورة مصغّرة؟
    pub thumbnail: bool,
    /// الخصوصية.
    pub privacy: String,
    /// وقت النشر المجدول.
    pub publish_at: Option<String>,
    /// معرّف الفيديو بعد النجاح.
    pub video_id: Option<String>,
    /// رابط المشاهدة بعد النجاح.
    pub url: Option<String>,
    /// سبب الفشل.
    pub error: Option<String>,
    /// وقت الإضافة.
    pub created_at: i64,
}

/// استهلاك الحصة اليومية للعرض.
#[derive(Debug, Serialize)]
pub struct QuotaView {
    /// الحد اليومي.
    pub limit: i64,
    /// المستهلك.
    pub used: i64,
    /// المتبقي.
    pub remaining: i64,
}

/// حالة طابور النشر كلها في استجابة واحدة.
#[derive(Debug, Serialize)]
pub struct PublishState {
    /// هل يعمل العامل الآن؟
    pub running: bool,
    /// المهام بترتيب الإضافة.
    pub jobs: Vec<QueueJob>,
    /// الحصة اليومية.
    pub quota: QuotaView,
    /// هل الفيديو الناتج موجود؟
    pub video_ready: bool,
    /// آخر سبب لتوقف الطابور (إن وُجد).
    pub last_error: Option<String>,
}

/// طلب إضافة مهمة إلى الطابور (نفس حقول الرفع المباشر).
#[derive(Debug, Deserialize)]
pub struct EnqueueRequest {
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
    /// رفع الصورة المصغّرة؟
    #[serde(default)]
    pub thumbnail: bool,
}

fn internal(error: impl std::fmt::Display) -> ApiError {
    ApiError::internal(error.to_string())
}

fn parse_privacy(value: &str) -> Privacy {
    match value {
        "public" => Privacy::Public,
        "unlisted" => Privacy::Unlisted,
        _ => Privacy::Private,
    }
}

/// الحصة المسجّلة، مع تصفير تلقائي عند بداية يوم جديد.
fn quota_usage(state: &AppState) -> Result<DailyUsage, ApiError> {
    let today = queue::day_of(now_secs());
    let raw = state.with_store(|store| store.meta(META_QUOTA))?;
    let mut usage = raw
        .and_then(|raw| serde_json::from_str::<DailyUsage>(&raw).ok())
        .unwrap_or_else(|| DailyUsage::new(today));
    usage.rollover(today);
    Ok(usage)
}

fn save_quota(state: &AppState, usage: &DailyUsage) -> Result<(), ApiError> {
    let raw = serde_json::to_string(usage).map_err(internal)?;
    state.with_store(|store| store.set_meta(META_QUOTA, &raw))
}

fn job_view(item: &QueueItem) -> QueueJob {
    QueueJob {
        id: item.id,
        title: item.title.clone(),
        tags: serde_json::from_str(&item.tags).unwrap_or_default(),
        status: item.status.clone(),
        attempts: item.attempts,
        thumbnail: item.thumbnail,
        privacy: item.privacy.clone(),
        publish_at: item.publish_at.clone(),
        video_id: item.video_id.clone(),
        url: item.url.clone(),
        error: item.error.clone(),
        created_at: item.created_at,
    }
}

fn meta_from_queue(item: &QueueItem) -> VideoMeta {
    VideoMeta {
        title: item.title.clone(),
        description: item.description.clone(),
        tags: serde_json::from_str(&item.tags).unwrap_or_default(),
        privacy: parse_privacy(&item.privacy),
        publish_at: item.publish_at.clone(),
        category_id: upload::DEFAULT_CATEGORY.to_string(),
        made_for_kids: false,
    }
}

fn build(state: &AppState) -> Result<PublishState, ApiError> {
    let items = state.with_store(|store| store.queue_items())?;
    let usage = quota_usage(state)?;
    let last_error = state
        .with_store(|store| store.meta(META_LAST_ERROR))?
        .filter(|text| !text.is_empty());

    Ok(PublishState {
        running: state.publish_running(),
        jobs: items.iter().map(job_view).collect(),
        quota: QuotaView {
            limit: DAILY_LIMIT,
            used: usage.used,
            remaining: usage.remaining(DAILY_LIMIT),
        },
        video_ready: youtube::video_path().is_file(),
        last_error,
    })
}

/// `GET /api/publish`
pub async fn get_handler(State(state): State<AppState>) -> Result<Json<PublishState>, ApiError> {
    Ok(Json(build(&state)?))
}

/// `POST /api/publish/enqueue`
pub async fn enqueue_handler(
    State(state): State<AppState>,
    Json(request): Json<EnqueueRequest>,
) -> Result<Json<PublishState>, ApiError> {
    if !youtube::video_path().is_file() {
        return Err(ApiError::bad_request("لا يوجد فيديو مُصدَّر؛ نفّذ الرندر أولاً"));
    }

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
    meta.validate(now_secs())
        .map_err(youtube::map_youtube_error)?;

    let tags = serde_json::to_string(&meta.tags).map_err(internal)?;
    let item = NewQueueItem {
        title: meta.title,
        description: meta.description,
        tags,
        privacy: meta.privacy.as_str().to_string(),
        publish_at: meta.publish_at,
        thumbnail: request.thumbnail,
    };
    state.with_store(|store| store.queue_add(&item))?;
    Ok(Json(build(&state)?))
}

/// `POST /api/publish/run` — يبدأ عامل الطابور في الخلفية ويعود فوراً.
pub async fn run_handler(State(state): State<AppState>) -> Result<Json<PublishState>, ApiError> {
    if !state.start_publish() {
        return Err(ApiError::bad_request("الطابور يعمل بالفعل"));
    }

    let worker = state.clone();
    tokio::spawn(async move {
        if let Err(error) = process_queue(&worker).await {
            let message = error.message().to_string();
            let _ = worker.with_store(|store| store.set_meta(META_LAST_ERROR, &message));
        }
        worker.finish_publish();
    });

    Ok(Json(build(&state)?))
}

/// `POST /api/publish/{id}/retry` — يعيد مهمة فاشلة إلى الانتظار.
pub async fn retry_handler(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<PublishState>, ApiError> {
    state.with_store(|store| store.queue_requeue(id))?;
    Ok(Json(build(&state)?))
}

/// `DELETE /api/publish/{id}`
pub async fn delete_handler(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<PublishState>, ApiError> {
    let deleted = state.with_store(|store| store.queue_delete(id))?;
    if !deleted {
        return Err(ApiError::not_found(
            "لا توجد مهمة بهذا المعرّف، أو أنها قيد التنفيذ الآن",
        ));
    }
    Ok(Json(build(&state)?))
}

/// العامل: يرفع المهام بترتيب إضافتها بلا تزامن.
async fn process_queue(state: &AppState) -> Result<(), ApiError> {
    // مهمة عالقة من تشغيل سابق انقطع تعود إلى الانتظار.
    state.with_store(|store| store.queue_reset_running())?;
    state.with_store(|store| store.set_meta(META_LAST_ERROR, ""))?;

    loop {
        let Some(item) = state.with_store(|store| store.queue_next())? else {
            break;
        };
        let meta = meta_from_queue(&item);
        if let Err(error) = meta.validate(now_secs()) {
            state.with_store(|store| store.queue_fail(item.id, &error.to_string()))?;
            continue;
        }

        let cost = queue::publish_cost(item.thumbnail);
        let day = queue::day_of(now_secs());
        let mut usage = quota_usage(state)?;
        if let Err(error) = usage.reserve(day, cost, DAILY_LIMIT) {
            let message = error.to_string();
            state.with_store(|store| store.queue_fail(item.id, &message))?;
            // بقية المهام ستستهلك نفس الحصة الناقصة، فلا فائدة من المتابعة.
            state.with_store(|store| store.set_meta(META_LAST_ERROR, &message))?;
            break;
        }
        save_quota(state, &usage)?;

        let mut attempts = item.attempts;
        loop {
            state.with_store(|store| store.queue_begin(item.id))?;
            attempts += 1;
            match youtube::perform_upload(state, meta.clone(), item.thumbnail).await {
                Ok((video_id, _thumbnail)) => {
                    let url = upload::watch_url(&video_id);
                    state.with_store(|store| store.queue_complete(item.id, &video_id, &url))?;
                    break;
                }
                Err(error) => {
                    let transient = error.is_transient();
                    if transient && queue::should_retry(attempts) {
                        let delay = queue::retry_delay_secs(attempts);
                        tokio::time::sleep(std::time::Duration::from_secs(delay)).await;
                        continue;
                    }
                    state.with_store(|store| store.queue_fail(item.id, error.message()))?;
                    break;
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stored_item() -> QueueItem {
        QueueItem {
            id: 1,
            title: "عارف ليه الشاشة بتلمع?".to_string(),
            description: "شرح سريع".to_string(),
            tags: r#"["تقنية","شاشة"]"#.to_string(),
            privacy: "private".to_string(),
            publish_at: Some("2026-12-02T16:30:00Z".to_string()),
            thumbnail: true,
            status: "pending".to_string(),
            attempts: 0,
            video_id: None,
            url: None,
            error: None,
            created_at: 1_767_225_600,
            updated_at: 1_767_225_600,
        }
    }

    #[test]
    fn privacy_strings_round_trip() {
        for privacy in [Privacy::Private, Privacy::Unlisted, Privacy::Public] {
            assert_eq!(parse_privacy(privacy.as_str()), privacy);
        }
        assert_eq!(parse_privacy("غير معروف"), Privacy::Private);
    }

    #[test]
    fn stored_items_become_upload_metadata() {
        let meta = meta_from_queue(&stored_item());
        assert_eq!(meta.title, "عارف ليه الشاشة بتلمع?");
        assert_eq!(meta.tags, vec!["تقنية".to_string(), "شاشة".to_string()]);
        assert_eq!(meta.privacy, Privacy::Private);
        assert_eq!(meta.publish_at.as_deref(), Some("2026-12-02T16:30:00Z"));
        assert!(meta.validate(1_767_225_600).is_ok());
    }

    #[test]
    fn job_view_exposes_tags_and_status() {
        let view = job_view(&stored_item());
        assert_eq!(view.tags, vec!["تقنية".to_string(), "شاشة".to_string()]);
        assert_eq!(view.status, "pending");
        assert_eq!(view.id, 1);
    }
}
