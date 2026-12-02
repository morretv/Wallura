(() => {
  "use strict";

  const STORAGE_TOKEN = "wallura.phone.token";
  const STORAGE_DEVICE = "wallura.phone.device";
  const STORAGE_PROFILE = "wallura.phone.profile";

  const ICONS = {
    prev: '<path d="M7 5v14M19 5l-9 7 9 7z"/>',
    next: '<path d="M17 5v14M5 5l9 7-9 7z"/>',
    play: '<path d="M8 5l11 7-11 7z"/>',
    pause: '<path d="M8 4h3v16H8zM14 4h3v16h-3z"/>',
    music: '<path d="M9 18a3 3 0 1 1-2-2.8V5l12-2v11a3 3 0 1 1-2-2.8V7.2L9 8.6z"/>',
    library: '<path d="M4 4h4v16H4zM10 4h4v16h-4zM17 5l3-.8 3 15.4-3 .8z"/>',
    lock: '<path d="M12 2a5 5 0 0 1 5 5v2h1a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2v-8a2 2 0 0 1 2-2h1V7a5 5 0 0 1 5-5zm0 2a3 3 0 0 0-3 3v2h6V7a3 3 0 0 0-3-3z"/>',
    restart: '<path d="M12 4V2L8 5l4 3V6a6 6 0 1 1-6 6H4a8 8 0 1 0 8-8z"/>',
    power: '<path d="M11 3h2v10h-2zM6.3 6.7l1.4 1.4A6 6 0 1 0 18 12a6 6 0 0 0-1.7-4.2l1.4-1.4A8 8 0 1 1 6.3 6.7z"/>',
    default: '<path d="M12 2l3 7h7l-5.5 4.5L18 21l-6-4-6 4 1.5-7.5L2 9h7z"/>',
  };

  const PROFILE_FILTER = {
    Gaming: ["media-prev", "media-playpause", "media-next", "open-music", "launch-app"],
    Arbeit: ["open-music", "open-library", "lock", "media-playpause"],
    Klassisch: null,
  };

  const el = (id) => document.getElementById(id);
  const state = {
    token: localStorage.getItem(STORAGE_TOKEN) || "",
    device: localStorage.getItem(STORAGE_DEVICE) || "",
    profile: localStorage.getItem(STORAGE_PROFILE) || "Klassisch",
    socket: null,
    poll: 0,
    reconnect: 0,
    shortcuts: [],
    latest: null,
  };

  /* ---------- Hilfen ---------- */
  function setStatus(text, mode) {
    el("statusText").textContent = text;
    el("status").dataset.state = mode;
  }

  function toast(text) {
    const box = el("toast");
    box.textContent = text;
    box.hidden = false;
    clearTimeout(toast.timer);
    toast.timer = setTimeout(() => { box.hidden = true; }, 2600);
  }

  async function api(path, options = {}) {
    const headers = Object.assign({ "Content-Type": "application/json" }, options.headers || {});
    if (state.token) headers.Authorization = "Bearer " + state.token;
    const response = await fetch(path, Object.assign({}, options, { headers }));
    let body = null;
    try { body = await response.json(); } catch (_) { /* leer */ }
    return { ok: response.ok, status: response.status, body };
  }

  function icon(name) {
    return '<svg viewBox="0 0 24 24" aria-hidden="true">' + (ICONS[name] || ICONS.default) + "</svg>";
  }

  /* ---------- Kopplung ---------- */
  async function pair() {
    const code = el("pairCode").value.replace(/\D/g, "").slice(0, 6);
    const name = el("pairName").value.trim() || "Mein Handy";
    const hint = el("pairHint");
    hint.classList.remove("error");

    if (code.length !== 6) {
      hint.textContent = "Bitte den sechsstelligen Code vom PC eingeben.";
      hint.classList.add("error");
      return;
    }

    el("pairBtn").disabled = true;
    hint.textContent = "Verbinde …";
    try {
      const result = await api("/api/pair", { method: "POST", body: JSON.stringify({ code, deviceName: name }) });
      if (!result.ok || !result.body || !result.body.token) {
        hint.textContent = result.status === 429
          ? "Zu viele Versuche. Bitte am PC einen neuen Code erzeugen."
          : "Der Code stimmt nicht oder ist abgelaufen.";
        hint.classList.add("error");
        return;
      }

      state.token = result.body.token;
      state.device = result.body.deviceName || name;
      localStorage.setItem(STORAGE_TOKEN, state.token);
      localStorage.setItem(STORAGE_DEVICE, state.device);
      showDashboard();
      connect();
    } catch (_) {
      hint.textContent = "Der PC ist nicht erreichbar. Gleiches Netzwerk?";
      hint.classList.add("error");
    } finally {
      el("pairBtn").disabled = false;
    }
  }

  function unpair() {
    localStorage.removeItem(STORAGE_TOKEN);
    localStorage.removeItem(STORAGE_DEVICE);
    state.token = "";
    disconnect();
    showPairing();
  }

  /* ---------- Ansicht ---------- */
  function showPairing() {
    el("pairing").hidden = false;
    el("dashboard").hidden = true;
    setStatus("Nicht verbunden", "offline");
    el("pairCode").focus();
  }

  function showDashboard() {
    el("pairing").hidden = true;
    el("dashboard").hidden = false;
    el("pcName").textContent = state.device ? state.device + " · verbunden" : "Verbunden";
    setStatus("Verbunden", "online");
    applyProfile(state.profile);
  }

  function applyProfile(profile) {
    state.profile = profile;
    localStorage.setItem(STORAGE_PROFILE, profile);
    document.querySelectorAll("[data-profile]").forEach((button) => {
      button.classList.toggle("is-on", button.dataset.profile === profile);
    });
    renderShortcuts();
  }

  function renderShortcuts() {
    const row = el("shortcuts");
    const filter = PROFILE_FILTER[state.profile];
    const list = (state.shortcuts || []).filter((item) => !filter || filter.includes(item.id));
    row.innerHTML = "";
    list.forEach((item) => {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "shortcut";
      button.dataset.action = item.id;
      button.dataset.danger = item.dangerous ? "true" : "false";
      button.innerHTML = icon(item.icon) + "<span>" + escapeHtml(item.label) + "</span>";
      button.addEventListener("click", () => runAction(item));
      row.appendChild(button);
    });

    if (list.length === 0) {
      const empty = document.createElement("p");
      empty.className = "muted small";
      empty.textContent = "Für dieses Profil sind keine Verknüpfungen hinterlegt.";
      row.appendChild(empty);
    }
  }

  function escapeHtml(text) {
    return String(text).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  }

  function render(snapshot) {
    if (!snapshot) return;
    state.latest = snapshot;
    state.shortcuts = snapshot.shortcuts || [];
    renderShortcuts();

    el("clock").textContent = snapshot.timeText || "--:--";
    el("date").textContent = snapshot.dateText || "";

    const media = snapshot.media || {};
    el("trackTitle").textContent = media.hasMedia ? (media.title || "Unbekannter Titel") : "Keine Wiedergabe";
    el("trackArtist").textContent = media.hasMedia
      ? (media.artist || "Unbekannter Künstler")
      : "Starte einen Player auf dem PC";
    el("progressFill").style.width = Math.max(0, Math.min(100, (media.progress || 0) * 100)) + "%";

    const playButton = document.querySelector('[data-action="media-playpause"] svg');
    if (playButton) playButton.innerHTML = media.isPlaying ? ICONS.pause : ICONS.play;
    document.querySelectorAll('[data-action="media-playpause"]').forEach((button) => {
      button.setAttribute("aria-label", media.isPlaying ? "Pause" : "Wiedergabe");
    });

    el("cpuValue").textContent = Math.round(snapshot.cpuPercent || 0) + " %";
    el("ramValue").textContent = Math.round(snapshot.ramPercent || 0) + " %";
    el("cpuBar").style.width = Math.max(0, Math.min(100, snapshot.cpuPercent || 0)) + "%";
    el("ramBar").style.width = Math.max(0, Math.min(100, snapshot.ramPercent || 0)) + "%";
    el("ramText").textContent = snapshot.ramText || "";

    setStatus(snapshot.connected ? "Verbunden" : "PC nicht erreichbar", snapshot.connected ? "online" : "offline");
  }

  /* ---------- Aktionen ---------- */
  async function runAction(item) {
    let confirm = false;
    if (item.dangerous) {
      confirm = window.confirm(item.label + " wirklich ausführen?");
      if (!confirm) return;
    }

    try {
      const result = await api("/api/action", {
        method: "POST",
        body: JSON.stringify({ action: item.id, confirm }),
      });

      if (result.status === 429) {
        toast("Bitte kurz warten.");
        return;
      }

      if (!result.ok) {
        toast(result.status === 409 ? "Bitte bestätigen." : "Aktion nicht möglich.");
        return;
      }

      toast(item.label + " ausgeführt.");
      refresh();
    } catch (_) {
      toast("PC nicht erreichbar.");
      setStatus("PC nicht erreichbar", "offline");
    }
  }

  /* ---------- Live-Daten ---------- */
  async function refresh() {
    if (!state.token) return;
    try {
      const result = await api("/api/state");
      if (result.status === 401) { unpair(); return; }
      if (result.ok) render(result.body);
      else setStatus("PC nicht erreichbar", "offline");
    } catch (_) {
      setStatus("PC nicht erreichbar", "offline");
    }
  }

  function connect() {
    if (!state.token || !("WebSocket" in window)) { startPolling(); return; }
    disconnect(true);

    const protocol = location.protocol === "https:" ? "wss:" : "ws:";
    const socket = new WebSocket(protocol + "//" + location.host + "/ws?token=" + encodeURIComponent(state.token));
    state.socket = socket;

    socket.addEventListener("open", () => {
      clearInterval(state.poll);
      state.poll = 0;
      setStatus("Verbunden", "online");
    });

    socket.addEventListener("message", (event) => {
      try { render(JSON.parse(event.data)); } catch (_) { /* ignorieren */ }
    });

    socket.addEventListener("close", () => {
      state.socket = null;
      setStatus("Verbindung getrennt", "offline");
      startPolling();
      clearTimeout(state.reconnect);
      state.reconnect = setTimeout(connect, 5000);
    });

    socket.addEventListener("error", () => { try { socket.close(); } catch (_) {} });
  }

  function disconnect(quiet) {
    clearTimeout(state.reconnect);
    if (state.socket) {
      try { state.socket.close(); } catch (_) {}
      state.socket = null;
    }
    if (!quiet) {
      clearInterval(state.poll);
      state.poll = 0;
    }
  }

  function startPolling() {
    clearInterval(state.poll);
    refresh();
    state.poll = setInterval(refresh, 3000);
  }

  /* ---------- Start ---------- */
  function boot() {
    el("pairBtn").addEventListener("click", pair);
    el("pairCode").addEventListener("keydown", (event) => { if (event.key === "Enter") pair(); });
    el("pairName").addEventListener("keydown", (event) => { if (event.key === "Enter") pair(); });
    el("unpairBtn").addEventListener("click", unpair);
    document.querySelectorAll("[data-profile]").forEach((button) => {
      button.addEventListener("click", () => applyProfile(button.dataset.profile));
    });

    document.querySelectorAll("[data-action]").forEach((button) => {
      button.addEventListener("click", () => {
        const id = button.dataset.action;
        const known = state.shortcuts.find((item) => item.id === id);
        runAction(known || { id, label: button.getAttribute("aria-label") || "Aktion", dangerous: false });
      });
    });

    document.addEventListener("visibilitychange", () => {
      if (document.visibilityState === "visible" && state.token) {
        if (!state.socket) connect();
        refresh();
      }
    });

    if (state.token) {
      showDashboard();
      connect();
    } else {
      showPairing();
    }
  }

  boot();
})();
