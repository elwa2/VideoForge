// هيكل التطبيق: شريط العنوان، خط الإنتاج، حالة المحرّك، وربط الشاشات.

import { api, isDesktop } from "./api.js";
import { initProviders } from "./providers.js";
import { initChannel } from "./channel.js";
import { initContent } from "./content.js";
import { initVoice } from "./voice.js";
import { initProfiles } from "./profiles.js";
import { initCode } from "./code.js";
import { initRender } from "./render.js";
import { initYouTube } from "./youtube.js";
import { initUpdate } from "./update.js";

/** إلى أين تذهب كل مرحلة: الشاشة + اللوحة التي تُركَّز عليها. */
const STAGE_TARGET = {
  script: { view: "content", focus: "panel-script" },
  voice: { view: "voice", focus: "panel-voice" },
  timing: { view: "voice", focus: "panel-timings" },
  storyboard: { view: "content", focus: "panel-storyboard" },
  code: { view: "code", focus: "panel-code" },
  render: { view: "render", focus: "panel-render" },
  publish: { view: "publish", focus: "panel-publish" },
};

const FALLBACK_STAGES = [
  { slug: "script", label: "النص", index: 0 },
  { slug: "voice", label: "الصوت", index: 1 },
  { slug: "timing", label: "التوقيتات", index: 2 },
  { slug: "storyboard", label: "الـ storyboard", index: 3 },
  { slug: "code", label: "كود المشاهد", index: 4 },
  { slug: "render", label: "الرندر", index: 5 },
  { slug: "publish", label: "النشر", index: 6 },
];

const nodes = {
  winControls: document.getElementById("win-controls"),
  sideDot: document.getElementById("side-dot"),
  sideStatus: document.getElementById("side-status"),
  barMode: document.getElementById("bar-mode"),
  barVersion: document.getElementById("bar-version"),
  barView: document.getElementById("bar-view"),
  navStages: document.getElementById("nav-stages"),
  views: document.querySelectorAll(".view"),
};

let activeStage = null;

/** اسم الشاشة كما يظهر في شريط العنوان. */
const VIEW_LABEL = {
  channel: "القناة",
  content: "المحتوى",
  voice: "الصوت",
  code: "الكود",
  render: "الرندر",
  publish: "النشر",
  providers: "المزوّدون",
  update: "التحديثات",
};

function paintEngine(state, label) {
  if (nodes.sideDot) {
    nodes.sideDot.dataset.state = state;
  }
  if (nodes.sideStatus) {
    nodes.sideStatus.textContent = label;
  }
}

function markStage(slug) {
  activeStage = slug;
  for (const button of document.querySelectorAll("[data-stage]")) {
    button.classList.toggle("is-active", button.dataset.stage === slug);
  }
}

function focusPanel(id) {
  const target = document.getElementById(id);
  if (!target) {
    return;
  }
  target.scrollIntoView({ block: "start", behavior: "smooth" });
  target.classList.remove("is-focus");
  void target.offsetWidth;
  target.classList.add("is-focus");
  window.setTimeout(() => target.classList.remove("is-focus"), 1500);
}

function showView(name, focus) {
  for (const view of nodes.views) {
    view.hidden = view.id !== `view-${name}`;
  }
  if (nodes.barView) {
    nodes.barView.textContent = VIEW_LABEL[name] || "";
  }
  for (const button of document.querySelectorAll("[data-view]")) {
    button.classList.toggle("is-active", button.dataset.view === name);
  }
  if (focus) {
    requestAnimationFrame(() => focusPanel(focus));
  } else {
    const main = document.querySelector(".main");
    if (main) {
      main.scrollTo({ top: 0, behavior: "smooth" });
    }
  }
}

function goToStage(stage) {
  const target = STAGE_TARGET[stage.slug];
  if (!target) {
    return;
  }
  markStage(stage.slug);
  showView(target.view, target.focus);
}

function renderStages(stages) {
  if (!nodes.navStages) {
    return;
  }
  nodes.navStages.replaceChildren();
  for (const stage of stages) {
    const target = STAGE_TARGET[stage.slug];
    const item = document.createElement("button");
    item.type = "button";
    item.className = "nav-item";
    item.dataset.stage = stage.slug;
    if (!target) {
      item.disabled = true;
    } else {
      item.title = target.focus ? `افتح ${stage.label}` : stage.label;
      item.addEventListener("click", () => goToStage(stage));
    }

    const order = document.createElement("span");
    order.className = "stage-order";
    order.textContent = String(stage.index + 1).padStart(2, "0");

    const label = document.createElement("span");
    label.className = "nav-label";
    label.textContent = stage.label;

    item.append(order, label);
    nodes.navStages.append(item);
  }
  if (activeStage) {
    markStage(activeStage);
  }
}

function wireWindowControls() {
  if (nodes.barMode) {
    nodes.barMode.textContent = isDesktop ? "سطح المكتب" : "وضع المتصفح";
  }
  if (!isDesktop) {
    return;
  }

  const controls = window.__TAURI__.window;
  const appWindow = controls.getCurrentWindow();
  const run = (action) => {
    Promise.resolve(action()).catch((error) => console.warn("window action failed", error));
  };

  nodes.winControls.hidden = false;
  document.getElementById("win-min").addEventListener("click", () => run(() => appWindow.minimize()));
  document
    .getElementById("win-max")
    .addEventListener("click", () => run(() => appWindow.toggleMaximize()));
  document.getElementById("win-close").addEventListener("click", () => run(() => appWindow.close()));
}

async function boot() {
  wireWindowControls();
  for (const button of document.querySelectorAll("[data-view]")) {
    button.addEventListener("click", () => {
      markStage(null);
      showView(button.dataset.view);
    });
  }
  initChannel();
  initContent();
  initVoice();
  initProfiles();
  initCode();
  initRender();
  initYouTube();
  initUpdate();
  initProviders();

  renderStages(FALLBACK_STAGES);
  showView("channel");

  try {
    const [meta, health] = await Promise.all([api.meta(), api.health()]);
    if (meta && Array.isArray(meta.stages) && meta.stages.length > 0) {
      renderStages(meta.stages);
    }
    if (nodes.barVersion) {
      nodes.barVersion.textContent = `v${health.version}`;
    }
    paintEngine("online", "المحرّك متصل");
  } catch (error) {
    if (nodes.barVersion) {
      nodes.barVersion.textContent = "—";
    }
    paintEngine("offline", "المحرّك غير متصل");
    console.warn("engine unavailable", error);
  }
}

boot();
