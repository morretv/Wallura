/* Testoberfläche für die PC-Oberfläche (app/ui).
 * Ersetzt in der Vorschau die Tauri-Schicht durch einen lokalen Zustand im
 * Browser, damit sich Bibliothek, Einstellungen, Desktop und Dialoge ohne
 * Windows/WebView2 durchklicken und prüfen lassen. Wird nur vom
 * Vorschau-Server tools/ui-preview/server.mjs eingebunden. */
(function () {
  "use strict";

  const now = Math.floor(Date.now() / 1000);

  function poster(title, c1, c2, glyph) {
    const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="480" height="270" viewBox="0 0 480 270">' +
      '<defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1">' +
      '<stop offset="0" stop-color="' + c1 + '"/><stop offset="1" stop-color="' + c2 + '"/>' +
      '</linearGradient></defs>' +
      '<rect width="480" height="270" fill="url(#g)"/>' +
      '<circle cx="' + (glyph === "auto" ? 380 : 90) + '" cy="60" r="52" fill="rgba(255,255,255,.12)"/>' +
      '<circle cx="' + (glyph === "auto" ? 380 : 90) + '" cy="60" r="26" fill="rgba(255,255,255,.18)"/>' +
      '<path d="M0 210 L120 140 L210 190 L310 110 L410 175 L480 130 L480 270 L0 270 Z" fill="rgba(4,8,16,.35)"/>' +
      '<rect x="0" y="0" width="480" height="270" fill="url(#g)" opacity="0"/>' +
      '</svg>';
    return "data:image/svg+xml;charset=utf-8," + encodeURIComponent(svg);
  }

  const POSTERS = {
    "w-neon": poster("Neon-Wellen", "#0f2f4f", "#3a1d63", "auto"),
    "w-anime": poster("Anime-Dämmerung", "#43215c", "#0c3b55", "auto"),
    "w-berg": poster("Bergmorgen", "#1c3a52", "#7a4a2c", "auto"),
    "w-lofi": poster("Lofi-Regen", "#16283d", "#231a3c", "auto"),
    "w-klavier": poster("Klavier bei Nacht", "#101827", "#44284a", "auto"),
    "w-yt": poster("Synthwave Mix", "#3d1420", "#27103f", "auto"),
    "w-web": poster("Nordlichter", "#0a2a2c", "#102c52", "auto"),
    "w-desk": poster("Eigener Desktop", "#1a2240", "#0d3a4f", "auto"),
  };

  const items = [
    { id: "w-neon", src: "C:\\Users\\Gast\\Videos\\Neon-Wellen.mp4", kind: "local", title: "Neon-Wellen", plays: 14, fav: true, added: now - 3600, thumb: POSTERS["w-neon"] },
    { id: "w-anime", src: "C:\\Users\\Gast\\Videos\\Anime-Daemmerung.mp4", kind: "local", title: "Anime-Dämmerung", plays: 9, fav: true, added: now - 8600, thumb: POSTERS["w-anime"] },
    { id: "w-berg", src: "C:\\Users\\Gast\\Videos\\Bergmorgen.mp4", kind: "local", title: "Bergmorgen", plays: 3, fav: false, added: now - 19000, thumb: POSTERS["w-berg"] },
    { id: "w-lofi", src: "C:\\Users\\Gast\\Videos\\Lofi-Regen.mp4", kind: "local", title: "Lofi-Regen", plays: 0, fav: false, added: now - 30000 },
    { id: "w-klavier", src: "C:\\Users\\Gast\\Videos\\Klavier bei Nacht.mp4", kind: "local", title: "Klavier bei Nacht", plays: 5, fav: false, added: now - 41000 },
    { id: "w-yt", src: "https://www.youtube.com/watch?v=demo123", kind: "youtube", title: "Synthwave Mix – 1 Stunde", plays: 21, fav: true, added: now - 52000, thumb: POSTERS["w-yt"] },
    { id: "w-web", src: "https://example.org/nordlichter.mp4", kind: "web", title: "Nordlichter", plays: 1, fav: false, added: now - 63000, thumb: POSTERS["w-web"] },
  ];

  function defaultConfig() {
    return {
      items: JSON.parse(JSON.stringify(items)),
      current: null,
      assign: { "0": "w-neon", "1": "w-anime" },
      volume: 35,
      fit: "cover",
      monitor: "all",
      quality: "1080",
      fps_limit: 30,
      rotate_min: 0,
      sort: "new",
      fav_playlist: false,
      quiet_hours: false,
      pause_battery: false,
      random_start: false,
      notify_rotate: true,
      speed: 1,
      flip: false,
      rotate180: false,
      brightness: 100,
      grayscale: false,
      night_id: "",
      last_kind: "Alle",
      pause_fullscreen: true,
      autostart: false,
      auto_update: true,
      update_repo: "",
      admin_token: "",
      appearance: "Glas",
      icon: "Blau",
      bar: { on: false, style: "Blase", side: "Aus", apps: true, media: true, status: true, taskbar: true, monitor: 0, x: null, y: null },
      notch: { on: false, monitor: 0, glass: true },
      widgets: { music: false, battery: false, ping: false, clock_style: "Gestapelt", monitors: [], ping_host: "1.1.1.1:443", clock_24h: true },
      look: "Standard",
      desk: { bg: "", theme: "Anime-Dämmerung", clock: true, date: true, text: "", pos: "Unten links", color: "Weiß", font: "Segoe UI", size: 72 },
    };
  }

  const store = {
    version: "5.0.1",
    config: defaultConfig(),
    monitors: [
      { index: 0, x: 0, y: 0, width: 2560, height: 1440, primary: true },
      { index: 1, x: 2560, y: 0, width: 1920, height: 1080, primary: false },
    ],
    account: null,
    is_admin: false,
    admin_accounts: [],
    admin_notice: false,
    cloud_status: "",
    tools: { mpv: true, ytdlp: true },
    playing: [{ monitor: 0, id: "w-neon", title: "Neon-Wellen" }, { monitor: 1, id: "w-anime", title: "Anime-Dämmerung" }],
    paused: false,
    status: "Bereit.",
    update: null,
    download: null,
    users: [{ name: "Gast", role: "user", is_me: false }],
    stats: { mb: 412.6, text: "" },
    data_dir: "C:\\Users\\Gast\\AppData\\Roaming\\Wallura",
    repo: "morretv/Wallura",
    total: 7,
    dash: {
      enabled: false, running: false, port: 8765, urls: ["http://192.168.1.20:8765"],
      devices: [], apps_text: "",
      actions: [
        { id: "pause", label: "Pause / Weiter", dangerous: false, allowed: true },
        { id: "next", label: "Nächstes Wallpaper", dangerous: false, allowed: true },
        { id: "stop", label: "Alle stoppen", dangerous: true, allowed: false },
        { id: "launch", label: "Programm starten", dangerous: true, allowed: false },
      ],
    },
  };

  const listeners = new Map();
  const calls = [];

  function clone(value) { return JSON.parse(JSON.stringify(value)); }

  function emit(name, payload) {
    for (const cb of listeners.get(name) || []) {
      try { cb({ payload: clone(payload) }); } catch (error) { console.error(error); }
    }
  }

  function emitState() { emit("state", null); }

  function stateJson() {
    store.total = store.config.items.length;
    return clone({
      version: store.version,
      config: store.config,
      monitors: store.monitors,
      account: store.account,
      is_admin: store.is_admin,
      admin_accounts: store.admin_accounts,
      admin_notice: store.admin_notice,
      cloud_status: store.cloud_status,
      tools: store.tools,
      playing: store.playing,
      paused: store.paused,
      status: store.status,
      update: store.update,
      download: store.download,
      users: store.users,
      stats: store.stats,
      data_dir: store.data_dir,
      repo: store.repo,
      total: store.total,
    });
  }

  function setPath(obj, key, value) {
    const parts = key.split(".");
    let node = obj;
    for (let i = 0; i < parts.length - 1; i++) {
      if (!node[parts[i]] || typeof node[parts[i]] !== "object") node[parts[i]] = {};
      node = node[parts[i]];
    }
    node[parts[parts.length - 1]] = value;
  }

  function refreshPlaying() {
    const playing = [];
    for (const [monitor, id] of Object.entries(store.config.assign || {})) {
      if (!id) continue;
      const item = store.config.items.find((entry) => entry.id === id);
      if (item) playing.push({ monitor: Number(monitor), id, title: item.title });
    }
    store.playing = playing;
  }

  const handlers = {
    state: () => stateJson(),
    set_setting: ({ key, value }) => {
      setPath(store.config, key, value);
      if (key === "volume") store.status = "Lautstärke " + value + " %.";
      return null;
    },
    thumb: ({ id }) => POSTERS[id] || null,
    toggle_fav: ({ id }) => {
      const item = store.config.items.find((entry) => entry.id === id);
      if (item) item.fav = !item.fav;
      store.status = item && item.fav ? "Als Favorit markiert." : "Aus Favoriten entfernt.";
      return null;
    },
    apply_item: ({ id }) => {
      const targets = store.config.monitor === "all" ? store.monitors.map((m) => m.index) : [Number(store.config.monitor)];
      for (const monitor of targets) store.config.assign[String(monitor)] = id;
      refreshPlaying();
      const item = store.config.items.find((entry) => entry.id === id);
      if (item) { item.plays = (item.plays || 0) + 1; store.status = "Wallpaper läuft: " + item.title; }
      return null;
    },
    apply_all: ({ id }) => {
      for (const monitor of store.monitors) store.config.assign[String(monitor.index)] = id;
      refreshPlaying();
      store.status = "Auf allen Monitoren gestartet.";
      return null;
    },
    remove_item: ({ id }) => {
      store.config.items = store.config.items.filter((entry) => entry.id !== id);
      for (const key of Object.keys(store.config.assign)) {
        if (store.config.assign[key] === id) delete store.config.assign[key];
      }
      refreshPlaying();
      store.status = "Wallpaper entfernt.";
      return null;
    },
    rename_item: ({ id, title }) => {
      const item = store.config.items.find((entry) => entry.id === id);
      if (item) item.title = String(title).trim();
      refreshPlaying();
      return null;
    },
    add_link: ({ url }) => {
      const id = "w-link-" + Math.random().toString(36).slice(2, 7);
      store.config.items.unshift({ id, src: String(url).trim(), kind: "web", title: String(url).trim(), plays: 0, fav: false, added: Math.floor(Date.now() / 1000), thumb: null });
      store.status = "Link hinzugefügt.";
      return null;
    },
    add_files: () => { store.status = "2 Wallpaper hinzugefügt."; return null; },
    random_wallpaper: () => {
      const pool = store.config.items;
      if (!pool.length) return null;
      const pick = pool[Math.floor(Math.random() * pool.length)];
      handlers.apply_item({ id: pick.id });
      return null;
    },
    random_favorite: () => {
      const pool = store.config.items.filter((entry) => entry.fav);
      if (!pool.length) { store.status = "Keine Favoriten vorhanden."; return null; }
      handlers.apply_item({ id: pool[Math.floor(Math.random() * pool.length)].id });
      return null;
    },
    toggle_pause: () => { store.paused = !store.paused; store.status = store.paused ? "Pausiert." : "Wallpaper läuft."; return null; },
    stop_all: () => { store.config.assign = {}; store.playing = []; store.status = "Alle Wallpaper gestoppt."; store.paused = false; return null; },
    next_wallpaper: () => {
      const current = store.playing[0] && store.playing[0].id;
      const ids = store.config.items.map((entry) => entry.id);
      const index = ids.indexOf(current);
      const next = ids[(index + 1) % ids.length];
      if (next) handlers.apply_all({ id: next });
      return null;
    },
    install_tools: () => { store.tools = { mpv: true, ytdlp: true }; store.status = "Tools installiert."; return null; },
    check_updates: () => { store.update = null; store.status = "Wallura ist aktuell."; return null; },
    install_update: () => null,
    download_item: () => { store.status = "Download abgeschlossen."; return null; },
    remove_duplicates: () => { store.status = "Keine doppelten Einträge gefunden."; return null; },
    remove_favorites: () => {
      for (const item of store.config.items) item.fav = false;
      store.status = "Favoriten entfernt.";
      return null;
    },
    remake_thumbs: () => { store.status = "Vorschauen neu erzeugt."; return null; },
    screenshot: () => { store.status = "Screenshot gespeichert."; return null; },
    export_library: () => { store.status = "Bibliothek exportiert."; return null; },
    import_library: () => { store.status = "Bibliothek importiert."; return null; },
    open_data_dir: () => null,
    desk_background: () => POSTERS["w-anime"],
    desk_pick_background: () => { store.config.desk.bg = "C:\\Users\\Gast\\Bilder\\mein-desktop.png"; return null; },
    desk_set_background: ({ src }) => { store.config.desk.bg = src || ""; return null; },
    desk_export: () => { store.status = "Wallpaper gespeichert."; return null; },
    desk_apply: () => { store.config.assign = { "0": "desk", "1": "desk" }; store.playing = store.monitors.map((m) => ({ monitor: m.index, id: "desk", title: "Eigener Desktop" })); return null; },
    desk_stop: () => { store.config.assign = {}; store.playing = []; return null; },
    login: ({ name, password }) => {
      if (!name || !password) throw new Error("Bitte Name und Passwort eingeben.");
      if (password.length < 4) throw new Error("Name oder Passwort ist falsch.");
      store.account = { name, role: "user" };
      store.users = [{ name, role: "user", is_me: true }];
      store.status = "Angemeldet.";
      return null;
    },
    logout: () => { store.account = null; store.users = []; return null; },
    create_account: ({ name, password, repeat }) => {
      if (password !== repeat) throw new Error("Die Passwörter sind nicht gleich.");
      store.users.push({ name, role: "user", is_me: false });
      store.status = "Konto „" + name + "“ angelegt.";
      return null;
    },
    change_password: ({ current }) => {
      if (String(current).length < 4) throw new Error("Das aktuelle Passwort ist falsch.");
      return null;
    },
    admin_login: ({ password }) => {
      if (password !== "admin") throw new Error("Anmeldung fehlgeschlagen: Passwort falsch.");
      store.is_admin = true;
      store.admin_accounts = [
        { name: "MorreTv", role: "admin", locked: false, last_seen: now - 300, platform: "Windows", device: "PC" },
        { name: "Mia", role: "user", locked: false, last_seen: now - 7200, platform: "Android", device: "Pixel 8" },
      ];
      store.cloud_status = "Mit dem Server verbunden.";
      return null;
    },
    admin_logout: () => { store.is_admin = false; store.admin_accounts = []; return null; },
    admin_accounts: () => null,
    admin_action: () => { store.status = "Aktion ausgeführt."; return null; },
    dash_state: () => clone(store.dash),
    dash_start: () => { store.dash.enabled = true; store.dash.running = true; return null; },
    dash_stop: () => { store.dash.enabled = false; store.dash.running = false; return null; },
    dash_pair_code: () => ({ code: "482913", url: "http://192.168.1.20:8765", qr: '<svg viewBox="0 0 21 21" xmlns="http://www.w3.org/2000/svg"><rect width="21" height="21" fill="#fff"/><path fill="#08090d" d="M1 1h7v7H1zM2 2v5h5V2zM3 3h3v3H3zM13 1h7v7h-7zM14 2v5h5V2zM15 3h3v3h-3zM1 13h7v7H1zM2 14v5h5v-5zM3 15h3v3H3zM9 1h1v2H9zM9 4h1v2H9zM9 7h2v1H9zM9 9h1v3H9zM11 9h2v1h-2zM13 10h1v2h-1zM15 9h2v2h-2zM18 9h2v1h-2zM10 13h2v1h-2zM13 13h1v3h-1zM15 12h1v2h-1zM17 13h3v1h-3zM10 16h1v2h-1zM12 17h2v1h-2zM15 16h2v2h-2zM18 15h2v3h-2zM10 19h2v1h-2zM14 19h3v1h-3zM19 19h1v1h-1z"/></svg>' }),
    dash_revoke: () => null,
    dash_allow: () => null,
    dash_set_apps: () => null,
    dash_firewall: () => "Firewall-Regel gesetzt.",
    desk_export_done: () => null,
  };

  function invoke(cmd, args) {
    calls.push({ cmd, args: args || {} });
    return new Promise((resolve, reject) => {
      setTimeout(() => {
        try {
          if (!(cmd in handlers)) throw new Error("Unbekannter Befehl: " + cmd);
          const result = handlers[cmd](args || {});
          if (cmd !== "state" && cmd !== "thumb" && cmd !== "dash_state" && cmd !== "desk_background" && cmd !== "dash_pair_code") {
            emitState();
          }
          resolve(result);
        } catch (error) {
          reject(error);
        }
      }, 20);
    });
  }

  window.__TAURI__ = {
    core: { invoke },
    event: {
      listen(name, cb) {
        if (!listeners.has(name)) listeners.set(name, []);
        listeners.get(name).push(cb);
        return Promise.resolve(() => {});
      },
      emit(name, payload) { emit(name, payload); },
    },
  };

  // Testhilfen für die Browser-Konsole und automatisierte Prüfungen.
  window.__walluraMock = {
    store,
    calls,
    emit,
    reset() {
      store.config = defaultConfig();
      store.playing = [{ monitor: 0, id: "w-neon", title: "Neon-Wellen" }, { monitor: 1, id: "w-anime", title: "Anime-Dämmerung" }];
      store.paused = false;
      emitState();
    },
  };
})();
