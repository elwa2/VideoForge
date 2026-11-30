//! خدمة المزوّدين: القائمة، الحفظ، الحذف، جلب الموديلات، واختبار الاتصال.
//!
//! لا يخرج أي مفتاح من هذه الطبقة إلى الواجهة؛ الواجهة تعرف فقط `has_key`.

use crate::{ApiError, AppState};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use videoforge_llm::{http, is_valid_id, ModelInfo, Protocol, ProviderConfig};
use videoforge_store::secrets;

/// ملخص مزوّد للعرض في الواجهة (بدون مفاتيح).
#[derive(Debug, Serialize)]
pub struct ProviderSummary {
    /// معرّف المزوّد.
    pub id: String,
    /// الاسم الظاهر.
    pub display_name: String,
    /// عنوان الـ API.
    pub base_url: String,
    /// البروتوكول.
    pub protocol: Protocol,
    /// الموديلات المعروفة.
    pub models: Vec<ModelInfo>,
    /// هل يوجد مفتاح محفوظ في الـ keychain؟
    pub has_key: bool,
    /// عدد المفاتيح المحفوظة (للتدوير عند نفاد الحصة).
    pub key_count: usize,
}

/// طلب حفظ مزوّد.
#[derive(Debug, Deserialize)]
pub struct SaveProvider {
    /// الاسم الظاهر.
    pub display_name: String,
    /// عنوان الـ API.
    pub base_url: String,
    /// البروتوكول.
    pub protocol: Protocol,
    /// الموديلات (تُحفظ كما هي إن أُرسلت).
    #[serde(default)]
    pub models: Vec<ModelInfo>,
    /// مفتاح جديد (للتوافق): `null` يُبقي القديم، والنص الفارغ يحذفه.
    #[serde(default)]
    pub api_key: Option<String>,
    /// قائمة مفاتيح (استبدال كامل): `null` يُبقي القديم، وقائمة فارغة تحذف كل المفاتيح.
    #[serde(default)]
    pub api_keys: Option<Vec<String>>,
    /// مفاتيح للإضافة (append) إلى القائمة (بدون تكرار).
    #[serde(default)]
    pub add_keys: Option<Vec<String>>,
}

/// طلب جلب الموديلات أو اختبار الاتصال.
///
/// الحقول كلها اختيارية حتى يمكن اختبار مزوّد جديد قبل حفظه.
#[derive(Debug, Default, Deserialize)]
pub struct ProbeRequest {
    /// عنوان بديل (نموذج غير محفوظ).
    #[serde(default)]
    pub base_url: Option<String>,
    /// بروتوكول بديل.
    #[serde(default)]
    pub protocol: Option<Protocol>,
    /// مفتاح يُستخدم لهذا الطلب بدل المفتاح المحفوظ.
    #[serde(default)]
    pub api_key: Option<String>,
    /// قائمة مفاتيح بديلة (استبدال كامل لهذا الطلب فقط).
    #[serde(default)]
    pub api_keys: Option<Vec<String>>,
    /// مفاتيح بديلة للإضافة (append) لهذا الطلب فقط.
    #[serde(default)]
    pub add_keys: Option<Vec<String>>,
}

/// نتيجة اختبار الاتصال.
#[derive(Debug, Serialize)]
pub struct ProbeResult {
    /// نجح الاتصال والمفتاح صالح.
    pub ok: bool,
    /// عدد الموديلات المتاحة.
    pub models: usize,
}

fn validate_id(id: &str) -> Result<(), ApiError> {
    if is_valid_id(id) {
        return Ok(());
    }
    Err(ApiError::bad_request(
        "معرّف المزوّد غير صالح: حروف صغيرة وأرقام و«-» أو «_»، ويبدأ بحرف",
    ))
}

fn normalize_base_url(base_url: &str) -> Result<String, ApiError> {
    let base_url = base_url.trim().trim_end_matches('/');
    if !(base_url.starts_with("http://") || base_url.starts_with("https://")) {
        return Err(ApiError::bad_request(
            "عنوان API يجب أن يبدأ بـ http:// أو https://",
        ));
    }
    if base_url.chars().any(char::is_whitespace) {
        return Err(ApiError::bad_request("عنوان API يحتوي مسافات"));
    }
    Ok(base_url.to_string())
}

fn summary(config: &ProviderConfig) -> ProviderSummary {
    ProviderSummary {
        id: config.id.clone(),
        display_name: config.display_name.clone(),
        base_url: config.base_url.clone(),
        protocol: config.protocol,
        models: config.models.clone(),
        has_key: !secrets::api_keys(&config.id)
            .ok()
            .unwrap_or_default()
            .is_empty(),
        key_count: secrets::api_keys(&config.id).ok().unwrap_or_default().len(),
    }
}

/// عنوان API والمفتاح لمزوّد محفوظ (للصوت والتحليل).
pub(crate) fn resolve_credentials(
    state: &AppState,
    provider_id: &str,
) -> Result<(String, Vec<String>), ApiError> {
    validate_id(provider_id)?;
    let raw = state
        .with_store(|store| store.provider(provider_id))?
        .ok_or_else(|| ApiError::bad_request("المزوّد غير محفوظ"))?;
    let config: ProviderConfig = serde_json::from_str(&raw)
        .map_err(|error| ApiError::internal(format!("إعداد المزوّد تالف: {error}")))?;
    let api_keys =
        secrets::api_keys(provider_id).map_err(|error| ApiError::internal(error.to_string()))?;
    if api_keys.is_empty() {
        return Err(ApiError::bad_request("أضف مفتاح API لهذا المزوّد أولاً"));
    }
    Ok((config.base_url, api_keys))
}

fn load(state: &AppState, id: &str) -> Result<ProviderConfig, ApiError> {
    let raw = state
        .with_store(|store| store.provider(id))?
        .ok_or_else(|| ApiError::not_found("المزوّد غير موجود"))?;
    serde_json::from_str(&raw)
        .map_err(|error| ApiError::internal(format!("إعداد محفوظ تالف: {error}")))
}

/// قائمة المزوّدين المحفوظين.
pub(crate) async fn list_handler(
    State(state): State<AppState>,
) -> Result<Json<Vec<ProviderSummary>>, ApiError> {
    let rows = state.with_store(|store| store.providers())?;
    let mut providers = Vec::with_capacity(rows.len());
    for (_, json) in rows {
        // صف تالف لا يُسقط القائمة كلها.
        if let Ok(config) = serde_json::from_str::<ProviderConfig>(&json) {
            providers.push(summary(&config));
        }
    }
    Ok(Json(providers))
}

/// حفظ (إضافة/تعديل) مزوّد.
pub(crate) async fn save_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<SaveProvider>,
) -> Result<Json<ProviderSummary>, ApiError> {
    validate_id(&id)?;
    let display_name = body.display_name.trim();
    if display_name.is_empty() {
        return Err(ApiError::bad_request("اسم المزوّد مطلوب"));
    }
    let base_url = normalize_base_url(&body.base_url)?;

    let previous = state.with_store(|store| store.provider(&id))?;
    let models = if body.models.is_empty() {
        previous
            .as_deref()
            .and_then(|json| serde_json::from_str::<ProviderConfig>(json).ok())
            .map(|config| config.models)
            .unwrap_or_default()
    } else {
        body.models
    };

    let config = ProviderConfig {
        id: id.clone(),
        display_name: display_name.to_string(),
        base_url,
        protocol: body.protocol,
        models,
    };
    let json = serde_json::to_string(&config)
        .map_err(|error| ApiError::internal(format!("تعذّر تجهيز الإعداد: {error}")))?;
    state.with_store(|store| store.set_provider(&id, &json))?;

    if let Some(keys) = body.api_keys.as_ref() {
        secrets::set_api_keys(&id, keys).map_err(|error| ApiError::internal(error.to_string()))?;
    } else if let Some(new_keys) = body.add_keys.as_ref() {
        secrets::add_api_keys(&id, new_keys)
            .map_err(|error| ApiError::internal(error.to_string()))?;
    } else {
        match body.api_key.as_deref() {
            Some("") => secrets::delete_api_key(&id)
                .map_err(|error| ApiError::internal(error.to_string()))?,
            Some(key) => secrets::set_api_key(&id, key.trim())
                .map_err(|error| ApiError::internal(error.to_string()))?,
            None => {}
        }
    }

    Ok(Json(summary(&config)))
}

/// حذف مزوّد ومفتاحه.
pub(crate) async fn delete_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    validate_id(&id)?;
    state.with_store(|store| store.delete_provider(&id))?;
    // فشل حذف المفتاح لا يمنع حذف الإعداد، لكنه لا يُخفى خطؤه.
    secrets::delete_api_key(&id).map_err(|error| ApiError::internal(error.to_string()))?;
    Ok(StatusCode::NO_CONTENT)
}

/// جلب الموديلات من المزوّد، وحفظها في الإعداد إن كان محفوظاً.
async fn probe(state: &AppState, id: &str, body: ProbeRequest) -> Result<Vec<ModelInfo>, ApiError> {
    validate_id(id)?;
    let stored = load(state, id).ok();

    let base_url = match body.base_url.as_deref().map(str::trim) {
        Some(value) if !value.is_empty() => normalize_base_url(value)?,
        _ => stored
            .as_ref()
            .map(|config| config.base_url.clone())
            .ok_or_else(|| ApiError::bad_request("أدخل عنوان API"))?,
    };
    let protocol = match body.protocol {
        Some(protocol) => protocol,
        None => stored
            .as_ref()
            .map(|config| config.protocol)
            .ok_or_else(|| ApiError::bad_request("اختر البروتوكول"))?,
    };
    let candidate_keys: Vec<String> = match body.api_key.map(|key| key.trim().to_string()) {
        Some(key) if !key.is_empty() => vec![key],
        _ => {
            if let Some(keys) = body.api_keys.as_ref() {
                keys.iter()
                    .map(|key| key.trim().to_string())
                    .filter(|key| !key.is_empty())
                    .collect()
            } else if let Some(keys) = body.add_keys.as_ref() {
                keys.iter()
                    .map(|key| key.trim().to_string())
                    .filter(|key| !key.is_empty())
                    .collect()
            } else {
                secrets::api_keys(id).map_err(|error| ApiError::internal(error.to_string()))?
            }
        }
    };
    let candidate_keys = if candidate_keys.is_empty() {
        secrets::api_keys(id).map_err(|error| ApiError::internal(error.to_string()))?
    } else {
        candidate_keys
    };
    if candidate_keys.is_empty() {
        return Err(ApiError::bad_request("أضف مفتاح API أولاً"));
    }

    let mut models_result = None;
    let mut last_error = None;
    for key in &candidate_keys {
        match http::fetch_models(protocol, &base_url, key).await {
            Ok(models) => {
                models_result = Some(models);
                break;
            }
            Err(error) => last_error = Some(error),
        }
    }
    let models = models_result.ok_or_else(|| {
        ApiError::bad_request(last_error.map(|e| e.to_string()).unwrap_or_default())
    })?;

    if let Some(mut config) = stored {
        config.base_url = base_url;
        config.protocol = protocol;
        config.models = models.clone();
        if let Ok(json) = serde_json::to_string(&config) {
            state.with_store(|store| store.set_provider(id, &json))?;
        }
    }

    Ok(models)
}

/// جلب قائمة الموديلات.
pub(crate) async fn models_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<ProbeRequest>,
) -> Result<Json<Vec<ModelInfo>>, ApiError> {
    Ok(Json(probe(&state, &id, body).await?))
}

/// اختبار الاتصال والمفتاح.
pub(crate) async fn test_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<ProbeRequest>,
) -> Result<Json<ProbeResult>, ApiError> {
    let models = probe(&state, &id, body).await?;
    Ok(Json(ProbeResult {
        ok: true,
        models: models.len(),
    }))
}
