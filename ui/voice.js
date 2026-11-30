// شاشة الصوت: إعدادات المحرّك، التوليد أو الرفع، والتوقيتات.

import { api, voiceAudioUrl } from "./api.js";

const el = {
  form: document.getElementById("voice-form"),
  engine: document.getElementById("v-engine"),
  provider: document.getElementById("v-provider"),
  model: document.getElementById("v-model"),
  voice: document.getElementById("v-voice"),
  rate: document.getElementById("v-rate"),
  save: document.getElementById("v-save"),
  settingsNote: document.getElementById("voice-settings-note"),

  generate: document.getElementById("v-generate"),
  upload: document.getElementById("v-upload"),
  rebuild: document.getElementById("v-rebuild"),
  audio: document.getElementById("v-audio"),
  stats: document.getElementById("v-stats"),
  note: document.getElementById("voice-note"),

  timingsWrap: document.getElementById("v-timings-wrap"),
  timings: document.getElementById("v-timings"),
  timingsEmpty: document.getElementById("v-timings-empty"),
};

let providers = [];
let state = null;
let busy = false;

function note(node, text, tone = "") {
  node.textContent = text;
  node.dataset.tone = tone;
}

function setBusy(value) {
  busy = value;
  for (const button of [el.save, el.generate, el.rebuild]) {
    button.disabled = value;
  }
  el.upload.disabled = value;
}

const formatTime = (seconds) => `${(Number(seconds) || 0).toFixed(2)}s`;
const formatBytes = (bytes) => `${((Number(bytes) || 0) / 1024 / 1024).toFixed(2)} MB`;

function fillProviders() {
  const current = el.provider.value;
  el.provider.replaceChildren();

  const placeholder = document.createElement("option");
  placeholder.value = "";
  placeholder.textContent = "— اختر مزوّداً —";
  el.provider.append(placeholder);

  for (const provider of providers) {
    const option = document.createElement("option");
    option.value = provider.id;
    option.textContent = `${provider.display_name} (${provider.id})`;
    el.provider.append(option);
  }

  if (current && providers.some((provider) => provider.id === current)) {
    el.provider.value = current;
  }
}

function fillProfile(profile) {
  el.engine.value = profile.engine || "provider";
  el.provider.value = profile.provider_id || "";
  el.model.value = profile.model || "";
  el.voice.value = profile.voice || "";
  el.rate.value = String(profile.rate ?? 1);
}

function renderAudio(audio) {
  const present = Boolean(audio);
  el.audio.hidden = !present;
  if (present) {
    el.audio.src = voiceAudioUrl();
    el.stats.textContent =
      `المدة ${formatTime(audio.duration_sec)} • ${formatBytes(audio.bytes)} • ` +
      (audio.source === "tts" ? "توليد" : "ملف مرفوع");
  } else {
    el.audio.removeAttribute("src");
    el.stats.textContent = "لا يوجد ملف صوت بعد.";
  }
}

function renderTimings(timings) {
  const list = timings || [];
  el.timingsWrap.hidden = list.length === 0;
  el.timingsEmpty.hidden = list.length > 0;
  el.timings.replaceChildren();

  for (const timing of list) {
    const row = document.createElement("tr");
    if (timing.weak) {
      row.className = "is-weak";
    }

    const cells = [
      String(timing.i + 1),
      timing.w,
      formatTime(timing.s),
      formatTime(timing.e),
    ];
    for (const [index, value] of cells.entries()) {
      const cell = document.createElement("td");
      if (index === 1) {
        cell.dir = "auto";
        cell.className = "timing-word";
      } else {
        cell.className = "timing-num";
      }
      cell.textContent = value;
      row.append(cell);
    }

    const stateCell = document.createElement("td");
    const badge = document.createElement("span");
    badge.className = "badge";
    badge.textContent = timing.weak ? "تقديري" : "مطابق";
    if (timing.weak) {
      badge.dataset.tone = "warn";
    } else {
      badge.dataset.tone = "ok";
    }
    stateCell.append(badge);
    row.append(stateCell);

    el.timings.append(row);
  }
}

function applyState(next) {
  state = next;
  fillProfile(next.profile || {});
  renderAudio(next.audio);
  renderTimings(next.timings);
  // الهيدر يعرض ملخص البروفايل النشط.
  window.dispatchEvent(new CustomEvent("videoforge:voice-changed", { detail: next }));
}

async function loadProviders() {
  try {
    providers = await api.listProviders();
  } catch {
    providers = [];
  }
  fillProviders();
}

async function load() {
  try {
    applyState(await api.voice());
    if (!state.has_script) {
      note(el.note, "لا يوجد نص بعد؛ ولّده من شاشة المحتوى قبل التوليد.", "warn");
    }
  } catch (error) {
    note(el.note, error.message, "error");
  }
}

function profilePayload() {
  return {
    engine: el.engine.value,
    voice: el.voice.value.trim(),
    language: state?.profile?.language || "ar",
    rate: Number.parseFloat(el.rate.value) || 1,
    provider_id: el.provider.value || null,
    model: el.model.value.trim(),
  };
}

async function saveProfile(event) {
  event.preventDefault();
  if (busy) {
    return;
  }
  setBusy(true);
  try {
    applyState(await api.saveVoiceProfile(profilePayload()));
    note(el.settingsNote, "تم حفظ إعدادات الصوت ✓", "ok");
  } catch (error) {
    note(el.settingsNote, error.message, "error");
  } finally {
    setBusy(false);
  }
}

async function synthesize() {
  setBusy(true);
  note(el.note, "جارٍ توليد الصوت… قد يستغرق دقيقة أو أكثر.");
  try {
    applyState(await api.synthesizeVoice());
    note(el.note, "تم توليد الصوت وبناء التوقيتات ✓", "ok");
  } catch (error) {
    note(el.note, error.message, "error");
  } finally {
    setBusy(false);
  }
}

async function rebuild() {
  setBusy(true);
  note(el.note, "جارٍ إعادة بناء التوقيتات…");
  try {
    applyState(await api.rebuildTimings({}));
    note(el.note, "تم بناء التوقيتات ✓", "ok");
  } catch (error) {
    note(el.note, error.message, "error");
  } finally {
    setBusy(false);
  }
}

function readFile(file) {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(new Error("تعذّر قراءة الملف"));
    reader.onload = () => resolve(String(reader.result));
    reader.readAsDataURL(file);
  });
}

async function upload() {
  const file = el.upload.files && el.upload.files[0];
  if (!file) {
    return;
  }
  setBusy(true);
  note(el.note, "جارٍ رفع الملف…");
  try {
    const dataUrl = await readFile(file);
    applyState(await api.uploadVoice({ filename: file.name, data_base64: dataUrl }));
    note(el.note, "تم رفع الملف وبناء التوقيتات ✓", "ok");
  } catch (error) {
    note(el.note, error.message, "error");
  } finally {
    el.upload.value = "";
    setBusy(false);
  }
}

/** تهيئة شاشة الصوت مرة واحدة عند إقلاع التطبيق. */
export function initVoice() {
  el.form.addEventListener("submit", saveProfile);
  el.generate.addEventListener("click", () => {
    if (!busy) {
      synthesize();
    }
  });
  el.rebuild.addEventListener("click", () => {
    if (!busy) {
      rebuild();
    }
  });
  el.upload.addEventListener("change", () => {
    if (!busy) {
      upload();
    }
  });
  window.addEventListener("videoforge:providers", loadProviders);
  window.addEventListener("videoforge:voice", (event) => applyState(event.detail));

  loadProviders().then(load);
}
