// شاشة النشر: ربط حساب Google عبر OAuth ثم رفع الفيديو وجدولته.

import { api } from "./api.js";

const el = {
  form: document.getElementById("yt-form"),
  clientId: document.getElementById("yt-client-id"),
  clientSecret: document.getElementById("yt-client-secret"),
  save: document.getElementById("yt-save"),
  connect: document.getElementById("yt-connect"),
  disconnect: document.getElementById("yt-disconnect"),
  status: document.getElementById("yt-status"),
  redirect: document.getElementById("yt-redirect"),
  note: document.getElementById("yt-note"),

  uploadForm: document.getElementById("yt-upload-form"),
  title: document.getElementById("yt-title"),
  description: document.getElementById("yt-description"),
  tags: document.getElementById("yt-tags"),
  privacy: document.getElementById("yt-privacy"),
  publishAt: document.getElementById("yt-publish-at"),
  thumbnail: document.getElementById("yt-thumbnail"),
  upload: document.getElementById("yt-upload"),
  result: document.getElementById("yt-result"),
  uploadNote: document.getElementById("yt-upload-note"),

  queueAdd: document.getElementById("pq-add"),
  queueRun: document.getElementById("pq-run"),
  queueRefresh: document.getElementById("pq-refresh"),
  queueNote: document.getElementById("pq-note"),
  quota: document.getElementById("pq-quota"),
  quotaFill: document.getElementById("pq-quota-fill"),
  queueList: document.getElementById("pq-list"),
  queueEmpty: document.getElementById("pq-empty"),
};

const STATUS_LABEL = {
  pending: "بانتظار",
  running: "قيد الرفع",
  done: "تم",
  failed: "فشل",
};

let state = null;
let queueState = null;
let busy = false;
let pollTimer = null;
let queuePoll = null;

function note(node, text, tone = "") {
  node.textContent = text;
  node.dataset.tone = tone;
}

function setBusy(value) {
  busy = value;
  el.save.disabled = value;
  el.connect.disabled = value || !state || !state.client_configured;
  el.disconnect.disabled = value || !state || !state.connected;
  el.upload.disabled = value || !state || !state.connected || !state.video_ready;
  el.queueAdd.disabled = value || !state || !state.connected || !state.video_ready;
  el.queueRefresh.disabled = value;
  el.queueRun.disabled =
    value || !state || !state.connected || !queueState || queueState.running || !hasPending();
}

function hasPending() {
  return Boolean(
    queueState && queueState.jobs.some((job) => job.status === "pending"),
  );
}

function formatDate(seconds) {
  if (!seconds) {
    return "—";
  }
  return new Date(seconds * 1000).toLocaleString("ar-EG", {
    dateStyle: "short",
    timeStyle: "short",
  });
}

function apply(next) {
  state = next;
  el.redirect.textContent = next.redirect_uri;

  if (!next.client_configured) {
    el.status.textContent = "لم تُحفظ إعدادات العميل بعد.";
    el.status.dataset.tone = "warn";
  } else if (next.connected) {
    const channel = next.channel_title ? `«${next.channel_title}»` : "حساب";
    el.status.textContent =
      `${channel} مربوط • صلاحية الرمز حتى ${formatDate(next.expires_at)}`;
    el.status.dataset.tone = "ok";
  } else {
    el.status.textContent = "الإعدادات محفوظة، والحساب غير مربوط.";
    el.status.dataset.tone = "warn";
  }
  if (next.note) {
    note(el.note, next.note, next.client_configured ? "" : "warn");
  }

  el.upload.disabled = !next.connected || !next.video_ready || busy;
  if (!next.video_ready) {
    note(el.uploadNote, "لا يوجد فيديو مُصدَّر؛ نفّذ الرندر أولاً.", "warn");
  }

  if (next.last_upload) {
    el.result.replaceChildren();
    const link = document.createElement("a");
    link.href = next.last_upload.url;
    link.target = "_blank";
    link.rel = "noreferrer";
    link.textContent = next.last_upload.url;
    const label = document.createElement("span");
    label.textContent =
      next.last_upload.publish_at
        ? `آخر رفع مجدول عند ${next.last_upload.publish_at} — `
        : "آخر رفع — ";
    el.result.append(label, link);
  } else {
    el.result.textContent = "";
  }

  setBusy(busy);
}

async function load() {
  try {
    apply(await api.youtube());
  } catch (error) {
    note(el.note, error.message, "error");
  }
}

async function loadDraftTitle() {
  try {
    const video = await api.video();
    if (!el.title.value && video.idea && video.idea.title) {
      el.title.value = video.idea.title;
    }
    if (!el.description.value && video.script && Array.isArray(video.script.sections)) {
      const text = video.script.sections
        .map((section) => section.narration || "")
        .join(" ")
        .trim();
      if (text) {
        el.description.value = text.slice(0, 4900);
      }
    }
  } catch {
    // لا مسودة بعد: لا شيء يُملأ.
  }
}

async function saveSettings(event) {
  event.preventDefault();
  if (busy) {
    return;
  }
  setBusy(true);
  try {
    const next = await api.saveYouTubeSettings({
      client_id: el.clientId.value.trim(),
      client_secret: el.clientSecret.value,
    });
    el.clientSecret.value = "";
    apply(next);
    note(el.note, "تم حفظ إعدادات العميل ✓", "ok");
  } catch (error) {
    note(el.note, error.message, "error");
  } finally {
    setBusy(false);
  }
}

function stopPolling() {
  if (pollTimer) {
    clearInterval(pollTimer);
    pollTimer = null;
  }
}

function pollConnection() {
  stopPolling();
  let attempts = 0;
  pollTimer = setInterval(async () => {
    attempts += 1;
    try {
      const next = await api.youtube();
      apply(next);
      if (next.connected) {
        stopPolling();
        note(el.note, "تم ربط الحساب ✓", "ok");
      }
    } catch {
      // نستمر في المحاولة حتى انتهاء المهلة.
    }
    if (attempts > 40) {
      stopPolling();
      note(el.note, "لم يكتمل الربط. أعد المحاولة من جديد.", "warn");
    }
  }, 3000);
}

async function connect() {
  if (busy) {
    return;
  }
  setBusy(true);
  try {
    const { url } = await api.startYouTubeAuth();
    note(el.note, "أكمل الموافقة في المتصفح ثم عد إلى هنا…");
    try {
      await api.openExternal(url);
    } catch {
      window.open(url, "_blank", "noopener");
    }
    pollConnection();
  } catch (error) {
    note(el.note, error.message, "error");
  } finally {
    setBusy(false);
  }
}

async function disconnect() {
  if (busy) {
    return;
  }
  setBusy(true);
  try {
    apply(await api.disconnectYouTube());
    note(el.note, "تم فصل الحساب.", "warn");
  } catch (error) {
    note(el.note, error.message, "error");
  } finally {
    setBusy(false);
  }
}

/** datetime-local → RFC 3339 بتوقيت UTC. */
function publishAtValue() {
  const raw = el.publishAt.value.trim();
  if (!raw) {
    return null;
  }
  const date = new Date(raw);
  if (Number.isNaN(date.getTime())) {
    return "";
  }
  return date.toISOString().replace(/\.\d{3}Z$/, "Z");
}

/** حقول النموذج بصيغة طلب رفع، أو null إن كانت الجدولة غير صالحة. */
function formPayload() {
  const publishAt = publishAtValue();
  if (publishAt === "") {
    note(el.uploadNote, "وقت الجدولة غير مفهوم.", "error");
    return null;
  }
  if (publishAt && el.privacy.value !== "private") {
    note(el.uploadNote, "الفيديو المجدول يجب أن تكون خصوصيته «خاص».", "warn");
    return null;
  }
  return {
    title: el.title.value.trim(),
    description: el.description.value,
    tags: el.tags.value
      .split(",")
      .map((tag) => tag.trim())
      .filter(Boolean),
    privacy: el.privacy.value,
    publish_at: publishAt,
    thumbnail: el.thumbnail.checked,
  };
}

async function upload(event) {
  event.preventDefault();
  if (busy) {
    return;
  }
  const payload = formPayload();
  if (!payload) {
    return;
  }

  setBusy(true);
  note(el.uploadNote, "جارٍ الرفع إلى يوتيوب…");
  try {
    const result = await api.uploadYouTube(payload);
    note(
      el.uploadNote,
      result.thumbnail_uploaded
        ? "تم الرفع والصورة المصغّرة ✓"
        : "تم الرفع (بلا صورة مصغّرة) ✓",
      "ok",
    );
    await load();
  } catch (error) {
    note(el.uploadNote, error.message, "error");
  } finally {
    setBusy(false);
  }
}

/* ---------- طابور النشر والحصة ---------- */

function queueTime(seconds) {
  if (!seconds) {
    return "—";
  }
  return new Date(seconds * 1000).toLocaleString("ar-EG", {
    dateStyle: "short",
    timeStyle: "short",
  });
}

function queueItem(job) {
  const item = document.createElement("li");
  item.className = "queue-item";

  const status = document.createElement("span");
  status.className = "chip queue-status";
  status.dataset.status = job.status;
  status.textContent = STATUS_LABEL[job.status] || job.status;

  const body = document.createElement("div");
  body.className = "queue-body";

  const title = document.createElement("p");
  title.className = "queue-title";
  title.textContent = job.title;

  const meta = document.createElement("p");
  meta.className = "queue-meta";
  meta.textContent = [
    job.publish_at ? `مجدول: ${job.publish_at}` : "نشر مباشر",
    job.thumbnail ? "مع صورة مصغّرة" : "بلا صورة مصغّرة",
    `المحاولات: ${job.attempts}`,
    queueTime(job.created_at),
  ].join(" • ");
  body.append(title, meta);

  if (job.url) {
    const link = document.createElement("a");
    link.href = job.url;
    link.target = "_blank";
    link.rel = "noreferrer";
    link.className = "queue-link";
    link.textContent = job.url;
    body.append(link);
  }
  if (job.error) {
    const error = document.createElement("p");
    error.className = "queue-error";
    error.textContent = job.error;
    body.append(error);
  }

  const actions = document.createElement("div");
  actions.className = "queue-actions";
  if (job.status === "failed") {
    const retry = document.createElement("button");
    retry.type = "button";
    retry.className = "btn btn-small";
    retry.textContent = "إعادة";
    retry.addEventListener("click", () => retryJob(job.id, retry));
    actions.append(retry);
  }
  if (job.status !== "running") {
    const remove = document.createElement("button");
    remove.type = "button";
    remove.className = "btn btn-small";
    remove.textContent = "حذف";
    remove.addEventListener("click", () => deleteJob(job.id, remove));
    actions.append(remove);
  }

  item.append(status, body, actions);
  return item;
}

function applyQueue(next) {
  queueState = next;
  const { quota, jobs } = next;
  const percent = Math.min(
    100,
    Math.round((quota.used / Math.max(1, quota.limit)) * 100),
  );
  el.quotaFill.style.width = `${percent}%`;
  el.quota.textContent = `المستهلك ${quota.used} من ${quota.limit} — المتبقي ${quota.remaining} (${percent}%)`;

  el.queueList.replaceChildren(...jobs.map(queueItem));
  el.queueEmpty.hidden = jobs.length > 0;
  if (next.last_error) {
    note(el.queueNote, next.last_error, "error");
  }
  setBusy(busy);
}

async function loadQueue() {
  try {
    applyQueue(await api.publish());
  } catch (error) {
    note(el.queueNote, error.message, "error");
  }
}

async function retryJob(id, button) {
  button.disabled = true;
  try {
    applyQueue(await api.retryPublish(id));
    note(el.queueNote, "أُعيدت المهمة إلى الانتظار.", "ok");
  } catch (error) {
    note(el.queueNote, error.message, "error");
    button.disabled = false;
  }
}

async function deleteJob(id, button) {
  button.disabled = true;
  try {
    applyQueue(await api.deletePublish(id));
    note(el.queueNote, "حُذفت المهمة من الطابور.", "ok");
  } catch (error) {
    note(el.queueNote, error.message, "error");
    button.disabled = false;
  }
}

function pollQueueProgress() {
  if (queuePoll) {
    clearInterval(queuePoll);
  }
  queuePoll = setInterval(async () => {
    try {
      const next = await api.publish();
      applyQueue(next);
      if (!next.running) {
        clearInterval(queuePoll);
        queuePoll = null;
        const failed = next.jobs.filter((job) => job.status === "failed").length;
        note(
          el.queueNote,
          failed > 0 ? `توقف الطابور — ${failed} مهمة فاشلة.` : "انتهى الطابور ✓",
          failed > 0 ? "warn" : "ok",
        );
      }
    } catch (error) {
      clearInterval(queuePoll);
      queuePoll = null;
      note(el.queueNote, error.message, "error");
    }
  }, 2000);
}

async function enqueue() {
  if (busy) {
    return;
  }
  const payload = formPayload();
  if (!payload) {
    return;
  }
  setBusy(true);
  try {
    applyQueue(await api.enqueuePublish(payload));
    note(el.queueNote, "أُضيفت المهمة إلى الطابور ✓", "ok");
  } catch (error) {
    note(el.queueNote, error.message, "error");
  } finally {
    setBusy(false);
  }
}

async function runQueue() {
  if (busy) {
    return;
  }
  setBusy(true);
  try {
    applyQueue(await api.runPublish());
    note(el.queueNote, "جارٍ تنفيذ الطابور بالتسلسل…");
    pollQueueProgress();
  } catch (error) {
    note(el.queueNote, error.message, "error");
  } finally {
    setBusy(false);
  }
}

/** تهيئة شاشة النشر مرة واحدة عند إقلاع التطبيق. */
export function initYouTube() {
  el.form.addEventListener("submit", saveSettings);
  el.connect.addEventListener("click", connect);
  el.disconnect.addEventListener("click", disconnect);
  el.uploadForm.addEventListener("submit", upload);
  el.queueAdd.addEventListener("click", enqueue);
  el.queueRun.addEventListener("click", runQueue);
  el.queueRefresh.addEventListener("click", loadQueue);
  el.privacy.addEventListener("change", () => {
    if (el.privacy.value !== "private" && el.publishAt.value) {
      el.publishAt.value = "";
      note(el.uploadNote, "أُفرغت الجدولة لأنها تتطلب خصوصية «خاص».", "warn");
    }
  });

  load();
  loadQueue();
  loadDraftTitle();
}
