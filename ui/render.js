// شاشة الرندر: التقاط الإطارات من الإطار المعزول، ثم تجميعها بـ ffmpeg.

import { api, renderCaptureUrl, renderThumbnailUrl, renderVideoUrl } from "./api.js";

const FRAME_TIMEOUT_MS = 20000;
const READY_TIMEOUT_MS = 15000;

const el = {
  fps: document.getElementById("r-fps"),
  crf: document.getElementById("r-crf"),
  meta: document.getElementById("r-meta"),
  ffmpeg: document.getElementById("r-ffmpeg"),
  render: document.getElementById("r-render"),
  thumb: document.getElementById("r-thumb"),
  refresh: document.getElementById("r-refresh"),
  progressWrap: document.getElementById("r-progress-wrap"),
  progressFill: document.getElementById("r-progress-fill"),
  progressText: document.getElementById("r-progress-text"),
  note: document.getElementById("r-note"),
  video: document.getElementById("r-video"),
  empty: document.getElementById("r-empty"),
  thumbWrap: document.getElementById("r-thumb-wrap"),
  thumbImg: document.getElementById("r-thumb-img"),
  thumbMeta: document.getElementById("r-thumb-meta"),
  capture: document.getElementById("r-capture"),
};

let state = null;
let busy = false;
let captureLoaded = "";
let preferredFps = null;

const formatBytes = (bytes) => {
  const value = Number(bytes) || 0;
  if (value >= 1024 * 1024) {
    return `${(value / 1024 / 1024).toFixed(2)} MB`;
  }
  return `${Math.max(1, Math.round(value / 1024))} KB`;
};

function note(text, tone = "") {
  el.note.textContent = text;
  el.note.dataset.tone = tone;
}

function updateProgress(done, total) {
  el.progressWrap.hidden = false;
  const percent = total > 0 ? Math.min(100, Math.round((done / total) * 100)) : 0;
  el.progressFill.style.width = `${percent}%`;
  el.progressText.textContent = `إطار ${done} من ${total} — ${percent}%`;
}

function hideProgress() {
  el.progressWrap.hidden = true;
  el.progressFill.style.width = "0%";
}

function setBusy(value) {
  busy = value;
  el.refresh.disabled = value;
  el.fps.disabled = value;
  el.crf.disabled = value;
  applyDisabled();
}

function applyDisabled() {
  const ready = state && state.has_code && state.violations === 0;
  const canRender = ready && state.ffmpeg.available;
  el.render.disabled = busy || !canRender;
  el.thumb.disabled = busy || !ready;
}

function fillFps(options, current) {
  el.fps.replaceChildren();
  for (const fps of options || []) {
    const option = document.createElement("option");
    option.value = String(fps);
    option.textContent = `${fps}`;
    el.fps.append(option);
  }
  const chosen = preferredFps || current || options?.[0] || 30;
  el.fps.value = String(chosen);
  preferredFps = Number(el.fps.value);
}

function apply(next) {
  state = next;
  fillFps(next.fps_options, next.fps);
  el.crf.value = String(next.crf);

  el.meta.textContent =
    `${next.width}×${next.height} • ${next.duration_sec.toFixed(2)}s • ` +
    `${next.frame_count} إطاراً • الصوت: ${next.has_audio ? "جاهز" : "غير موجود"}`;

  if (next.ffmpeg.available) {
    el.ffmpeg.textContent = `ffmpeg: ${next.ffmpeg.version || next.ffmpeg.program}`;
    el.ffmpeg.dataset.tone = "ok";
  } else {
    el.ffmpeg.textContent = next.ffmpeg.hint;
    el.ffmpeg.dataset.tone = "warn";
  }

  if (!next.has_code) {
    el.ffmpeg.dataset.tone = "warn";
    note("ولّد كود المشاهد من شاشة الكود قبل الرندر.", "warn");
  } else if (next.violations > 0) {
    note(`الكود فيه ${next.violations} مخالفة؛ أصلحها قبل الرندر.`, "warn");
  }

  if (next.output) {
    el.video.src = renderVideoUrl();
    el.video.hidden = false;
    el.empty.hidden = true;
  } else {
    el.video.hidden = true;
    el.video.removeAttribute("src");
    el.empty.hidden = false;
  }

  if (next.thumbnail) {
    el.thumbImg.src = renderThumbnailUrl();
    el.thumbWrap.hidden = false;
    el.thumbMeta.textContent =
      `${formatBytes(next.thumbnail.bytes)} • عند ` +
      `${(next.thumbnail_time || 0).toFixed(2)}s`;
  } else {
    el.thumbWrap.hidden = true;
  }

  applyDisabled();
}

async function load() {
  try {
    apply(await api.renderState());
  } catch (error) {
    note(error.message, "error");
  }
}

function waitForReady() {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      cleanup();
      reject(new Error("لم يستجب مستند الالتقاط"));
    }, READY_TIMEOUT_MS);

    function onMessage(event) {
      const data = event.data || {};
      if (data.type === "vf:ready") {
        cleanup();
        resolve();
      }
    }

    function cleanup() {
      clearTimeout(timer);
      window.removeEventListener("message", onMessage);
    }

    window.addEventListener("message", onMessage);
  });
}

async function loadCapture(force) {
  if (!force && captureLoaded === renderCaptureUrl()) {
    return;
  }
  const ready = waitForReady();
  el.capture.src = `${renderCaptureUrl()}?t=${Date.now()}`;
  await ready;
  captureLoaded = renderCaptureUrl();
}

function requestFrame(index, time) {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      cleanup();
      reject(new Error(`انتهت مهلة الإطار ${index}`));
    }, FRAME_TIMEOUT_MS);

    function onMessage(event) {
      const data = event.data || {};
      if (data.type === "vf:frame" && data.index === index) {
        cleanup();
        resolve(data.png);
      }
      if (data.type === "vf:error" && data.index === index) {
        cleanup();
        reject(new Error(data.message || "خطأ داخل الكود المولَّد"));
      }
    }

    function cleanup() {
      clearTimeout(timer);
      window.removeEventListener("message", onMessage);
    }

    window.addEventListener("message", onMessage);
    const target = el.capture.contentWindow;
    if (!target) {
      cleanup();
      reject(new Error("مستند الالتقاط غير جاهز"));
      return;
    }
    target.postMessage({ type: "vf:frame", index, t: time }, "*");
  });
}

async function renderVideo() {
  if (busy) {
    return;
  }
  setBusy(true);
  updateProgress(0, 1);
  try {
    note("جارٍ تجهيز الإطارات…");
    const started = await api.renderStart({
      fps: Number(el.fps.value),
      crf: Number(el.crf.value),
    });
    apply(started);
    if (!started.ffmpeg.available) {
      throw new Error(started.ffmpeg.hint);
    }

    await loadCapture(true);
    const total = started.frame_count;
    for (let index = 0; index < total; index += 1) {
      const png = await requestFrame(index, index / started.fps);
      await api.renderFrame({ index, png });
      updateProgress(index + 1, total);
    }

    note("جارٍ التجميع بـ ffmpeg…");
    const finished = await api.renderFinish();
    apply(finished);
    note(
      finished.output
        ? `تم الرندر ✓ (${formatBytes(finished.output.bytes)})`
        : "انتهى ffmpeg بلا ملف ناتج.",
      finished.output ? "ok" : "warn",
    );
  } catch (error) {
    note(error.message, "error");
  } finally {
    hideProgress();
    setBusy(false);
  }
}

async function renderThumbnail() {
  if (busy) {
    return;
  }
  setBusy(true);
  try {
    const duration = state ? state.duration_sec : 0;
    const time = Math.max(0, Math.min(duration * 0.4, duration - 0.1));
    note("جارٍ التقاط الصورة المصغّرة…");
    await loadCapture(false);
    const png = await requestFrame(0, duration > 0 ? time : 0);
    const next = await api.renderThumbnail({ png, time });
    apply(next);
    note("تم حفظ الصورة المصغّرة ✓", "ok");
  } catch (error) {
    note(error.message, "error");
  } finally {
    setBusy(false);
  }
}

/** تهيئة شاشة الرندر مرة واحدة عند إقلاع التطبيق. */
export function initRender() {
  el.render.addEventListener("click", () => {
    renderVideo();
  });
  el.thumb.addEventListener("click", () => {
    renderThumbnail();
  });
  el.refresh.addEventListener("click", () => {
    if (!busy) {
      load();
    }
  });
  el.fps.addEventListener("change", () => {
    preferredFps = Number(el.fps.value);
  });

  load();
}
