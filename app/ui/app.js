"use strict";

/* Wallura – Oberfläche der Rust-Fassung.
 * Alle sichtbaren Texte stammen aus Wallura 2.3.0 (wallura.py, Tag v2.3.0).
 * Die Rust-Seite wird ausschließlich über invoke() angesprochen. */

const tauri = window.__TAURI__ || {};
const invoke = (cmd, args = {}) => tauri.core.invoke(cmd, args);
const listen = (name, cb) => {
  if (tauri.event && tauri.event.listen) tauri.event.listen(name, (event) => cb(event.payload));
};

const ADMIN_NAME = "MorreTv";
const LOOKS = ["Standard", "Mitternacht", "Neon", "Ruhig"];
const ICON_STYLES = ["Blau", "Neon", "Violett", "Gold", "Mint", "Anthrazit"];
const BAR_STYLES = ["Blase", "Leiste", "Kreis"];
const BAR_SIDES = ["Aus", "Links", "Rechts"];
const DESK_THEMES = ["Anime-Dämmerung", "Neon-Auto", "Bergmorgen", "Neon-Wellen"];
const DESK_POS = ["Unten links", "Unten rechts", "Unten mitte", "Oben links", "Oben rechts"];
const DESK_COLORS = ["Weiß", "Anthrazit", "Akzent", "Gold", "Mint", "Rosé"];
const DESK_FONTS = [
  "Segoe UI", "Segoe UI Semibold", "Segoe UI Light", "Arial", "Arial Black", "Verdana",
  "Tahoma", "Trebuchet MS", "Calibri", "Georgia", "Times New Roman", "Consolas",
  "Courier New", "Impact", "Comic Sans MS", "Segoe UI Variable", "Bahnschrift", "Cambria",
  "Candara", "Corbel", "Constantia", "Franklin Gothic", "Palatino Linotype", "Rockwell",
  "Century Gothic", "Cascadia Mono", "Gabriola",
];
const DAY_CLOCK_STYLES = ["Gestapelt", "Uhr groß", "Kompakt", "Nur Uhrzeit"];
const DAY_CLOCK_HINT = {
  "Gestapelt": "Wochentag, Datum und Uhrzeit untereinander – drei große Zeilen.",
  "Uhr groß": "Uhrzeit sehr groß, Datum klein darunter.",
  "Kompakt": "Uhrzeit und Datum in einer Zeile.",
};
const QUALITIES = ["720", "1080", "1440", "2160"];

const SORT_LABELS = {
  new: "Zuletzt hinzugefügt",
  az: "Titel A–Z",
  plays: "Meistgesehen",
  fav: "Favoriten zuerst",
};
const KIND_LABELS = { local: "Lokal", youtube: "YouTube", web: "Web" };

let state = null;
let page = "library";
let searchText = "";
let searchTimer = null;
let volumeTimer = null;
let settingsSignature = "";
let settingsQuery = "";
let deskSignature = "";
let deskImage = null;
let deskTimer = null;
let viewMode = "grid";
try { viewMode = localStorage.getItem("wallura.view") === "list" ? "list" : "grid"; } catch (e) {}
let selecting = false;
const selectedIds = new Set();
let lastVolume = 0;
let palette = null;
let clickTimer = null;

// ------------------------------------------------------------------ Helfer

function el(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

// Einheitliche Symbole (24×24, Linienstärke aus app.css).
const ICON_PATHS = {
  library: '<rect x="3" y="3" width="7.5" height="7.5" rx="2"/><rect x="13.5" y="3" width="7.5" height="7.5" rx="2"/><rect x="3" y="13.5" width="7.5" height="7.5" rx="2"/><rect x="13.5" y="13.5" width="7.5" height="7.5" rx="2"/>',
  desk: '<rect x="2.5" y="4" width="19" height="13" rx="3"/><path d="M8 21h8M12 17v4"/>',
  settings: '<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2.2"/><circle cx="9" cy="17" r="2.2"/>',
  search: '<circle cx="11" cy="11" r="6.5"/><path d="m16 16 4.5 4.5"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  link: '<path d="M10 14a4.5 4.5 0 0 0 6.4 0l3-3a4.5 4.5 0 0 0-6.4-6.4l-1.3 1.3"/><path d="M14 10a4.5 4.5 0 0 0-6.4 0l-3 3a4.5 4.5 0 0 0 6.4 6.4l1.3-1.3"/>',
  play: '<path d="M7 5.5 18 12 7 18.5z" fill="currentColor" stroke="none"/>',
  pause: '<path d="M9 5.5v13M15 5.5v13"/>',
  edit: '<path d="M4 20h4l10.5-10.5a2.1 2.1 0 0 0-3-3L5 17v3z"/><path d="m13.5 6.5 3 3"/>',
  star: '<path d="m12 3 2.7 5.5 6.1.9-4.4 4.3 1 6-5.4-2.8-5.4 2.8 1-6L3.2 9.4l6.1-.9z"/>',
  download: '<path d="M12 4v11M8 11l4 4 4-4M5 20h14"/>',
  trash: '<path d="M4 7h16M9 7V5a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2M6.5 7l.8 12a1 1 0 0 0 1 1h7.4a1 1 0 0 0 1-1l.8-12M10 11v5M14 11v5"/>',
  close: '<path d="M6 6l12 12M18 6 6 18"/>',
  check: '<path d="m5 12.5 4.5 4.5L19 7.5"/>',
  grid: '<rect x="4" y="4" width="6.5" height="6.5" rx="1.5"/><rect x="13.5" y="4" width="6.5" height="6.5" rx="1.5"/><rect x="4" y="13.5" width="6.5" height="6.5" rx="1.5"/><rect x="13.5" y="13.5" width="6.5" height="6.5" rx="1.5"/>',
  list: '<path d="M9 6h11M9 12h11M9 18h11"/><circle cx="4.5" cy="6" r="1.2" class="fill"/><circle cx="4.5" cy="12" r="1.2" class="fill"/><circle cx="4.5" cy="18" r="1.2" class="fill"/>',
  shuffle: '<path d="M3 7h3.5c4 0 5.5 10 9.5 10H21M21 17l-3-3M21 17l-3 3M3 17h3.5c1.3 0 2.3-1 3.2-2.4M13.6 8.3C14.4 7.5 15.3 7 16 7h5M21 7l-3-3M21 7l-3 3"/>',
  select: '<rect x="3.5" y="3.5" width="17" height="17" rx="4"/><path d="m8 12 2.6 2.6L16 9"/>',
  clock: '<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/>',
  hdd: '<rect x="3" y="5" width="18" height="14" rx="3"/><path d="M3 13h18M7 16h.5M11 16h.5"/>',
  layers: '<path d="m12 3 9 5-9 5-9-5z"/><path d="m3 13 9 5 9-5"/>',
  film: '<rect x="3" y="4" width="18" height="16" rx="3"/><path d="M7 4v16M17 4v16M3 9h4M3 15h4M17 9h4M17 15h4"/>',
  keyboard: '<rect x="2.5" y="6" width="19" height="12" rx="3"/><path d="M6 10h.01M9.5 10h.01M13 10h.01M16.5 10h.01M7 14h10"/>',
  volume: '<path d="M4 9.5h3.5L12 5.5v13l-4.5-4H4z"/><path d="M15.5 9a4.2 4.2 0 0 1 0 6"/>',
  user: '<circle cx="12" cy="8" r="4"/><path d="M4 20c.8-3.6 4-5.5 8-5.5s7.2 1.9 8 5.5"/>',
  info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 8h.01"/>',
};

function icon(name, size) {
  const node = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  node.setAttribute("viewBox", "0 0 24 24");
  node.setAttribute("aria-hidden", "true");
  if (size) {
    node.style.width = size + "px";
    node.style.height = size + "px";
  }
  node.innerHTML = ICON_PATHS[name] || "";
  return node;
}

function button(label, kind, onClick, extra) {
  const node = el("button", "btn " + kind, label);
  if (extra) {
    if (extra.width) node.style.width = extra.width + "px";
    if (extra.height) node.style.height = extra.height + "px";
    if (extra.title) node.title = extra.title;
    if (extra.className) node.className += " " + extra.className;
    if (extra.icon) node.insertBefore(icon(extra.icon), node.firstChild);
    if (extra.ariaLabel) node.setAttribute("aria-label", extra.ariaLabel);
  }
  node.addEventListener("click", onClick);
  return node;
}

function iconButton(iconName, title, onClick, extra) {
  const node = el("button", "btn ghost icon" + (extra && extra.className ? " " + extra.className : ""));
  node.type = "button";
  node.title = title;
  node.setAttribute("aria-label", title);
  node.appendChild(icon(iconName));
  node.addEventListener("click", onClick);
  return node;
}

function section(parent, title, desc) {
  const box = el("section", "section");
  const head = el("div", "section-head");
  head.appendChild(el("div", "rail"));
  const texts = el("div");
  texts.appendChild(el("h2", null, title));
  if (desc) texts.appendChild(el("p", null, desc));
  head.appendChild(texts);
  box.appendChild(head);
  parent.appendChild(box);
  return box;
}

function row(parent, title, desc) {
  const node = el("div", "row");
  const texts = el("div", "text");
  texts.appendChild(el("div", "title", title));
  if (desc) texts.appendChild(el("div", "desc", desc));
  node.appendChild(texts);
  parent.appendChild(node);
  return node;
}

function note(parent, text, accent) {
  const node = el("div", "section-note" + (accent ? " accent" : ""), text);
  parent.appendChild(node);
  return node;
}

function selectControl(options, value, onChange, wide) {
  const wrap = el("div", "control" + (wide ? " wide" : ""));
  const select = el("select");
  for (const [label, val] of options) {
    const option = el("option", null, label);
    option.value = String(val);
    if (String(val) === String(value)) option.selected = true;
    select.appendChild(option);
  }
  select.addEventListener("change", () => {
    const chosen = options.find(([, val]) => String(val) === select.value);
    if (chosen) onChange(chosen[1]);
  });
  wrap.appendChild(select);
  return wrap;
}

function switchControl(checked, onChange) {
  const wrap = el("div", "control");
  const label = el("label", "switch");
  const input = el("input");
  input.type = "checkbox";
  input.checked = !!checked;
  input.addEventListener("change", () => onChange(input.checked));
  label.appendChild(input);
  label.appendChild(el("span", "track"));
  wrap.appendChild(label);
  return wrap;
}

function textControl(value, placeholder, onCommit) {
  const wrap = el("div", "control wide");
  const input = el("input");
  input.type = "text";
  input.value = value || "";
  input.placeholder = placeholder || "";
  input.addEventListener("change", () => onCommit(input.value));
  input.addEventListener("keydown", (event) => {
    if (event.key === "Enter") input.blur();
  });
  wrap.appendChild(input);
  return wrap;
}

function rangeControl(value, min, max, onChange) {
  const wrap = el("div", "control");
  const output = el("span", null, Math.round(value) + " px");
  output.style.cssText = "font-size:11px;color:var(--muted);width:52px;text-align:right";
  const input = el("input");
  input.type = "range";
  input.min = String(min);
  input.max = String(max);
  input.step = "1";
  input.value = String(value);
  input.addEventListener("input", () => {
    output.textContent = input.value + " px";
  });
  input.addEventListener("change", () => onChange(Number(input.value)));
  wrap.appendChild(input);
  wrap.appendChild(output);
  return wrap;
}

function setSetting(key, value) {
  return invoke("set_setting", { key, value })
    .then(refresh)
    .catch((error) => toast(errorText(error), true));
}

function roleLabel(role) {
  return role === "admin" ? "Administrator" : "Nutzer";
}

function errorText(error) {
  if (error === null || error === undefined) return "";
  if (typeof error === "string") return error;
  return error.message || String(error);
}

// ------------------------------------------------------------------ Laden und Zeichnen

async function refresh() {
  try {
    state = await invoke("state");
  } catch (error) {
    toast(errorText(error), true);
    return;
  }
  render();
}

function render() {
  if (!state) return;
  if (Number(state.config.volume) > 0) lastVolume = Number(state.config.volume);
  renderSidebar();
  renderBanners();
  renderLibrary();
  renderSettings();
  renderDesk();
  renderPlayer();
  document.getElementById("app-version").textContent = "Version " + state.version;
}

function renderSidebar() {
  const account = state.account;
  const avatar = document.getElementById("user-avatar");
  const stateLabel = document.getElementById("user-state");
  const nameLabel = document.getElementById("user-name");
  const roleNode = document.getElementById("user-role");
  const userBtn = document.getElementById("user-btn");

  if (account) {
    const name = (account.name || "Gast").trim();
    avatar.textContent = (name[0] || "G").toUpperCase();
    avatar.className = "avatar signed";
    stateLabel.textContent = "ANGEMELDET";
    nameLabel.textContent = name;
    roleNode.textContent = roleLabel(account.role);
    roleNode.className = "userrole";
    userBtn.textContent = "Abmelden";
    userBtn.onclick = () => invoke("logout").then(refresh).catch((e) => toast(errorText(e), true));
  } else {
    avatar.textContent = "G";
    avatar.className = "avatar";
    stateLabel.textContent = "GASTMODUS";
    nameLabel.textContent = "Gast";
    roleNode.textContent = "Ohne Konto";
    roleNode.className = "userrole";
    userBtn.textContent = "Anmelden";
    userBtn.onclick = showLogin;
  }

  renderMonitorPreview();
  document.getElementById("monitor-all").onclick = () => setSetting("monitor", "all");
}

/// Monitor-Vorschau wie in 2.3.0: alle Monitore in ihrer echten Anordnung,
/// jeder mit dem Wallpaper-Bild, das auf ihm läuft. Klick wählt das Ziel.
function renderMonitorPreview() {
  const preview = document.getElementById("monitor-preview");
  if (!preview) return;
  preview.replaceChildren();
  const monitors = (state.monitors || []).slice().sort((a, b) => a.index - b.index);
  const target = String(state.config.monitor);
  const hint = document.getElementById("monitor-hint");
  if (!monitors.length) {
    preview.classList.add("empty");
    if (hint) hint.textContent = "Keine Monitore gefunden";
    return;
  }
  preview.classList.remove("empty");

  const W = 400, H = 200, M = 10;
  const left = Math.min(...monitors.map((m) => m.x));
  const top = Math.min(...monitors.map((m) => m.y));
  const right = Math.max(...monitors.map((m) => m.x + m.width));
  const bottom = Math.max(...monitors.map((m) => m.y + m.height));
  const scale = Math.min((W - 2 * M) / Math.max(1, right - left), (H - 2 * M) / Math.max(1, bottom - top));
  const ox = (W - (right - left) * scale) / 2;
  const oy = (H - (bottom - top) * scale) / 2;
  const targets = target === "all"
    ? monitors.map((m) => m.index)
    : [Number(target)];

  const items = state.config.items || [];
  for (const monitor of monitors) {
    const box = el("button", "mon-screen");
    box.type = "button";
    const label = "Monitor " + (monitor.index + 1) + (monitor.primary ? " (Haupt)" : "");
    box.title = label;
    box.setAttribute("aria-label", label + " als Ziel wählen");
    box.style.left = ((ox + (monitor.x - left) * scale) / W * 100) + "%";
    box.style.top = ((oy + (monitor.y - top) * scale) / H * 100) + "%";
    box.style.width = (Math.max(24, monitor.width * scale) / W * 100) + "%";
    box.style.height = (Math.max(24, monitor.height * scale) / H * 100) + "%";

    const assigned = (state.config.assign || {})[String(monitor.index)];
    const item = items.find((entry) => entry.id === assigned);
    if (item) {
      if (item.thumb) {
        box.style.backgroundImage = 'url("' + item.thumb + '")';
      } else {
        box.dataset.monThumb = item.id;
      }
    }
    box.appendChild(el("span", "mon-num", String(monitor.index + 1)));
    if (targets.includes(monitor.index)) box.classList.add("target");
    box.addEventListener("click", () => setSetting("monitor", String(monitor.index)));
    preview.appendChild(box);
  }
  // Bilder ohne Sofort-Vorschau jetzt nachladen (alle Kästen stehen im DOM).
  preview.querySelectorAll("[data-mon-thumb]").forEach((node) => loadThumb(node.dataset.monThumb, null));

  if (hint) {
    if (target === "all") {
      hint.textContent = "Ziel: Alle Monitore";
    } else {
      const chosen = monitors.find((m) => String(m.index) === target);
      hint.textContent = chosen
        ? "Ziel: Monitor " + (chosen.index + 1) + (chosen.primary ? " (Haupt)" : "")
        : "Ziel: Alle Monitore";
    }
  }
}

function renderBanners() {
  const tools = state.tools || {};
  const banner = document.getElementById("tools-banner");
  const missing = [];
  if (!tools.mpv) missing.push("mpv");
  if (!tools.ytdlp) missing.push("yt-dlp");
  if (missing.length) {
    banner.classList.remove("hidden");
    document.getElementById("tools-banner-text").textContent = "Fehlt noch: " + missing.join(", ");
  } else {
    banner.classList.add("hidden");
  }
  document.getElementById("tools-banner-btn").onclick = installTools;

  const update = state.update;
  const updateBanner = document.getElementById("update-banner");
  if (update && update.version) {
    updateBanner.classList.remove("hidden");
    document.getElementById("update-banner-text").textContent = "Update v" + update.version + " ist bereit.";
  } else {
    updateBanner.classList.add("hidden");
  }
  document.getElementById("update-banner-btn").onclick = installUpdate;
}

// ------------------------------------------------------------------ Bibliothek

function kindLabel(kind) {
  return KIND_LABELS[kind] || "?";
}

function visibleItems() {
  const cfg = state.config;
  const query = searchText.trim().toLowerCase();
  const filter = cfg.last_kind || "Alle";
  let items = (cfg.items || []).filter((item) => {
    if (query) {
      const title = (item.title || "").toLowerCase();
      const src = (item.src || "").toLowerCase();
      if (!title.includes(query) && !src.includes(query)) return false;
    }
    if (filter === "★ Favoriten") return !!item.fav;
    const kindFor = { "Lokal": "local", "YouTube": "youtube", "Web": "web" }[filter];
    if (kindFor) return item.kind === kindFor;
    return true;
  });
  const sort = cfg.sort || "new";
  items.sort((a, b) => {
    const titleA = (a.title || "").toLowerCase();
    const titleB = (b.title || "").toLowerCase();
    if (sort === "az") return titleA < titleB ? -1 : titleA > titleB ? 1 : 0;
    if (sort === "plays") {
      return (b.plays || 0) - (a.plays || 0) || (titleA < titleB ? -1 : titleA > titleB ? 1 : 0);
    }
    if (sort === "fav") {
      return (Number(!!b.fav) - Number(!!a.fav)) ||
        (b.plays || 0) - (a.plays || 0) ||
        (titleA < titleB ? -1 : titleA > titleB ? 1 : 0);
    }
    return (b.added || 0) - (a.added || 0);
  });
  return items;
}

function playingMap() {
  const map = new Map();
  for (const entry of state.playing || []) map.set(entry.id, entry);
  return map;
}

function activeLabel(id) {
  const entries = (state.playing || []).filter((entry) => entry.id === id);
  if (!entries.length) return "";
  const monitors = (state.monitors || []).length;
  if (entries.length >= monitors && monitors > 0) return "Alle Monitore";
  return entries.map((entry) => "Monitor " + (entry.monitor + 1)).join(", ");
}

function renderLibrary() {
  const cfg = state.config;
  const items = cfg.items || [];
  const shown = visibleItems();
  const filtered = searchText.trim() !== "" || (cfg.last_kind || "Alle") !== "Alle";
  document.getElementById("library-count").textContent = items.length === 0
    ? ""
    : filtered
      ? shown.length + " von " + items.length + " Wallpaper"
      : items.length + (items.length === 1 ? " Wallpaper" : " Wallpaper");

  // Nur setzen, wenn der Text abweicht – sonst springt der Cursor beim Tippen.
  const searchNode = document.getElementById("search");
  if (searchNode.value !== searchText) searchNode.value = searchText;
  const filters = document.querySelectorAll("#kind-filter button");
  filters.forEach((node) => node.classList.toggle("active", node.dataset.kind === (cfg.last_kind || "Alle")));
  document.getElementById("sort").value = cfg.sort || "new";

  const grid = document.getElementById("library-grid");
  const empty = document.getElementById("library-empty");
  grid.replaceChildren();
  empty.replaceChildren();
  renderStatsRow(items);
  renderViewToggle();
  pruneSelection(items);

  if (items.length === 0) {
    const box = el("div", "empty");
    box.appendChild(icon("film", 34));
    box.appendChild(el("h2", null, "Deine Leinwand ist noch leer"));
    box.appendChild(el("p", null,
      "Füge ein Video, ein Bild oder einen Link (YouTube, Web) hinzu – danach läuft es hinter " +
      "deinen Desktop-Icons, auf einem oder allen Monitoren."));
    const actions = el("div", "actions");
    actions.appendChild(button("Datei hinzufügen", "primary", addFiles, { width: 180, height: 38, icon: "plus" }));
    actions.appendChild(button("Link", "secondary", showAddLink, { width: 130, height: 38, icon: "link" }));
    box.appendChild(actions);
    empty.appendChild(box);
    renderBulkBar();
    return;
  }

  if (shown.length === 0) {
    const box = el("div", "empty");
    box.appendChild(icon("search", 32));
    box.appendChild(el("h2", null, "Keine Treffer"));
    box.appendChild(el("p", null, "Andere Suche oder einen anderen Filter probieren."));
    box.appendChild(button("Filter zurücksetzen", "secondary", resetFilter, { width: 170, height: 36 }));
    empty.appendChild(box);
    renderBulkBar();
    return;
  }

  grid.classList.toggle("list-view", viewMode === "list");
  grid.classList.toggle("selecting", selecting);
  const active = playingMap();
  for (const item of shown) {
    grid.appendChild(libraryCard(item, active.get(item.id)));
  }
  renderBulkBar();
}

function renderStatsRow(items) {
  const row = document.getElementById("stats-row");
  if (!row) return;
  const favorites = items.filter((item) => item.fav).length;
  const local = items.filter((item) => item.kind === "local").length;
  const plays = items.reduce((sum, item) => sum + (Number(item.plays) || 0), 0);
  row.replaceChildren();
  const add = (iconName, value, label, accent) => {
    const pill = el("span", "stat" + (accent ? " accent" : ""));
    pill.appendChild(icon(iconName));
    pill.appendChild(el("b", null, String(value)));
    pill.appendChild(document.createTextNode(" " + label));
    row.appendChild(pill);
  };
  add("layers", items.length, items.length === 1 ? "Wallpaper" : "Wallpaper", false);
  add("star", favorites, favorites === 1 ? "Favorit" : "Favoriten", favorites > 0);
  add("film", local, "lokal", false);
  if (state.stats && typeof state.stats.mb === "number") {
    add("hdd", Math.round(state.stats.mb) + " MB", "Speicher", false);
  }
  if (plays > 0) add("play", plays, "Wiedergaben", false);
}

function renderViewToggle() {
  const gridBtn = document.getElementById("view-grid");
  const listBtn = document.getElementById("view-list");
  if (!gridBtn || !listBtn) return;
  // Die HTML-Symbole bleiben erhalten; nur der aktive Zustand wechselt.
  gridBtn.classList.toggle("active", viewMode !== "list");
  listBtn.classList.toggle("active", viewMode === "list");
  const toggle = document.getElementById("select-toggle");
  if (toggle) toggle.classList.toggle("active", selecting);
}

function setViewMode(mode) {
  viewMode = mode === "list" ? "list" : "grid";
  try { localStorage.setItem("wallura.view", viewMode); } catch (e) {}
  renderViewToggle();
  renderLibrary();
}

const thumbCache = new Map();
const thumbPending = new Set();
const THUMB_CACHE_LIMIT = 24;

function showThumb(thumb, uri) {
  if (thumb.querySelector("img")) return;
  thumb.querySelector(".placeholder")?.remove();
  thumb.querySelector(".triangle")?.remove();
  const image = el("img");
  image.loading = "lazy";
  image.decoding = "async";
  image.src = uri;
  image.alt = "";
  thumb.insertBefore(image, thumb.firstChild);
}

/// Vorschaubilder kommen aus dem Datenordner und werden einmal geholt.
/// Der Cache bleibt begrenzt, damit der Speicher nicht mit der Bibliothek wächst.
function loadThumb(id, thumb) {
  if (thumbCache.has(id)) {
    const uri = thumbCache.get(id);
    if (thumb) showThumb(thumb, uri);
    else {
      document.querySelectorAll("[data-mon-thumb]").forEach((node) => {
        if (node.dataset.monThumb === id) node.style.backgroundImage = 'url("' + uri + '")';
      });
    }
    return;
  }
  if (thumbPending.has(id)) return;
  thumbPending.add(id);
  invoke("thumb", { id }).then((uri) => {
    thumbPending.delete(id);
    if (!uri) return;
    thumbCache.set(id, uri);
    while (thumbCache.size > THUMB_CACHE_LIMIT) {
      thumbCache.delete(thumbCache.keys().next().value);
    }
    // Alle sichtbaren Platzhalter mit diesem Bild versorgen.
    document.querySelectorAll("[data-thumb-id]").forEach((node) => {
      if (node.dataset.thumbId === id) showThumb(node, uri);
    });
    document.querySelectorAll("[data-mon-thumb]").forEach((node) => {
      if (node.dataset.monThumb === id) node.style.backgroundImage = 'url("' + uri + '")';
    });
  }).catch(() => thumbPending.delete(id));
}

function libraryCard(item, active) {
  const selected = selectedIds.has(item.id);
  const card = el("div", "card" + (active ? " active" : "") + (selected ? " selected" : ""));
  card.dataset.id = item.id;
  const thumb = el("div", "thumb");
  if (item.thumb) {
    const image = el("img");
    image.loading = "lazy";
    image.decoding = "async";
    image.src = item.thumb;
    image.alt = item.title || "";
    thumb.appendChild(image);
  } else {
    thumb.appendChild(el("div", "placeholder"));
    thumb.appendChild(el("div", "triangle"));
    thumb.dataset.thumbId = item.id;
    loadThumb(item.id, thumb);
  }

  if (selecting) {
    const mark = el("button", "select-mark");
    mark.type = "button";
    mark.setAttribute("aria-label", selected ? "Auswahl aufheben" : "Auswählen");
    mark.setAttribute("aria-pressed", selected ? "true" : "false");
    mark.appendChild(icon("check"));
    mark.addEventListener("click", (event) => {
      event.stopPropagation();
      toggleSelected(item.id);
    });
    thumb.appendChild(mark);
  } else {
    thumb.appendChild(el("div", "pill kind", kindLabel(item.kind)));
  }
  const label = activeLabel(item.id);
  if (label) thumb.appendChild(el("div", "pill state", label));
  if ((item.plays || 0) > 0) thumb.appendChild(el("div", "pill plays", item.plays + "×"));

  thumb.addEventListener("click", () => {
    if (selecting) {
      toggleSelected(item.id);
      return;
    }
    // Doppelklick soll nicht zweimal „Anwenden“ auslösen.
    if (clickTimer) {
      clearTimeout(clickTimer);
      clickTimer = null;
      applyAll(item.id);
      return;
    }
    clickTimer = setTimeout(() => {
      clickTimer = null;
      applyItem(item.id);
    }, 210);
  });
  card.appendChild(thumb);

  card.appendChild(el("div", "card-title", item.title || item.src));
  const meta = kindLabel(item.kind) + ((item.plays || 0) > 0 ? "  ·  " + item.plays + "× genutzt" : "");
  card.appendChild(el("div", "card-meta", meta));

  const actions = el("div", "card-actions");
  const apply = button(label ? "Aktiv" : "Anwenden", label ? "secondary" : "primary",
    () => applyItem(item.id), { className: "apply", icon: label ? null : "play" });
  actions.appendChild(apply);
  actions.appendChild(iconButton("edit", "Titel ändern", () => showRename(item)));
  actions.appendChild(iconButton("star", "Favorit", () => toggleFavorite(item.id),
    { className: item.fav ? "fav-on" : "" }));
  if (item.kind !== "local") {
    actions.appendChild(iconButton("download", "Herunterladen", () => downloadItem(item.id)));
  }
  actions.appendChild(iconButton("trash", "Entfernen", () => removeItem(item), { className: "remove" }));
  card.appendChild(actions);
  return card;
}

// ------------------------------------------------------------------ Mehrfachauswahl

function pruneSelection(items) {
  const ids = new Set(items.map((item) => item.id));
  for (const id of Array.from(selectedIds)) {
    if (!ids.has(id)) selectedIds.delete(id);
  }
  if (!items.length) selecting = false;
}

function renderBulkBar() {
  const bar = document.getElementById("bulk-bar");
  if (!bar) return;
  bar.classList.toggle("hidden", !selecting);
  if (!selecting) return;
  document.getElementById("bulk-count").textContent = selectedIds.size === 0
    ? "Noch nichts ausgewählt"
    : selectedIds.size + " Wallpaper ausgewählt";
  const favBtn = document.getElementById("bulk-fav");
  const removeBtn = document.getElementById("bulk-remove");
  favBtn.disabled = selectedIds.size === 0;
  removeBtn.disabled = selectedIds.size === 0;
}

function toggleSelected(id) {
  if (selectedIds.has(id)) selectedIds.delete(id); else selectedIds.add(id);
  const card = document.querySelector('.card[data-id="' + CSS.escape(id) + '"]');
  if (card) {
    const now = selectedIds.has(id);
    card.classList.toggle("selected", now);
    const mark = card.querySelector(".select-mark");
    if (mark) {
      mark.setAttribute("aria-pressed", now ? "true" : "false");
      mark.setAttribute("aria-label", now ? "Auswahl aufheben" : "Auswählen");
    }
  }
  renderBulkBar();
}

function setSelecting(on) {
  selecting = !!on;
  if (!selecting) selectedIds.clear();
  renderViewToggle();
  renderLibrary();
}

function bulkSelectAll() {
  const shown = visibleItems();
  if (selectedIds.size === shown.length) {
    selectedIds.clear();
  } else {
    for (const item of shown) selectedIds.add(item.id);
  }
  renderLibrary();
}

async function bulkFavorite() {
  const ids = Array.from(selectedIds);
  if (!ids.length) return;
  const items = (state.config.items || []);
  const open = ids.filter((id) => {
    const item = items.find((entry) => entry.id === id);
    return item && !item.fav;
  });
  if (!open.length) {
    toast("Alle ausgewählten Wallpaper sind schon Favoriten.");
    return;
  }
  try {
    for (const id of open) await invoke("toggle_fav", { id });
    toast(open.length + (open.length === 1 ? " Wallpaper" : " Wallpaper") + " als Favorit markiert.");
  } catch (error) {
    toast(errorText(error), true);
  }
  selectedIds.clear();
  selecting = false;
  refresh();
}

function bulkRemove() {
  const ids = Array.from(selectedIds);
  if (!ids.length) return;
  confirmDialog("Wallpaper entfernen",
    ids.length + " ausgewählte Wallpaper wirklich entfernen? Die Einträge werden aus der " +
    "Bibliothek gelöscht.",
    "Entfernen", true, async () => {
      for (const id of ids) await invoke("remove_item", { id });
      selectedIds.clear();
      selecting = false;
    });
}

function resetFilter() {
  searchText = "";
  invoke("set_setting", { key: "last_kind", value: "Alle" }).then(refresh).catch(() => renderLibrary());
}

function addFiles() {
  invoke("add_files").then(refresh).catch((error) => toast(errorText(error), true));
}

function applyItem(id) {
  invoke("apply_item", { id }).then(refresh).catch((error) => toast(errorText(error), true));
}

function applyAll(id) {
  invoke("apply_all", { id }).then(refresh).catch((error) => toast(errorText(error), true));
}

function removeItem(item) {
  const title = typeof item === "string" ? item : (item.title || item.src || "Wallpaper");
  const id = typeof item === "string" ? item : item.id;
  confirmDialog("Wallpaper entfernen",
    "„" + title + "“ wirklich aus der Bibliothek entfernen?",
    "Entfernen", true,
    () => invoke("remove_item", { id }));
}

function toggleFavorite(id) {
  invoke("toggle_fav", { id }).then(refresh).catch((error) => toast(errorText(error), true));
}

function downloadItem(id) {
  invoke("download_item", { id }).then(refresh).catch((error) => toast(errorText(error), true));
}

function installTools() {
  invoke("install_tools").then(refresh).catch((error) => toast(errorText(error), true));
}

function installUpdate() {
  invoke("install_update").catch((error) => toast(errorText(error), true));
}

// ------------------------------------------------------------------ Einstellungen

function renderSettings() {
  if (!state) return;
  const cfg = state.config;
  const signature = JSON.stringify([
    cfg, state.account, state.is_admin, state.admin_accounts || [],
    state.tools || {}, state.version, state.data_dir || "", state.users || [],
  ]);
  if (signature === settingsSignature) return;
  const active = document.activeElement;
  if (active && active.closest && active.closest("#page-settings") && active.tagName === "INPUT") return;
  settingsSignature = signature;

  const root = document.getElementById("settings-sections");
  root.replaceChildren();
  buildAccountSection(root);
  buildPlaybackSection(root);
  buildLookSection(root);
  buildExtrasSection(root);
  buildDashboardSection(root);
  buildSystemSection(root);
  buildToolsSection(root);
  if (state.is_admin) {
    buildUsersSection(root);
    buildCloudSection(root);
  }
  buildLibrarySettings(root);
  buildDataSection(root);
  applySettingsFilter();
}

/// Filtert die Einstellungen nach Stichwort. Kopfzeilen, die selbst passen,
/// zeigen ihre ganze Gruppe; sonst bleiben nur passende Zeilen sichtbar.
function applySettingsFilter() {
  const root = document.getElementById("settings-sections");
  const empty = document.getElementById("settings-no-results");
  if (!root) return;
  const query = settingsQuery.trim().toLowerCase();
  let visibleSections = 0;
  root.querySelectorAll(".section").forEach((box) => {
    if (!query) {
      box.classList.remove("hidden");
      box.querySelectorAll(".row, .section-note, .list-row, .dash-pair, .dash-devices, .dash-actions").forEach((node) => node.classList.remove("hidden"));
      visibleSections += 1;
      return;
    }
    const head = box.querySelector(".section-head");
    const headText = head ? head.textContent.toLowerCase() : "";
    const headMatches = headText.includes(query);
    const rows = Array.from(box.querySelectorAll(".row"));
    const listRows = Array.from(box.querySelectorAll(".list-row"));
    let rowHits = 0;
    for (const node of rows) {
      const hit = headMatches || node.textContent.toLowerCase().includes(query);
      node.classList.toggle("hidden", !hit);
      if (hit) rowHits += 1;
    }
    for (const node of listRows) {
      const hit = headMatches || node.textContent.toLowerCase().includes(query);
      node.classList.toggle("hidden", !hit);
    }
    if (head) head.classList.toggle("hidden", !headMatches && rowHits === 0);
    box.querySelectorAll(".section-note, .dash-pair, .dash-devices, .dash-actions").forEach((node) => {
      node.classList.toggle("hidden", !headMatches && rowHits === 0);
    });
    const show = headMatches || rowHits > 0;
    box.classList.toggle("hidden", !show);
    if (show) visibleSections += 1;
  });
  if (empty) empty.classList.toggle("hidden", visibleSections > 0);
}

function buildAccountSection(root) {
  const cfg = state.config;
  const box = section(root, "Konto", "Anmeldung, Rolle und Passwort auf diesem PC.");
  const account = state.account;
  if (!account) {
    const node = row(box, "Nicht angemeldet",
      "Wallura läuft ohne Anmeldung. System, Tools und Updates sind frei nutzbar. " +
      "Anmelden für die Benutzerverwaltung und dauerhaftes Angemeldetbleiben – " +
      "Bibliothek und laufende Wallpaper bleiben dabei erhalten.");
    node.appendChild(button("Anmelden", "primary", showLogin, { width: 130, height: 32 }));
  } else {
    let node = row(box, account.name + "  ·  " + roleLabel(account.role),
      "Angemeldet auf diesem PC – Bibliothek und Wallpaper laufen weiter.");
    node.appendChild(button("Abmelden", "secondary",
      () => invoke("logout").then(refresh).catch((e) => toast(errorText(e), true)),
      { width: 130, height: 32 }));
    node = row(box, "Passwort ändern", "Für das eigene Konto (aktuelles Passwort nötig).");
    node.appendChild(button("Ändern", "secondary", showChangePassword, { width: 130, height: 32 }));
  }
  const adminRow = row(box, "Administrator",
    "Adminfunktionen gibt es nur mit der Server-Anmeldung als „" + ADMIN_NAME + "“ – " +
    "auf jedem PC, jederzeit.");
  if (state.is_admin) {
    adminRow.appendChild(button("Abmelden", "secondary",
      () => invoke("admin_logout").then(refresh).catch((e) => toast(errorText(e), true)),
      { width: 130, height: 32 }));
  } else {
    adminRow.appendChild(button("Anmelden", "primary", showAdminLogin, { width: 130, height: 32 }));
  }
  if (state.admin_notice) note(box, state.admin_notice, true);
  if (!state.is_admin) {
    note(box, "System, Tools und Updates sind ohne Konto nutzbar – die " +
      "Benutzerverwaltung braucht ein Administratorkonto.");
  }
}

function buildPlaybackSection(root) {
  const cfg = state.config;
  const box = section(root, "Wiedergabe", "Anpassung, Tempo, Effekte und Tag/Nacht.");

  let node = row(box, "Anpassung", "Wie das Video auf den Monitor gelegt wird.");
  node.appendChild(selectControl([
    ["Füllen (zuschneiden)", "cover"],
    ["Einpassen (Balken)", "contain"],
    ["Strecken", "stretch"],
  ], cfg.fit, (value) => setSetting("fit", value)));

  node = row(box, "Max. FPS",
    "Weniger Bilder pro Sekunde sparen Leistung und Akku – „24 FPS (sparsam)“ " +
    "reicht für die meisten Wallpaper.");
  node.appendChild(selectControl([
    ["Original", 0], ["60 FPS", 60], ["30 FPS", 30], ["24 FPS (sparsam)", 24],
  ], cfg.fps_limit, (value) => setSetting("fps_limit", value)));

  node = row(box, "Automatisch wechseln",
    "Wechselt das Wallpaper in festem Abstand – mit Favoriten als Playlist.");
  node.appendChild(selectControl([
    ["Aus", 0], ["Alle 5 Minuten", 5], ["Alle 15 Minuten", 15],
    ["Alle 30 Minuten", 30], ["Jede Stunde", 60], ["Alle 3 Stunden", 180],
  ], cfg.rotate_min, (value) => setSetting("rotate_min", value)));

  node = row(box, "Geschwindigkeit", "Wiedergabe schneller oder langsamer.");
  node.appendChild(selectControl([
    ["0,5×", 0.5], ["0,75×", 0.75], ["Normal", 1], ["1,25×", 1.25], ["1,5×", 1.5], ["2×", 2],
  ], cfg.speed, (value) => setSetting("speed", value)));

  node = row(box, "Helligkeit", "Dunkelt das Wallpaper ab – abends angenehmer.");
  node.appendChild(selectControl([
    ["100 %", 100], ["85 %", 85], ["70 %", 70], ["50 %", 50],
  ], cfg.brightness, (value) => setSetting("brightness", value)));

  node = row(box, "Bild spiegeln", "Spiegelt das Video horizontal.");
  node.appendChild(switchControl(cfg.flip, (value) => setSetting("flip", value)));

  node = row(box, "Bild um 180° drehen", "Für kopfüber gefilmte Videos.");
  node.appendChild(switchControl(cfg.rotate180, (value) => setSetting("rotate180", value)));

  node = row(box, "Schwarzweiß", "Graustufen statt Farbe.");
  node.appendChild(switchControl(cfg.grayscale, (value) => setSetting("grayscale", value)));

  node = row(box, "Tag/Nacht-Wallpaper",
    "Zwischen 20 und 7 Uhr läuft automatisch das gewählte Nacht-Wallpaper.");
  const counted = new Map();
  const nightOptions = [["Aus", ""]];
  for (const item of (cfg.items || []).slice(0, 60)) {
    let label = shorten(item.title || "", 28);
    if (counted.has(label)) label = shorten(item.title || "", 22) + "…" + item.id.slice(0, 4);
    counted.set(label, true);
    nightOptions.push([label, item.id]);
  }
  node.appendChild(selectControl(nightOptions, cfg.night_id || "", (value) => setSetting("night_id", value)));

  node = row(box, "Max. Qualität (Streams, p)", "Gilt für YouTube/Web-Links und Downloads.");
  node.appendChild(selectControl(QUALITIES.map((q) => [q, q]), cfg.quality, (value) => setSetting("quality", value)));
}

function shorten(text, max) {
  if (text.length <= max) return text;
  return text.slice(0, Math.max(0, max - 1)) + "…";
}

function monitorOptions() {
  const monitors = state.monitors || [];
  return monitors.map((monitor) => ["Monitor " + (monitor.index + 1), monitor.index])
    .map(([label, value]) => [label, value]);
}

function buildLookSection(root) {
  const cfg = state.config;
  const box = section(root, "Darstellung", "App-Symbol und deine eigene Taskleiste.");

  let node = row(box, "App-Symbol", "Farbe des Symbols in Fenster, Infobereich und Taskleiste.");
  node.appendChild(selectControl(ICON_STYLES.map((v) => [v, v]), cfg.icon, (value) => setSetting("icon", value)));

  node = row(box, "Schwebende Taskleiste",
    "Kleine Leiste über allen Fenstern – Pause, Weiter, Stop und Öffnen. Mit der Maus verschiebbar.");
  node.appendChild(switchControl(cfg.bar.on, (value) => setSetting("bar.on", value)));

  node = row(box, "Form der Taskleiste", "Blase, klassische Leiste oder runder Kreis.");
  node.appendChild(selectControl(BAR_STYLES.map((v) => [v, v]), cfg.bar.style,
    (value) => setSetting("bar.style", value)));

  node = row(box, "Programm-Symbole anzeigen",
    "Zeigt die offenen Programme wie in der Taskleiste – Klick wechselt, Klick aufs aktive Programm minimiert.");
  node.appendChild(switchControl(cfg.bar.apps, (value) => setSetting("bar.apps", value)));

  node = row(box, "Windows-Taskleiste ersetzen",
    "Blendet die System-Taskleiste aus, solange die Wallura-Taskleiste läuft – beim Beenden ist sie wieder da.");
  node.appendChild(switchControl(cfg.bar.taskbar, (value) => setSetting("bar.taskbar", value)));
}

function buildExtrasSection(root) {
  const cfg = state.config;
  const box = section(root, "Desktop-Extras",
    "Notch, Seiten-Taskleiste und Widgets auf dem Wallpaper – alles einzeln " +
    "und pro Monitor schaltbar.");

  let node = row(box, "Island-Taskbar (Notch)",
    "Insel oben in der Mitte: klappt zu Musik, Widgets und Schnellzugriff auf.");
  node.appendChild(switchControl(cfg.notch.on, (value) => setSetting("notch.on", value)));

  node = row(box, "Notch-Monitor", "Auf welchem Monitor die Insel erscheint.");
  node.appendChild(selectControl(monitorOptions(cfg.notch.monitor), cfg.notch.monitor,
    (value) => setSetting("notch.monitor", value)));

  node = row(box, "Side-Taskbar", "Senkrechte Leiste am linken oder rechten Rand statt unten.");
  node.appendChild(selectControl(BAR_SIDES.map((v) => [v, v]), cfg.bar.side,
    (value) => setSetting("bar.side", value)));

  node = row(box, "Mini-Player in der Taskleiste",
    "Cover, Titel (Tooltip) und Play/Pause direkt in der Leiste.");
  node.appendChild(switchControl(cfg.bar.media, (value) => setSetting("bar.media", value)));

  node = row(box, "Netzwerk, Lautstärke, Mitteilungen",
    "Drei Symbole plus Pfeil für ausgeblendete Symbole – ein Klick öffnet Windows.");
  node.appendChild(switchControl(cfg.bar.status, (value) => setSetting("bar.status", value)));

  node = row(box, "Monitor für die Leiste", "Bottom-Leiste und Side-Taskbar sitzen dort.");
  node.appendChild(selectControl(monitorOptions(cfg.bar.monitor), cfg.bar.monitor,
    (value) => setSetting("bar.monitor", value)));

  node = row(box, "Music-Widget", "Glas-Karte mit Schallplatte, Titel, Künstler und Fortschritt.");
  node.appendChild(switchControl(cfg.widgets.music, (value) => setSetting("widgets.music", value)));

  node = row(box, "Battery-Widget", "Akku-Stand und Ladezustand unten rechts auf dem Wallpaper.");
  node.appendChild(switchControl(cfg.widgets.battery, (value) => setSetting("widgets.battery", value)));

  node = row(box, "Ping-Widget", "Latenz zum gewählten Host, grün/gelb/rot eingefärbt.");
  node.appendChild(switchControl(cfg.widgets.ping, (value) => setSetting("widgets.ping", value)));

  node = row(box, "Ping-Ziel", "Host oder Host:Port – Standard 1.1.1.1:443.");
  node.appendChild(textControl(cfg.widgets.ping_host, "1.1.1.1:443",
    (value) => setSetting("widgets.ping_host", value)));

  node = row(box, "Widgets auf", "Ein Monitor oder alle – pro Monitor schaltbar.");
  const widgetOptions = [["Alle Monitore", "all"]].concat(monitorOptions());
  const chosen = (cfg.widgets.monitors || []);
  node.appendChild(selectControl(widgetOptions, chosen.length ? chosen[0] : "all", (value) => {
    setSetting("widgets.monitors", value === "all" ? [] : [Number(value)]);
  }));

  node = row(box, "Day-Clock-Stil", "Wochentag, Datum und Uhrzeit – drei Zeilen oder kompakt.");
  node.appendChild(selectControl(DAY_CLOCK_STYLES.map((v) => [v, v]), cfg.widgets.clock_style,
    (value) => setSetting("widgets.clock_style", value)));

  node = row(box, "24-Stunden-Format", "Aus = 12-Stunden-Format mit AM/PM.");
  node.appendChild(switchControl(cfg.widgets.clock_24h, (value) => setSetting("widgets.clock_24h", value)));

  node = row(box, "Pick a look", "Fertige Looks für Leiste, Notch, Widgets und Desk.");
  node.appendChild(selectControl(LOOKS.map((v) => [v, v]), cfg.look, (value) => setSetting("look", value)));

  node = row(box, "New wallpaper", "Springt in die Bibliothek – dort Datei oder Link hinzufügen.");
  node.appendChild(button("Zur Bibliothek", "secondary", () => showPage("library"),
    { width: 150, height: 30 }));
}

/// Eigenes Handy-Dashboard (Punkt 5): Server standardmäßig aus, Kopplung per
/// Einmal-Code/QR, ein Token je Gerät, Freigabeliste für Aktionen.
function buildDashboardSection(root) {
  const box = section(root, "Handy-Dashboard",
    "Dein Handy als zweiter Bildschirm im gleichen WLAN: Uhr, Wiedergabe und " +
    "Verknüpfungen. Der Server ist standardmäßig aus und nie aus dem Internet erreichbar.");

  const status = row(box, "Handy-Dashboard",
    "Startet den kleinen Server in Wallura. Erst danach lässt sich ein Handy koppeln.");
  const toggleWrap = switchControl(false, (on) => {
    const call = on ? invoke("dash_start") : invoke("dash_stop");
    call.then(loadDash).catch((e) => { toast(errorText(e), true); loadDash(); });
  });
  const toggleInput = toggleWrap.querySelector("input");
  status.appendChild(toggleWrap);

  const info = el("div", "section-note");
  box.appendChild(info);

  const pair = row(box, "Koppeln",
    "Einmal-Code gilt fünf Minuten. Der QR-Code enthält Adresse und Code.");
  pair.appendChild(button("Code anzeigen", "secondary", () => {
    invoke("dash_pair_code").then((data) => {
      pairBox.replaceChildren();
      pairBox.appendChild(el("div", "dash-code", data.code));
      if (data.qr) {
        const qr = el("div", "dash-qr");
        qr.innerHTML = data.qr;
        pairBox.appendChild(qr);
      }
      pairBox.appendChild(el("div", "section-note", "Adresse: " + data.url));
    }).catch((e) => toast(errorText(e), true));
  }, { width: 160, height: 32 }));
  const pairBox = el("div", "dash-pair");
  box.appendChild(pairBox);

  const devices = el("div", "dash-devices");
  box.appendChild(devices);

  const actionsRow = el("div", "dash-actions");
  box.appendChild(actionsRow);

  const apps = row(box, "Programme",
    "Nur diese Programme darf das Handy starten – je Zeile „Name|C:\\Pfad\\programm.exe“.");
  const appsInput = textControl("", "Musik|C:\\Program Files\\App\\app.exe", (value) => {
    invoke("dash_set_apps", { text: value }).then(loadDash)
      .catch((e) => toast(errorText(e), true));
  });
  apps.appendChild(appsInput);

  const firewall = row(box, "Windows-Firewall",
    "Gibt den Port nur im privaten Netz frei – Windows fragt nach Administratorrechten.");
  firewall.appendChild(button("Port freigeben", "secondary", () => {
    invoke("dash_firewall").then((text) => toast(text))
      .catch((e) => toast(errorText(e), true));
  }, { width: 160, height: 32 }));

  note(box, "Gefährliche Aktionen sind gesperrt, bis du sie hier freigibst. Das Handy bestätigt " +
    "jede davon, Wallura begrenzt die Häufigkeit und schreibt alles in dashboard.log.");

  function loadDash() {
    invoke("dash_state").then((data) => {
      toggleInput.checked = !!data.enabled;
      info.textContent = data.running
        ? "Läuft auf Port " + data.port + " – Adressen: " + (data.urls || []).join(", ")
        : "Aus. Beim Einschalten lauscht Wallura nur im lokalen Netz.";

      devices.replaceChildren();
      devices.appendChild(el("div", "section-note", (data.devices || []).length
        ? "Gekoppelte Geräte (" + data.devices.length + "):"
        : "Noch kein Handy gekoppelt."));
      for (const device of data.devices || []) {
        const line = row(devices, device.name, device.online ? "verbunden" : "nicht verbunden");
        line.appendChild(button("Widerrufen", "secondary", () => {
          invoke("dash_revoke", { id: device.id }).then(loadDash)
            .catch((e) => toast(errorText(e), true));
        }, { width: 130, height: 30 }));
      }

      actionsRow.replaceChildren();
      actionsRow.appendChild(el("div", "section-note", "Freigegebene Aktionen:"));
      for (const action of data.actions || []) {
        const line = row(actionsRow, action.label,
          action.dangerous
            ? "Gefährlich – das Handy bestätigt jede Ausführung."
            : "Unbedenklich.");
        line.appendChild(switchControl(action.allowed, (on) => {
          invoke("dash_allow", { action: action.id, on }).then(loadDash)
            .catch((e) => toast(errorText(e), true));
        }));
      }

      appsInput.querySelector("input").value = data.apps_text || "";
    }).catch((e) => { info.textContent = "Handy-Dashboard: " + errorText(e); });
  }
  loadDash();
}

function buildSystemSection(root) {
  const cfg = state.config;
  const box = section(root, "System", "Start, Ruhezeiten und Verhalten im Hintergrund.");
  const switches = [
    ["Pause, wenn der Desktop verdeckt ist",
      "Spart Leistung bei Spielen, Vollbild-Apps und gesperrtem Windows.", "pause_fullscreen"],
    ["Mit Windows starten", "Wallura startet im Hintergrund (Tray-Symbol).", "autostart"],
    ["Ruhezeiten (22–7 Uhr)", "Nachts nicht automatisch wechseln.", "quiet_hours"],
    ["Im Akkubetrieb pausieren",
      "Spart Strom, sobald das Netzteil nicht angeschlossen ist.", "pause_battery"],
    ["Zufällig beim Start",
      "Beim Start ein zufälliges Wallpaper statt des letzten.", "random_start"],
    ["Hinweis beim Wechsel",
      "Tray-Hinweis, wenn automatisch gewechselt wurde.", "notify_rotate"],
  ];
  for (const [title, desc, key] of switches) {
    const node = row(box, title, desc);
    node.appendChild(switchControl(cfg[key], (value) => setSetting(key, value)));
  }
}

function buildToolsSection(root) {
  const tools = state.tools || {};
  const box = section(root, "Tools & Updates", "Player, Downloader und Aktualisierung.");
  const line = "mpv: " + (tools.mpv ? "gefunden" : "fehlt") +
    " · yt-dlp: " + (tools.ytdlp ? "gefunden" : "fehlt");

  let node = row(box, "Tools", line);
  node.appendChild(button("Installieren / aktualisieren", "secondary", installTools,
    { width: 200, height: 32 }));

  node = row(box, "Wallura " + state.version, "Sucht bei GitHub nach einer neuen Version.");
  node.appendChild(button("Nach Updates suchen", "secondary",
    () => invoke("check_updates").then(refresh).catch((e) => toast(errorText(e), true)),
    { width: 200, height: 32 }));

  node = row(box, "Updates automatisch laden",
    "Prüft beim Start und alle 6 Stunden, lädt neue Versionen herunter.");
  node.appendChild(switchControl(state.config.auto_update, (value) => setSetting("auto_update", value)));
}

function buildUsersSection(root) {
  const box = section(root, "Benutzer", "Konten auf diesem PC – nur für Administratoren.");
  const node = row(box, "Konten",
    "Wer sich anmelden darf und wer Adminrechte hat (nur Administratoren).");
  node.appendChild(button("Neues Konto", "secondary", showNewUser, { width: 140, height: 32 }));
  for (const user of state.users || []) {
    const line = el("div", "list-row");
    const info = el("div", "grow");
    const name = el("div", "name", user.name + (user.self ? "  (du)" : ""));
    info.appendChild(name);
    const meta = el("div", "meta", roleLabel(user.role));
    if (user.role === "admin") meta.style.color = "var(--accent)";
    info.appendChild(meta);
    line.appendChild(info);
    if (user.role === "admin") line.appendChild(el("span", "badge-role", "ADMIN"));
    line.appendChild(button("Passwort", "secondary",
      () => showResetPassword(user.name, false), { height: 30 }));
    line.appendChild(button("Löschen", "danger",
      () => confirmDialog("Konto löschen",
        "„" + user.name + "“ endgültig löschen? Das Konto kann sich danach nicht mehr anmelden.",
        "Löschen", true,
        () => invoke("admin_action", { action: "local_delete", name: user.name })), { height: 30 }));
    box.appendChild(line);
  }
}

function buildCloudSection(root) {
  const box = section(root, "Konten auf allen PCs",
    "Alle Konten, die auf PCs mit Wallura angelegt wurden – " +
    "nur sichtbar, wenn der Server „" + ADMIN_NAME + "“ bestätigt hat.");
  const node = row(box, "Konten-Übersicht",
    "Admin, Sperre, Passwort und Löschen wirken auf dem Server und damit auf allen Geräten.");
  node.appendChild(button("Aktualisieren", "secondary",
    () => invoke("admin_accounts").then(refresh).catch((e) => toast(errorText(e), true)),
    { width: 130, height: 32 }));
  node.appendChild(button(state.is_admin ? "Abmelden" : "Als Administrator anmelden",
    state.is_admin ? "secondary" : "primary",
    state.is_admin
      ? () => invoke("admin_logout").then(refresh).catch((e) => toast(errorText(e), true))
      : showAdminLogin,
    { width: 190, height: 32 }));

  if (state.is_admin) {
    const extra = el("div", "row");
    const spacer = el("div", "text");
    extra.appendChild(spacer);
    const controls = el("div", "control");
    controls.appendChild(button("Admin-Passwort ändern", "ghost", showAdminPassword,
      { width: 176, height: 28 }));
    controls.appendChild(button("Alle Tokens widerrufen", "ghost", showRevokeTokens,
      { width: 176, height: 28 }));
    extra.appendChild(controls);
    box.appendChild(extra);
  }

  const status = el("div", "cloud-status", state.cloud_status || "");
  box.appendChild(status);

  for (const account of state.admin_accounts || []) {
    const line = el("div", "list-row");
    const info = el("div", "grow");
    const nameRow = el("div");
    nameRow.appendChild(el("span", "name", account.name));
    if (account.role === "admin") {
      nameRow.appendChild(document.createTextNode(" "));
      nameRow.appendChild(el("span", "badge-role", "ADMIN"));
    }
    if (account.locked) {
      nameRow.appendChild(document.createTextNode(" "));
      nameRow.appendChild(el("span", "badge-locked", "GESPERRT"));
    }
    info.appendChild(nameRow);
    const seen = account.last_seen ? formatDate(account.last_seen) : "unbekannt";
    const place = account.platform || account.device
      ? (account.platform || "unbekannt") + "  ·  " + (account.device || "unbekannt")
      : "kein Gerät gemeldet";
    info.appendChild(el("div", "meta",
      roleLabel(account.role) + "  ·  " + place + "  ·  zuletzt " + seen));
    line.appendChild(info);
    if (account.name.toLowerCase() !== ADMIN_NAME.toLowerCase()) {
      line.appendChild(button(account.role === "admin" ? "Kein Admin" : "Admin", "secondary",
        () => confirmDialog(account.role === "admin" ? "Adminrechte entziehen" : "Zum Administrator machen",
          account.role === "admin"
            ? "„" + account.name + "“ ist danach wieder ein normales Konto."
            : "„" + account.name + "“ zum Administrator machen? Der Account darf danach die Benutzer verwalten.",
          account.role === "admin" ? "Entziehen" : "Admin geben", false,
          () => invoke("admin_action", {
            action: "role", name: account.name, value: account.role !== "admin",
          })), { height: 30 }));
    }
    line.appendChild(button(account.locked ? "Entsperren" : "Sperren", "secondary",
      () => confirmDialog(account.locked ? "Konto entsperren" : "Konto sperren",
        account.locked
          ? "„" + account.name + "“ wieder entsperren?"
          : "„" + account.name + "“ sperren? Das Konto kann sich danach auf keinem Gerät mehr anmelden.",
        account.locked ? "Entsperren" : "Sperren", false,
        () => invoke("admin_action", { action: "lock", name: account.name, value: !account.locked })),
      { height: 30 }));
    line.appendChild(button("Passwort", "secondary",
      () => showResetPassword(account.name, true), { height: 30 }));
    line.appendChild(button("Löschen", "danger",
      () => confirmDialog("Konto löschen",
        "„" + account.name + "“ endgültig vom Server löschen? Sitzungen, Bibliothek und " +
        "hochgeladene Dateien werden mit entfernt.",
        "Löschen", true,
        () => invoke("admin_action", { action: "delete", name: account.name })), { height: 30 }));
    box.appendChild(line);
  }
}

function formatDate(unix) {
  const date = new Date(unix * 1000);
  const pad = (n) => String(n).padStart(2, "0");
  return pad(date.getDate()) + "." + pad(date.getMonth() + 1) + "." + date.getFullYear() +
    " " + pad(date.getHours()) + ":" + pad(date.getMinutes());
}

function statsText() {
  const items = state.config.items || [];
  const favorites = items.filter((item) => item.fav).length;
  const local = items.filter((item) => item.kind === "local").length;
  let text = items.length + " Wallpaper · " + favorites + " Favoriten · " + local + " lokal";
  if (state.stats && typeof state.stats.mb === "number") {
    text += " · " + Math.round(state.stats.mb) + " MB";
  }
  const best = items.filter((item) => (item.plays || 0) > 0)
    .sort((a, b) => (b.plays || 0) - (a.plays || 0))[0];
  if (best) text += " · meistgesehen: " + best.title + " (" + best.plays + "×)";
  return text;
}

function updateStatsRow() {
  const node = document.getElementById("stats-value");
  if (node) node.textContent = statsText();
}

function buildLibrarySettings(root) {
  const box = section(root, "Bibliothek", "Sortierung, Statistik und Aufräumen.");

  let node = row(box, "Sortierung", "Reihenfolge der Wallpaper in der Bibliothek.");
  node.appendChild(selectControl(Object.entries(SORT_LABELS), state.config.sort,
    (value) => setSetting("sort", value)));

  node = row(box, "Statistik", statsText());
  node.querySelector(".desc").id = "stats-value";

  node = row(box, "Sichern & Teilen",
    "Bibliotheksliste als JSON exportieren oder importieren (ohne Videodateien).");
  let controls = el("div", "control");
  controls.appendChild(button("Exportieren", "secondary",
    () => invoke("export_library").then(refresh).catch((e) => toast(errorText(e), true)),
    { width: 104, height: 30 }));
  controls.appendChild(button("Importieren", "secondary",
    () => invoke("import_library").then(refresh).catch((e) => toast(errorText(e), true)),
    { width: 104, height: 30 }));
  node.appendChild(controls);

  node = row(box, "Aufräumen", "Doppelte Einträge, Favoriten und Vorschaubilder.");
  controls = el("div", "control");
  controls.appendChild(button("Duplikate", "ghost",
    () => invoke("remove_duplicates").then(refresh).catch((e) => toast(errorText(e), true)),
    { width: 88, height: 30 }));
  controls.appendChild(button("Favoriten löschen", "ghost",
    () => invoke("remove_favorites").then(refresh).catch((e) => toast(errorText(e), true)),
    { width: 132, height: 30 }));
  controls.appendChild(button("Vorschauen", "ghost",
    () => {
      thumbCache.clear();
      thumbPending.clear();
      invoke("remake_thumbs").then(refresh).catch((e) => toast(errorText(e), true));
    },
    { width: 96, height: 30 }));
  node.appendChild(controls);

  node = row(box, "Screenshot", "Speichert das laufende Wallpaper als PNG im Datenordner.");
  node.appendChild(button("Aufnehmen", "secondary",
    () => invoke("screenshot").catch((e) => toast(errorText(e), true)),
    { width: 110, height: 30 }));
}

function buildDataSection(root) {
  const box = section(root, "Daten", "Speicherort von Einstellungen, Downloads und Vorschaubildern.");
  const node = row(box, "Datenordner",
    (state.data_dir || "%APPDATA%\\Wallura") + "\nEinstellungen, Downloads, Vorschaubilder und mpv-Logs");
  node.querySelector(".desc").style.whiteSpace = "pre-line";
  node.appendChild(button("Ordner öffnen", "secondary",
    () => invoke("open_data_dir").catch((e) => toast(errorText(e), true)),
    { width: 200, height: 32 }));
}

// ------------------------------------------------------------------ Eigener Desktop

// Farben, Wochentage und Monate wie in wallura.py:154-158 und 1584-1606.
const DESK_RGB = {
  "Weiß": [255, 255, 255],
  "Anthrazit": [22, 24, 29],
  "Akzent": [76, 194, 255],
  "Gold": [245, 191, 63],
  "Mint": [126, 240, 192],
  "Rosé": [255, 111, 174],
};
const DESK_WEEK = ["Sonntag", "Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag"];
const DESK_MONTH = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August",
  "September", "Oktober", "November", "Dezember"];

function deskClockText(now, use24) {
  const pad = (value) => String(value).padStart(2, "0");
  if (use24) return pad(now.getHours()) + ":" + pad(now.getMinutes());
  let hour = now.getHours() % 12;
  if (hour === 0) hour = 12;
  return hour + ":" + pad(now.getMinutes()) + (now.getHours() < 12 ? " AM" : " PM");
}

/// Dieselben Zeilen, die auch das Lua-Overlay zeichnet (wallura.py:1584-1606).
function deskLines(desk, style, use24, now) {
  const size = Number(desk.size) || 72;
  const clock = deskClockText(now, use24);
  const weekday = DESK_WEEK[now.getDay()];
  const long = weekday + ", " + now.getDate() + ". " + DESK_MONTH[now.getMonth()];
  const day = now.getDate() + ". " + DESK_MONTH[now.getMonth()];
  const sub = Math.max(13, Math.floor(size * 0.34));
  let lines = [];
  if (!desk.clock && !desk.date) {
    lines = [];
  } else if (!desk.clock) {
    lines = [[long, sub, false]];
  } else if (!desk.date) {
    lines = [[clock, size, true]];
  } else if (style === "Uhr groß") {
    lines = [[clock, size, true], [long, sub, false]];
  } else if (style === "Kompakt") {
    lines = [[clock + "  ·  " + long, Math.max(20, Math.floor(size * 0.62)), true]];
  } else if (style === "Nur Uhrzeit") {
    lines = [[clock, size, true]];
  } else {
    lines = [[weekday, sub, false], [day, Math.floor(size * 0.44), true], [clock, size, true]];
  }
  const text = String(desk.text || "").split(/\s+/).filter(Boolean).join(" ").slice(0, 80);
  if (text) lines.push([text, Math.max(13, Math.floor(size * 0.36)), false]);
  return lines;
}

/// Hintergrund + Abdunklung + Uhr auf eine Leinwand zeichnen – Vorschau und Export
/// nutzen dieselbe Funktion, damit beide gleich aussehen (wallura.py:1608-1640).
function drawDesk(canvas, desk, style, use24, image, now) {
  const W = canvas.width;
  const H = canvas.height;
  const ctx = canvas.getContext("2d");
  ctx.clearRect(0, 0, W, H);
  ctx.fillStyle = "#0a0c12";
  ctx.fillRect(0, 0, W, H);
  if (image && image.complete && image.naturalWidth) {
    const scale = Math.max(W / image.naturalWidth, H / image.naturalHeight);
    const w = image.naturalWidth * scale;
    const h = image.naturalHeight * scale;
    ctx.drawImage(image, (W - w) / 2, (H - h) / 2, w, h);
  }
  const start = Math.floor(H * 0.42);
  const scrim = ctx.createLinearGradient(0, start, 0, H);
  scrim.addColorStop(0, "rgba(0,0,0,0)");
  scrim.addColorStop(0.3, "rgba(0,0,0,0.055)");
  scrim.addColorStop(0.65, "rgba(0,0,0,0.23)");
  scrim.addColorStop(1, "rgba(0,0,0,0.49)");
  ctx.fillStyle = scrim;
  ctx.fillRect(0, start, W, H - start);

  const lines = deskLines(desk, style, use24, now);
  if (!lines.length) return;
  const pos = String(desk.pos || "");
  const top = pos.startsWith("Oben");
  const align = pos.endsWith("rechts") ? "right" : (pos.endsWith("links") ? "left" : "center");
  const margin = Math.max(24, Math.floor(Math.min(W, H) * 0.06));
  const heights = lines.map(([, lineSize]) => Math.floor(lineSize * H / 1080 * 1.3));
  let y = top ? margin : H - margin - heights.reduce((sum, value) => sum + value, 0);
  const rgb = DESK_RGB[desk.color] || DESK_RGB["Weiß"];
  ctx.fillStyle = "rgb(" + rgb.join(",") + ")";
  ctx.textAlign = align;
  ctx.textBaseline = "top";
  const x = align === "left" ? margin : (align === "right" ? W - margin : Math.floor(W / 2));
  lines.forEach(([text, lineSize, bold], index) => {
    const px = Math.max(10, Math.floor(lineSize * H / 1080));
    ctx.font = (bold ? "600 " : "400 ") + px + "px \"" + (desk.font || "Segoe UI") +
      "\", \"Segoe UI\", sans-serif";
    ctx.fillText(text, x, y);
    y += heights[index];
  });
}

function drawDeskPreview() {
  if (!state) return;
  const canvas = document.getElementById("desk-preview");
  if (!canvas) return;
  drawDesk(canvas, state.config.desk, state.config.widgets.clock_style,
    state.config.widgets.clock_24h !== false, deskImage, new Date());
}

function startDeskClock() {
  clearInterval(deskTimer);
  deskTimer = setInterval(() => {
    if (!document.getElementById("desk-preview")) {
      clearInterval(deskTimer);
      deskTimer = null;
      return;
    }
    drawDeskPreview();
  }, 1000);
}

/// Bibliotheksauswahl für den Hintergrund (wallura.py:4528-4544).
function showDeskLibrary() {
  const items = (state.config.items || []).filter((item) => item.id !== "desk");
  if (!items.length) {
    toast("Deine Bibliothek ist noch leer – füge zuerst ein Wallpaper hinzu.", true);
    return;
  }
  const root = document.getElementById("dialog-root");
  root.replaceChildren();
  const overlay = el("div", "overlay");
  const dialog = el("div", "dialog picker-dialog");
  dialog.appendChild(el("h2", null, "Aus Bibliothek wählen"));
  dialog.appendChild(el("p", "sub",
    "Ein bereits hinzugefügtes Wallpaper als Hintergrund für deinen Desktop."));
  const grid = el("div", "picker-grid");
  for (const item of items) {
    const card = el("button", "picker-card");
    card.type = "button";
    const thumb = el("div", "thumb");
    if (item.thumb) {
      const image = el("img");
      image.src = item.thumb;
      image.alt = item.title || "";
      thumb.appendChild(image);
    } else {
      thumb.appendChild(el("div", "placeholder"));
      thumb.dataset.thumbId = item.id;
      loadThumb(item.id, thumb);
    }
    card.appendChild(thumb);
    card.appendChild(el("div", "picker-title", item.title || item.src));
    card.addEventListener("click", () => {
      close();
      invoke("desk_set_background", { src: item.src })
        .then(refresh)
        .catch((error) => toast(errorText(error), true));
    });
    grid.appendChild(card);
  }
  dialog.appendChild(grid);
  const actions = el("div", "actions");
  const cancel = button("Abbrechen", "secondary", close);
  actions.appendChild(cancel);
  dialog.appendChild(actions);
  overlay.appendChild(dialog);
  root.appendChild(overlay);
  overlay.addEventListener("click", (event) => {
    if (event.target === overlay) close();
  });

  function close() {
    root.replaceChildren();
    document.removeEventListener("keydown", onKey);
  }
  function onKey(event) {
    if (event.key === "Escape") close();
  }
  document.addEventListener("keydown", onKey);
}

function exportDesk() {
  if (!deskImage) {
    toast("Die Vorschau ist noch nicht fertig geladen.", true);
    return;
  }
  const desk = state.config.desk;
  const canvas = document.createElement("canvas");
  canvas.width = 1920;
  canvas.height = 1080;
  drawDesk(canvas, desk, state.config.widgets.clock_style,
    state.config.widgets.clock_24h !== false, deskImage, new Date());
  invoke("desk_export", { png: canvas.toDataURL("image/png") })
    .then(() => {
      toast("Wallpaper gespeichert");
      return refresh();
    })
    .catch((error) => toast(errorText(error), true));
}

function renderDesk() {
  if (!state) return;
  const signature = JSON.stringify([state.config.desk, state.config.items, state.config.assign,
    state.config.widgets.clock_style, state.config.widgets.clock_24h,
    state.account, state.is_admin]);
  if (signature === deskSignature) return;
  deskSignature = signature;
  const root = document.getElementById("desk-body");
  root.replaceChildren();

  const desk = state.config.desk;
  const bg = section(root, "Hintergrund", "Mitgelieferte Motive oder eine eigene Bild-/Videodatei.");
  let node = row(bg, "Motiv", "Anime, Auto, Natur und Neon sind offline schon dabei.");
  const themes = el("div", "theme-grid");
  const themeClasses = ["theme-anime", "theme-auto", "theme-berg", "theme-wellen"];
  DESK_THEMES.forEach((theme, index) => {
    const card = el("div", "theme-card " + (themeClasses[index] || "theme-anime") +
      (desk.theme === theme && !desk.bg ? " active" : ""));
    card.appendChild(el("span", null, theme));
    card.addEventListener("click", () => setSetting("desk.theme", theme));
    themes.appendChild(card);
  });
  bg.appendChild(themes);

  const own = String(desk.bg || "").trim();
  const picked = (state.config.items || []).find((item) => item.id !== "desk" && item.src === own);
  const shown = own ? ((picked && picked.title) || own.split(/[\\/]/).pop() || own) : "";
  node = row(bg, "Eigene Datei", shown || "Noch keine eigene Datei gewählt.");
  let acts = el("div", "control");
  acts.appendChild(button("Aus Bibliothek", "secondary", showDeskLibrary, { width: 124, height: 30 }));
  acts.appendChild(button("Datei wählen", "secondary",
    () => invoke("desk_pick_background").then(refresh).catch((e) => toast(errorText(e), true)),
    { width: 114, height: 30 }));
  if (own) {
    acts.appendChild(button("Entfernen", "ghost",
      () => invoke("desk_set_background", { src: "" }).then(refresh)
        .catch((e) => toast(errorText(e), true)),
      { width: 100, height: 30 }));
  }
  node.appendChild(acts);

  const preview = el("div", "desk-preview");
  const canvas = el("canvas");
  canvas.id = "desk-preview";
  canvas.width = 960;
  canvas.height = 540;
  preview.appendChild(canvas);
  const loading = el("div", "desk-preview-note", "Vorschau wird geladen …");
  preview.appendChild(loading);
  bg.appendChild(preview);
  deskImage = null;
  drawDeskPreview();
  invoke("desk_background").then((uri) => {
    if (!uri) {
      loading.textContent = "Vorschau gerade nicht verfügbar";
      return;
    }
    const image = new Image();
    image.onload = () => {
      deskImage = image;
      loading.remove();
      drawDeskPreview();
    };
    image.onerror = () => { loading.textContent = "Vorschau gerade nicht verfügbar"; };
    image.src = uri;
  }).catch(() => { loading.textContent = "Vorschau gerade nicht verfügbar"; });
  startDeskClock();

  const overlay = section(root, "Overlay", "Uhr, Datum und eigener Text – live über dem Hintergrund.");
  node = row(overlay, "Uhrzeit", "Große Digitaluhr, aktualisiert sich jede Sekunde.");
  node.appendChild(switchControl(desk.clock, (value) => setSetting("desk.clock", value)));

  node = row(overlay, "Datum", "Wochentag und Datum passend zur Uhr.");
  node.appendChild(switchControl(desk.date, (value) => setSetting("desk.date", value)));

  node = row(overlay, "Eigener Text", "z. B. dein Name, ein Zitat oder „Fokus“.");
  node.appendChild(textControl(desk.text, "Optional", (value) => setSetting("desk.text", value)));

  node = row(overlay, "Position", "Ecke oder untere Mitte – frei wählbar.");
  node.appendChild(selectControl(DESK_POS.map((v) => [v, v]), desk.pos,
    (value) => setSetting("desk.pos", value)));

  node = row(overlay, "Farbe", "Schrift- und Uhrfarbe.");
  node.appendChild(selectControl(DESK_COLORS.map((v) => [v, v]), desk.color,
    (value) => setSetting("desk.color", value)));

  node = row(overlay, "Schriftart",
    "Gilt für Uhr, Datum und Text – Auswahl aus vielen Windows-Schriften.");
  node.appendChild(selectControl(DESK_FONTS.map((v) => [v, v]), desk.font,
    (value) => setSetting("desk.font", value)));

  node = row(overlay, "Schriftgröße", "Größe der Uhr in Pixel (für 1080p).");
  node.appendChild(rangeControl(desk.size, 32, 140, (value) => setSetting("desk.size", value)));

  node = row(overlay, "Day-Clock-Stil", DAY_CLOCK_HINT[state.config.widgets.clock_style] || "");
  node.appendChild(selectControl(DAY_CLOCK_STYLES.map((v) => [v, v]), state.config.widgets.clock_style,
    (value) => setSetting("widgets.clock_style", value)));

  acts = el("div", "desk-actions");
  acts.appendChild(button("Desktop anwenden", "primary",
    () => invoke("desk_apply").then(refresh).catch((e) => toast(errorText(e), true)),
    { width: 200, height: 40 }));
  acts.appendChild(button("Als Wallpaper speichern", "secondary", exportDesk,
    { width: 210, height: 40 }));
  const running = Object.values(state.config.assign || {}).includes("desk");
  if (running) {
    acts.appendChild(button("Beenden", "ghost",
      () => invoke("desk_stop").then(refresh).catch((e) => toast(errorText(e), true)),
      { width: 120, height: 40 }));
  }
  root.appendChild(acts);
  root.appendChild(el("p", "desk-tip",
    "Tipp: „Als Wallpaper speichern“ legt ein fertiges Bild mit Uhr und Text in deiner " +
    "Bibliothek ab."));
}

// ------------------------------------------------------------------ Player-Leiste

function renderPlayer() {
  const titles = (state.playing || []).map((entry) => entry.title).filter(Boolean);
  const titleNode = document.getElementById("now-title");
  if (titles.length === 0) {
    titleNode.textContent = "Nichts aktiv";
  } else if (titles.length === 1) {
    titleNode.textContent = titles[0];
  } else {
    titleNode.textContent = titles[0] + "  +" + (titles.length - 1);
  }
  setStatus(state.status || "Bereit.", false);
  const pauseBtn = document.getElementById("pause");
  const pauseLabel = document.getElementById("pause-label");
  if (pauseLabel) pauseLabel.textContent = state.paused ? "Weiter" : "Pause";
  else pauseBtn.textContent = state.paused ? "Weiter" : "Pause";
  pauseBtn.title = state.paused ? "Wiedergabe fortsetzen" : "Wiedergabe pausieren";
  const volume = Number(state.config.volume || 0);
  const slider = document.getElementById("volume");
  if (document.activeElement !== slider) slider.value = String(volume);
  document.getElementById("volume-label").textContent = volume + " %";
  const muteBtn = document.getElementById("mute");
  if (muteBtn) {
    muteBtn.classList.toggle("active", volume === 0);
    muteBtn.title = volume === 0 ? "Ton einschalten" : "Ton stumm schalten";
    muteBtn.setAttribute("aria-label", muteBtn.title);
    muteBtn.setAttribute("aria-pressed", volume === 0 ? "true" : "false");
  }
  const player = document.querySelector(".player");
  if (player) {
    player.classList.toggle("playing", titles.length > 0 && !state.paused);
    player.classList.toggle("paused", !!state.paused);
    player.classList.toggle("idle", titles.length === 0);
  }
  const download = state.download;
  showProgress(download ? download.percent : null);
}

/// Ton stumm schalten und die letzte Lautstärke merken.
function toggleMute() {
  if (!state) return;
  const volume = Number(state.config.volume || 0);
  if (volume > 0) {
    lastVolume = volume;
    setSetting("volume", 0);
  } else {
    setSetting("volume", lastVolume > 0 ? lastVolume : 50);
  }
}

function setStatus(text, error) {
  const node = document.getElementById("status");
  node.textContent = text;
  node.className = "status" + (error ? " error" : "");
}

function showProgress(percent) {
  const bar = document.getElementById("progress");
  if (percent === null || percent === undefined) {
    bar.classList.add("hidden");
    bar.querySelector("i").style.width = "0%";
  } else {
    bar.classList.remove("hidden");
    bar.querySelector("i").style.width = Math.max(0, Math.min(100, percent)) + "%";
  }
}

// ------------------------------------------------------------------ Dialoge

function openDialog(options) {
  const root = document.getElementById("dialog-root");
  root.replaceChildren();
  const previousFocus = document.activeElement;
  const overlay = el("div", "overlay");
  const dialog = el("div", "dialog");
  dialog.setAttribute("role", "dialog");
  dialog.setAttribute("aria-modal", "true");
  if (options.logo) {
    // 2.3.0 zeigt in Anmelde- und Passwortdialogen das App-Symbol (38 px).
    const logo = el("img", "dialog-logo");
    logo.src = "icons/wallura-76.png";
    logo.width = 38;
    logo.height = 38;
    logo.alt = "Wallura";
    dialog.appendChild(logo);
  }
  dialog.appendChild(el("h2", null, options.title));
  if (options.subtitle) dialog.appendChild(el("p", "sub", options.subtitle));
  if (options.notice) dialog.appendChild(el("p", "notice", options.notice));

  const values = {};
  const fields = options.fields || [];
  for (const field of fields) {
    const wrap = el("div", "field");
    const label = el("label", "field", field.label);
    wrap.appendChild(label);
    const input = el("input");
    input.type = field.type || "text";
    input.value = field.value || "";
    input.placeholder = field.placeholder || "";
    if (field.name) {
      values[field.name] = field.value || "";
      input.addEventListener("input", () => { values[field.name] = input.value; });
    }
    wrap.appendChild(input);
    dialog.appendChild(wrap);
    if (field.autofocus) setTimeout(() => input.focus(), 20);
  }

  let remember = options.check ? options.check.checked : false;
  if (options.check) {
    const check = el("label", "check");
    const box = el("input");
    box.type = "checkbox";
    box.checked = remember;
    box.addEventListener("change", () => { remember = box.checked; });
    check.appendChild(box);
    check.appendChild(document.createTextNode(" " + options.check.label));
    dialog.appendChild(check);
  }

  const error = el("div", "error");
  dialog.appendChild(error);
  const actions = el("div", "actions");
  const cancel = button(options.cancelLabel || "Abbrechen", "secondary", close);
  const submit = button(options.submitLabel || "Speichern",
    options.danger ? "danger" : "primary", async () => {
      error.textContent = "";
      submit.disabled = true;
      cancel.disabled = true;
      try {
        const message = await options.onSubmit(values, { remember });
        if (message) {
          error.textContent = message;
          submit.disabled = false;
          cancel.disabled = false;
        } else {
          close();
          await refresh();
        }
      } catch (err) {
        error.textContent = errorText(err);
        submit.disabled = false;
        cancel.disabled = false;
      }
    });
  actions.appendChild(cancel);
  actions.appendChild(submit);
  dialog.appendChild(actions);
  overlay.appendChild(dialog);
  overlay.addEventListener("mousedown", (event) => {
    if (event.target === overlay) close();
  });
  const keyHandler = (event) => {
    if (event.key === "Escape") {
      event.preventDefault();
      close();
      return;
    }
    if (event.key === "Enter" && event.target.tagName === "INPUT" && event.target.type !== "checkbox") {
      event.preventDefault();
      submit.click();
      return;
    }
    if (event.key === "Tab") {
      // Fokus im Dialog halten (Barrierefreiheit).
      const focusable = Array.from(dialog.querySelectorAll("button:not(:disabled), input:not(:disabled), select, [tabindex]:not([tabindex='-1'])"));
      if (!focusable.length) return;
      const firstNode = focusable[0];
      const lastNode = focusable[focusable.length - 1];
      if (event.shiftKey && document.activeElement === firstNode) {
        event.preventDefault();
        lastNode.focus();
      } else if (!event.shiftKey && document.activeElement === lastNode) {
        event.preventDefault();
        firstNode.focus();
      }
    }
  };
  document.addEventListener("keydown", keyHandler);

  function close() {
    document.removeEventListener("keydown", keyHandler);
    root.replaceChildren();
    if (previousFocus && previousFocus.focus && document.contains(previousFocus)) {
      try { previousFocus.focus(); } catch (e) {}
    }
  }
  root.appendChild(overlay);
  dialog.querySelector("h2").id = "dialog-title";
  dialog.setAttribute("aria-labelledby", "dialog-title");
  const first = dialog.querySelector("input");
  if (first) setTimeout(() => first.focus(), 20);
}

function showLogin() {
  openDialog({
    logo: true,
    title: "Anmelden",
    subtitle: "Bitte mit Name und Passwort anmelden. Wallpaper und Bibliothek bleiben beim Anmelden erhalten.",
    fields: [
      { name: "name", label: "Benutzername", autofocus: true },
      { name: "password", label: "Passwort", type: "password" },
    ],
    check: { label: "Angemeldet bleiben (beim nächsten Start nicht erneut anmelden)", checked: true },
    submitLabel: "Anmelden",
    onSubmit: async (values, extra) => {
      if (!values.name.trim() || !values.password) return "Bitte Name und Passwort eingeben.";
      await invoke("login", {
        name: values.name.trim(), password: values.password, remember: extra.remember,
      });
      return null;
    },
  });
}

function showCreateAccount() {
  openDialog({
    logo: true,
    title: "Konto erstellen",
    subtitle: "Das Konto ist ein normaler Nutzer. Administratorrechte hat nur das Besitzerkonto " +
      "„" + ADMIN_NAME + "“ (bzw. wer von ihm zum Administrator gemacht wird).",
    fields: [
      { name: "name", label: "Benutzername", placeholder: "z. B. Admin", autofocus: true },
      { name: "password", label: "Passwort", type: "password" },
      { name: "repeat", label: "Passwort wiederholen", type: "password" },
    ],
    submitLabel: "Konto erstellen",
    onSubmit: async (values) => {
      if (!values.name.trim() || !values.password) return "Bitte Name und Passwort eingeben.";
      if (values.password !== values.repeat) return "Die Passwörter sind nicht gleich.";
      await invoke("create_account", {
        name: values.name.trim(), password: values.password, repeat: values.repeat,
      });
      return null;
    },
  });
}

function showChangePassword() {
  openDialog({
    logo: true,
    title: "Passwort ändern",
    subtitle: "Bestätige zuerst dein aktuelles Passwort und lege dann ein neues fest.",
    fields: [
      { name: "current", label: "Aktuelles Passwort", type: "password", autofocus: true },
      { name: "new", label: "Neues Passwort", type: "password" },
      { name: "repeat", label: "Neues Passwort wiederholen", type: "password" },
    ],
    submitLabel: "Passwort speichern",
    onSubmit: async (values) => {
      await invoke("change_password", {
        current: values.current, new: values.new, repeat: values.repeat,
      });
      return null;
    },
  });
}

function showAddLink() {
  openDialog({
    title: "Link hinzufügen",
    subtitle: "Wallura erkennt YouTube-Links, direkte Videodateien und alles, was yt-dlp kann. " +
      "Einfügen geht mit dem Knopf, Strg+V oder Rechtsklick.",
    fields: [{ name: "url", label: "YouTube-, Video- oder Web-Link", placeholder: "https://…", autofocus: true }],
    submitLabel: "Hinzufügen",
    onSubmit: async (values) => {
      if (!values.url.trim()) return "Bitte einen Link eingeben oder einfügen.";
      await invoke("add_link", { url: values.url });
      return null;
    },
  });
}

function showRename(item) {
  openDialog({
    title: "Titel ändern",
    subtitle: "Bisher: " + (item.title || ""),
    fields: [{ name: "title", label: "Neuer Titel", value: item.title || "", autofocus: true }],
    submitLabel: "Speichern",
    onSubmit: async (values) => {
      if (!values.title.trim()) return "Der Titel darf nicht leer sein.";
      await invoke("rename_item", { id: item.id, title: values.title });
      return null;
    },
  });
}

function showAdminLogin() {
  openDialog({
    logo: true,
    title: "Als Administrator anmelden",
    subtitle: "Nur „" + ADMIN_NAME + "“ ist Administrator. Das Passwort wird auf dem Server geprüft " +
      "und auf diesem PC nie gespeichert – nur das Token, verschlüsselt mit DPAPI.",
    fields: [
      { name: "name", label: "Name", value: ADMIN_NAME },
      { name: "password", label: "Passwort", type: "password", autofocus: true },
    ],
    submitLabel: "Anmelden",
    onSubmit: async (values) => {
      await invoke("admin_login", { name: values.name.trim(), password: values.password });
      return null;
    },
  });
}

function showNewUser() {
  openDialog({
    title: "Neues Konto",
    subtitle: "Das Konto kann sich ab sofort bei Wallura anmelden. Administrator wird man nur " +
      "über die Server-Anmeldung als „" + ADMIN_NAME + "“.",
    fields: [
      { name: "name", label: "Benutzername", autofocus: true },
      { name: "password", label: "Passwort", type: "password" },
    ],
    submitLabel: "Konto anlegen",
    onSubmit: async (values) => {
      if (!values.name.trim() || !values.password) return "Bitte Name und Passwort eingeben.";
      await invoke("admin_action", {
        action: "local_create", name: values.name.trim(), password: values.password,
      });
      return null;
    },
  });
}

function showResetPassword(name, server) {
  openDialog({
    title: "Passwort zurücksetzen",
    subtitle: server
      ? "Neues Passwort für „" + name + "“ auf dem Server. Das Konto wird dabei abgemeldet."
      : "Neues Passwort für „" + name + "“.",
    fields: [
      { name: "password", label: "Neues Passwort", type: "password", autofocus: true },
      { name: "repeat", label: "Neues Passwort wiederholen", type: "password" },
    ],
    submitLabel: "Speichern",
    onSubmit: async (values) => {
      if (values.password.length < 4) return "Das neue Passwort braucht mindestens 4 Zeichen.";
      if (values.password !== values.repeat) return "Die neuen Passwörter sind nicht gleich.";
      await invoke("admin_action", {
        action: server ? "password" : "local_password",
        name, password: values.password, value: values.repeat,
      });
      return null;
    },
  });
}

function showAdminPassword() {
  openDialog({
    title: "Admin-Passwort ändern",
    subtitle: "Das Passwort gilt auf dem Server für alle PCs. Andere Admin-Tokens werden dabei " +
      "abgemeldet, dieser PC bleibt angemeldet.",
    fields: [
      { name: "current", label: "Aktuelles Passwort", type: "password", autofocus: true },
      { name: "new", label: "Neues Passwort", type: "password" },
      { name: "repeat", label: "Neues Passwort wiederholen", type: "password" },
    ],
    submitLabel: "Passwort speichern",
    onSubmit: async (values) => {
      if (values.new.length < 10) return "Das neue Passwort braucht mindestens 10 Zeichen.";
      if (values.new !== values.repeat) return "Die neuen Passwörter sind nicht gleich.";
      await invoke("admin_action", {
        action: "self_password", name: ADMIN_NAME, value: values.current, password: values.new,
      });
      return null;
    },
  });
}

function showRevokeTokens() {
  openDialog({
    title: "Alle Anmeldungen widerrufen",
    subtitle: "Meldet alle Administrator-Tokens ab – auch auf anderen PCs. Jeder PC muss sich " +
      "danach neu als " + ADMIN_NAME + " anmelden.",
    submitLabel: "Widerrufen",
    danger: true,
    onSubmit: async () => {
      await invoke("admin_action", { action: "revoke", name: "" });
      return null;
    },
  });
}

function confirmDialog(title, text, label, danger, action) {
  openDialog({
    title,
    subtitle: text,
    submitLabel: label,
    danger: !!danger,
    onSubmit: async () => {
      await action();
      return null;
    },
  });
}

function showUpdate(version) {
  openDialog({
    title: "Wallura " + version + " ist bereit",
    subtitle: "Das Update ist heruntergeladen. Nach der Installation startet Wallura von selbst neu.",
    submitLabel: "Jetzt installieren",
    cancelLabel: "Später",
    onSubmit: async () => {
      await invoke("install_update");
      return null;
    },
  });
}

// ------------------------------------------------------------------ Toast und Status

function toast(text, error) {
  const root = document.getElementById("toast-root");
  const node = el("div", "toast" + (error ? " error" : ""), text);
  root.appendChild(node);
  while (root.children.length > 3) root.firstChild.remove();
  setTimeout(() => node.remove(), 3800);
}

// ------------------------------------------------------------------ Befehlspalette

function paletteActions() {
  const actions = [
    { group: "Seiten", icon: "library", label: "Bibliothek öffnen", hint: "1", run: () => showPage("library") },
    { group: "Seiten", icon: "desk", label: "Eigener Desktop öffnen", hint: "2", run: () => showPage("desk") },
    { group: "Seiten", icon: "settings", label: "Einstellungen öffnen", hint: "3", run: () => showPage("settings") },
    { group: "Aktionen", icon: "plus", label: "Datei hinzufügen", run: () => { showPage("library"); addFiles(); } },
    { group: "Aktionen", icon: "link", label: "Link hinzufügen", run: () => { showPage("library"); showAddLink(); } },
    { group: "Aktionen", icon: "search", label: "Wallpaper suchen", hint: "/", run: () => { showPage("library"); focusSearch(); } },
    { group: "Aktionen", icon: "shuffle", label: "Zufälliges Wallpaper abspielen", run: () => invoke("random_wallpaper").then(refresh).catch((e) => toast(errorText(e), true)) },
    { group: "Aktionen", icon: "star", label: "Zufälligen Favoriten abspielen", run: () => invoke("random_favorite").then(refresh).catch((e) => toast(errorText(e), true)) },
    { group: "Aktionen", icon: "pause", label: "Pause / Weiter", run: () => invoke("toggle_pause").then(refresh).catch((e) => toast(errorText(e), true)) },
    { group: "Aktionen", icon: "close", label: "Alle Wallpaper stoppen", run: () => invoke("stop_all").then(refresh).catch((e) => toast(errorText(e), true)) },
    { group: "Ansicht", icon: "grid", label: "Ansicht wechseln (Raster / Liste)", run: () => setViewMode(viewMode === "list" ? "grid" : "list") },
    { group: "Ansicht", icon: "select", label: selecting ? "Mehrfachauswahl beenden" : "Mehrfachauswahl starten", run: () => { showPage("library"); setSelecting(!selecting); } },
    { group: "Ansicht", icon: "settings", label: "Einstellungen durchsuchen", run: () => {
      showPage("settings");
      const field = document.getElementById("settings-search");
      if (field) { setTimeout(() => { field.focus(); field.select(); }, 30); }
    } },
  ];
  if (state && state.account) {
    actions.push({ group: "Konto", icon: "user", label: "Abmelden", run: () => invoke("logout").then(refresh).catch((e) => toast(errorText(e), true)) });
  } else {
    actions.push({ group: "Konto", icon: "user", label: "Anmelden", run: showLogin });
  }
  return actions;
}

function focusSearch() {
  const field = document.getElementById("search");
  if (field) { field.focus(); field.select(); }
}

function openPalette() {
  if (palette) return;
  const root = document.getElementById("palette-root");
  if (!root) return;
  const previousFocus = document.activeElement;
  const overlay = el("div", "overlay");
  const box = el("div", "palette");
  box.setAttribute("role", "dialog");
  box.setAttribute("aria-modal", "true");
  box.setAttribute("aria-label", "Befehle");

  const inputRow = el("div", "palette-input");
  inputRow.appendChild(icon("search", 18));
  const input = el("input");
  input.type = "text";
  input.placeholder = "Befehl suchen – z. B. „Zufall“, „Liste“ oder „Einstellungen“";
  input.autocomplete = "off";
  input.spellcheck = false;
  inputRow.appendChild(input);
  inputRow.appendChild(el("kbd", null, "Esc"));
  box.appendChild(inputRow);

  const list = el("div", "palette-list");
  box.appendChild(list);
  const foot = el("div", "palette-foot");
  foot.appendChild(el("span", null, "↑ ↓  Auswählen"));
  foot.appendChild(el("span", null, "Enter  Ausführen"));
  foot.appendChild(el("span", null, "Esc  Schließen"));
  box.appendChild(foot);
  overlay.appendChild(box);
  root.replaceChildren(overlay);

  const actions = paletteActions();
  let matches = actions;
  let index = 0;

  function applyFilter() {
    const query = input.value.trim().toLowerCase();
    matches = actions.filter((action) =>
      !query || action.label.toLowerCase().includes(query) || action.group.toLowerCase().includes(query));
    if (index >= matches.length) index = Math.max(0, matches.length - 1);
    draw();
  }

  function draw() {
    list.replaceChildren();
    if (!matches.length) {
      list.appendChild(el("div", "palette-empty", "Kein Befehl gefunden."));
      return;
    }
    let group = "";
    matches.forEach((action, i) => {
      if (action.group !== group) {
        group = action.group;
        list.appendChild(el("div", "palette-group", group.toUpperCase()));
      }
      const item = el("button", "palette-item" + (i === index ? " active" : ""));
      item.type = "button";
      item.appendChild(icon(action.icon));
      item.appendChild(el("span", null, action.label));
      if (action.hint) item.appendChild(el("kbd", null, action.hint));
      item.addEventListener("mousemove", () => { if (index !== i) { index = i; markActive(); } });
      item.addEventListener("click", () => run(i));
      list.appendChild(item);
    });
  }

  function markActive() {
    const nodes = list.querySelectorAll(".palette-item");
    nodes.forEach((node, i) => node.classList.toggle("active", i === index));
    const active = nodes[index];
    if (active && active.scrollIntoView) active.scrollIntoView({ block: "nearest" });
  }

  function run(i) {
    const action = matches[i];
    close();
    if (action) action.run();
  }

  function close() {
    document.removeEventListener("keydown", onKey, true);
    root.replaceChildren();
    palette = null;
    if (previousFocus && previousFocus.focus && document.contains(previousFocus)) {
      try { previousFocus.focus(); } catch (e) {}
    }
  }

  function onKey(event) {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      close();
    } else if (event.key === "ArrowDown") {
      event.preventDefault();
      if (matches.length) { index = (index + 1) % matches.length; markActive(); }
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      if (matches.length) { index = (index - 1 + matches.length) % matches.length; markActive(); }
    } else if (event.key === "Enter") {
      event.preventDefault();
      run(index);
    } else if (event.key === "Tab") {
      event.preventDefault();
    }
  }

  input.addEventListener("input", () => { index = 0; applyFilter(); });
  overlay.addEventListener("mousedown", (event) => { if (event.target === overlay) close(); });
  document.addEventListener("keydown", onKey, true);
  palette = { close, input };
  draw();
  setTimeout(() => input.focus(), 20);
}

// ------------------------------------------------------------------ Seitenwechsel

function showPage(name) {
  page = name;
  document.querySelectorAll(".page").forEach((node) => {
    node.classList.toggle("active", node.id === "page-" + name);
  });
  document.querySelectorAll(".nav-btn").forEach((node) => {
    const active = node.dataset.page === name;
    node.classList.toggle("active", active);
    if (active) node.setAttribute("aria-current", "page");
    else node.removeAttribute("aria-current");
  });
}

// ------------------------------------------------------------------ Start

function bindEvents() {
  document.querySelectorAll(".nav-btn").forEach((node) => {
    node.addEventListener("click", () => showPage(node.dataset.page));
  });

  document.getElementById("add-file").addEventListener("click", addFiles);
  document.getElementById("add-link").addEventListener("click", showAddLink);

  document.getElementById("search").addEventListener("input", (event) => {
    searchText = event.target.value;
    clearTimeout(searchTimer);
    searchTimer = setTimeout(renderLibrary, 250);
  });

  document.querySelectorAll("#kind-filter button").forEach((node) => {
    node.addEventListener("click", () => setSetting("last_kind", node.dataset.kind));
  });

  document.getElementById("sort").addEventListener("change", (event) => {
    setSetting("sort", event.target.value);
  });

  document.getElementById("random-all").addEventListener("click", () => {
    invoke("random_wallpaper").then(refresh).catch((e) => toast(errorText(e), true));
  });
  document.getElementById("random-favorite").addEventListener("click", () => {
    invoke("random_favorite").then(refresh).catch((e) => toast(errorText(e), true));
  });

  document.getElementById("pause").addEventListener("click", () => {
    invoke("toggle_pause").then(refresh).catch((e) => toast(errorText(e), true));
  });
  document.getElementById("next").addEventListener("click", () => {
    invoke("next_wallpaper").then(refresh).catch((e) => toast(errorText(e), true));
  });
  document.getElementById("stop").addEventListener("click", () => {
    invoke("stop_all").then(refresh).catch((e) => toast(errorText(e), true));
  });

  const volume = document.getElementById("volume");
  volume.addEventListener("input", () => {
    document.getElementById("volume-label").textContent = volume.value + " %";
    clearTimeout(volumeTimer);
    volumeTimer = setTimeout(() => {
      invoke("set_setting", { key: "volume", value: Number(volume.value) }).catch(() => {});
    }, 400);
  });

  const mute = document.getElementById("mute");
  if (mute) mute.addEventListener("click", toggleMute);

  const viewGrid = document.getElementById("view-grid");
  const viewList = document.getElementById("view-list");
  if (viewGrid) viewGrid.addEventListener("click", () => setViewMode("grid"));
  if (viewList) viewList.addEventListener("click", () => setViewMode("list"));

  const selectToggle = document.getElementById("select-toggle");
  if (selectToggle) selectToggle.addEventListener("click", () => setSelecting(!selecting));
  const bulkAll = document.getElementById("bulk-all");
  if (bulkAll) bulkAll.addEventListener("click", bulkSelectAll);
  const bulkFav = document.getElementById("bulk-fav");
  if (bulkFav) bulkFav.addEventListener("click", bulkFavorite);
  const bulkRemoveBtn = document.getElementById("bulk-remove");
  if (bulkRemoveBtn) bulkRemoveBtn.addEventListener("click", bulkRemove);
  const bulkCancel = document.getElementById("bulk-cancel");
  if (bulkCancel) bulkCancel.addEventListener("click", () => setSelecting(false));

  const settingsSearch = document.getElementById("settings-search");
  if (settingsSearch) {
    settingsSearch.addEventListener("input", () => {
      settingsQuery = settingsSearch.value;
      applySettingsFilter();
    });
  }

  // Globale Tastenkürzel – nur außerhalb von Eingabefeldern und Dialogen.
  document.addEventListener("keydown", (event) => {
    const mod = event.ctrlKey || event.metaKey;
    if (document.querySelector(".overlay") || palette) {
      // In Dialogen und der Palette übernimmt deren eigener Tastatur-Handler.
      return;
    }
    if (mod && !event.shiftKey && !event.altKey && event.key.toLowerCase() === "k") {
      event.preventDefault();
      openPalette();
      return;
    }
    const tag = (event.target && event.target.tagName) || "";
    const typing = tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || (event.target && event.target.isContentEditable);
    if (typing) {
      if (event.key === "Escape" && event.target.id === "search") {
        searchText = "";
        event.target.value = "";
        renderLibrary();
        event.target.blur();
      }
      return;
    }
    if (event.altKey) return;
    if (event.key === "/") {
      event.preventDefault();
      showPage("library");
      focusSearch();
    } else if (event.key === "1") {
      showPage("library");
    } else if (event.key === "2") {
      showPage("desk");
    } else if (event.key === "3") {
      showPage("settings");
    } else if (event.key === " " && tag !== "BUTTON") {
      event.preventDefault();
      invoke("toggle_pause").then(refresh).catch((e) => toast(errorText(e), true));
    }
  });

  listen("status", (payload) => {
    if (payload && typeof payload === "object") {
      setStatus(payload.text || "", !!payload.error);
      if (payload.error) toast(payload.text || "", true);
    } else {
      setStatus(String(payload), false);
    }
  });
  listen("progress", (payload) => {
    showProgress(payload === null || payload === undefined ? null : Number(payload));
  });
  listen("update-ready", (payload) => {
    const version = payload && payload.version ? payload.version : String(payload || "");
    showUpdate(version);
  });
  listen("state", () => refresh());
}

bindEvents();
refresh();
