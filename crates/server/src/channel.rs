//! شاشة القناة: المدخلات، تحليل القناة (brief)، الهوية، والاعتماد النهائي.

use crate::{ApiError, AppState};
use axum::{extract::State, Json};
use serde::{Deserialize, Serialize};
use videoforge_channel::{
    brief_prompt, identity_prompt, parse_brief, parse_identity, ChannelBrief, ChannelIdentity,
    ChannelInputs, BRIEF_SYSTEM, IDENTITY_SYSTEM,
};
use videoforge_llm::{chat, is_valid_id, ProviderConfig};
use videoforge_store::{secrets, ChannelField};

/// مفتاح meta الذي يسجّل اعتماد الهوية.
const APPROVAL_KEY: &str = "channel_identity_approved";

/// حالة القناة كما تعرضها الواجهة.
#[derive(Debug, Default, Serialize)]
pub struct ChannelState {
    /// مدخلات القناة.
    pub inputs: Option<ChannelInputs>,
    /// الـ brief المعتمد أو المسودة.
    pub brief: Option<ChannelBrief>,
    /// الهوية.
    pub identity: Option<ChannelIdentity>,
    /// هل اعتمد المستخدم الهوية؟
    pub approved: bool,
}

/// طلب توليد الهوية (يمكن تعديل النبرة قبل التوليد).
#[derive(Debug, Default, Deserialize)]
pub struct IdentityRequest {
    /// ملاحظات إضافية تُضاف إلى رسالة المستخدم.
    #[serde(default)]
    pub notes: String,
}

fn internal(error: impl std::fmt::Display) -> ApiError {
    ApiError::internal(error.to_string())
}

fn bad_request(error: impl std::fmt::Display) -> ApiError {
    ApiError::bad_request(error.to_string())
}

/// قراءة حالة القناة كاملة من التخزين.
pub(crate) fn load(state: &AppState) -> Result<ChannelState, ApiError> {
    let profile = state.with_store(|store| store.channel_profile())?;
    let approved = state
        .with_store(|store| store.meta(APPROVAL_KEY))?
        .as_deref()
        == Some("1");

    Ok(ChannelState {
        inputs: profile
            .inputs
            .and_then(|raw| serde_json::from_str::<ChannelInputs>(&raw).ok()),
        brief: profile
            .brief
            .and_then(|raw| serde_json::from_str::<ChannelBrief>(&raw).ok()),
        identity: profile
            .identity
            .and_then(|raw| serde_json::from_str::<ChannelIdentity>(&raw).ok()),
        approved,
    })
}

pub(crate) fn stored_inputs(state: &AppState) -> Result<ChannelInputs, ApiError> {
    load(state)?
        .inputs
        .ok_or_else(|| ApiError::bad_request("احفظ بيانات القناة أولاً"))
}

fn stored_brief(state: &AppState) -> Result<ChannelBrief, ApiError> {
    load(state)?
        .brief
        .ok_or_else(|| ApiError::bad_request("ولّد الـ brief أولاً"))
}

fn save_json<T: Serialize>(
    state: &AppState,
    field: ChannelField,
    value: &T,
) -> Result<(), ApiError> {
    let json = serde_json::to_string(value).map_err(internal)?;
    state.with_store(|store| store.save_channel(field, &json))?;
    Ok(())
}

fn set_approved(state: &AppState, approved: bool) -> Result<(), ApiError> {
    let value = if approved { "1" } else { "0" };
    state.with_store(|store| store.set_meta(APPROVAL_KEY, value))?;
    Ok(())
}

/// مزوّد جاهز للتنفيذ: بروتوكوله وعنوانه ومفتاحه والموديل.
struct Resolved {
    protocol: videoforge_llm::Protocol,
    base_url: String,
    api_keys: Vec<String>,
    model: String,
}

fn resolve(state: &AppState, inputs: &ChannelInputs) -> Result<Resolved, ApiError> {
    let provider_id = inputs
        .provider_id
        .as_deref()
        .ok_or_else(|| ApiError::bad_request("اختر مزوّد النموذج في بيانات القناة"))?;
    if !is_valid_id(provider_id) {
        return Err(ApiError::bad_request("معرّف المزوّد غير صالح"));
    }

    let model = inputs
        .model
        .as_deref()
        .map(str::trim)
        .filter(|model| !model.is_empty())
        .ok_or_else(|| ApiError::bad_request("اختر الموديل في بيانات القناة"))?;

    let raw = state
        .with_store(|store| store.provider(provider_id))?
        .ok_or_else(|| ApiError::bad_request("المزوّد غير محفوظ"))?;
    let config: ProviderConfig = serde_json::from_str(&raw)
        .map_err(|error| ApiError::internal(format!("إعداد المزوّد تالف: {error}")))?;

    let api_keys = secrets::api_keys(provider_id)
        .map_err(internal)?
        .into_iter()
        .filter(|key| !key.is_empty())
        .collect::<Vec<_>>();
    if api_keys.is_empty() {
        return Err(ApiError::bad_request("أضف مفتاح API لهذا المزوّد أولاً"));
    }

    Ok(Resolved {
        protocol: config.protocol,
        base_url: config.base_url,
        api_keys,
        model: model.to_string(),
    })
}

/// توليد نص بالمزوّد/الموديل المحفوظين في إعدادات القناة.
///
/// تُستخدم من شاشة القناة وشاشة المحتوى معاً، فلا يوجد مكانان لتكوين المزوّد.
pub(crate) async fn generate(
    state: &AppState,
    system: &str,
    user: String,
    max_tokens: u32,
) -> Result<String, ApiError> {
    let inputs = stored_inputs(state)?;
    let resolved = resolve(state, &inputs)?;
    let request = chat::ChatRequest {
        model: resolved.model,
        system: system.to_string(),
        user,
        max_tokens,
        temperature: 0.4,
    };

    // تدوير المفاتيح: عند نفاد حصة أو رفض مفتاح، جرّب التالي حتى ينجح أو
    // تُستنفد كل المفاتيح (لا توقف العمل).
    let mut last_error = None;
    for key in &resolved.api_keys {
        match chat::complete(resolved.protocol, &resolved.base_url, key, &request).await {
            Ok(text) => return Ok(text),
            Err(error) => last_error = Some(error),
        }
    }
    Err(bad_request(
        last_error
            .map(|error| error.to_string())
            .unwrap_or_else(|| "لا يوجد مفتاح API متاح".to_string()),
    ))
}

/// حالة القناة الحالية.
pub(crate) async fn get_handler(
    State(state): State<AppState>,
) -> Result<Json<ChannelState>, ApiError> {
    Ok(Json(load(&state)?))
}

/// حفظ مدخلات القناة.
pub(crate) async fn save_inputs_handler(
    State(state): State<AppState>,
    Json(inputs): Json<ChannelInputs>,
) -> Result<Json<ChannelState>, ApiError> {
    let inputs = inputs.normalized();
    inputs.validate().map_err(bad_request)?;
    save_json(&state, ChannelField::Inputs, &inputs)?;
    Ok(Json(load(&state)?))
}

/// تحليل القناة وتوليد الـ brief.
pub(crate) async fn analyze_handler(
    State(state): State<AppState>,
) -> Result<Json<ChannelBrief>, ApiError> {
    let inputs = stored_inputs(&state)?;
    inputs.validate().map_err(bad_request)?;

    let raw = generate(&state, BRIEF_SYSTEM, brief_prompt(&inputs), 3000).await?;
    let brief = parse_brief(&raw).map_err(bad_request)?;
    save_json(&state, ChannelField::Brief, &brief)?;
    // أي brief جديد يُبطل الاعتماد السابق.
    set_approved(&state, false)?;

    Ok(Json(brief))
}

/// حفظ تعديلات المستخدم على الـ brief.
pub(crate) async fn save_brief_handler(
    State(state): State<AppState>,
    Json(brief): Json<ChannelBrief>,
) -> Result<Json<ChannelBrief>, ApiError> {
    let brief = brief.normalized();
    brief.validate().map_err(bad_request)?;
    save_json(&state, ChannelField::Brief, &brief)?;
    set_approved(&state, false)?;
    Ok(Json(brief))
}

/// توليد الهوية من الـ brief.
pub(crate) async fn identity_handler(
    State(state): State<AppState>,
    Json(request): Json<IdentityRequest>,
) -> Result<Json<ChannelIdentity>, ApiError> {
    let brief = stored_brief(&state)?;
    let inputs = stored_inputs(&state)?;

    let mut user = identity_prompt(&brief, inputs.language());
    let notes = request.notes.trim();
    if !notes.is_empty() {
        user.push_str(&format!("\nملاحظات إضافية من صاحب القناة: {notes}\n"));
    }

    let raw = generate(&state, IDENTITY_SYSTEM, user, 2500).await?;
    let identity = parse_identity(&raw).map_err(bad_request)?;
    save_json(&state, ChannelField::Identity, &identity)?;
    set_approved(&state, false)?;

    Ok(Json(identity))
}

/// حفظ تعديلات المستخدم على الهوية (تمر بنفس فحص التباين).
pub(crate) async fn save_identity_handler(
    State(state): State<AppState>,
    Json(identity): Json<ChannelIdentity>,
) -> Result<Json<ChannelIdentity>, ApiError> {
    let identity = identity.normalized();
    identity.validate().map_err(bad_request)?;
    save_json(&state, ChannelField::Identity, &identity)?;
    set_approved(&state, false)?;
    Ok(Json(identity))
}

/// اعتماد الهوية (المراجعة النهائية قبل خط الإنتاج).
pub(crate) async fn approve_handler(
    State(state): State<AppState>,
) -> Result<Json<ChannelState>, ApiError> {
    let current = load(&state)?;
    current
        .identity
        .as_ref()
        .ok_or_else(|| ApiError::bad_request("ولّد الهوية أولاً"))?;
    current
        .brief
        .as_ref()
        .ok_or_else(|| ApiError::bad_request("ولّد الـ brief أولاً"))?;
    set_approved(&state, true)?;
    Ok(Json(load(&state)?))
}
