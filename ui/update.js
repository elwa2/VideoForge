// شاشة التحديثات: تتحقق من صفحة إصدارات GitHub وتثبّت الحزمة الموقّعة.
// في وضع المتصفح لا يوجد مُثبِّت، فتُعرض الحالة للتوضيح فقط.

import { api, isDesktop } from "./api.js";

const el = {
  badge: document.getElementById("update-badge"),
  version: document.getElementById("up-version"),
  status: document.getElementById("up-status"),
  check: document.getElementById("up-check"),
  install: document.getElementById("up-install"),
  note: document.getElementById("up-note"),
  notes: document.getElementById("up-notes"),
  notesEmpty: document.getElementById("up-notes-empty"),
};

const invoke =
  isDesktop && window.__TAURI__ && window.__TAURI__.core
    ? window.__TAURI__.core.invoke
    : null;

let pending = null;
let busy = false;

function note(text, tone = "") {
  el.note.textContent = text;
  el.note.dataset.tone = tone;
}

function setBusy(value) {
  busy = value;
  el.check.disabled = value || !invoke;
  el.install.disabled = value;
}

function paintVersion(version) {
  el.version.textContent = `النسخة الحالية: ${version || "—"}`;
}

function renderNotes(notes) {
  el.notes.replaceChildren();
  const text = (notes || "").trim();
  el.notesEmpty.hidden = Boolean(text);
  if (!text) {
    return;
  }
  const body = document.createElement("pre");
  body.className = "update-body";
  body.textContent = text;
  el.notes.append(body);
}

function reason(error) {
  if (error && typeof error.message === "string" && error.message) {
    return error.message;
  }
  return String(error);
}

async function check(auto = false) {
  if (!invoke || busy) {
    return;
  }
  setBusy(true);
  if (!auto) {
    note("جارٍ التحقق من التحديث…");
  }
  try {
    const status = await invoke("app_update_check");
    paintVersion(status.current_version);
    pending = status.available ? status : null;
    el.badge.hidden = !status.available;
    el.install.hidden = !status.available;

    if (status.available) {
      const date = status.date ? ` — ${status.date}` : "";
      el.status.textContent = `تحديث متاح: v${status.version}${date}`;
      note("تحديث جديد جاهز. يُتحقق من التوقيع قبل التثبيت ثم يُعاد تشغيل التطبيق.", "ok");
      renderNotes(status.notes);
    } else {
      el.status.textContent = "أنت على أحدث نسخة.";
      if (!auto) {
        note("لا يوجد تحديث أحدث.", "ok");
      }
      renderNotes("");
    }
  } catch (error) {
    el.status.textContent = "تعذّر التحقق من التحديث.";
    note(
      auto ? `تعذّر التحقق الآن: ${reason(error)}` : reason(error),
      auto ? "warn" : "error",
    );
  } finally {
    setBusy(false);
  }
}

async function install() {
  if (!invoke || busy || !pending) {
    return;
  }
  setBusy(true);
  el.install.hidden = true;
  note("جارٍ تنزيل التحديث وتثبيته… سيُغلق التطبيق ثم يُفتح على النسخة الجديدة.", "warn");
  try {
    await invoke("app_update_install");
    note("اكتمل التثبيت. أعد تشغيل التطبيق إن لم يُفتح تلقائياً.", "ok");
  } catch (error) {
    note(reason(error), "error");
    el.install.hidden = false;
  } finally {
    setBusy(false);
  }
}

function showVersion() {
  api
    .health()
    .then((health) => paintVersion(health.version))
    .catch(() => paintVersion("—"));
}

/** تهيئة شاشة التحديثات مرة واحدة عند إقلاع التطبيق. */
export function initUpdate() {
  if (!isDesktop || !invoke) {
    el.check.disabled = true;
    el.status.textContent = "التحديث التلقائي يعمل في نسخة سطح المكتب فقط.";
    note(
      "وضع المتصفح لا يملك مُثبِّتاً؛ بعد إصدار نسخة جديدة شغّل الملف التنفيذي الجديد يدوياً.",
    );
    renderNotes("");
    showVersion();
    return;
  }

  el.check.addEventListener("click", () => check(false));
  el.install.addEventListener("click", install);
  showVersion();
  window.setTimeout(() => check(true), 1200);
}
