/* Schwebende Taskleiste – Aufbau nach Wallura 2.3.0 (`_build_bar`,
 * `_build_side_bar`, `_bar_actions`, `_bar_glyph`, `_bar_poll`).
 *
 * Die Rust-Seite liefert den Zustand (`bar_state`), die Symbole als rohe
 * RGBA-Pixel (`bar_icon`) und führt Aktionen aus (`bar_action`). Gezeichnet
 * wird im 2-Sekunden-Takt wie `_bar_poll` in 2.3.0.
 */

const tauri = window.__TAURI__ || {};
const invoke = (cmd, args = {}) => tauri.core.invoke(cmd, args);
const listen = (name, callback) => {
  if (tauri.event && tauri.event.listen) tauri.event.listen(name, (event) => callback(event.payload));
};

/* `_bar_glyph` (wallura.py:5773): Menü-Symbol → MDL2-Glyphe. */
const GLYPH = {
  play: "\uE768",
  pause: "\uE769",
  next: "\uE893",
  stop: "\uE71A",
  home: "\uE80F",
  close: "\uE711",
  media: "\uE8D6",
};

/* `_bar_add_status` (wallura.py:5969): vier Windows-Seiten. */
const STATUS_BUTTONS = [
  ["\uE774", "ms-settings:network", "Netzwerk"],
  ["\uE767", "ms-settings:sound", "Lautstärke"],
  ["\uEA8F", "ms-settings:notifications", "Mitteilungen"],
  ["\uE70E", "ms-settings:taskbar", "Taskleiste"],
];

const iconCache = new Map();
let signature = "";

function node(tag, className) {
  const element = document.createElement(tag);
  if (className) element.className = className;
  return element;
}

function glyph(symbol) {
  const span = node("span", "glyph");
  span.textContent = symbol;
  return span;
}

function chip(symbol, options = {}) {
  const button = node("button", "chip" + (options.className ? " " + options.className : ""));
  button.type = "button";
  if (options.title) button.title = options.title;
  if (options.action) button.dataset.action = options.action;
  if (options.value) button.dataset.value = options.value;
  button.appendChild(glyph(symbol));
  return button;
}

function section(className) {
  return node("div", "section " + className);
}

function separator() {
  return node("div", "sep");
}

function styleSlug(style) {
  switch (style) {
    case "Leiste": return "leiste";
    case "Kreis": return "kreis";
    default: return "blase";
  }
}

/* --------------------------------------------------------------- Aufbau */

function actionChips(state) {
  const chips = [];
  const paused = !!state.paused;
  chips.push(chip(paused ? GLYPH.play : GLYPH.pause, {
    action: "pause",
    title: paused ? "Weiter" : "Pause",
  }));
  chips.push(chip(GLYPH.next, { action: "next", title: "Nächstes Wallpaper" }));
  chips.push(chip(GLYPH.stop, { action: "stop", title: "Wallpaper stoppen" }));
  return chips;
}

function mediaSection(state) {
  const media = state.media || {};
  const wrap = section("media media-start");
  const cover = node("button", "chip cover");
  cover.type = "button";
  cover.dataset.action = "media";
  cover.title = media.title || "Keine Wiedergabe";
  const holder = node("span", "holder");
  holder.appendChild(glyph(GLYPH.media));
  cover.appendChild(holder);
  wrap.appendChild(cover);
  const play = chip(media.playing ? GLYPH.pause : GLYPH.play, {
    className: "play",
    action: "media",
    title: media.title || "Keine Wiedergabe",
  });
  wrap.appendChild(play);
  return wrap;
}

function statusSection() {
  const wrap = section("status");
  for (const [symbol, uri, title] of STATUS_BUTTONS) {
    wrap.appendChild(chip(symbol, { action: "uri", value: uri, title }));
  }
  return wrap;
}

function appButton(app) {
  const button = node("button", "chip app" + (app.active ? " active" : ""));
  button.type = "button";
  button.dataset.action = "switch";
  button.dataset.value = String(app.hwnd);
  button.dataset.pid = String(app.pid);
  button.title = app.title || "";
  const letter = node("span", "letter");
  letter.textContent = (app.title || "?").trim().slice(0, 1).toUpperCase() || "?";
  button.appendChild(letter);
  const mark = node("span", "mark");
  button.appendChild(mark);
  if (iconCache.has(app.pid)) {
    applyIcon(button, iconCache.get(app.pid));
  } else {
    loadIcon(app, button);
  }
  return button;
}

function applyIcon(button, url) {
  if (!url) return;
  const image = node("img");
  image.src = url;
  image.alt = "";
  image.draggable = false;
  const letter = button.querySelector(".letter");
  if (letter) letter.replaceWith(image);
}

async function loadIcon(app, button) {
  try {
    const data = await invoke("bar_icon", { pid: app.pid });
    if (!data || !data.pixels || !data.w || !data.h) {
      iconCache.set(app.pid, null);
      return;
    }
    const canvas = document.createElement("canvas");
    canvas.width = data.w;
    canvas.height = data.h;
    const context = canvas.getContext("2d");
    const image = context.createImageData(data.w, data.h);
    image.data.set(new Uint8ClampedArray(data.pixels));
    context.putImageData(image, 0, 0);
    const url = canvas.toDataURL("image/png");
    iconCache.set(app.pid, url);
    applyIcon(button, url);
  } catch (error) {
    iconCache.set(app.pid, null);
  }
}

/* `_build_bar` / `_build_side_bar` */
function build(state) {
  const bar = document.getElementById("bar");
  bar.replaceChildren();
  const side = state.side === "Links" || state.side === "Rechts";
  const circle = state.style === "Kreis" && !side;
  const apps = Array.isArray(state.apps) ? state.apps : [];

  if (circle) {
    const actions = actionChips(state);
    const wrap = section("actions");
    wrap.appendChild(actions[0]);
    bar.appendChild(wrap);
    return;
  }

  if (side) {
    if (state.media_on) {
      bar.appendChild(mediaSection(state));
      bar.appendChild(separator());
    }
    const actions = section("actions");
    for (const button of actionChips(state)) actions.appendChild(button);
    bar.appendChild(actions);
    if (state.apps_on && apps.length) {
      const list = section("apps");
      for (const app of apps) list.appendChild(appButton(app));
      bar.appendChild(list);
    }
    if (state.status_on) bar.appendChild(statusSection());
    const end = section("end");
    end.appendChild(chip(GLYPH.home, { action: "home", title: "Wallura öffnen" }));
    end.appendChild(chip(GLYPH.close, { action: "close", className: "muted", title: "Taskleiste aus" }));
    bar.appendChild(end);
    return;
  }

  const actions = section("actions");
  for (const button of actionChips(state)) actions.appendChild(button);
  bar.appendChild(actions);

  if (state.apps_on && apps.length) {
    bar.appendChild(separator());
    const list = section("apps");
    for (const app of apps) list.appendChild(appButton(app));
    bar.appendChild(list);
  }
  if (state.media_on) {
    bar.appendChild(separator());
    bar.appendChild(mediaSection(state));
  }
  if (state.status_on) {
    bar.appendChild(separator());
    bar.appendChild(statusSection());
  }
  bar.appendChild(separator());
  const end = section("end");
  end.appendChild(chip(GLYPH.home, { action: "home", title: "Wallura öffnen" }));
  end.appendChild(chip(GLYPH.close, { action: "close", className: "muted", title: "Taskleiste aus" }));
  bar.appendChild(end);
}

/* ------------------------------------------------------------- Zeichnen */

function render(state) {
  if (!state) return;
  const side = state.side === "Links" || state.side === "Rechts";
  document.body.className = "style-" + styleSlug(state.style) + (side ? " side" : "");
  const next = JSON.stringify([
    state.style, state.side, state.apps_on, state.media_on, state.status_on,
    state.paused, state.media && state.media.playing,
    (state.apps || []).map((app) => [app.hwnd, app.title]),
  ]);
  if (next !== signature) {
    signature = next;
    build(state);
    return;
  }
  // Nur Markierung und Play/Pause auffrischen (kein Neuaufbau, kein Flackern).
  const active = new Set((state.apps || []).filter((app) => app.active).map((app) => app.hwnd));
  for (const button of document.querySelectorAll(".app")) {
    const hwnd = Number(button.dataset.value);
    button.classList.toggle("active", active.has(hwnd));
  }
}

async function refresh() {
  try {
    const state = await invoke("bar_state");
    if (state) render(state);
  } catch (error) {
    /* Leiste bleibt stehen; der nächste Takt versucht es erneut. */
  }
}

/* -------------------------------------------------------------- Bedienung */

document.getElementById("bar").addEventListener("click", (event) => {
  const target = event.target.closest("[data-action]");
  if (!target) return;
  const action = target.dataset.action;
  const value = target.dataset.value || null;
  invoke("bar_action", { action, value }).catch((error) => {
    console.error(error);
  });
});

/* Ziehen am Hintergrund – 2.3.0 verschiebt die Leiste mit der Maus
   (wallura.py:5867-5905) und merkt sich bar.x/bar.y. */
document.getElementById("bar").addEventListener("pointerdown", (event) => {
  if (event.button !== 0) return;
  if (event.target.closest("[data-action]")) return;
  invoke("bar_drag").catch(() => {});
});

listen("bar-state", (payload) => render(payload));
refresh();
setInterval(refresh, 2000);
