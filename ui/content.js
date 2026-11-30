// شاشة المحتوى: أفكار، نص منطوق، storyboard — كلها قابلة للتحرير قبل المتابعة.

import { api } from "./api.js";

const el = {
  count: document.getElementById("i-count"),
  generateIdeas: document.getElementById("i-generate"),
  ideaList: document.getElementById("idea-list"),
  ideaEmpty: document.getElementById("idea-empty"),
  ideaNote: document.getElementById("idea-note"),

  scriptFields: document.getElementById("script-fields"),
  scriptEmpty: document.getElementById("script-empty"),
  sTitle: document.getElementById("s-title"),
  sTarget: document.getElementById("s-target"),
  sections: document.getElementById("sections"),
  sCta: document.getElementById("s-cta"),
  sGenerate: document.getElementById("s-generate"),
  sAdd: document.getElementById("s-add"),
  sSave: document.getElementById("s-save"),
  scriptStats: document.getElementById("script-stats"),
  scriptNote: document.getElementById("script-note"),

  storyboardFields: document.getElementById("storyboard-fields"),
  storyboardEmpty: document.getElementById("storyboard-empty"),
  scenes: document.getElementById("scenes"),
  bGenerate: document.getElementById("b-generate"),
  bAdd: document.getElementById("b-add"),
  bSave: document.getElementById("b-save"),
  storyboardStats: document.getElementById("storyboard-stats"),
  storyboardNote: document.getElementById("storyboard-note"),
};

const WORDS_PER_MINUTE = 150;

let state = { ideas: null, idea: null, script: null, storyboard: null };
let busy = false;

function note(node, text, tone = "") {
  node.textContent = text;
  node.dataset.tone = tone;
}

function setBusy(value) {
  busy = value;
  for (const button of [
    el.generateIdeas,
    el.sGenerate,
    el.sAdd,
    el.sSave,
    el.bGenerate,
    el.bAdd,
    el.bSave,
  ]) {
    button.disabled = value;
  }
}

const words = (text) => String(text || "").split(/\s+/).filter(Boolean).length;
const secondsOf = (count) => (count / WORDS_PER_MINUTE) * 60;
const numberValue = (value) => {
  const parsed = Number.parseFloat(value);
  return Number.isFinite(parsed) ? parsed : 0;
};

/* ---------- عناصر مساعدة ---------- */

function labeled(label, node) {
  const field = document.createElement("label");
  field.className = "field";
  const title = document.createElement("span");
  title.textContent = label;
  field.append(title, node);
  return field;
}

function textarea(value, rows, placeholder, className) {
  const node = document.createElement("textarea");
  node.rows = rows;
  node.placeholder = placeholder;
  node.value = value || "";
  if (className) {
    node.className = className;
  }
  return node;
}

function textInput(value, placeholder, className, dir) {
  const node = document.createElement("input");
  node.type = "text";
  node.placeholder = placeholder;
  node.value = value || "";
  if (className) {
    node.className = className;
  }
  if (dir) {
    node.dir = dir;
  }
  return node;
}

function smallButton(text, tone, onClick) {
  const button = document.createElement("button");
  button.type = "button";
  button.className = tone === "danger" ? "btn btn-danger btn-small" : "btn btn-small";
  button.textContent = text;
  button.addEventListener("click", onClick);
  return button;
}

/* ---------- الأفكار ---------- */

function renderIdeas() {
  const ideas = state.ideas || [];
  el.ideaEmpty.hidden = ideas.length > 0;
  el.ideaList.replaceChildren();

  for (const idea of ideas) {
    const card = document.createElement("article");
    card.className = "idea-card";
    if (state.idea && state.idea.title === idea.title) {
      card.classList.add("is-selected");
    }

    const head = document.createElement("div");
    head.className = "idea-head";

    const title = document.createElement("strong");
    title.textContent = idea.title;

    const duration = document.createElement("span");
    duration.className = "badge";
    duration.textContent = `${idea.duration_sec} ثانية`;

    head.append(title, duration);

    const hook = document.createElement("p");
    hook.className = "idea-hook";
    hook.textContent = idea.hook;

    const outline = document.createElement("ul");
    outline.className = "idea-outline";
    for (const point of idea.outline || []) {
      const item = document.createElement("li");
      item.textContent = point;
      outline.append(item);
    }

    const footer = document.createElement("div");
    footer.className = "idea-foot";
    const why = document.createElement("small");
    why.textContent = idea.why || "";
    const actions = document.createElement("div");
    actions.className = "form-actions";
    actions.append(
      smallButton(
        state.idea && state.idea.title === idea.title ? "مختارة ✓" : "اختيار",
        "primary",
        () => chooseIdea(idea),
      ),
    );
    footer.append(why, actions);

    card.append(head, hook, outline, footer);
    el.ideaList.append(card);
  }
}

/* ---------- النص ---------- */

function sectionCard(section) {
  const card = document.createElement("article");
  card.className = "section-card";

  const head = document.createElement("div");
  head.className = "section-head";
  const order = document.createElement("span");
  order.className = "scene-index";
  order.textContent = "مقطع";
  const remove = smallButton("حذف", "danger", () => {
    card.remove();
    updateScriptStats();
  });
  head.append(order, remove);

  const heading = textInput(section.heading, "اسم داخلي للمقطع", "section-heading");
  const narration = textarea(section.narration, 3, "النص المنطوق", "section-narration");
  narration.dir = "auto";
  narration.addEventListener("input", updateScriptStats);

  card.append(head, labeled("الاسم", heading), labeled("النص المنطوق", narration));
  return card;
}

function renderScript() {
  const script = state.script;
  el.scriptFields.hidden = !script;
  el.scriptEmpty.hidden = Boolean(script);
  if (!script) {
    return;
  }

  el.sTitle.value = script.title || "";
  el.sCta.value = script.cta || "";
  if (!el.sTarget.value) {
    el.sTarget.value = String(state.idea ? state.idea.duration_sec : 45);
  }

  el.sections.replaceChildren();
  for (const section of script.sections || []) {
    el.sections.append(sectionCard(section));
  }
  updateScriptStats();
}

function readScript() {
  const sections = [...el.sections.querySelectorAll(".section-card")].map((card) => ({
    heading: card.querySelector(".section-heading").value.trim(),
    narration: card.querySelector(".section-narration").value.trim(),
  }));

  return {
    title: el.sTitle.value.trim(),
    sections,
    cta: el.sCta.value.trim(),
  };
}

function updateScriptStats() {
  const script = readScript();
  const count = words(
    [...script.sections.map((section) => section.narration), script.cta].join(" "),
  );
  el.scriptStats.textContent =
    `${count} كلمة • ~${secondsOf(count).toFixed(0)} ثانية` +
    (state.idea ? ` • الهدف ${state.idea.duration_sec} ثانية` : "");
}

/* ---------- الـ storyboard ---------- */

function sceneCard(scene) {
  const card = document.createElement("article");
  card.className = "scene-card";

  const head = document.createElement("div");
  head.className = "scene-head";

  const order = document.createElement("span");
  order.className = "scene-index";
  order.textContent = "مشهد";

  const durationField = document.createElement("label");
  durationField.className = "inline-field";
  const durationLabel = document.createElement("span");
  durationLabel.textContent = "المدة";
  const duration = document.createElement("input");
  duration.type = "number";
  duration.min = "0.5";
  duration.max = "60";
  duration.step = "0.5";
  duration.className = "scene-duration";
  duration.value = String(scene.duration_sec || 2);
  duration.addEventListener("input", updateStoryboardStats);
  durationField.append(durationLabel, duration);

  const transitionField = document.createElement("label");
  transitionField.className = "inline-field";
  const transitionLabel = document.createElement("span");
  transitionLabel.textContent = "الانتقال";
  const transition = textInput(scene.transition, "cut", "scene-transition", "ltr");
  transitionField.append(transitionLabel, transition);

  const remove = smallButton("حذف", "danger", () => {
    card.remove();
    updateStoryboardStats();
  });

  head.append(order, durationField, transitionField, remove);

  const narration = textarea(scene.narration, 2, "النص المنطوق", "scene-narration");
  narration.dir = "auto";
  const visual = textarea(scene.visual, 2, "الوصف البصري", "scene-visual");
  const onScreen = textInput(scene.on_screen_text, "نص قصير على الشاشة", "scene-text");

  card.append(
    head,
    labeled("السرد", narration),
    labeled("الوصف البصري", visual),
    labeled("نص الشاشة", onScreen),
  );
  return card;
}

function renderStoryboard() {
  const storyboard = state.storyboard;
  el.storyboardFields.hidden = !storyboard;
  el.storyboardEmpty.hidden = Boolean(storyboard);
  if (!storyboard) {
    return;
  }

  el.scenes.replaceChildren();
  for (const scene of storyboard.scenes || []) {
    el.scenes.append(sceneCard(scene));
  }
  updateStoryboardStats();
}

function readStoryboard() {
  const scenes = [...el.scenes.querySelectorAll(".scene-card")].map((card, index) => ({
    index: index + 1,
    narration: card.querySelector(".scene-narration").value.trim(),
    visual: card.querySelector(".scene-visual").value.trim(),
    on_screen_text: card.querySelector(".scene-text").value.trim(),
    duration_sec: numberValue(card.querySelector(".scene-duration").value),
    transition: card.querySelector(".scene-transition").value.trim() || "cut",
  }));
  return { scenes };
}

function updateStoryboardStats() {
  const total = readStoryboard().scenes.reduce((sum, scene) => sum + scene.duration_sec, 0);
  const script = state.script;
  let target = 0;
  if (script) {
    const count = words(
      [...(script.sections || []).map((section) => section.narration), script.cta].join(" "),
    );
    target = secondsOf(count);
  }
  const count = readStoryboard().scenes.length;
  const scenesLabel = count === 1 ? "مشهد" : "مشاهد";
  el.storyboardStats.textContent =
    `المجموع ${total.toFixed(1)} ثانية` +
    (target > 0 ? ` • النص ~${target.toFixed(0)} ثانية` : "") +
    ` • ${count} ${scenesLabel}`;
}

/* ---------- الإجراءات ---------- */

function applyState(next) {
  state = next;
  renderIdeas();
  renderScript();
  renderStoryboard();
}

async function load() {
  try {
    applyState(await api.video());
  } catch (error) {
    note(el.ideaNote, error.message, "error");
  }
}

async function generateIdeas() {
  setBusy(true);
  note(el.ideaNote, "جارٍ توليد الأفكار… قد يستغرق حتى دقيقة.");
  try {
    const count = Number.parseInt(el.count.value, 10) || 4;
    applyState(await api.generateIdeas({ count, avoid: [] }));
    note(el.ideaNote, "تم توليد الأفكار — اختر واحدة للمتابعة.", "ok");
  } catch (error) {
    note(el.ideaNote, error.message, "error");
  } finally {
    setBusy(false);
  }
}

async function chooseIdea(idea) {
  if (state.script && !window.confirm("اختيار فكرة جديدة سيمسح النص والـ storyboard الحاليين. متابعة؟")) {
    return;
  }
  setBusy(true);
  try {
    applyState(await api.selectIdea(idea));
    el.sTarget.value = String(idea.duration_sec);
    note(el.scriptNote, "تم اختيار الفكرة — ولّد النص الآن.", "ok");
  } catch (error) {
    note(el.ideaNote, error.message, "error");
  } finally {
    setBusy(false);
  }
}

async function generateScript() {
  setBusy(true);
  note(el.scriptNote, "جارٍ كتابة النص… قد يستغرق حتى دقيقة.");
  try {
    const target = Number.parseInt(el.sTarget.value, 10);
    const payload = Number.isFinite(target) && target > 0 ? { target_seconds: target } : {};
    applyState(await api.generateScript(payload));
    note(el.scriptNote, "تم توليد النص — راجعه ثم احفظه.", "ok");
  } catch (error) {
    note(el.scriptNote, error.message, "error");
  } finally {
    setBusy(false);
  }
}

async function saveScript() {
  setBusy(true);
  try {
    applyState(await api.saveScript(readScript()));
    note(el.scriptNote, "تم حفظ النص ✓", "ok");
  } catch (error) {
    note(el.scriptNote, error.message, "error");
  } finally {
    setBusy(false);
  }
}

async function generateStoryboard() {
  setBusy(true);
  note(el.storyboardNote, "جارٍ بناء المشاهد… قد يستغرق حتى دقيقة.");
  try {
    const target = Number.parseInt(el.sTarget.value, 10);
    const payload = Number.isFinite(target) && target > 0 ? { target_seconds: target } : {};
    applyState(await api.generateStoryboard(payload));
    note(el.storyboardNote, "تم توليد الـ storyboard — عدّل المدد ثم احفظ.", "ok");
  } catch (error) {
    note(el.storyboardNote, error.message, "error");
  } finally {
    setBusy(false);
  }
}

async function saveStoryboard() {
  setBusy(true);
  try {
    applyState(await api.saveStoryboard(readStoryboard()));
    note(el.storyboardNote, "تم حفظ الـ storyboard ✓", "ok");
  } catch (error) {
    note(el.storyboardNote, error.message, "error");
  } finally {
    setBusy(false);
  }
}

/** تهيئة شاشة المحتوى مرة واحدة عند إقلاع التطبيق. */
export function initContent() {
  el.generateIdeas.addEventListener("click", () => {
    if (!busy) {
      generateIdeas();
    }
  });
  el.sGenerate.addEventListener("click", () => {
    if (!busy) {
      generateScript();
    }
  });
  el.sSave.addEventListener("click", () => {
    if (!busy) {
      saveScript();
    }
  });
  el.bGenerate.addEventListener("click", () => {
    if (!busy) {
      generateStoryboard();
    }
  });
  el.bSave.addEventListener("click", () => {
    if (!busy) {
      saveStoryboard();
    }
  });
  el.sAdd.addEventListener("click", () => {
    const card = sectionCard({ heading: "", narration: "" });
    el.sections.append(card);
    updateScriptStats();
    card.querySelector(".section-narration").focus();
  });
  el.bAdd.addEventListener("click", () => {
    const card = sceneCard({ narration: "", visual: "", duration_sec: 3, transition: "cut" });
    el.scenes.append(card);
    updateStoryboardStats();
    card.querySelector(".scene-narration").focus();
  });
  el.sCta.addEventListener("input", updateScriptStats);

  load();
}
