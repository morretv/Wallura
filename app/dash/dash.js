/* Wallura – Dein Schreibtisch (Handy).
 *
 * Die Seite redet ausschließlich mit dem PC im selben WLAN. Jede Anfrage
 * braucht das Gerätetoken aus der Kopplung; ohne Token gibt es nur die
 * Kopplungsansicht.
 */
"use strict";

const TOKEN_KEY = "wallura-dash-token";
const NAME_KEY = "wallura-dash-name";

const ACTIONS = {
  shutdown: {
    label: "PC herunterfahren", glyph: "⏻", danger: true,
    confirm: "Der PC wird heruntergefahren. Nicht gespeicherte Arbeit geht verloren.",
  },
  restart: {
    label: "PC neu starten", glyph: "↻", danger: true,
    confirm: "Der PC wird neu gestartet. Nicht gespeicherte Arbeit geht verloren.",
  },
  lock: {
    label: "PC sperren", glyph: "🔒", danger: true,
    confirm: "Der PC wird gesperrt.",
  },
  wallpaper_next: { label: "Nächstes Wallpaper", glyph: "⏭" },
  wallpaper_stop: { label: "Wallpaper stoppen", glyph: "⏹" },
  media_play_pause: { label: "Pause / Weiter", glyph: "⏯" },
};

const SHORTCUTS = {
  Gaming: ["open_app", "wallpaper_next", "lock", "shutdown"],
  Arbeit: ["lock", "open_app", "restart", "shutdown"],
  Klassisch: ["lock", "wallpaper_next", "shutdown"],
};

let token = localStorage.getItem(TOKEN_KEY) || "";
let socket = null;
let retry = 0;
let retryTimer = null;
let latest = null;
let shortcutSignature = "";
let coverKey = "";

const $ = (id) => document.getElementById(id);

// ---------------------------------------------------------------- Anfragen
function api(path, options = {}) {
  const opts = Object.assign({ headers: {} }, options);
  opts.headers = Object.assign({ "Content-Type": "application/json" }, options.headers || {});
  if (token) opts.headers.Authorization = "Bearer " + token;
  return fetch(path, opts).then(async (response) => {
    const text = await response.text();
    let data = {};
    try { data = text ? JSON.parse(text) : {}; } catch (_) { data = {}; }
    if (!response.ok) {
      const error = new Error(data.error || "Der PC hat nicht geantwortet (" + response.status + ").");
      error.status = response.status;
      throw error;
    }
    return data;
  });
}

function toast(text, isError) {
  const node = $("toast");
  node.textContent = text;
  node.classList.toggle("err", !!isError);
  node.hidden = false;
  clearTimeout(toast.timer);
  toast.timer = setTimeout(() => { node.hidden = true; }, 3200);
}

// ---------------------------------------------------------------- Koppeln
function showPair(message) {
  closeSocket();
  $("app").hidden = true;
  $("pair").hidden = false;
  $("pair-error").textContent = message || "";
  const params = new URLSearchParams(location.search);
  const code = params.get("code");
  if (code && /^\d{6}$/.test(code)) {
    $("pair-code").value = code;
    pair().catch(() => {});
  }
}

async function pair() {
  const code = $("pair-code").value.trim();
  const name = $("pair-name").value.trim() || "Handy";
  if (!/^\d{6}$/.test(code)) {
    $("pair-error").textContent = "Bitte den sechsstelligen Code vom PC eingeben.";
    return;
  }
  $("pair-error").textContent = "";
  try {
    const data = await api("/api/pair", {
      method: "POST",
      body: JSON.stringify({ code, name }),
    });
    token = data.token;
    localStorage.setItem(TOKEN_KEY, token);
    localStorage.setItem(NAME_KEY, data.name || name);
    history.replaceState(null, "", "/");
    start();
  } catch (error) {
    $("pair-error").textContent = error.message;
  }
}

// ---------------------------------------------------------------- Verbindung
function closeSocket() {
  clearTimeout(retryTimer);
  retryTimer = null;
  if (socket) {
    const old = socket;
    socket = null;
    try { old.close(); } catch (_) {}
  }
}

function setStatus(online) {
  $("status").classList.toggle("off", !online);
  $("status-text").textContent = online ? "Verbunden" : "Nicht verbunden";
}

function connect() {
  closeSocket();
  const scheme = location.protocol === "https:" ? "wss" : "ws";
  const url = scheme + "://" + location.host + "/api/ws?t=" + encodeURIComponent(token);
  let opened = false;
  try {
    socket = new WebSocket(url);
  } catch (_) {
    scheduleReconnect();
    return;
  }
  socket.onopen = () => {
    opened = true;
    retry = 0;
    setStatus(true);
  };
  socket.onmessage = (event) => {
    try {
      render(JSON.parse(event.data));
    } catch (_) {}
  };
  socket.onclose = () => {
    setStatus(false);
    socket = null;
    if (!opened) {
      // Vielleicht wurde das Gerät widerrufen – dann zurück zum Koppeln.
      api("/api/state").catch((error) => {
        if (error.status === 401) {
          localStorage.removeItem(TOKEN_KEY);
          token = "";
          showPair("Die Kopplung wurde am PC entfernt. Bitte neu koppeln.");
        } else {
          scheduleReconnect();
        }
      });
      return;
    }
    scheduleReconnect();
  };
  socket.onerror = () => {};
}

function scheduleReconnect() {
  clearTimeout(retryTimer);
  const delay = Math.min(10000, 700 * Math.pow(1.7, retry));
  retry = Math.min(retry + 1, 8);
  retryTimer = setTimeout(() => {
    if (token) connect();
  }, delay);
}

function start() {
  $("pair").hidden = true;
  $("app").hidden = false;
  setStatus(false);
  api("/api/state")
    .then((data) => {
      render(data);
      connect();
    })
    .catch((error) => {
      if (error.status === 401) {
        localStorage.removeItem(TOKEN_KEY);
        token = "";
        showPair("Die Kopplung ist nicht mehr gültig. Bitte neu koppeln.");
      } else {
        toast(error.message, true);
        scheduleReconnect();
      }
    });
}

// ---------------------------------------------------------------- Zeichnen
function render(data) {
  latest = data;
  document.body.dataset.profile = data.profile || "Gaming";
  for (const button of document.querySelectorAll(".profile")) {
    button.setAttribute("aria-selected", String(button.dataset.profile === data.profile));
  }
  $("host").textContent = (data.host || "PC") +
    ((data.live && data.live.monitors) ? " · " + data.live.monitors + " Monitor(e)" : " · Wallpaper");
  $("clock-time").textContent = data.time || "--:--";
  $("clock-day").textContent = data.weekday || "";
  $("clock-date").textContent = data.date || "";

  const live = data.live || {};
  $("player-title").textContent = live.title || "Kein Wallpaper aktiv";
  $("player-artist").textContent = live.artist || (live.monitors ? live.monitors + " Monitor(e)" : "Wallura");
  $("btn-play").textContent = live.playing ? "⏸" : "▶";
  $("btn-play").setAttribute("aria-label", live.playing ? "Pausieren" : "Weiterspielen");

  const progress = $("progress");
  const bar = $("progress-bar");
  if (typeof live.progress === "number" && live.progress > 0 && live.progress <= 1) {
    progress.classList.remove("unknown");
    bar.style.width = Math.round(live.progress * 100) + "%";
  } else {
    progress.classList.add("unknown");
    bar.style.width = "0";
  }

  if (live.cover && token) {
    const key = (live.title || "") + "|" + token;
    if (key !== coverKey) {
      coverKey = key;
      const image = $("cover");
      image.onload = () => { image.hidden = false; $("cover-fallback").hidden = true; };
      image.onerror = () => { image.hidden = true; $("cover-fallback").hidden = false; };
      image.src = "/api/cover?t=" + encodeURIComponent(token);
    }
  } else {
    $("cover").hidden = true;
    $("cover-fallback").hidden = false;
  }

  $("cpu-value").textContent = Math.round(data.cpu || 0) + " %";
  $("ram-value").textContent = Math.round(data.ram || 0) + " %";
  $("cpu-bar").style.width = Math.max(0, Math.min(100, data.cpu || 0)) + "%";
  $("ram-bar").style.width = Math.max(0, Math.min(100, data.ram || 0)) + "%";

  buildShortcuts(data);
}

function buildShortcuts(data) {
  const allowed = new Set(data.allowed || []);
  const apps = data.apps || [];
  const list = (SHORTCUTS[data.profile] || SHORTCUTS.Gaming)
    .filter((action) => action !== "open_app" || (allowed.has("open_app") && apps.length))
    .map((action) => ({ action, app: "" }));
  for (const app of apps) list.push({ action: "open_app", app: app.id, label: app.label });

  const signature = data.profile + "|" + [...allowed].sort().join(",") + "|" +
    apps.map((app) => app.id + ":" + app.label).join(",");
  if (signature === shortcutSignature) {
    // Nur die Schaltflächen sperren/entsperren, nicht neu bauen.
    for (const node of document.querySelectorAll(".shortcut")) {
      node.disabled = !allowed.has(node.dataset.action);
    }
    return;
  }
  shortcutSignature = signature;

  const root = $("shortcuts");
  root.replaceChildren();
  const seen = new Set();
  for (const entry of list) {
    const action = entry.action;
    const key = action + ":" + entry.app;
    if (seen.has(key)) continue;
    seen.add(key);
    const meta = ACTIONS[action] || { label: action, glyph: "•" };
    const node = document.createElement("button");
    node.className = "shortcut" + (meta.danger ? " danger" : "");
    node.dataset.action = action;
    if (entry.app) node.dataset.app = entry.app;
    node.disabled = !allowed.has(action);
    if (node.disabled) node.title = "Am PC nicht freigegeben";
    const glyph = document.createElement("span");
    glyph.className = "glyph";
    glyph.textContent = meta.glyph;
    const label = document.createElement("span");
    label.textContent = entry.label || meta.label;
    node.append(glyph, label);
    root.appendChild(node);
  }
  if (!root.children.length) {
    const hint = document.createElement("p");
    hint.className = "pair-hint";
    hint.textContent = "Der PC hat noch keine Verknüpfungen freigegeben.";
    root.appendChild(hint);
  }
}

// ---------------------------------------------------------------- Aktionen
async function runAction(action, app) {
  const meta = ACTIONS[action] || {};
  if (meta.confirm) {
    const ok = await ask(meta.label, meta.confirm);
    if (!ok) return;
  }
  try {
    const result = await api("/api/action", {
      method: "POST",
      body: JSON.stringify({ action, app: app || "", confirm: !!meta.confirm }),
    });
    toast(result.message || "Ausgeführt.");
  } catch (error) {
    toast(error.message, true);
  }
}

function ask(title, text) {
  const dialog = $("confirm");
  $("confirm-title").textContent = title || "Bestätigen";
  $("confirm-text").textContent = text || "";
  if (typeof dialog.showModal !== "function") {
    return Promise.resolve(window.confirm(text || title));
  }
  return new Promise((resolve) => {
    const done = (value) => {
      dialog.close();
      $("confirm-yes").removeEventListener("click", yes);
      $("confirm-no").removeEventListener("click", no);
      dialog.removeEventListener("cancel", cancel);
      resolve(value);
    };
    const yes = () => done(true);
    const no = () => done(false);
    const cancel = (event) => { event.preventDefault(); done(false); };
    $("confirm-yes").addEventListener("click", yes);
    $("confirm-no").addEventListener("click", no);
    dialog.addEventListener("cancel", cancel);
    dialog.showModal();
  });
}

// ---------------------------------------------------------------- Start
$("pair-go").addEventListener("click", () => pair());
$("pair-code").addEventListener("keydown", (event) => {
  if (event.key === "Enter") pair();
});
$("pair-code").addEventListener("input", () => {
  const value = $("pair-code").value.replace(/\D/g, "").slice(0, 6);
  if ($("pair-code").value !== value) $("pair-code").value = value;
});

$("profiles").addEventListener("click", (event) => {
  const button = event.target.closest(".profile");
  if (!button) return;
  const profile = button.dataset.profile;
  document.body.dataset.profile = profile;
  api("/api/profile", { method: "POST", body: JSON.stringify({ profile }) })
    .then((data) => render(data))
    .catch((error) => toast(error.message, true));
});

$("shortcuts").addEventListener("click", (event) => {
  const button = event.target.closest(".shortcut");
  if (!button || button.disabled) return;
  runAction(button.dataset.action, button.dataset.app);
});

for (const id of ["btn-play", "btn-next"]) {
  $(id).addEventListener("click", () => {
    const node = $(id);
    if (node.disabled) return;
    runAction(node.dataset.action);
  });
}

$("disconnect").addEventListener("click", async () => {
  if (!(await ask("Kopplung entfernen", "Dieses Handy wird vom PC getrennt. Zum Steuern ist danach ein neuer Code nötig."))) return;
  localStorage.removeItem(TOKEN_KEY);
  token = "";
  closeSocket();
  showPair("Kopplung entfernt.");
});

document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "visible" && token && !socket) {
    connect();
  }
});

window.addEventListener("online", () => { if (token && !socket) connect(); });

if (token) {
  start();
} else {
  showPair("");
}
