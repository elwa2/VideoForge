// طبقة الاتصال الوحيدة بالمحرّك. تعمل بنفس الشكل في نافذة Tauri ووضع --web.
//
// في نافذة Tauri تُقدَّم الواجهة من tauri:// لذا نحتاج عنوان الخادم المحلي صراحةً،
// أما في وضع المتصفح فالطلب نسبي على نفس الأصل.

const isTauri = typeof window !== "undefined" && Boolean(window.__TAURI__);
const BASE = isTauri ? "http://127.0.0.1:8741" : "";

/** خطأ من المحرّك مع رسالة عربية جاهزة للعرض. */
class ApiError extends Error {
  constructor(message, status) {
    super(message);
    this.name = "ApiError";
    this.status = status;
  }
}

function parseJson(text) {
  try {
    return JSON.parse(text);
  } catch {
    return null;
  }
}

async function request(path, { method = "GET", body } = {}) {
  let response;
  try {
    response = await fetch(`${BASE}${path}`, {
      method,
      headers: body === undefined ? {} : { "Content-Type": "application/json" },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
  } catch {
    throw new ApiError(
      "تعذّر الوصول إلى المحرّك المحلي. تأكد أن التطبيق يعمل ثم أعد المحاولة.",
      0,
    );
  }

  if (response.status === 204) {
    return null;
  }

  const text = await response.text();
  const data = text ? parseJson(text) : null;
  if (!response.ok) {
    const message =
      (data && typeof data.error === "string" && data.error) ||
      `خطأ من المحرّك (HTTP ${response.status})`;
    throw new ApiError(message, response.status);
  }
  return data;
}

/** هل الواجهة تعمل داخل نافذة Tauri؟ */
export const isDesktop = isTauri;

export const api = {
  health: () => request("/api/health"),
  meta: () => request("/api/meta"),

  listProviders: () => request("/api/providers"),
  saveProvider: (id, payload) =>
    request(`/api/providers/${encodeURIComponent(id)}`, { method: "PUT", body: payload }),
  deleteProvider: (id) =>
    request(`/api/providers/${encodeURIComponent(id)}`, { method: "DELETE" }),
  providerModels: (id, payload = {}) =>
    request(`/api/providers/${encodeURIComponent(id)}/models`, { method: "POST", body: payload }),
  testProvider: (id, payload = {}) =>
    request(`/api/providers/${encodeURIComponent(id)}/test`, { method: "POST", body: payload }),

  channel: () => request("/api/channel"),
  saveChannelInputs: (payload) =>
    request("/api/channel/inputs", { method: "PUT", body: payload }),
  analyzeChannel: () => request("/api/channel/analyze", { method: "POST", body: {} }),
  saveBrief: (payload) => request("/api/channel/brief", { method: "PUT", body: payload }),
  generateIdentity: (payload = {}) =>
    request("/api/channel/identity", { method: "POST", body: payload }),
  saveIdentity: (payload) =>
    request("/api/channel/identity", { method: "PUT", body: payload }),
  approveChannel: () => request("/api/channel/approve", { method: "POST", body: {} }),

  video: () => request("/api/video"),
  generateIdeas: (payload) => request("/api/video/ideas", { method: "POST", body: payload }),
  selectIdea: (payload) => request("/api/video/idea", { method: "PUT", body: payload }),
  generateScript: (payload = {}) =>
    request("/api/video/script", { method: "POST", body: payload }),
  saveScript: (payload) => request("/api/video/script", { method: "PUT", body: payload }),
  generateStoryboard: (payload = {}) =>
    request("/api/video/storyboard", { method: "POST", body: payload }),
  saveStoryboard: (payload) =>
    request("/api/video/storyboard", { method: "PUT", body: payload }),

  voice: () => request("/api/voice"),
  saveVoiceProfile: (payload) => request("/api/voice", { method: "PUT", body: payload }),
  voicePresets: () => request("/api/voice/presets"),
  createVoicePreset: (name, profile) =>
    request("/api/voice/presets", { method: "POST", body: { name, profile } }),
  updateVoicePreset: (id, name, profile) =>
    request(`/api/voice/presets/${encodeURIComponent(id)}`, {
      method: "PUT",
      body: { name, profile },
    }),
  applyVoicePreset: (id) =>
    request(`/api/voice/presets/${encodeURIComponent(id)}/apply`, {
      method: "POST",
      body: {},
    }),
  synthesizeVoice: () => request("/api/voice/synthesize", { method: "POST", body: {} }),
  uploadVoice: (payload) => request("/api/voice/upload", { method: "POST", body: payload }),
  rebuildTimings: (payload = {}) =>
    request("/api/voice/timings", { method: "POST", body: payload }),

  code: () => request("/api/code"),
  saveCode: (scene) => request("/api/code", { method: "PUT", body: { scene } }),
  generateCode: () => request("/api/code/generate", { method: "POST", body: {} }),

  renderState: () => request("/api/render"),
  renderStart: (payload = {}) =>
    request("/api/render/start", { method: "POST", body: payload }),
  renderFrame: (payload) => request("/api/render/frame", { method: "POST", body: payload }),
  renderFinish: () => request("/api/render/finish", { method: "POST", body: {} }),
  renderThumbnail: (payload) =>
    request("/api/render/thumbnail", { method: "POST", body: payload }),

  youtube: () => request("/api/youtube"),
  saveYouTubeSettings: (payload) =>
    request("/api/youtube/settings", { method: "POST", body: payload }),
  startYouTubeAuth: () =>
    request("/api/youtube/auth/start", { method: "POST", body: {} }),
  disconnectYouTube: () =>
    request("/api/youtube/disconnect", { method: "POST", body: {} }),
  uploadYouTube: (payload) =>
    request("/api/youtube/upload", { method: "POST", body: payload }),
  openExternal: (url) => request("/api/system/open", { method: "POST", body: { url } }),

  publish: () => request("/api/publish"),
  enqueuePublish: (payload) =>
    request("/api/publish/enqueue", { method: "POST", body: payload }),
  runPublish: () => request("/api/publish/run", { method: "POST", body: {} }),
  retryPublish: (id) =>
    request(`/api/publish/${encodeURIComponent(id)}/retry`, { method: "POST", body: {} }),
  deletePublish: (id) =>
    request(`/api/publish/${encodeURIComponent(id)}`, { method: "DELETE" }),
};

/** رابط ملف الصوت مع تجنّب الكاش بعد كل توليد. */
export const voiceAudioUrl = () => `${BASE}/api/voice/audio?v=${Date.now()}`;

/** رابط مستند المعاينة (يُحمَّل داخل iframe معزول). */
export const codePreviewUrl = () => `${BASE}/api/code/preview?v=${Date.now()}`;

/** مستند التقاط الإطارات (iframe معزول). */
export const renderCaptureUrl = () => `${BASE}/api/render/capture`;

/** الفيديو الناتج. */
export const renderVideoUrl = () => `${BASE}/api/render/video?v=${Date.now()}`;

/** الصورة المصغّرة الناتجة. */
export const renderThumbnailUrl = () => `${BASE}/api/render/thumbnail?v=${Date.now()}`;
