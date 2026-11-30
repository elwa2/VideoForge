//! الرفع إلى يوتيوب: `videos.insert` القابل للاستئناف، الجدولة، والصورة المصغّرة.
//!
//! الجدولة تعني `status.publishAt` مع `privacyStatus = private`، وهو ما يفرضه
//! يوتيوب نفسه؛ لذلك يُرفض أي طلب مجدول بخصوصية أخرى قبل النداء.

use crate::Error;
use serde::{Deserialize, Serialize};

/// نقطة الرفع القابل للاستئناف.
pub const UPLOAD_URL: &str = "https://www.googleapis.com/upload/youtube/v3/videos";

/// نقطة الصورة المصغّرة.
pub const THUMBNAIL_URL: &str = "https://www.googleapis.com/upload/youtube/v3/thumbnails/set";

/// نقطة بيانات القناة.
pub const CHANNELS_URL: &str = "https://www.googleapis.com/youtube/v3/channels";

/// قالب رابط المشاهدة.
pub const WATCH_URL: &str = "https://www.youtube.com/watch?v=";

/// أقصى طول عنوان مقبول عند يوتيوب.
pub const MAX_TITLE_CHARS: usize = 100;

/// أقصى طول وصف.
pub const MAX_DESCRIPTION_CHARS: usize = 5_000;

/// أقصى مجموع أحرف للوسوم.
pub const MAX_TAGS_CHARS: usize = 500;

/// أقصى عدد وسوم.
pub const MAX_TAGS: usize = 30;

/// تصنيف افتراضي (People & Blogs).
pub const DEFAULT_CATEGORY: &str = "22";

/// خصوصية الفيديو.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Privacy {
    /// خاص (مطلوب للجدولة).
    #[default]
    Private,
    /// غير مُدرج.
    Unlisted,
    /// عام.
    Public,
}

impl Privacy {
    /// القيمة التي يفهمها الـ API.
    pub fn as_str(self) -> &'static str {
        match self {
            Privacy::Private => "private",
            Privacy::Unlisted => "unlisted",
            Privacy::Public => "public",
        }
    }
}

/// بيانات الفيديو كما تُرسل إلى يوتيوب.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoMeta {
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
    /// وقت النشر المجدول `YYYY-MM-DDTHH:MM:SSZ`.
    #[serde(default)]
    pub publish_at: Option<String>,
    /// التصنيف.
    #[serde(default = "default_category")]
    pub category_id: String,
    /// مخصّص للأطفال؟
    #[serde(default)]
    pub made_for_kids: bool,
}

fn default_category() -> String {
    DEFAULT_CATEGORY.to_string()
}

impl VideoMeta {
    /// تقليم الحقول، حذف الوسوم الفارغة والمكرّرة، وتحديد العدد.
    pub fn normalized(mut self) -> Self {
        self.title = self.title.trim().to_string();
        self.description = self.description.trim().to_string();
        self.publish_at = self
            .publish_at
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());

        let mut tags: Vec<String> = Vec::new();
        for tag in self.tags {
            let tag = tag.trim().trim_start_matches('#').to_string();
            if !tag.is_empty() && !tags.contains(&tag) {
                tags.push(tag);
            }
        }
        tags.truncate(MAX_TAGS);
        self.tags = tags;

        if self.category_id.trim().is_empty() {
            self.category_id = DEFAULT_CATEGORY.to_string();
        }
        self
    }

    /// التحقق قبل الرفع.
    pub fn validate(&self, now: i64) -> Result<(), Error> {
        if self.title.trim().is_empty() {
            return Err(Error::InvalidInput("العنوان مطلوب".to_string()));
        }
        if self.title.chars().count() > MAX_TITLE_CHARS {
            return Err(Error::InvalidInput(format!(
                "العنوان أطول من {MAX_TITLE_CHARS} حرفاً"
            )));
        }
        if self.description.chars().count() > MAX_DESCRIPTION_CHARS {
            return Err(Error::InvalidInput(format!(
                "الوصف أطول من {MAX_DESCRIPTION_CHARS} حرفاً"
            )));
        }
        if self.tags.len() > MAX_TAGS {
            return Err(Error::InvalidInput(format!(
                "عدد الوسوم أكبر من {MAX_TAGS}"
            )));
        }
        let tags_chars: usize = self.tags.iter().map(|tag| tag.chars().count() + 1).sum();
        if tags_chars > MAX_TAGS_CHARS {
            return Err(Error::InvalidInput(format!(
                "مجموع الوسوم أطول من {MAX_TAGS_CHARS} حرفاً"
            )));
        }
        if let Some(at) = &self.publish_at {
            if self.privacy != Privacy::Private {
                return Err(Error::InvalidInput(
                    "الفيديو المجدول يجب أن تكون خصوصيته private".to_string(),
                ));
            }
            crate::time::validate_schedule(at, now)?;
        }
        Ok(())
    }

    /// جسم `videos.insert`.
    pub fn insert_body(&self) -> serde_json::Value {
        let mut status = serde_json::json!({
            "privacyStatus": self.privacy.as_str(),
            "selfDeclaredMadeForKids": self.made_for_kids,
        });
        if let Some(at) = &self.publish_at {
            status["publishAt"] = serde_json::Value::String(at.clone());
        }

        serde_json::json!({
            "snippet": {
                "title": self.title.clone(),
                "description": self.description.clone(),
                "tags": self.tags.clone(),
                "categoryId": self.category_id.clone(),
            },
            "status": status,
        })
    }
}

/// رسالة الخطأ من جسم رد Google.
pub fn google_message(body: &str) -> String {
    #[derive(Deserialize)]
    struct Wrapper {
        error: Inner,
    }
    #[derive(Deserialize)]
    struct Inner {
        #[serde(default)]
        message: String,
    }

    match serde_json::from_str::<Wrapper>(body) {
        Ok(wrapper) if !wrapper.error.message.trim().is_empty() => wrapper.error.message,
        _ => body.trim().chars().take(200).collect(),
    }
}

async fn api_error(response: reqwest::Response) -> Error {
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    if status == reqwest::StatusCode::UNAUTHORIZED {
        return Error::Unauthorized;
    }
    Error::Api {
        status: status.as_u16(),
        message: google_message(&body),
    }
}

fn http_error(error: reqwest::Error) -> Error {
    Error::Http(format!("تعذّر الوصول إلى يوتيوب: {error}"))
}

#[derive(Deserialize)]
struct VideoId {
    id: String,
}

/// رفع فيديو عبر جلسة قابلة للاستئناف، وإرجاع معرّفه.
pub async fn resumable_upload(
    client: &reqwest::Client,
    access_token: &str,
    meta: &VideoMeta,
    bytes: Vec<u8>,
    content_type: &str,
) -> Result<String, Error> {
    let start = client
        .post(UPLOAD_URL)
        .query(&[("uploadType", "resumable"), ("part", "snippet,status")])
        .bearer_auth(access_token)
        .header("X-Upload-Content-Type", content_type)
        .header("X-Upload-Content-Length", bytes.len().to_string())
        .json(&meta.insert_body())
        .send()
        .await
        .map_err(http_error)?;

    if !start.status().is_success() {
        return Err(api_error(start).await);
    }

    let location = start
        .headers()
        .get(reqwest::header::LOCATION)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string)
        .ok_or_else(|| Error::Api {
            status: start.status().as_u16(),
            message: "لم يُرجع يوتيوب رابط جلسة الرفع".to_string(),
        })?;

    let upload = client
        .put(location)
        .bearer_auth(access_token)
        .header("Content-Type", content_type)
        .header("Content-Length", bytes.len().to_string())
        .body(bytes)
        .send()
        .await
        .map_err(http_error)?;

    if !upload.status().is_success() {
        return Err(api_error(upload).await);
    }

    let body = upload.text().await.map_err(http_error)?;
    let parsed: VideoId = serde_json::from_str(&body).map_err(|error| Error::Api {
        status: 200,
        message: format!("رد الرفع بلا معرّف فيديو: {error}"),
    })?;
    if parsed.id.trim().is_empty() {
        return Err(Error::Api {
            status: 200,
            message: "رد الرفع بمعرّف فارغ".to_string(),
        });
    }
    Ok(parsed.id)
}

/// تعيين صورة مصغّرة لفيديو مرفوع.
pub async fn set_thumbnail(
    client: &reqwest::Client,
    access_token: &str,
    video_id: &str,
    png: Vec<u8>,
) -> Result<(), Error> {
    let response = client
        .post(THUMBNAIL_URL)
        .query(&[("videoId", video_id)])
        .bearer_auth(access_token)
        .header("Content-Type", "image/png")
        .header("Content-Length", png.len().to_string())
        .body(png)
        .send()
        .await
        .map_err(http_error)?;

    if response.status().is_success() {
        return Ok(());
    }
    Err(api_error(response).await)
}

/// عنوان القناة المرتبطة (لعرضه في الواجهة).
pub async fn channel_title(client: &reqwest::Client, access_token: &str) -> Result<String, Error> {
    #[derive(Deserialize)]
    struct Channels {
        #[serde(default)]
        items: Vec<Item>,
    }
    #[derive(Deserialize)]
    struct Item {
        snippet: Snippet,
    }
    #[derive(Deserialize)]
    struct Snippet {
        #[serde(default)]
        title: String,
    }

    let response = client
        .get(CHANNELS_URL)
        .query(&[("part", "snippet"), ("mine", "true")])
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(http_error)?;

    if !response.status().is_success() {
        return Err(api_error(response).await);
    }
    let body = response.text().await.map_err(http_error)?;
    let parsed: Channels = serde_json::from_str(&body)
        .map_err(|error| Error::Http(format!("رد القناة غير مفهوم: {error}")))?;
    Ok(parsed
        .items
        .into_iter()
        .next()
        .map(|item| item.snippet.title)
        .unwrap_or_default())
}

/// رابط مشاهدة الفيديو.
pub fn watch_url(video_id: &str) -> String {
    format!("{WATCH_URL}{video_id}")
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_767_225_600;

    fn meta() -> VideoMeta {
        VideoMeta {
            title: "  عارف ليه الشاشة بتلمع?  ".to_string(),
            description: "شرح سريع".to_string(),
            tags: vec![
                "#تقنية".to_string(),
                "شاشة".to_string(),
                " ".to_string(),
                "شاشة".to_string(),
            ],
            privacy: Privacy::Private,
            publish_at: None,
            category_id: DEFAULT_CATEGORY.to_string(),
            made_for_kids: false,
        }
    }

    #[test]
    fn normalizes_titles_and_tags() {
        let meta = meta().normalized();
        assert_eq!(meta.title, "عارف ليه الشاشة بتلمع?");
        assert_eq!(meta.tags, vec!["تقنية".to_string(), "شاشة".to_string()]);
        assert!(meta.validate(NOW).is_ok());
    }

    #[test]
    fn scheduled_video_requires_private_privacy() {
        let mut scheduled = meta();
        scheduled.publish_at = Some("2026-01-02T18:00:00Z".to_string());
        scheduled.privacy = Privacy::Public;
        assert!(scheduled.validate(NOW).is_err());

        scheduled.privacy = Privacy::Private;
        assert!(scheduled.validate(NOW).is_ok());
    }

    #[test]
    fn rejects_oversized_fields() {
        let mut long_title = meta();
        long_title.title = "ع".repeat(MAX_TITLE_CHARS + 1);
        assert!(long_title.validate(NOW).is_err());

        let mut many_tags = meta();
        many_tags.tags = (0..40).map(|index| format!("وسم{index}")).collect();
        assert!(many_tags.validate(NOW).is_err());
    }

    #[test]
    fn insert_body_carries_status_and_snippet() {
        let mut scheduled = meta().normalized();
        scheduled.publish_at = Some("2026-01-02T18:00:00Z".to_string());
        let body = scheduled.insert_body();

        assert_eq!(body["snippet"]["title"], "عارف ليه الشاشة بتلمع?");
        assert_eq!(body["snippet"]["categoryId"], DEFAULT_CATEGORY);
        assert_eq!(body["snippet"]["tags"][0], "تقنية");
        assert_eq!(body["status"]["privacyStatus"], "private");
        assert_eq!(body["status"]["publishAt"], "2026-01-02T18:00:00Z");
        assert_eq!(body["status"]["selfDeclaredMadeForKids"], false);
    }

    #[test]
    fn reads_google_error_messages() {
        let body = r#"{"error":{"code":403,"message":"quota exceeded"}}"#;
        assert_eq!(google_message(body), "quota exceeded");
        assert_eq!(google_message("plain text"), "plain text");
        assert_eq!(google_message(""), "");
    }

    #[test]
    fn watch_urls_are_built() {
        assert_eq!(
            watch_url("abc123"),
            "https://www.youtube.com/watch?v=abc123"
        );
    }
}
