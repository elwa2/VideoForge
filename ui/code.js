// شاشة الكود: توليد كود المشاهد وتحريره وفحصه ومعاينته في إطار معزول.

import { api, codePreviewUrl } from "./api.js";

const el = {
  generate: document.getElementById("v-code-generate"),
  save: document.getElementById("v-code-save"),
  editor: document.getElementById("v-code-editor"),
  note: document.getElementById("code-note"),
  report: document.getElementById("code-report"),
  reportList: document.getElementById("code-report-list"),
  stats: document.getElementById("code-stats"),
  preview: document.getElementById("v-code-preview"),
};

let busy = false;
let loadedPreview = "";

function note(text, tone = "") {
  el.note.textContent = text;
  el.note.dataset.tone = tone;
}

function setBusy(value) {
  busy = value;
  el.generate.disabled = value;
  el.save.disabled = value || !el.editor.value.trim();
}

function clearPreview() {
  loadedPreview = "";
  el.preview.removeAttribute("src");
  el.preview.src = "about:blank";
}

function showPreview() {
  const url = codePreviewUrl();
  if (url === loadedPreview) {
    return;
  }
  loadedPreview = url;
  el.preview.src = url;
}

function renderReport(violations) {
  const list = violations || [];
  el.report.hidden = list.length === 0;
  el.reportList.replaceChildren();

  for (const violation of list) {
    const item = document.createElement("li");
    item.textContent = violation.message;
    el.reportList.append(item);
  }
}

function renderStats(scene) {
  const lines = scene.trim() ? scene.split("\n").length : 0;
  el.stats.textContent = lines
    ? `${lines} سطر • ${scene.length} حرف • ${scene.includes("renderFrame") ? "العقد مكتمل" : "بلا renderFrame"}`
    : "لا كود بعد.";
}

function applyState(state) {
  const scene = state.scene || "";
  el.editor.value = scene;
  renderReport(state.violations);
  renderStats(scene);

  const clean = scene.trim() && state.violations.length === 0;
  el.save.disabled = !scene.trim() || busy;
  if (clean) {
    showPreview();
  } else {
    clearPreview();
  }

  if (!state.has_storyboard) {
    note("ولّد الـ storyboard من شاشة المحتوى قبل توليد الكود.", "warn");
  } else if (!state.has_timings) {
    note("لا توقيتات صوت بعد؛ ستُعرض المشاهد بمدة الـ storyboard وحدها.", "warn");
  }
}

async function load() {
  try {
    applyState(await api.code());
  } catch (error) {
    note(error.message, "error");
  }
}

async function generate() {
  setBusy(true);
  note("جارٍ كتابة كود المشاهد… قد يستغرق دقيقة.");
  try {
    const state = await api.generateCode();
    applyState(state);
    note(
      state.violations.length
        ? `الكود وصل لكن فيه ${state.violations.length} مخالفة — أصلحها ثم احفظ.`
        : "تم توليد الكود ومعاينته ✓",
      state.violations.length ? "warn" : "ok",
    );
  } catch (error) {
    note(error.message, "error");
  } finally {
    setBusy(false);
  }
}

async function save() {
  setBusy(true);
  note("جارٍ الحفظ…");
  try {
    const state = await api.saveCode(el.editor.value);
    applyState(state);
    note(
      state.violations.length
        ? "حُفظ، لكن الفحص الثابت ما زال يرفض الكود."
        : "تم الحفظ وتحديث المعاينة ✓",
      state.violations.length ? "warn" : "ok",
    );
  } catch (error) {
    note(error.message, "error");
  } finally {
    setBusy(false);
  }
}

/** تهيئة شاشة الكود مرة واحدة عند إقلاع التطبيق. */
export function initCode() {
  el.generate.addEventListener("click", () => {
    if (!busy) {
      generate();
    }
  });
  el.save.addEventListener("click", () => {
    if (!busy) {
      save();
    }
  });
  el.editor.addEventListener("input", () => {
    renderStats(el.editor.value);
    el.save.disabled = busy || !el.editor.value.trim();
  });

  load();
}
