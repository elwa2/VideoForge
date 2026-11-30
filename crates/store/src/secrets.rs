//! مفاتيح المزوّدين في OS keychain (Windows Credential Manager)، وليس في ملف.
//!
//! اسم الخدمة ثابت لكل التطبيق، واسم المستخدم هو معرّف المزوّد نفسه المستخدم في
//! الواجهة، فلا يحتاج أي مفتاح إلى رقم إضافي للحفظ.

use crate::{Error, Result};

/// اسم الخدمة في المخزن (معرّف التطبيق).
pub const SERVICE: &str = "com.videoforge.desktop";

fn entry(provider_id: &str) -> Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, provider_id).map_err(|error| Error::Keyring(error.to_string()))
}

/// حفظ (أو تحديث) مفتاح واحد (للتوافق مع الإصدارات السابقة).
///
/// يُخزَّن كعنصر واحد في القائمة `api_keys`.
pub fn set_api_key(provider_id: &str, api_key: &str) -> Result<()> {
    let trimmed = api_key.trim();
    if trimmed.is_empty() {
        delete_secret(provider_id)
    } else {
        set_api_keys(provider_id, &[trimmed.to_string()])
    }
}

/// قراءة كل مفاتيح مزوّد (قد تكون 0 أو أكثر).
///
/// التخزين: JSON array (`["key1","key2"]`) في إدخال واحد من الـ keychain.
/// للتوافق، إذا وُجدت قيمة قديمة (نص غير JSON) تُعامل كمفتاح واحد.
pub fn api_keys(provider_id: &str) -> Result<Vec<String>> {
    match entry(provider_id)?.get_password() {
        Ok(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return Ok(Vec::new());
            }
            if let Ok(keys) = serde_json::from_str::<Vec<String>>(trimmed) {
                Ok(keys
                    .into_iter()
                    .map(|key| key.trim().to_string())
                    .filter(|key| !key.is_empty())
                    .collect())
            } else {
                Ok(vec![trimmed.to_string()])
            }
        }
        Err(keyring::Error::NoEntry) => Ok(Vec::new()),
        Err(error) => Err(Error::Keyring(error.to_string())),
    }
}

/// قراءة مفتاح مزوّد (الأول) — للتوافق.
pub fn api_key(provider_id: &str) -> Result<Option<String>> {
    Ok(api_keys(provider_id)?.into_iter().next())
}

/// حفظ (أو استبدال) قائمة مفاتيح مزوّد. قائمة فارغة تحذف الإدخال.
pub fn set_api_keys(provider_id: &str, api_keys: &[String]) -> Result<()> {
    let keys: Vec<String> = api_keys
        .iter()
        .map(|key| key.trim().to_string())
        .filter(|key| !key.is_empty())
        .collect();
    if keys.is_empty() {
        return delete_secret(provider_id);
    }
    let json = serde_json::to_string(&keys).map_err(|error| Error::Keyring(error.to_string()))?;
    entry(provider_id)?
        .set_password(&json)
        .map_err(|error| Error::Keyring(error.to_string()))
}

/// إضافة مفاتيح إلى القائمة (بدون تكرار) — للتوافق (يُستخدم من الخادم).
pub fn add_api_keys(provider_id: &str, new_keys: &[String]) -> Result<Vec<String>> {
    let mut existing = api_keys(provider_id)?;
    for key in new_keys {
        let trimmed = key.trim();
        if !trimmed.is_empty() && !existing.iter().any(|item| item == trimmed) {
            existing.push(trimmed.to_string());
        }
    }
    set_api_keys(provider_id, &existing)?;
    Ok(existing)
}

/// حذف جميع مفاتيح مزوّد (لا خطأ إن لم يوجد).
pub fn delete_api_key(provider_id: &str) -> Result<()> {
    delete_secret(provider_id)
}

/// حفظ سرّ باسم حرّ (بيانات ربط يوتيوب مثلاً).
pub fn set_secret(name: &str, value: &str) -> Result<()> {
    entry(name)?
        .set_password(value)
        .map_err(|error| Error::Keyring(error.to_string()))
}

/// قراءة سرّ باسم حرّ، أو `None` إن لم يكن محفوظاً.
pub fn secret(name: &str) -> Result<Option<String>> {
    match entry(name)?.get_password() {
        Ok(value) => Ok(Some(value)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(Error::Keyring(error.to_string())),
    }
}

/// حذف سرّ (لا خطأ إن لم يوجد).
pub fn delete_secret(name: &str) -> Result<()> {
    match entry(name)?.delete_credential() {
        Ok(()) => Ok(()),
        Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(Error::Keyring(error.to_string())),
    }
}
