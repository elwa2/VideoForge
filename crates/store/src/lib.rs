//! التخزين: قاعدة SQLite واحدة للطابور والبروفايلات والسجل، والمفاتيح في
//! OS keychain فقط (لا ملفات نصية).
//!
//! `rusqlite` يعمل بخاصية `bundled`، فيُترجم SQLite بـ gcc على target GNU.

use rusqlite::Connection;
use std::path::Path;

/// إصدار مخطط قاعدة البيانات الحالي.
pub const SCHEMA_VERSION: i64 = 1;

/// أخطاء التخزين برسائل عربية.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// خطأ من SQLite.
    #[error("خطأ في قاعدة البيانات: {0}")]
    Sqlite(#[from] rusqlite::Error),

    /// خطأ في نظام الملفات.
    #[error("تعذّر الوصول إلى مجلد البيانات: {0}")]
    Io(#[from] std::io::Error),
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

    /// ترقية المخطط إلى `SCHEMA_VERSION` (idempotent).
    fn migrate(&self) -> Result<()> {
        let current: i64 = self
            .conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if current < SCHEMA_VERSION {
            self.conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS meta (
                     key   TEXT PRIMARY KEY,
                     value TEXT NOT NULL
                 );",
            )?;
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
}
