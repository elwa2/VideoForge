//! أوامر التحديث التلقائي: غلاف رفيع حول `tauri-plugin-updater`، بلا أي منطق إنتاج.
//!
//! الحزمة تُبنى وتُوقّع بمفتاح خاص في GitHub Actions (سرّ
//! `TAURI_SIGNING_PRIVATE_KEY`)، والمفتاح العام في `tauri.conf.json` يرفض أي
//! حزمة غير موقّعة قبل التثبيت.

use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_updater::UpdaterExt;

/// حالة التحديث كما تعرضها الواجهة.
#[derive(Debug, Serialize)]
pub struct UpdateStatus {
    /// النسخة المشغّلة الآن.
    pub current_version: String,
    /// هل يوجد إصدار أحدث؟
    pub available: bool,
    /// رقم الإصدار الأحدث.
    pub version: Option<String>,
    /// ملاحظات الإصدار (من جسم الـ Release).
    pub notes: Option<String>,
    /// تاريخ نشر الإصدار.
    pub date: Option<String>,
}

/// رسالة عربية موحّدة لأخطاء التحديث.
fn message(error: impl std::fmt::Display) -> String {
    format!("تعذّر التحقق من التحديث: {error}")
}

/// `app_update_version` — النسخة الحالية من التطبيق.
#[tauri::command]
pub fn app_update_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

/// `app_update_check` — يقرأ `latest.json` من صفحة الإصدارات ويقارن النسخة.
#[tauri::command]
pub async fn app_update_check(app: AppHandle) -> Result<UpdateStatus, String> {
    let current_version = app.package_info().version.to_string();
    let update = app
        .updater()
        .map_err(message)?
        .check()
        .await
        .map_err(message)?;

    Ok(match update {
        Some(update) => UpdateStatus {
            current_version,
            available: true,
            version: Some(update.version.clone()),
            notes: update.body.clone(),
            date: update.date.map(|date| date.to_string()),
        },
        None => UpdateStatus {
            current_version,
            available: false,
            version: None,
            notes: None,
            date: None,
        },
    })
}

/// `app_update_install` — ينزّل الحزمة، يتحقق من توقيعها، ثم يثبّتها.
///
/// على Windows يخرج التطبيق بعد تشغيل المثبّت، ثم يفتح على النسخة الجديدة.
#[tauri::command]
pub async fn app_update_install(app: AppHandle) -> Result<(), String> {
    let update = app
        .updater()
        .map_err(message)?
        .check()
        .await
        .map_err(message)?;

    if let Some(update) = update {
        update
            .download_and_install(|_chunk, _total| {}, || {})
            .await
            .map_err(|error| format!("تعذّر تثبيت التحديث: {error}"))?;
        app.restart();
    }
    Ok(())
}
