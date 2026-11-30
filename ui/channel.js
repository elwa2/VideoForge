// شاشة القناة: البيانات، الـ brief، الهوية، والاعتماد.

import { api } from "./api.js";

const el = {
  form: document.getElementById("channel-form"),
  name: document.getElementById("c-name"),
  niche: document.getElementById("c-niche"),
  audience: document.getElementById("c-audience"),
  language: document.getElementById("c-language"),
  description: document.getElementById("c-description"),
  titles: document.getElementById("c-titles"),
  provider: document.getElementById("c-provider"),
  model: document.getElementById("c-model"),
  modelOptions: document.getElementById("model-options"),
  note: document.getElementById("c-note"),

  briefFields: document.getElementById("brief-fields"),
  briefEmpty: document.getElementById("brief-empty"),
  summary: document.getElementById("b-summary"),
  briefAudience: document.getElementById("b-audience"),
  tone: document.getElementById("b-tone"),
  positioning: document.getElementById("b-positioning"),
  pillars: document.getElementById("b-pillars"),
  strengths: document.getElementById("b-strengths"),
  gaps: document.getElementById("b-gaps"),
  keywords: document.getElementById("b-keywords"),
  briefNote: document.getElementById("b-note"),

  identityFields: document.getElementById("identity-fields"),
  identityEmpty: document.getElementById("identity-empty"),
  iName: document.getElementById("i-name"),
  iTagline: document.getElementById("i-tagline"),
  iBio: document.getElementById("i-bio"),
  iPrimary: document.getElementById("i-primary"),
  iSecondary: document.getElementById("i-secondary"),
  iAccent: document.getElementById("i-accent"),
  iText: document.getElementById("i-text"),
  iPrimaryHex: document.getElementById("i-primary-hex"),
  iSecondaryHex: document.getElementById("i-secondary-hex"),
  iAccentHex: document.getElementById("i-accent-hex"),
  iTextHex: document.getElementById("i-text-hex"),
  iFont: document.getElementById("i-font"),
  iLogo: document.getElementById("i-logo"),
  iVisual: document.getElementById("i-visual"),
  iThumb: document.getElementById("i-thumb"),
  iKeywords: document.getElementById("i-keywords"),
  preview: document.getElementById("i-preview"),
  sample: document.getElementById("i-sample"),
  accentDot: document.getElementById("i-accent-dot"),
  contrast: document.getElementById("i-contrast"),
  identityNote: document.getElementById("i-note"),

  approved: document.getElementById("channel-approved"),
  buttons: [
    "c-save",
    "c-analyze",
    "b-save",
    "b-identity",
    "i-save",
    "i-approve",
  ].map((id) => document.getElementById(id)),
};

let providers = [];
let busy = false;

function note(node, text, tone = "") {
  node.textContent = text;
  node.dataset.tone = tone;
}

function setBusy(value) {
  busy = value;
  for (const button of el.buttons) {
    if (button) {
      button.disabled = value;
    }
  }
}

const lines = (value) =>
  value
    .split("\n")
    .map((item) => item.trim())
    .filter(Boolean);

const keywords = (value) =>
  value
    .split(/[\n,،]/)
    .map((item) => item.trim())
    .filter(Boolean);

/* ---------- الألوان والتباين ---------- */

function hexToRgb(hex) {
  const value = String(hex || "").replace("#", "");
  if (value.length !== 6) {
    return null;
  }
  const number = Number.parseInt(value, 16);
  if (Number.isNaN(number)) {
    return null;
  }
  return {
    r: (number >> 16) & 255,
    g: (number >> 8) & 255,
    b: number & 255,
  };
}

function luminance({ r, g, b }) {
  const channel = (value) => {
    const normalized = value / 255;
    return normalized <= 0.03928
      ? normalized / 12.92
      : ((normalized + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b);
}

function contrast(first, second) {
  const a = hexToRgb(first);
  const b = hexToRgb(second);
  if (!a || !b) {
    return 0;
  }
  const la = luminance(a);
  const lb = luminance(b);
  const lighter = Math.max(la, lb);
  const darker = Math.min(la, lb);
  return (lighter + 0.05) / (darker + 0.05);
}

function paintPalette() {
  el.preview.style.background = el.iPrimary.value;
  el.sample.style.color = el.iText.value;
  el.accentDot.style.background = el.iAccent.value;
  el.iPrimaryHex.textContent = el.iPrimary.value;
  el.iSecondaryHex.textContent = el.iSecondary.value;
  el.iAccentHex.textContent = el.iAccent.value;
  el.iTextHex.textContent = el.iText.value;

  const textRatio = contrast(el.iText.value, el.iPrimary.value);
  const accentRatio = contrast(el.iAccent.value, el.iPrimary.value);
  const ok = textRatio >= 4.5 && accentRatio >= 3;
  el.contrast.textContent =
    `تباين النص ${textRatio.toFixed(2)} (المطلوب 4.5) • ` +
    `تباين التمييز ${accentRatio.toFixed(2)} (المطلوب 3.0)`;
  el.contrast.dataset.ok = ok ? "1" : "0";
}

/* ---------- تعبئة الحقول ---------- */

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
  fillModelOptions(el.provider.value);
}

function fillModelOptions(providerId) {
  el.modelOptions.replaceChildren();
  const provider = providers.find((item) => item.id === providerId);
  for (const model of provider ? provider.models : []) {
    const option = document.createElement("option");
    option.value = model.id;
    el.modelOptions.append(option);
  }
}

function fillInputs(inputs) {
  const value = inputs || {};
  el.name.value = value.channel_name || "";
  el.niche.value = value.niche || "";
  el.audience.value = value.audience || "";
  el.description.value = value.description || "";
  el.titles.value = (value.sample_titles || []).join("\n");
  el.language.value = value.language || "ar";
  el.provider.value = value.provider_id || "";
  el.model.value = value.model || "";
  fillModelOptions(el.provider.value);
}

function fillBrief(brief) {
  const present = Boolean(brief);
  el.briefFields.hidden = !present;
  el.briefEmpty.hidden = present;
  if (!present) {
    return;
  }
  el.summary.value = brief.summary || "";
  el.briefAudience.value = brief.audience || "";
  el.tone.value = brief.tone || "";
  el.positioning.value = brief.positioning || "";
  el.pillars.value = (brief.pillars || []).join("\n");
  el.strengths.value = (brief.strengths || []).join("\n");
  el.gaps.value = (brief.gaps || []).join("\n");
  el.keywords.value = (brief.keywords || []).join("، ");
}

function fillIdentity(identity) {
  const present = Boolean(identity);
  el.identityFields.hidden = !present;
  el.identityEmpty.hidden = present;
  if (!present) {
    return;
  }
  el.iName.value = identity.display_name || "";
  el.iTagline.value = identity.tagline || "";
  el.iBio.value = identity.bio || "";
  el.iPrimary.value = identity.primary_color || "#111114";
  el.iSecondary.value = identity.secondary_color || "#2b2b34";
  el.iAccent.value = identity.accent_color || "#4caf50";
  el.iText.value = identity.text_color || "#ececf1";
  el.iFont.value = identity.font_family || "";
  el.iLogo.value = identity.logo_text || "";
  el.iVisual.value = identity.visual_style || "";
  el.iThumb.value = identity.thumbnail_style || "";
  el.iKeywords.value = (identity.keywords || []).join("، ");
  paintPalette();
}

/* ---------- قراءة النماذج ---------- */

function readInputs() {
  return {
    channel_name: el.name.value.trim(),
    niche: el.niche.value.trim(),
    audience: el.audience.value.trim(),
    description: el.description.value.trim(),
    sample_titles: lines(el.titles.value),
    language: el.language.value,
    provider_id: el.provider.value || null,
    model: el.model.value.trim() || null,
  };
}

function readBrief() {
  return {
    summary: el.summary.value.trim(),
    audience: el.briefAudience.value.trim(),
    tone: el.tone.value.trim(),
    positioning: el.positioning.value.trim(),
    pillars: lines(el.pillars.value),
    strengths: lines(el.strengths.value),
    gaps: lines(el.gaps.value),
    keywords: keywords(el.keywords.value),
  };
}

function readIdentity() {
  return {
    display_name: el.iName.value.trim(),
    tagline: el.iTagline.value.trim(),
    bio: el.iBio.value.trim(),
    primary_color: el.iPrimary.value,
    secondary_color: el.iSecondary.value,
    accent_color: el.iAccent.value,
    text_color: el.iText.value,
    font_family: el.iFont.value.trim(),
    visual_style: el.iVisual.value.trim(),
    thumbnail_style: el.iThumb.value.trim(),
    logo_text: el.iLogo.value.trim(),
    keywords: keywords(el.iKeywords.value),
  };
}

/* ---------- الإجراءات ---------- */

function applyState(state) {
  fillInputs(state.inputs);
  fillBrief(state.brief);
  fillIdentity(state.identity);
  el.approved.hidden = !state.approved;
}

async function loadChannel() {
  try {
    applyState(await api.channel());
  } catch (error) {
    note(el.note, error.message, "error");
  }
}

async function loadProviders() {
  try {
    providers = await api.listProviders();
  } catch {
    providers = [];
  }
  fillProviders();
}

async function saveInputs(silent) {
  const saved = await api.saveChannelInputs(readInputs());
  fillInputs(saved.inputs);
  if (!silent) {
    note(el.note, "تم حفظ بيانات القناة ✓", "ok");
  }
}

async function analyze() {
  setBusy(true);
  note(el.note, "جارٍ حفظ البيانات…");
  try {
    await saveInputs(true);
    note(el.note, "جارٍ تحليل القناة… قد يستغرق حتى دقيقة.");
    const brief = await api.analyzeChannel();
    fillBrief(brief);
    note(el.note, "تم توليد الـ brief — راجعه في البطاقة التالية.", "ok");
  } catch (error) {
    note(el.note, error.message, "error");
  } finally {
    setBusy(false);
  }
}

async function saveBrief(silent) {
  const saved = await api.saveBrief(readBrief());
  fillBrief(saved);
  el.approved.hidden = true;
  if (!silent) {
    note(el.briefNote, "تم حفظ الـ brief ✓", "ok");
  }
  return saved;
}

async function saveBriefOnly() {
  setBusy(true);
  try {
    await saveBrief(false);
  } catch (error) {
    note(el.briefNote, error.message, "error");
  } finally {
    setBusy(false);
  }
}

async function generateIdentity() {
  setBusy(true);
  note(el.briefNote, "جارٍ حفظ الـ brief…");
  try {
    await saveBrief(true);
    note(el.briefNote, "جارٍ توليد الهوية… قد يستغرق حتى دقيقة.");
    const identity = await api.generateIdentity({});
    fillIdentity(identity);
    note(el.briefNote, "تم توليد الهوية — راجعها في البطاقة التالية.", "ok");
  } catch (error) {
    note(el.briefNote, error.message, "error");
  } finally {
    setBusy(false);
  }
}

async function saveIdentityOnly() {
  setBusy(true);
  try {
    const identity = await api.saveIdentity(readIdentity());
    fillIdentity(identity);
    el.approved.hidden = true;
    note(el.identityNote, "تم حفظ الهوية ✓", "ok");
  } catch (error) {
    note(el.identityNote, error.message, "error");
  } finally {
    setBusy(false);
  }
}

async function approve() {
  setBusy(true);
  try {
    const state = await api.approveChannel();
    applyState(state);
    note(el.identityNote, "تم اعتماد هوية القناة ✓", "ok");
  } catch (error) {
    note(el.identityNote, error.message, "error");
  } finally {
    setBusy(false);
  }
}

/** تهيئة الشاشة مرة واحدة عند إقلاع التطبيق. */
export function initChannel() {
  el.form.addEventListener("submit", (event) => {
    event.preventDefault();
    if (busy) {
      return;
    }
    setBusy(true);
    saveInputs(false)
      .catch((error) => note(el.note, error.message, "error"))
      .finally(() => setBusy(false));
  });

  document.getElementById("c-analyze").addEventListener("click", () => {
    if (!busy) {
      analyze();
    }
  });
  document.getElementById("b-save").addEventListener("click", () => {
    if (!busy) {
      saveBriefOnly();
    }
  });
  document.getElementById("b-identity").addEventListener("click", () => {
    if (!busy) {
      generateIdentity();
    }
  });
  document.getElementById("i-save").addEventListener("click", () => {
    if (!busy) {
      saveIdentityOnly();
    }
  });
  document.getElementById("i-approve").addEventListener("click", () => {
    if (!busy) {
      approve();
    }
  });

  el.provider.addEventListener("change", () => {
    fillModelOptions(el.provider.value);
  });

  for (const input of [el.iPrimary, el.iSecondary, el.iAccent, el.iText]) {
    input.addEventListener("input", paintPalette);
  }

  window.addEventListener("videoforge:providers", loadProviders);

  paintPalette();
  loadProviders().then(loadChannel);
}
