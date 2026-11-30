//! شاشة المحتوى: أفكار الفيديو، النص المنطوق، والـ storyboard.

use crate::{channel, ApiError, AppState};
use axum::{extract::State, Json};
use serde::{Deserialize, Serialize};
use videoforge_channel::ChannelIdentity;
use videoforge_content::{
    ideas_prompt, parse_ideas, parse_script, parse_storyboard, script_prompt, storyboard_prompt,
    Storyboard, VideoIdea, VideoScript, IDEAS_SYSTEM, SCRIPT_SYSTEM, STORYBOARD_SYSTEM,
};
use videoforge_store::VideoField;

/// حالة مسودة الفيديو.
#[derive(Debug, Default, Serialize)]
pub struct VideoState {
    /// آخر أفكار مُولَّدة.
    pub ideas: Option<Vec<VideoIdea>>,
    /// الفكرة المختارة.
    pub idea: Option<VideoIdea>,
    /// النص.
    pub script: Option<VideoScript>,
    /// الـ storyboard.
    pub storyboard: Option<Storyboard>,
}

/// طلب توليد الأفكار.
#[derive(Debug, Default, Deserialize)]
pub struct IdeasRequest {
    /// عدد الأفكار المطلوبة.
    #[serde(default)]
    pub count: Option<usize>,
    /// عناوين يجب تجنّبها.
    #[serde(default)]
    pub avoid: Vec<String>,
}

/// طلب توليد يعتمد على المدة.
#[derive(Debug, Default, Deserialize)]
pub struct DurationRequest {
    /// المدة المستهدفة بالثواني (اختياري).
    #[serde(default)]
    pub target_seconds: Option<u32>,
}

fn bad_request(error: impl std::fmt::Display) -> ApiError {
    ApiError::bad_request(error.to_string())
}

/// قراءة الحالة كاملة من التخزين.
pub(crate) fn load(state: &AppState) -> Result<VideoState, ApiError> {
    let draft = state.with_store(|store| store.video_draft())?;
    Ok(VideoState {
        ideas: draft
            .ideas
            .and_then(|raw| serde_json::from_str::<Vec<VideoIdea>>(&raw).ok()),
        idea: draft
            .idea
            .and_then(|raw| serde_json::from_str::<VideoIdea>(&raw).ok()),
        script: draft
            .script
            .and_then(|raw| serde_json::from_str::<VideoScript>(&raw).ok()),
        storyboard: draft
            .storyboard
            .and_then(|raw| serde_json::from_str::<Storyboard>(&raw).ok()),
    })
}

fn stored_idea(state: &AppState) -> Result<VideoIdea, ApiError> {
    load(state)?
        .idea
        .ok_or_else(|| ApiError::bad_request("اختر فكرة أولاً"))
}

fn stored_script(state: &AppState) -> Result<VideoScript, ApiError> {
    load(state)?
        .script
        .ok_or_else(|| ApiError::bad_request("ولّد النص أولاً"))
}

fn save<T: Serialize>(state: &AppState, field: VideoField, value: &T) -> Result<(), ApiError> {
    let json =
        serde_json::to_string(value).map_err(|error| ApiError::internal(error.to_string()))?;
    state.with_store(|store| store.save_video(field, &json))?;
    Ok(())
}

fn channel_brief(state: &AppState) -> Result<videoforge_channel::ChannelBrief, ApiError> {
    channel::load(state)?
        .brief
        .ok_or_else(|| ApiError::bad_request("أكمل تحليل القناة أولاً من شاشة القناة"))
}

fn channel_identity(state: &AppState) -> Option<ChannelIdentity> {
    channel::load(state)
        .ok()
        .and_then(|channel| channel.identity)
}

/// حالة المسودة الحالية.
pub(crate) async fn get_handler(
    State(state): State<AppState>,
) -> Result<Json<VideoState>, ApiError> {
    Ok(Json(load(&state)?))
}

/// توليد أفكار جديدة للفيديو.
pub(crate) async fn ideas_handler(
    State(state): State<AppState>,
    Json(request): Json<IdeasRequest>,
) -> Result<Json<VideoState>, ApiError> {
    let brief = channel_brief(&state)?;
    let identity = channel_identity(&state);
    let language = channel::load(&state)
        .ok()
        .and_then(|channel| channel.inputs)
        .map(|inputs| inputs.language().to_string())
        .unwrap_or_else(|| "ar".to_string());

    let count = request.count.unwrap_or(4).clamp(1, 6);
    let avoid = request.avoid;
    let prompt = ideas_prompt(&brief, identity.as_ref(), count, &avoid, &language);

    let raw = channel::generate(&state, IDEAS_SYSTEM, prompt, 3000).await?;
    let ideas = parse_ideas(&raw).map_err(bad_request)?;
    save(&state, VideoField::Ideas, &ideas)?;

    Ok(Json(load(&state)?))
}

/// اختيار فكرة (وتفريغ النص والـ storyboard القديمين).
pub(crate) async fn select_idea_handler(
    State(state): State<AppState>,
    Json(idea): Json<VideoIdea>,
) -> Result<Json<VideoState>, ApiError> {
    let idea = idea.normalized();
    idea.validate().map_err(bad_request)?;
    save(&state, VideoField::Idea, &idea)?;
    state.with_store(|store| store.clear_video(VideoField::Script))?;
    state.with_store(|store| store.clear_video(VideoField::Storyboard))?;
    Ok(Json(load(&state)?))
}

/// توليد النص من الفكرة المختارة.
pub(crate) async fn script_handler(
    State(state): State<AppState>,
    Json(request): Json<DurationRequest>,
) -> Result<Json<VideoState>, ApiError> {
    let idea = stored_idea(&state)?;
    let brief = channel_brief(&state)?;
    let identity = channel_identity(&state);
    let language = channel::load(&state)
        .ok()
        .and_then(|channel| channel.inputs)
        .map(|inputs| inputs.language().to_string())
        .unwrap_or_else(|| "ar".to_string());

    let target = request
        .target_seconds
        .unwrap_or(idea.duration_sec)
        .clamp(15, 600);
    let prompt = script_prompt(&idea, &brief, identity.as_ref(), target, &language);

    let raw = channel::generate(&state, SCRIPT_SYSTEM, prompt, 4000).await?;
    let script = parse_script(&raw).map_err(bad_request)?;
    save(&state, VideoField::Script, &script)?;
    // أي نص جديد يُبطل الـ storyboard القديم.
    state.with_store(|store| store.clear_video(VideoField::Storyboard))?;

    Ok(Json(load(&state)?))
}

/// حفظ تعديلات المستخدم على النص.
pub(crate) async fn save_script_handler(
    State(state): State<AppState>,
    Json(script): Json<VideoScript>,
) -> Result<Json<VideoState>, ApiError> {
    let script = script.normalized();
    script.validate().map_err(bad_request)?;
    save(&state, VideoField::Script, &script)?;
    Ok(Json(load(&state)?))
}

/// توليد الـ storyboard من النص.
pub(crate) async fn storyboard_handler(
    State(state): State<AppState>,
    Json(request): Json<DurationRequest>,
) -> Result<Json<VideoState>, ApiError> {
    let script = stored_script(&state)?;
    let identity = channel_identity(&state);
    let language = channel::load(&state)
        .ok()
        .and_then(|channel| channel.inputs)
        .map(|inputs| inputs.language().to_string())
        .unwrap_or_else(|| "ar".to_string());

    let target = request
        .target_seconds
        .unwrap_or_else(|| script.estimated_seconds().round().max(15.0) as u32)
        .clamp(15, 600);
    let prompt = storyboard_prompt(&script, identity.as_ref(), target, &language);

    let raw = channel::generate(&state, STORYBOARD_SYSTEM, prompt, 4000).await?;
    let storyboard = parse_storyboard(&raw).map_err(bad_request)?;
    save(&state, VideoField::Storyboard, &storyboard)?;

    Ok(Json(load(&state)?))
}

/// حفظ تعديلات المستخدم على الـ storyboard.
pub(crate) async fn save_storyboard_handler(
    State(state): State<AppState>,
    Json(storyboard): Json<Storyboard>,
) -> Result<Json<VideoState>, ApiError> {
    let storyboard = storyboard.normalized();
    storyboard.validate().map_err(bad_request)?;
    save(&state, VideoField::Storyboard, &storyboard)?;
    Ok(Json(load(&state)?))
}
