//! التخزين: قاعدة SQLite واحدة للطابور والبروفايلات والسجل، والمفاتيح في
//! OS keychain فقط (لا ملفات نصية).
//!
//! `rusqlite` يعمل بخاصية `bundled`، فيُترجم SQLite بـ gcc على target GNU.

use rusqlite::Connection;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub mod secrets;

/// إصدار مخطط قاعدة البيانات الحالي.
pub const SCHEMA_VERSION: i64 = 8;

/// المخطط الأول: جدول meta.
const SCHEMA_V1: &str = "CREATE TABLE IF NOT EXISTS meta (
         key   TEXT PRIMARY KEY,
         value TEXT NOT NULL
     );";

/// المخطط الثاني: إعدادات المزوّدين كـ JSON (بلا مفاتيح).
const SCHEMA_V2: &str = "CREATE TABLE IF NOT EXISTS providers (
         id         TEXT PRIMARY KEY,
         json       TEXT NOT NULL,
         updated_at INTEGER NOT NULL
     );";

/// المخطط الخامس: أعمدة الصوت والتوقيتات في مسودة الفيديو.
const SCHEMA_V5: &str = "ALTER TABLE video_draft ADD COLUMN audio TEXT;
     ALTER TABLE video_draft ADD COLUMN voice TEXT;
     ALTER TABLE video_draft ADD COLUMN timings TEXT;";

/// المخطط السادس: كود المشاهد المولَّد في مسودة الفيديو.
const SCHEMA_V6: &str = "ALTER TABLE video_draft ADD COLUMN code TEXT;";

/// المخطط الثامن: بروفايلات الصوت المحفوظة (قائمة منسدلة في الهيدر).
const SCHEMA_V8: &str = "CREATE TABLE IF NOT EXISTS voice_presets (
         id         INTEGER PRIMARY KEY AUTOINCREMENT,
         name       TEXT NOT NULL,
         json       TEXT NOT NULL,
         created_at INTEGER NOT NULL,
         updated_at INTEGER NOT NULL
     );";

/// المخطط السابع: طابور النشر (مهمة لكل صف).
const SCHEMA_V7: &str = "CREATE TABLE IF NOT EXISTS publish_queue (
         id          INTEGER PRIMARY KEY AUTOINCREMENT,
         title       TEXT NOT NULL,
         description TEXT NOT NULL DEFAULT '',
         tags        TEXT NOT NULL DEFAULT '[]',
         privacy     TEXT NOT NULL DEFAULT 'private',
         publish_at  TEXT,
         thumbnail   INTEGER NOT NULL DEFAULT 1,
         status      TEXT NOT NULL DEFAULT 'pending',
         attempts    INTEGER NOT NULL DEFAULT 0,
         video_id    TEXT,
         url         TEXT,
         error       TEXT,
         created_at  INTEGER NOT NULL,
         updated_at  INTEGER NOT NULL
     );";

/// المخطط الرابع: مسودة الفيديو الحالية (أفكار + فكرة + نص + storyboard).
const SCHEMA_V4: &str = "CREATE TABLE IF NOT EXISTS video_draft (
         id         INTEGER PRIMARY KEY CHECK (id = 1),
         ideas      TEXT,
         idea       TEXT,
         script     TEXT,
         storyboard TEXT,
         updated_at INTEGER NOT NULL
     );";

/// المخطط الثالث: ملف القناة الوحيد (مدخلات + brief + هوية).
const SCHEMA_V3: &str = "CREATE TABLE IF NOT EXISTS channel_profile (
         id         INTEGER PRIMARY KEY CHECK (id = 1),
         inputs     TEXT,
         brief      TEXT,
         identity   TEXT,
         updated_at INTEGER NOT NULL
     );";

/// أخطاء التخزين برسائل عربية.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// خطأ من SQLite.
    #[error("خطأ في قاعدة البيانات: {0}")]
    Sqlite(#[from] rusqlite::Error),

    /// خطأ في نظام الملفات.
    #[error("تعذّر الوصول إلى مجلد البيانات: {0}")]
    Io(#[from] std::io::Error),

    /// خطأ من مخزن مفاتيح النظام.
    #[error("تعذّر الوصول إلى مخزن مفاتيح النظام: {0}")]
    Keyring(String),
}

/// نتيجة عمليات التخزين.
pub type Result<T> = std::result::Result<T, Error>;

/// مخزن التطبيق.
#[derive(Debug)]
pub struct Store {
    conn: Connection,
}

impl Store {
    /// فتح (أو إنشاء) قاعدة البيانات في المسار المطلوب.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if let Some(parent) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        Self::from_connection(Connection::open(path)?)
    }

    /// قاعدة بيانات في الذاكرة (للاختبارات).
    pub fn open_in_memory() -> Result<Self> {
        Self::from_connection(Connection::open_in_memory()?)
    }

    fn from_connection(conn: Connection) -> Result<Self> {
        // WAL يقلل الكتابة على القرص، وforeign_keys يُبقي العلاقات صحيحة.
        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")?;
        let store = Store { conn };
        store.migrate()?;
        Ok(store)
    }

    /// ترقية المخطط خطوة بخطوة حتى `SCHEMA_VERSION` (idempotent).
    fn migrate(&self) -> Result<()> {
        let current: i64 = self
            .conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if current < 1 {
            self.conn.execute_batch(SCHEMA_V1)?;
        }
        if current < 2 {
            self.conn.execute_batch(SCHEMA_V2)?;
        }
        if current < 3 {
            self.conn.execute_batch(SCHEMA_V3)?;
        }
        if current < 4 {
            self.conn.execute_batch(SCHEMA_V4)?;
        }
        if current < 5 {
            self.conn.execute_batch(SCHEMA_V5)?;
        }
        if current < 6 {
            self.conn.execute_batch(SCHEMA_V6)?;
        }
        if current < 7 {
            self.conn.execute_batch(SCHEMA_V7)?;
        }
        if current < 8 {
            self.conn.execute_batch(SCHEMA_V8)?;
        }
        if current < SCHEMA_VERSION {
            self.conn
                .pragma_update(None, "user_version", SCHEMA_VERSION)?;
        }
        Ok(())
    }

    /// إصدار المخطط الحالي.
    pub fn schema_version(&self) -> Result<i64> {
        Ok(self
            .conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))?)
    }

    /// قراءة قيمة من جدول meta.
    pub fn meta(&self, key: &str) -> Result<Option<String>> {
        let mut statement = self
            .conn
            .prepare_cached("SELECT value FROM meta WHERE key = ?1")?;
        let mut rows = statement.query([key])?;
        match rows.next()? {
            Some(row) => Ok(Some(row.get(0)?)),
            None => Ok(None),
        }
    }

    /// كتابة قيمة في جدول meta.
    pub fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO meta (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [key, value],
        )?;
        Ok(())
    }

    /// كل إعدادات المزوّدين المحفوظة كأزواج (المعرّف، JSON).
    pub fn providers(&self) -> Result<Vec<(String, String)>> {
        let mut statement = self
            .conn
            .prepare_cached("SELECT id, json FROM providers ORDER BY id ASC")?;
        let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        let mut providers = Vec::new();
        for row in rows {
            providers.push(row?);
        }
        Ok(providers)
    }

    /// إعداد مزوّد واحد (JSON)، أو `None` إن لم يكن محفوظاً.
    pub fn provider(&self, id: &str) -> Result<Option<String>> {
        let mut statement = self
            .conn
            .prepare_cached("SELECT json FROM providers WHERE id = ?1")?;
        let mut rows = statement.query([id])?;
        match rows.next()? {
            Some(row) => Ok(Some(row.get(0)?)),
            None => Ok(None),
        }
    }

    /// حفظ إعداد مزوّد (إضافة أو تحديث).
    pub fn set_provider(&self, id: &str, json: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO providers (id, json, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(id) DO UPDATE SET json = excluded.json, updated_at = excluded.updated_at",
            rusqlite::params![id, json, now()],
        )?;
        Ok(())
    }

    /// حذف مزوّد (المفتاح يُحذف من الـ keychain على مستوى الخادم).
    pub fn delete_provider(&self, id: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM providers WHERE id = ?1", [id])?;
        Ok(())
    }

    /// كل بروفايلات الصوت المحفوظة بترتيب الإضافة.
    pub fn voice_presets(&self) -> Result<Vec<VoicePreset>> {
        let mut statement = self
            .conn
            .prepare_cached("SELECT id, name, json FROM voice_presets ORDER BY id ASC")?;
        let rows = statement.query_map([], |row| {
            Ok(VoicePreset {
                id: row.get(0)?,
                name: row.get(1)?,
                json: row.get(2)?,
            })
        })?;
        let mut presets = Vec::new();
        for row in rows {
            presets.push(row?);
        }
        Ok(presets)
    }

    /// بروفايل صوت واحد بالمعرّف، أو `None` إن لم يوجد.
    pub fn voice_preset(&self, id: i64) -> Result<Option<VoicePreset>> {
        let mut statement = self
            .conn
            .prepare_cached("SELECT id, name, json FROM voice_presets WHERE id = ?1")?;
        let mut rows = statement.query([id])?;
        match rows.next()? {
            Some(row) => Ok(Some(VoicePreset {
                id: row.get(0)?,
                name: row.get(1)?,
                json: row.get(2)?,
            })),
            None => Ok(None),
        }
    }

    /// إضافة بروفايل صوت وإرجاع معرّفه.
    pub fn add_voice_preset(&self, name: &str, json: &str) -> Result<i64> {
        let stamp = now();
        self.conn.execute(
            "INSERT INTO voice_presets (name, json, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?3)",
            rusqlite::params![name, json, stamp],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// تحديث اسم بروفايل وإعداداته، وإرجاع هل وُجد.
    pub fn update_voice_preset(&self, id: i64, name: &str, json: &str) -> Result<bool> {
        let affected = self.conn.execute(
            "UPDATE voice_presets SET name = ?2, json = ?3, updated_at = ?4 WHERE id = ?1",
            rusqlite::params![id, name, json, now()],
        )?;
        Ok(affected > 0)
    }

    /// قراءة ملف القناة (فارغ إن لم يُحفظ شيء بعد).
    pub fn channel_profile(&self) -> Result<ChannelProfile> {
        let mut statement = self
            .conn
            .prepare_cached("SELECT inputs, brief, identity FROM channel_profile WHERE id = 1")?;
        let mut rows = statement.query([])?;
        match rows.next()? {
            Some(row) => Ok(ChannelProfile {
                inputs: row.get(0)?,
                brief: row.get(1)?,
                identity: row.get(2)?,
            }),
            None => Ok(ChannelProfile::default()),
        }
    }

    /// حفظ حقل واحد من ملف القناة.
    pub fn save_channel(&self, field: ChannelField, json: &str) -> Result<()> {
        self.upsert_single("channel_profile", field.column(), Some(json))
    }

    /// قراءة مسودة الفيديو الحالية (فارغة إن لم يُحفظ شيء بعد).
    pub fn video_draft(&self) -> Result<VideoDraft> {
        let mut statement = self.conn.prepare_cached(
            "SELECT ideas, idea, script, storyboard, audio, voice, timings, code
             FROM video_draft WHERE id = 1",
        )?;
        let mut rows = statement.query([])?;
        match rows.next()? {
            Some(row) => Ok(VideoDraft {
                ideas: row.get(0)?,
                idea: row.get(1)?,
                script: row.get(2)?,
                storyboard: row.get(3)?,
                audio: row.get(4)?,
                voice: row.get(5)?,
                timings: row.get(6)?,
                code: row.get(7)?,
            }),
            None => Ok(VideoDraft::default()),
        }
    }

    /// حفظ حقل واحد من مسودة الفيديو.
    pub fn save_video(&self, field: VideoField, json: &str) -> Result<()> {
        self.upsert_single("video_draft", field.column(), Some(json))
    }

    /// تفريغ حقل من مسودة الفيديو (مثلاً بعد تغيير الفكرة).
    pub fn clear_video(&self, field: VideoField) -> Result<()> {
        self.upsert_single("video_draft", field.column(), None)
    }

    /// كل مهام طابور النشر بترتيب الإضافة.
    pub fn queue_items(&self) -> Result<Vec<QueueItem>> {
        let mut statement = self.conn.prepare_cached(
            "SELECT id, title, description, tags, privacy, publish_at, thumbnail, status,
                    attempts, video_id, url, error, created_at, updated_at
             FROM publish_queue ORDER BY id ASC",
        )?;
        let rows = statement.query_map([], QueueItem::from_row)?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    /// إضافة مهمة جديدة (بانتظار الدور) وإرجاع معرّفها.
    pub fn queue_add(&self, item: &NewQueueItem) -> Result<i64> {
        let stamp = now();
        self.conn.execute(
            "INSERT INTO publish_queue
                (title, description, tags, privacy, publish_at, thumbnail, status,
                 attempts, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'pending', 0, ?7, ?7)",
            rusqlite::params![
                item.title,
                item.description,
                item.tags,
                item.privacy,
                item.publish_at,
                item.thumbnail,
                stamp
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// أول مهمة بانتظار الدور.
    pub fn queue_next(&self) -> Result<Option<QueueItem>> {
        let mut statement = self.conn.prepare_cached(
            "SELECT id, title, description, tags, privacy, publish_at, thumbnail, status,
                    attempts, video_id, url, error, created_at, updated_at
             FROM publish_queue WHERE status = 'pending' ORDER BY id ASC LIMIT 1",
        )?;
        let mut rows = statement.query([])?;
        match rows.next()? {
            Some(row) => Ok(Some(QueueItem::from_row(row)?)),
            None => Ok(None),
        }
    }

    /// بدء محاولة: المهمة تصبح «قيد التنفيذ» وتزيد المحاولات.
    pub fn queue_begin(&self, id: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE publish_queue
                SET status = 'running', attempts = attempts + 1, error = NULL, updated_at = ?2
              WHERE id = ?1",
            rusqlite::params![id, now()],
        )?;
        Ok(())
    }

    /// إنهاء مهمة بنجاح.
    pub fn queue_complete(&self, id: i64, video_id: &str, url: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE publish_queue
                SET status = 'done', video_id = ?2, url = ?3, error = NULL, updated_at = ?4
              WHERE id = ?1",
            rusqlite::params![id, video_id, url, now()],
        )?;
        Ok(())
    }

    /// وسم المهمة فاشلة مع سبب الفشل.
    pub fn queue_fail(&self, id: i64, error: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE publish_queue SET status = 'failed', error = ?2, updated_at = ?3
              WHERE id = ?1",
            rusqlite::params![id, error, now()],
        )?;
        Ok(())
    }

    /// إعادة مهمة فاشلة إلى الانتظار بمحاولات جديدة.
    pub fn queue_requeue(&self, id: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE publish_queue
                SET status = 'pending', attempts = 0, error = NULL, updated_at = ?2
              WHERE id = ?1 AND status = 'failed'",
            rusqlite::params![id, now()],
        )?;
        Ok(())
    }

    /// حذف مهمة (لا تُحذف مهمة قيد التنفيذ)، وإرجاع هل حُذف شيء.
    pub fn queue_delete(&self, id: i64) -> Result<bool> {
        let affected = self.conn.execute(
            "DELETE FROM publish_queue WHERE id = ?1 AND status != 'running'",
            [id],
        )?;
        Ok(affected > 0)
    }

    /// إرجاع المهام العالقة (من تشغيل سابق انقطع) إلى الانتظار.
    pub fn queue_reset_running(&self) -> Result<usize> {
        let affected = self.conn.execute(
            "UPDATE publish_queue SET status = 'pending', updated_at = ?1
              WHERE status = 'running'",
            [now()],
        )?;
        Ok(affected)
    }

    /// كتابة صف وحيد (id = 1) في جدول، أو تفريغ عموده.
    ///
    /// أسماء الجداول والأعمدة تأتي من enums مغلقة، لا من إدخال المستخدم.
    fn upsert_single(
        &self,
        table: &'static str,
        column: &'static str,
        json: Option<&str>,
    ) -> Result<()> {
        let sql = format!(
            "INSERT INTO {table} (id, {column}, updated_at) VALUES (1, ?1, ?2)
             ON CONFLICT(id) DO UPDATE SET {column} = excluded.{column}, updated_at = excluded.updated_at"
        );
        // `None` يُكتب NULL ويُنسخ إلى الصف الموجود عبر excluded.
        self.conn.execute(&sql, rusqlite::params![json, now()])?;
        Ok(())
    }
}

/// حقول ملف القناة التي تُحفظ كل واحدة على حدة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelField {
    /// مدخلات القناة.
    Inputs,
    /// الـ brief.
    Brief,
    /// الهوية.
    Identity,
}

impl ChannelField {
    /// اسم العمود في الجدول (ثابت، لا يأتي من المستخدم).
    fn column(self) -> &'static str {
        match self {
            ChannelField::Inputs => "inputs",
            ChannelField::Brief => "brief",
            ChannelField::Identity => "identity",
        }
    }
}

/// حقول مسودة الفيديو التي تُحفظ كل واحدة على حدة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoField {
    /// آخر قائمة أفكار مُولَّدة.
    Ideas,
    /// الفكرة المختارة.
    Idea,
    /// النص المنطوق.
    Script,
    /// الـ storyboard.
    Storyboard,
    /// ملف الصوت ومدته.
    Audio,
    /// إعدادات الصوت (المحرّك والموديل والنبرة).
    Voice,
    /// توقيتات الكلمات.
    Timings,
    /// كود المشاهد المولَّد.
    Code,
}

impl VideoField {
    /// اسم العمود في الجدول (ثابت، لا يأتي من المستخدم).
    fn column(self) -> &'static str {
        match self {
            VideoField::Ideas => "ideas",
            VideoField::Idea => "idea",
            VideoField::Script => "script",
            VideoField::Storyboard => "storyboard",
            VideoField::Audio => "audio",
            VideoField::Voice => "voice",
            VideoField::Timings => "timings",
            VideoField::Code => "code",
        }
    }
}

/// مسودة الفيديو الحالية (JSON خام؛ التفسير على طبقة الخادم).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VideoDraft {
    /// الأفكار المُولَّدة.
    pub ideas: Option<String>,
    /// الفكرة المختارة.
    pub idea: Option<String>,
    /// النص.
    pub script: Option<String>,
    /// الـ storyboard.
    pub storyboard: Option<String>,
    /// ملف الصوت ومعلوماته.
    pub audio: Option<String>,
    /// إعدادات الصوت.
    pub voice: Option<String>,
    /// توقيتات الكلمات.
    pub timings: Option<String>,
    /// كود المشاهد المولَّد.
    pub code: Option<String>,
}

/// مهمة في طابور النشر (الوسوم JSON خام؛ التفسير على طبقة الخادم).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueItem {
    /// المعرّف المتزايد.
    pub id: i64,
    /// عنوان الفيديو.
    pub title: String,
    /// الوصف.
    pub description: String,
    /// الوسوم كـ JSON array.
    pub tags: String,
    /// الخصوصية (`private`/`unlisted`/`public`).
    pub privacy: String,
    /// وقت النشر المجدول.
    pub publish_at: Option<String>,
    /// رفع الصورة المصغّرة؟
    pub thumbnail: bool,
    /// الحالة (`pending`/`running`/`done`/`failed`).
    pub status: String,
    /// عدد المحاولات المستهلكة.
    pub attempts: i64,
    /// معرّف الفيديو بعد النجاح.
    pub video_id: Option<String>,
    /// رابط المشاهدة بعد النجاح.
    pub url: Option<String>,
    /// سبب الفشل الأخير.
    pub error: Option<String>,
    /// وقت الإضافة.
    pub created_at: i64,
    /// وقت آخر تغيير.
    pub updated_at: i64,
}

impl QueueItem {
    /// قراءة صف من نتيجة استعلام كاملة الأعمدة.
    fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(QueueItem {
            id: row.get(0)?,
            title: row.get(1)?,
            description: row.get(2)?,
            tags: row.get(3)?,
            privacy: row.get(4)?,
            publish_at: row.get(5)?,
            thumbnail: row.get(6)?,
            status: row.get(7)?,
            attempts: row.get(8)?,
            video_id: row.get(9)?,
            url: row.get(10)?,
            error: row.get(11)?,
            created_at: row.get(12)?,
            updated_at: row.get(13)?,
        })
    }
}

/// بيانات مهمة جديدة في الطابور.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewQueueItem {
    /// عنوان الفيديو.
    pub title: String,
    /// الوصف.
    pub description: String,
    /// الوسوم كـ JSON array.
    pub tags: String,
    /// الخصوصية (`private`/`unlisted`/`public`).
    pub privacy: String,
    /// وقت النشر المجدول.
    pub publish_at: Option<String>,
    /// رفع الصورة المصغّرة؟
    pub thumbnail: bool,
}

/// بروفايل صوت محفوظ (JSON خام؛ التفسير على طبقة الخادم).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoicePreset {
    /// المعرّف المتزايد.
    pub id: i64,
    /// الاسم الظاهر في القائمة المنسدلة.
    pub name: String,
    /// إعدادات الصوت كـ JSON.
    pub json: String,
}

/// صف ملف القناة الوحيد (JSON خام؛ التفسير على طبقة الخادم).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChannelProfile {
    /// مدخلات القناة.
    pub inputs: Option<String>,
    /// الـ brief.
    pub brief: Option<String>,
    /// الهوية.
    pub identity: Option<String>,
}

/// الوقت الحالي بالثواني (لترتيب الإعدادات).
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_to_current_schema() {
        let store = Store::open_in_memory().expect("in-memory db");
        assert_eq!(store.schema_version().expect("version"), SCHEMA_VERSION);
    }

    #[test]
    fn meta_values_round_trip() {
        let store = Store::open_in_memory().expect("in-memory db");
        assert!(store.meta("locale").expect("read").is_none());
        store.set_meta("locale", "ar").expect("write");
        assert_eq!(store.meta("locale").expect("read"), Some("ar".to_string()));
        store.set_meta("locale", "en").expect("update");
        assert_eq!(store.meta("locale").expect("read"), Some("en".to_string()));
    }

    #[test]
    fn providers_round_trip_and_delete() {
        let store = Store::open_in_memory().expect("in-memory db");
        assert!(store.providers().expect("list").is_empty());
        store
            .set_provider("gemini", r#"{"id":"gemini"}"#)
            .expect("add");
        assert_eq!(
            store.provider("gemini").expect("read"),
            Some(r#"{"id":"gemini"}"#.to_string())
        );
        store
            .set_provider("gemini", r#"{"id":"gemini","models":[]}"#)
            .expect("update");
        assert_eq!(store.providers().expect("list").len(), 1);
        store.delete_provider("gemini").expect("delete");
        assert!(store.provider("gemini").expect("read").is_none());
    }

    #[test]
    fn channel_profile_starts_empty_and_saves_per_field() {
        let store = Store::open_in_memory().expect("in-memory db");
        assert_eq!(
            store.channel_profile().expect("read"),
            ChannelProfile::default()
        );

        store
            .save_channel(ChannelField::Inputs, r#"{"channel_name":"قناة"}"#)
            .expect("inputs");
        let profile = store.channel_profile().expect("read");
        assert!(profile.inputs.is_some());
        assert!(profile.brief.is_none());

        store
            .save_channel(ChannelField::Brief, r#"{"summary":"ملخص"}"#)
            .expect("brief");
        store
            .save_channel(ChannelField::Identity, r#"{"display_name":"قناة"}"#)
            .expect("identity");
        let profile = store.channel_profile().expect("read");
        assert!(profile.inputs.is_some());
        assert!(profile.brief.is_some());
        assert!(profile.identity.is_some());
    }

    #[test]
    fn video_draft_saves_and_clears_fields() {
        let store = Store::open_in_memory().expect("in-memory db");
        assert_eq!(store.video_draft().expect("read"), VideoDraft::default());

        store
            .save_video(VideoField::Idea, r#"{"title":"فكرة"}"#)
            .expect("idea");
        store
            .save_video(VideoField::Script, r#"{"title":"نص"}"#)
            .expect("script");
        let draft = store.video_draft().expect("read");
        assert!(draft.idea.is_some());
        assert!(draft.script.is_some());
        assert!(draft.ideas.is_none());

        store.clear_video(VideoField::Script).expect("clear");
        assert!(store.video_draft().expect("read").script.is_none());

        store.save_video(VideoField::Ideas, r#"[]"#).expect("ideas");
        assert!(store.video_draft().expect("read").ideas.is_some());
    }

    fn new_queue_item() -> NewQueueItem {
        NewQueueItem {
            title: "فيديو".to_string(),
            description: String::new(),
            tags: r#"["تقنية"]"#.to_string(),
            privacy: "private".to_string(),
            publish_at: Some("2026-12-02T16:30:00Z".to_string()),
            thumbnail: true,
        }
    }

    #[test]
    fn publish_queue_moves_items_through_states() {
        let store = Store::open_in_memory().expect("in-memory db");
        let first = store.queue_add(&new_queue_item()).expect("add");
        let items = store.queue_items().expect("items");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].status, "pending");
        assert_eq!(items[0].tags, r#"["تقنية"]"#);

        let next = store.queue_next().expect("next").expect("pending item");
        assert_eq!(next.id, first);
        store.queue_begin(first).expect("begin");
        let items = store.queue_items().expect("items");
        assert_eq!(items[0].status, "running");
        assert_eq!(items[0].attempts, 1);
        assert!(store.queue_next().expect("next").is_none());

        store
            .queue_complete(first, "abc", "https://www.youtube.com/watch?v=abc")
            .expect("complete");
        let done = store.queue_items().expect("items")[0].clone();
        assert_eq!(done.status, "done");
        assert_eq!(done.video_id.as_deref(), Some("abc"));

        let second = store.queue_add(&new_queue_item()).expect("add");
        store.queue_begin(second).expect("begin");
        store.queue_fail(second, "حصة غير كافية").expect("fail");
        let failed = store.queue_items().expect("items")[1].clone();
        assert_eq!(failed.status, "failed");
        assert_eq!(failed.error.as_deref(), Some("حصة غير كافية"));

        store.queue_requeue(second).expect("requeue");
        let requeued = store.queue_items().expect("items")[1].clone();
        assert_eq!(requeued.status, "pending");
        assert_eq!(requeued.attempts, 0);
        assert!(requeued.error.is_none());

        assert!(store.queue_delete(second).expect("delete"));
        assert_eq!(store.queue_items().expect("items").len(), 1);
    }

    #[test]
    fn stuck_running_items_are_reset() {
        let store = Store::open_in_memory().expect("in-memory db");
        let id = store.queue_add(&new_queue_item()).expect("add");
        store.queue_begin(id).expect("begin");
        assert_eq!(store.queue_reset_running().expect("reset"), 1);
        assert_eq!(store.queue_items().expect("items")[0].status, "pending");
        assert!(store.queue_delete(id).expect("delete"));
        assert!(!store.queue_delete(id).expect("delete missing"));
    }

    #[test]
    fn voice_presets_are_added_and_updated() {
        let store = Store::open_in_memory().expect("in-memory db");
        assert!(store.voice_presets().expect("list").is_empty());

        let first = store
            .add_voice_preset("إنجليزي", r#"{"engine":"tiny-voca"}"#)
            .expect("add");
        let second = store
            .add_voice_preset("عربي", r#"{"engine":"provider"}"#)
            .expect("add");
        assert_eq!(store.voice_presets().expect("list").len(), 2);

        let preset = store.voice_preset(first).expect("read").expect("exists");
        assert_eq!(preset.name, "إنجليزي");
        assert_eq!(preset.json, r#"{"engine":"tiny-voca"}"#);

        assert!(store
            .update_voice_preset(
                first,
                "إنجليزي جديد",
                r#"{"engine":"tiny-voca","voice":"F2"}"#
            )
            .expect("update"));
        let preset = store.voice_preset(first).expect("read").expect("exists");
        assert_eq!(preset.name, "إنجليزي جديد");
        assert!(!store
            .update_voice_preset(999, "x", "{}")
            .expect("update missing"));
        assert!(store.voice_preset(second).expect("read").is_some());
    }

    #[test]
    fn audio_and_timings_columns_round_trip() {
        let store = Store::open_in_memory().expect("in-memory db");
        store
            .save_video(VideoField::Audio, r#"{"duration_sec":12.5}"#)
            .expect("audio");
        store
            .save_video(VideoField::Timings, "[]")
            .expect("timings");
        let draft = store.video_draft().expect("read");
        assert!(draft.audio.is_some());
        assert_eq!(draft.timings.as_deref(), Some("[]"));
        store
            .save_video(VideoField::Voice, r#"{"engine":"provider"}"#)
            .expect("voice");
        assert!(store.video_draft().expect("read").voice.is_some());
    }
}
