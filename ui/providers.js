// شاشة المزوّدين: القائمة، التحرير، جلب الموديلات، اختبار الاتصال.

import { api } from "./api.js";

const PRESETS = {
  gemini: {
    id: "gemini",
    display_name: "Google Gemini",
    base_url: "https://generativelanguage.googleapis.com/v1beta",
    protocol: "gemini-native",
  },
  openrouter: {
    id: "openrouter",
    display_name: "OpenRouter",
    base_url: "https://openrouter.ai/api/v1",
    protocol: "openai-chat-completions",
  },
};

const el = {
  list: document.getElementById("provider-list"),
  empty: document.getElementById("provider-empty"),
  title: document.getElementById("editor-title"),
  form: document.getElementById("provider-form"),
  id: document.getElementById("f-id"),
  name: document.getElementById("f-name"),
  base: document.getElementById("f-base"),
  protocol: document.getElementById("f-protocol"),
  keyState: document.getElementById("f-key-state"),
  keyCount: document.getElementById("f-key-count"),
  newKeys: document.getElementById("f-new-keys"),
  replaceKeys: document.getElementById("f-replace-keys"),
  clearKeys: document.getElementById("f-clear-keys"),
  save: document.getElementById("p-save"),
  test: document.getElementById("p-test"),
  models: document.getElementById("p-models"),
  del: document.getElementById("p-delete"),
  note: document.getElementById("editor-note"),
  modelsBlock: document.getElementById("models-block"),
  modelsCount: document.getElementById("models-count"),
  modelsList: document.getElementById("models-list"),
};

/** المزوّدون المحفوظون كما أعادهم المحرّك. */
let providers = [];
/** معرّف المزوّد المحفوظ الذي نعدّله، أو null في مزوّد جديد. */
let editingId = null;
/** المعرّف الظاهر في النموذج حالياً. */
let draftId = "";
/** الموديلات المعروفة للنموذج الحالي (تُحفظ كما هي عند الحفظ). */
let draftModels = [];
let busy = false;

function setNote(text, tone = "") {
  el.note.textContent = text;
  el.note.dataset.tone = tone;
}

function setBusy(value) {
  busy = value;
  for (const button of [el.save, el.test, el.models, el.del]) {
    button.disabled = value;
  }
  el.form.classList.toggle("is-busy", value);
}

function badge(text, tone) {
  const span = document.createElement("span");
  span.className = "badge";
  if (tone) {
    span.dataset.tone = tone;
  }
  span.textContent = text;
  return span;
}

function renderList() {
  el.list.replaceChildren();
  el.empty.hidden = providers.length > 0;

  for (const provider of providers) {
    const card = document.createElement("button");
    card.type = "button";
    card.className = "provider-card";
    card.classList.toggle("is-selected", provider.id === editingId);
    card.addEventListener("click", () => selectProvider(provider.id));

    const head = document.createElement("span");
    head.className = "provider-card-head";

    const title = document.createElement("span");
    title.className = "provider-card-title";
    const name = document.createElement("strong");
    name.textContent = provider.display_name;
    const code = document.createElement("code");
    code.textContent = provider.id;
    title.append(name, code);

    const badges = document.createElement("span");
    badges.className = "badges";
    badges.append(badge(`${provider.models.length} موديل`));
    badges.append(
      badge(
        provider.key_count ? `${provider.key_count} مفتاح` : "بلا مفتاح",
        provider.key_count ? "ok" : "warn",
      ),
    );

    head.append(title, badges);

    const meta = document.createElement("span");
    meta.className = "provider-meta";
    meta.dir = "ltr";
    meta.textContent = provider.base_url;

    card.append(head, meta);
    el.list.append(card);
  }
}

function renderModels(models) {
  draftModels = models;
  el.modelsBlock.hidden = models.length === 0;
  el.modelsCount.textContent = String(models.length);
  el.modelsList.replaceChildren();

  for (const model of models) {
    const item = document.createElement("li");
    const code = document.createElement("code");
    code.textContent = model.id;
    code.dir = "ltr";
    item.append(code);
    if (model.supports_vision) {
      item.append(badge("صور", "ok"));
    }
    el.modelsList.append(item);
  }
}

function fillEditor(source) {
  const saved = Boolean(source.saved);
  editingId = saved ? source.id : null;
  draftId = source.id || "";

  el.id.value = draftId;
  el.id.disabled = saved;
  el.name.value = source.display_name || "";
  el.base.value = source.base_url || "";
  el.protocol.value = source.protocol || "openai-chat-completions";
  el.newKeys.value = "";
  el.replaceKeys.checked = false;
  const count = source.key_count || 0;
  el.keyCount.textContent = String(count);
  el.keyState.textContent = count
    ? `${count} مفتاح محفوظ في مخزن النظام`
    : "لا يوجد مفتاح محفوظ";
  el.del.hidden = !saved;
  el.title.textContent = saved ? "تعديل مزوّد" : "إضافة مزوّد";

  if (el.clearKeys) {
    el.clearKeys.onclick = async () => {
      if (!editingId) {
        return;
      }
      if (!window.confirm("حذف جميع مفاتيح هذا المزوّد؟")) {
        return;
      }
      setBusy(true);
      try {
        await api.saveProvider(editingId, {
          display_name: el.name.value.trim() || editingId,
          base_url: el.base.value.trim(),
          protocol: el.protocol.value,
          models: draftModels,
          api_keys: [],
        });
        await loadProviders(editingId);
        el.newKeys.value = "";
        setNote("تم حذف جميع المفاتيح.", "ok");
      } catch (error) {
        setNote(error.message, "error");
      } finally {
        setBusy(false);
      }
    };
  }
  setNote("");

  renderModels(source.models || []);
  renderList();
}

/** معرّف صالح كما يفرضه المحرّك. */
function isValidId(id) {
  return /^[a-z][a-z0-9_-]*$/.test(id);
}

function newKeysList() {
  return el.newKeys.value
    .split(/\r?\n|,/)
    .map((value) => value.trim())
    .filter(Boolean);
}

function formValues() {
  const values = {
    id: el.id.value.trim(),
    base_url: el.base.value.trim(),
    protocol: el.protocol.value,
  };
  const keys = newKeysList();
  if (keys.length) {
    if (el.replaceKeys.checked) {
      values.api_keys = keys;
    } else {
      values.add_keys = keys;
    }
  }
  return values;
}

function probePayload(values) {
  const payload = { base_url: values.base_url, protocol: values.protocol };
  const keys = newKeysList();
  if (keys.length) {
    payload.api_keys = keys;
  }
  return payload;
}

function selectProvider(id) {
  const provider = providers.find((item) => item.id === id);
  if (!provider) {
    return;
  }
  fillEditor({ ...provider, saved: true });
}

function newDraft(preset) {
  fillEditor({ ...preset, models: [], has_key: false, saved: false });
  el.name.focus();
}

async function loadProviders(selectId) {
  try {
    providers = await api.listProviders();
  } catch (error) {
    providers = [];
    setNote(error.message, "error");
  }
  renderList();

  // شاشة القناة تعيد بناء قائمة المزوّدين بعد أي إضافة أو حذف.
  window.dispatchEvent(new CustomEvent("videoforge:providers"));

  if (selectId && providers.some((provider) => provider.id === selectId)) {
    selectProvider(selectId);
  }
}

async function save() {
  const values = formValues();
  if (!isValidId(values.id)) {
    setNote("المعرّف غير صالح: حروف صغيرة وأرقام و«-» أو «_»، ويبدأ بحرف.", "error");
    return;
  }
  if (!values.base_url) {
    setNote("عنوان API مطلوب.", "error");
    return;
  }

  setBusy(true);
  try {
    await api.saveProvider(values.id, {
      display_name: el.name.value.trim() || values.id,
      base_url: values.base_url,
      protocol: values.protocol,
      models: draftModels,
      api_keys: values.api_keys || null,
      add_keys: values.add_keys || null,
    });
    await loadProviders(values.id);
    setNote("تم الحفظ ✓", "ok");
  } catch (error) {
    setNote(error.message, "error");
  } finally {
    setBusy(false);
  }
}

async function testConnection() {
  const values = formValues();
  if (!isValidId(values.id)) {
    setNote("أصلح المعرّف أولاً قبل الاختبار.", "error");
    return;
  }

  setBusy(true);
  setNote("جارٍ اختبار الاتصال…");
  try {
    const result = await api.testProvider(values.id, probePayload(values));
    setNote(`الاتصال ناجح ✓ — ${result.models} موديل متاح`, "ok");
    if (editingId) {
      await loadProviders(editingId);
    }
  } catch (error) {
    setNote(error.message, "error");
  } finally {
    setBusy(false);
  }
}

async function fetchModels() {
  const values = formValues();
  if (!isValidId(values.id)) {
    setNote("أصلح المعرّف أولاً قبل جلب الموديلات.", "error");
    return;
  }

  setBusy(true);
  setNote("جارٍ جلب الموديلات…");
  try {
    const models = await api.providerModels(values.id, probePayload(values));
    renderModels(models);
    setNote(`تم جلب ${models.length} موديل. احفظ لتثبيتها.`, "ok");
    if (editingId) {
      await loadProviders(editingId);
    }
  } catch (error) {
    setNote(error.message, "error");
  } finally {
    setBusy(false);
  }
}

async function remove() {
  if (!editingId) {
    return;
  }
  const provider = providers.find((item) => item.id === editingId);
  const name = provider ? provider.display_name : editingId;
  if (!window.confirm(`حذف «${name}» ومفتاحه من مخزن النظام؟`)) {
    return;
  }

  setBusy(true);
  try {
    await api.deleteProvider(editingId);
    await loadProviders(null);
    newDraft({ id: "", display_name: "", base_url: "", protocol: "openai-chat-completions" });
    setNote("تم حذف المزوّد.", "ok");
  } catch (error) {
    setNote(error.message, "error");
  } finally {
    setBusy(false);
  }
}

/** تهيئة الشاشة مرة واحدة عند إقلاع التطبيق. */
export function initProviders() {
  el.form.addEventListener("submit", (event) => {
    event.preventDefault();
    if (!busy) {
      save();
    }
  });
  el.test.addEventListener("click", () => {
    if (!busy) {
      testConnection();
    }
  });
  el.models.addEventListener("click", () => {
    if (!busy) {
      fetchModels();
    }
  });
  el.del.addEventListener("click", () => {
    if (!busy) {
      remove();
    }
  });
  document
    .getElementById("p-preset-gemini")
    .addEventListener("click", () => newDraft(PRESETS.gemini));
  document
    .getElementById("p-preset-openrouter")
    .addEventListener("click", () => newDraft(PRESETS.openrouter));
  document
    .getElementById("p-new")
    .addEventListener("click", () =>
      newDraft({ id: "", display_name: "", base_url: "", protocol: "openai-chat-completions" }),
    );

  newDraft({ id: "", display_name: "", base_url: "", protocol: "openai-chat-completions" });
  loadProviders(null);
}
