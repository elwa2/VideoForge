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

/// حفظ (أو تحديث) مفتاح مزوّد.
pub fn set_api_key(provider_id: &str, api_key: &str) -> Result<()> {
    entry(provider_id)?
        .set_password(api_key)
        .map_err(|error| Error::Keyring(error.to_string()))
}

/// قراءة مفتاح مزوّد، أو `None` إن لم يكن محفوظاً.
pub fn api_key(provider_id: &str) -> Result<Option<String>> {
    match entry(provider_id)?.get_password() {
        Ok(key) => Ok(Some(key)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(Error::Keyring(error.to_string())),
    }
}

/// حذف مفتاح مزوّد (لا خطأ إن لم يوجد).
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
