// هيكل التطبيق: شريط العنوان، القائمة الجانبية، حالة المحرّك، وربط الشاشات.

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

const nodes = {
  winControls: document.getElementById("win-controls"),
  sideDot: document.getElementById("side-dot"),
  sideStatus: document.getElementById("side-status"),
  barDot: document.getElementById("bar-dot"),
  barStatus: document.getElementById("bar-status"),
  barMode: document.getElementById("bar-mode"),
  barVersion: document.getElementById("bar-version"),
  navStages: document.getElementById("nav-stages"),
  views: document.querySelectorAll(".view"),
  navButtons: document.querySelectorAll("[data-view]"),
};

function paintEngine(state, label) {
  for (const dot of [nodes.sideDot, nodes.barDot]) {
    dot.dataset.state = state;
  }
  nodes.sideStatus.textContent = label;
  nodes.barStatus.textContent = label;
}

function showView(name) {
  for (const view of nodes.views) {
    view.hidden = view.id !== `view-${name}`;
  }
  for (const button of nodes.navButtons) {
    button.classList.toggle("is-active", button.dataset.view === name);
  }
}

function wireWindowControls() {
  nodes.barMode.textContent = isDesktop ? "سطح المكتب" : "وضع المتصفح";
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

function renderStages(stages) {
  nodes.navStages.replaceChildren();
  for (const stage of stages) {
    const item = document.createElement("div");
    item.className = "nav-item nav-item--soon";
    item.title = "يُفتح في مرحلة لاحقة";

    const order = document.createElement("span");
    order.className = "nav-order";
    order.textContent = String(stage.index + 1).padStart(2, "0");

    const label = document.createTextNode(stage.label);

    const soon = document.createElement("span");
    soon.className = "chip chip--muted";
    soon.textContent = "قريباً";

    item.append(order, label, soon);
    nodes.navStages.append(item);
  }
}

async function boot() {
  wireWindowControls();
  for (const button of nodes.navButtons) {
    button.addEventListener("click", () => showView(button.dataset.view));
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

  try {
    const [meta, health] = await Promise.all([api.meta(), api.health()]);
    renderStages(meta.stages);
    nodes.barVersion.textContent = `v${health.version}`;
    paintEngine("online", "المحرّك متصل");
  } catch (error) {
    paintEngine("offline", "المحرّك غير متصل");
    nodes.barVersion.textContent = "—";
    console.warn("engine unavailable", error);
  }
}

boot();
