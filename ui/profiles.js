// بروفايلات الصوت في الهيدر: القائمة المنسدلة، الإضافة، وإعادة التسمية.
//
// اختيار بروفايل يطبّقه على إعدادات الصوت فوراً ويُحدّث شاشة الصوت، وحفظ
// إعدادات الصوت يعدّل البروفايل النشط تلقائياً.

import { api } from "./api.js";

const el = {
  bar: document.getElementById("hp-bar"),
  select: document.getElementById("hp-select"),
  summary: document.getElementById("hp-summary"),
  add: document.getElementById("hp-add"),
  edit: document.getElementById("hp-edit"),
  pop: document.getElementById("hp-pop"),
  popTitle: document.getElementById("hp-pop-title"),
  name: document.getElementById("hp-name"),
  save: document.getElementById("hp-save"),
  cancel: document.getElementById("hp-cancel"),
  note: document.getElementById("hp-note"),
};

const ENGINE_LABELS = {
  provider: "مزوّد",
  "tiny-voca": "tiny-voca",
  "custom-file": "ملف مرفوع",
  oddadmix: "oddadmix",
  edge: "Edge",
  elevenlabs: "ElevenLabs",
  deepgram: "Deepgram",
};

let presets = { active: null, presets: [] };
let profile = null;
let mode = "create";
let busy = false;
let flashTimer = 0;

function note(text, tone = "") {
  el.note.textContent = text;
  el.note.dataset.tone = tone;
}

function setBusy(value) {
  busy = value;
  render();
}

function summaryText(next) {
  if (!next) {
    return "";
  }
  const bits = [ENGINE_LABELS[next.engine] || next.engine || ""];
  if (next.voice) {
    bits.push(next.voice);
  }
  if (next.rate && Number(next.rate) !== 1) {
    bits.push(`${Number(next.rate).toFixed(2)}×`);
  }
  if (next.model) {
    bits.push(next.model);
  }
  return bits.filter(Boolean).join(" · ");
}

function renderSummary() {
  const text = summaryText(profile);
  el.summary.textContent = text;
  el.summary.title = text;
}

function renderSelect() {
  el.select.replaceChildren();

  if (!presets.presets.length) {
    const option = document.createElement("option");
    option.value = "";
    option.textContent = "— لا توجد بروفايلات —";
    el.select.append(option);
    el.select.disabled = true;
    return;
  }

  const placeholder = document.createElement("option");
  placeholder.value = "";
  placeholder.textContent = "— اختر بروفايلاً —";
  el.select.append(placeholder);

  for (const preset of presets.presets) {
    const option = document.createElement("option");
    option.value = String(preset.id);
    option.textContent = preset.name;
    el.select.append(option);
  }

  el.select.value = presets.active ? String(presets.active) : "";
  el.select.disabled = busy;
}

function render() {
  renderSelect();
  renderSummary();
  el.add.disabled = busy || !profile;
  el.edit.disabled = busy || !presets.active;
  el.save.disabled = busy;
}

function flash(text, tone = "error") {
  el.summary.textContent = text;
  el.summary.dataset.tone = tone;
  window.clearTimeout(flashTimer);
  flashTimer = window.setTimeout(() => {
    el.summary.dataset.tone = "";
    renderSummary();
  }, 4000);
}

function applyVoiceState(voice) {
  profile = (voice && voice.profile) || null;
  render();
}

/** إعدادات الصوت الظاهرة الآن في شاشة الصوت (تشمل غير المحفوظ). */
function currentProfilePayload() {
  const rate = Number.parseFloat(document.getElementById("v-rate").value);
  return {
    engine: document.getElementById("v-engine").value,
    voice: document.getElementById("v-voice").value.trim(),
    language: (profile && profile.language) || "ar",
    rate: Number.isFinite(rate) ? rate : 1,
    provider_id: document.getElementById("v-provider").value || null,
    model: document.getElementById("v-model").value.trim(),
  };
}

function openPopover(nextMode) {
  if (busy) {
    return;
  }
  const active = presets.presets.find((preset) => preset.id === presets.active);
  if (nextMode === "edit" && !active) {
    return;
  }
  mode = nextMode;
  note("");
  if (mode === "create") {
    el.popTitle.textContent = "بروفايل جديد";
    el.name.value = `بروفايل ${presets.presets.length + 1}`;
  } else {
    el.popTitle.textContent = "تعديل البروفايل";
    el.name.value = active.name;
  }
  el.pop.hidden = false;
  el.name.focus();
  el.name.select();
}

function closePopover() {
  el.pop.hidden = true;
  note("");
}

async function loadPresets() {
  try {
    presets = await api.voicePresets();
    render();
  } catch (error) {
    flash(error.message);
    render();
  }
}

async function applyPreset(id) {
  setBusy(true);
  try {
    const result = await api.applyVoicePreset(id);
    presets = result.presets;
    applyVoiceState(result.voice);
    window.dispatchEvent(new CustomEvent("videoforge:voice", { detail: result.voice }));
  } catch (error) {
    flash(error.message);
  } finally {
    setBusy(false);
  }
}

async function savePreset() {
  if (busy) {
    return;
  }
  const name = el.name.value.trim();
  if (!name) {
    note("اكتب اسم البروفايل", "error");
    return;
  }
  if (mode === "edit" && !presets.active) {
    return;
  }

  setBusy(true);
  note("جارٍ الحفظ…");
  try {
    const payload = currentProfilePayload();
    const result =
      mode === "create"
        ? await api.createVoicePreset(name, payload)
        : await api.updateVoicePreset(presets.active, name, payload);
    presets = result.presets;
    applyVoiceState(result.voice);
    window.dispatchEvent(new CustomEvent("videoforge:voice", { detail: result.voice }));
    closePopover();
  } catch (error) {
    note(error.message, "error");
  } finally {
    setBusy(false);
  }
}

/** تهيئة شريط البروفايل في الهيدر مرة واحدة عند الإقلاع. */
export function initProfiles() {
  el.select.addEventListener("change", () => {
    const id = Number.parseInt(el.select.value, 10);
    if (Number.isFinite(id)) {
      applyPreset(id);
    }
  });
  el.add.addEventListener("click", () => openPopover("create"));
  el.edit.addEventListener("click", () => openPopover("edit"));
  el.save.addEventListener("click", savePreset);
  el.cancel.addEventListener("click", closePopover);
  el.name.addEventListener("keydown", (event) => {
    if (event.key === "Enter") {
      event.preventDefault();
      savePreset();
    } else if (event.key === "Escape") {
      closePopover();
    }
  });
  document.addEventListener("click", (event) => {
    if (el.pop.hidden) {
      return;
    }
    if (event.target === el.add || event.target === el.edit) {
      return;
    }
    if (!el.bar.contains(event.target)) {
      closePopover();
    }
  });

  window.addEventListener("videoforge:voice-changed", (event) => {
    applyVoiceState(event.detail);
  });

  loadPresets();
  api.voice().then(applyVoiceState).catch(() => {});
}
