# -*- coding: utf-8 -*-
"""
Wallura – Desktop-Widgets (Akku, Ping, Musik) als mpv-ASS-Overlay

Warum ASS und kein eigenes Fenster?
-----------------------------------
Die Widgets sollen über dem Live-Wallpaper liegen, aber *hinter* den
Desktop-Symbolen und ohne Mausklick. Genau das leistet das bestehende
mpv-Overlay: Wallura schickt dem mpv-Prozess jedes Monitors ein
``osd-overlay``-Kommando, mpv zeichnet den Text in den Videoframe. Kein
zusätzliches Fenster, kein Fokusklau, kein Flackern.

Overlay-Ids
-----------
``27`` gehört dem Desk-Skript (wallura.py, Uhr/Datum/Text, eigener Sekundentakt).
Damit sich beide nicht gegenseitig überschreiben, benutzen die Widgets ``28``.
Beide sind mpv-ASS-Overlays, es gibt also weiterhin nur einen Zeichentakt pro
Sekunde und keine doppelte Last.

Cover oder Vinyl?
------------------
Ein echtes Coverbild ginge nur über ``overlay-add`` und würde dann *im Video*
kleben (auch nach dem Pausieren, beim Wechsel und auf jedem Screenshot). Der
Notch und die Taskleiste zeigen das echte Cover (tkinter kann Bilder), das
Desktop-Widget zeichnet stattdessen eine Vinyl-Scheibe als ASS-Grafik. Das ist
billiger, bleibt immer lesbar und verschwindet mit dem Overlay.

Das Modul ist auf jedem System importierbar: Es benutzt nur reine
Zeichenfunktionen, keine Windows-Aufrufe. Die Daten kommen von außen.
"""

from __future__ import annotations

import math

OVL_ID = 28          # 27 = Desk-Uhr, 28 = Widgets
ACCENT_RGB = (92, 200, 255)
TEXT_RGB = (243, 245, 249)
MUTED_RGB = (141, 150, 168)
OK_RGB = (126, 240, 192)
WARN_RGB = (245, 191, 63)
BAD_RGB = (255, 111, 126)
PANEL_RGB = (17, 19, 25)


# ----------------------------------------------------------------------------- ASS-Helfer
def ass_color(rgb):
    """RGB -> ASS-Farbe (BBGGRR)."""
    r, g, b = rgb[:3]
    return f"&H{int(b):02X}{int(g):02X}{int(r):02X}&"


def ass_alpha(alpha):
    """ASS-Deckkraft: 0 = deckend, 255 = unsichtbar."""
    return "" if not alpha else f"\\1a&H{min(255, max(0, int(alpha))):02X}&"


def ass_escape(text):
    """ASS kennt { } als Tags und \\ als Escape – alles andere ist normaler Text."""
    out = []
    for ch in str(text):
        if ch in "{}":
            out.append("(" if ch == "{" else ")")
        elif ch == "\\":
            out.append("/")
        elif ord(ch) < 32:
            out.append(" ")
        else:
            out.append(ch)
    return "".join(out)


def ass_text(text, x, y, size, rgb, font="Segoe UI", bold=False, align=7, alpha=0):
    """Eine ASS-Zeile mit sauberem Text: kein Rand, kein Schatten (bord0/shad0)."""
    return (f"{{\\an{align}\\pos({int(x)},{int(y)})\\fs{max(8, int(size))}"
            f"\\c{ass_color(rgb)}{ass_alpha(alpha)}\\bord0\\shad0\\b{1 if bold else 0}"
            f"\\fn{font}}}{ass_escape(text)}")


def ass_rect(x, y, w, h, rgb, alpha=0, radius=8):
    """Gefülltes, abgerundetes Rechteck als ASS-Zeichnung."""
    x, y, w, h = int(x), int(y), max(1, int(w)), max(1, int(h))
    r = max(0, min(int(radius), w // 2, h // 2))
    if r == 0:
        path = f"m 0 0 l {w} 0 {w} {h} 0 {h}"
    else:
        path = (f"m {r} 0 l {w - r} 0 b {w} 0 {w} {r} {w} {r} "
                f"l {w} {h - r} b {w} {h} {w - r} {h} {w - r} {h} "
                f"l {r} {h} b 0 {h} 0 {h - r} 0 {h - r} "
                f"l 0 {r} b 0 0 {r} 0 {r} 0")
    return (f"{{\\an7\\pos({x},{y})\\p1\\c{ass_color(rgb)}{ass_alpha(alpha)}"
            f"\\bord0\\shad0}}{path}{{\\p0}}")


def ass_rect_stroke(x, y, w, h, rgb, alpha=0x20, radius=14, width=1):
    """Nur die Kontur eines abgerundeten Rechtecks (Glas-Kante)."""
    x, y, w, h = int(x), int(y), max(1, int(w)), max(1, int(h))
    r = max(0, min(int(radius), w // 2, h // 2))
    path = (f"m {r} 0 l {w - r} 0 b {w} 0 {w} {r} {w} {r} "
            f"l {w} {h - r} b {w} {h} {w - r} {h} {w - r} {h} "
            f"l {r} {h} b 0 {h} 0 {h - r} 0 {h - r} "
            f"l 0 {r} b 0 0 {r} 0 {r} 0")
    return (f"{{\\an7\\pos({x},{y})\\p1\\1a&HFF&\\bord{max(1, int(width))}"
            f"\\3c{ass_color(rgb)}\\3a&H{min(255, max(0, int(alpha))):02X}&\\shad0}}"
            f"{path}{{\\p0}}")


def ass_circle(cx, cy, radius, rgb, alpha=0, segments=28):
    """Kreis als ASS-Polygon (Vinyl-Scheibe)."""
    points = []
    for i in range(segments):
        angle = (2.0 * math.pi * i) / segments
        points.append(f"{int(radius + radius * math.cos(angle))} "
                      f"{int(radius + radius * math.sin(angle))}")
    path = "m " + " l ".join(points)
    return (f"{{\\an7\\pos({int(cx - radius)},{int(cy - radius)})\\p1"
            f"\\c{ass_color(rgb)}{ass_alpha(alpha)}\\bord0\\shad0}}{path}{{\\p0}}")


def ass_circle_ring(cx, cy, radius, rgb, alpha=0x30, segments=40, width=1):
    """Kreis nur als Kontur – die Rillen der Vinyl-Scheibe."""
    points = []
    for i in range(segments):
        angle = (2.0 * math.pi * i) / segments
        points.append(f"{int(radius + radius * math.cos(angle))} "
                      f"{int(radius + radius * math.sin(angle))}")
    path = "m " + " l ".join(points)
    return (f"{{\\an7\\pos({int(cx - radius)},{int(cy - radius)})\\p1\\1a&HFF&"
            f"\\bord{max(1, int(width))}\\3c{ass_color(rgb)}"
            f"\\3a&H{min(255, max(0, int(alpha))):02X}&\\shad0}}{path}{{\\p0}}")


def fmt_seconds(value):
    try:
        value = max(0, int(float(value)))
    except (TypeError, ValueError):
        value = 0
    return f"{value // 60}:{value % 60:02d}"


def ping_color(ms):
    if ms is None:
        return MUTED_RGB
    if ms < 60:
        return OK_RGB
    if ms < 150:
        return WARN_RGB
    return BAD_RGB


# ----------------------------------------------------------------------------- Zeichnen
def build_widget_events(widgets, state, width=1920, height=1080, font="Segoe UI"):
    """Baut die ASS-Zeilen für ein Monitor-Overlay.

    ``widgets``: Konfigurationsblock ``cfg["widgets"]``
    ``state``:   {"battery": {...}|None, "ping": {...}, "media": {...}}
    -> Liste von ASS-Events (leer = Overlay ausblenden).
    """
    widgets = widgets if isinstance(widgets, dict) else {}
    state = state if isinstance(state, dict) else {}
    W, H = max(320, int(width)), max(240, int(height))
    scale = H / 1080.0
    margin = max(18, int(min(W, H) * 0.045))
    events = []

    # -- Musik-Widget unten links: Glaskarte mit Vinyl --------------------
    if widgets.get("music"):
        media = state.get("media") or {}
        active = bool(media.get("active"))
        card_w, card_h = int(430 * scale), int(134 * scale)
        x, y = margin, H - margin - card_h
        radius = int(22 * scale)
        events.append(ass_rect(x, y, card_w, card_h, PANEL_RGB, alpha=0x54, radius=radius))
        events.append(ass_rect_stroke(x, y, card_w, card_h, (255, 255, 255), alpha=0xE8,
                                      radius=radius, width=1))
        events.append(ass_rect(x + radius, y + 1, card_w - 2 * radius,
                               max(1, int(1 * scale)), (255, 255, 255), alpha=0xC8, radius=1))
        events.append(ass_rect(x, y + int(18 * scale), max(2, int(3 * scale)),
                               card_h - int(36 * scale), ACCENT_RGB, alpha=0x60, radius=2))
        vinyl_cx, vinyl_cy = x + int(66 * scale), y + card_h // 2
        vinyl_r = int(46 * scale)
        events.append(ass_circle(vinyl_cx, vinyl_cy, vinyl_r, (10, 12, 18), alpha=0x10))
        for factor, ring_alpha in ((0.94, 0x38), (0.78, 0x42), (0.60, 0x4C), (0.44, 0x54)):
            events.append(ass_circle_ring(vinyl_cx, vinyl_cy, int(vinyl_r * factor),
                                          (150, 170, 200), alpha=ring_alpha,
                                          width=max(1, int(scale))))
        events.append(ass_circle(vinyl_cx, vinyl_cy, int(vinyl_r * 0.30), ACCENT_RGB))
        events.append(ass_circle(vinyl_cx, vinyl_cy, int(vinyl_r * 0.06), (10, 12, 18)))
        tx = x + int(132 * scale)
        if active:
            title = (media.get("title") or "").strip() or "Unbekannter Titel"
            artist = (media.get("artist") or "").strip()
            if len(title) > 32:
                title = title[:31].rstrip() + "…"
            if len(artist) > 38:
                artist = artist[:37].rstrip() + "…"
            events.append(ass_text("JETZT LÄUFT", tx, y + int(16 * scale), int(14 * scale),
                                   (112, 124, 142), font, True))
            events.append(ass_text(title, tx, y + int(34 * scale), int(29 * scale), TEXT_RGB,
                                   font, True))
            events.append(ass_text(artist or "Unbekannter Künstler", tx, y + int(70 * scale),
                                   int(19 * scale), ACCENT_RGB, font))
            pos = media.get("position") or 0
            dur = media.get("duration") or 0
            line_y = y + card_h - int(24 * scale)
            bar_w = card_w - int(150 * scale)
            events.append(ass_rect(tx, line_y, bar_w, max(3, int(4 * scale)), (72, 78, 94),
                                   alpha=0x3C, radius=2))
            if dur > 0:
                fraction = max(0.0, min(1.0, pos / dur))
            else:
                fraction = 0.0
            filled = max(2, int(bar_w * fraction))
            events.append(ass_rect(tx, line_y, filled, max(3, int(4 * scale)), ACCENT_RGB,
                                   radius=2))
            if fraction > 0:
                events.append(ass_circle(tx + filled, line_y + max(2, int(2 * scale)),
                                         max(2, int(3 * scale)), ACCENT_RGB))
            events.append(ass_text(f"{fmt_seconds(pos)} / {fmt_seconds(dur)}",
                                   tx + bar_w + int(10 * scale), line_y - int(8 * scale),
                                   int(16 * scale), MUTED_RGB, font))
            events.append(ass_text("⏸" if media.get("playing") else "▶",
                                   x + card_w - int(30 * scale), y + int(16 * scale),
                                   int(19 * scale), MUTED_RGB, "Segoe UI Symbol"))
        else:
            events.append(ass_text("Keine Wiedergabe", tx, y + int(36 * scale),
                                   int(24 * scale), TEXT_RGB, font, True))
            events.append(ass_text("Musik starten – das Widget zeigt Titel und Künstler.",
                                   tx, y + int(72 * scale), int(16 * scale), MUTED_RGB, font))

    # -- System-Karten unten rechts: Akku und Ping ------------------------
    card_w2 = int(216 * scale)
    cursor_y = H - margin
    card_radius = int(16 * scale)
    if widgets.get("ping"):
        ping = state.get("ping") or {}
        ms = ping.get("ms")
        h2 = int(58 * scale)
        x2 = W - margin - card_w2
        y2 = cursor_y - h2
        events.append(ass_rect(x2, y2, card_w2, h2, PANEL_RGB, alpha=0x54, radius=card_radius))
        events.append(ass_rect_stroke(x2, y2, card_w2, h2, (255, 255, 255), alpha=0xE8,
                                      radius=card_radius, width=1))
        if ms is None:
            value, color, host = "–", MUTED_RGB, "keine Verbindung"
        else:
            value, color = f"{int(round(ms))} ms", ping_color(ms)
            host = (ping.get("host") or "Ping")[:24]
        events.append(ass_circle(x2 + int(22 * scale), y2 + h2 // 2, max(3, int(4 * scale)), color))
        events.append(ass_text("PING", x2 + int(36 * scale), y2 + int(10 * scale),
                               int(12 * scale), (112, 124, 142), font, True))
        events.append(ass_text(value, x2 + int(36 * scale), y2 + int(25 * scale),
                               int(19 * scale), color, font, True))
        events.append(ass_text(host, x2 + card_w2 - int(14 * scale), y2 + int(22 * scale),
                               int(13 * scale), MUTED_RGB, font, align=9))
        cursor_y = y2 - int(8 * scale)
    if widgets.get("battery"):
        battery = state.get("battery")
        h3 = int(70 * scale)
        x3 = W - margin - card_w2
        y3 = cursor_y - h3
        events.append(ass_rect(x3, y3, card_w2, h3, PANEL_RGB, alpha=0x54, radius=card_radius))
        events.append(ass_rect_stroke(x3, y3, card_w2, h3, (255, 255, 255), alpha=0xE8,
                                      radius=card_radius, width=1))
        events.append(ass_text("AKKU", x3 + int(16 * scale), y3 + int(10 * scale),
                               int(12 * scale), (112, 124, 142), font, True))
        if battery is None:
            events.append(ass_text("Kein Akku erkannt", x3 + int(16 * scale),
                                   y3 + int(28 * scale), int(15 * scale), MUTED_RGB, font))
        else:
            percent = battery.get("percent")
            percent = 100 if percent is None else max(0, min(100, int(percent)))
            color = OK_RGB if percent > 30 else (WARN_RGB if percent > 12 else BAD_RGB)
            events.append(ass_text(f"{percent} %", x3 + int(16 * scale), y3 + int(26 * scale),
                                   int(22 * scale), TEXT_RGB, font, True))
            cap = "lädt" if battery.get("charging") else ""
            if cap:
                events.append(ass_text(cap, x3 + card_w2 - int(16 * scale), y3 + int(30 * scale),
                                       int(13 * scale), OK_RGB, font, align=9))
            bar_w, bar_h = card_w2 - int(32 * scale), max(4, int(5 * scale))
            bx, by = x3 + int(16 * scale), y3 + h3 - int(18 * scale)
            events.append(ass_rect(bx, by, bar_w, bar_h, (64, 70, 84), alpha=0x40,
                                   radius=bar_h // 2))
            events.append(ass_rect(bx, by, max(3, int(bar_w * percent / 100)), bar_h, color,
                                   radius=bar_h // 2))

    return events


# ----------------------------------------------------------------------------- Steuerung
class WidgetOverlay:
    """Hält die Widget-Overlays aller Monitore aktuell.

    ``tick()`` wird von der App jede Sekunde aufgerufen (UI-Thread), sammelt den
    Zustand und schickt nur bei Änderung neue ASS-Zeilen an die mpv-Prozesse.
    Bei Vollbild, Pause oder Akkuschonung wird das Overlay ausgeblendet.
    """

    def __init__(self, player, cfg_getter, media, ping, battery_fn, premium_fn,
                 on_error=None):
        self.player = player
        self.cfg_getter = cfg_getter
        self.media = media
        self.ping = ping
        self.battery_fn = battery_fn
        self.premium_fn = premium_fn
        self.on_error = on_error
        self._sent = {}
        self._cleared = False
        self._battery = None
        self._battery_at = 0.0

    # -- Konfiguration ------------------------------------------------------
    def _cfg(self):
        cfg = self.cfg_getter() or {}
        widgets = cfg.get("widgets") if isinstance(cfg.get("widgets"), dict) else {}
        return cfg, widgets

    def wanted(self):
        cfg, widgets = self._cfg()
        if not any(widgets.get(k) for k in ("music", "battery", "ping")):
            return False
        return bool(self.premium_fn())

    def _monitors(self, widgets):
        raw = widgets.get("monitors")
        if isinstance(raw, list) and raw:
            return {int(i) for i in raw if str(i).isdigit()}
        return None  # None = alle

    # -- Daten --------------------------------------------------------------
    def _battery_state(self):
        import time
        now = time.time()
        if now - self._battery_at >= 5.0:  # Akku ändert sich langsam – alle 5 s reicht
            self._battery = self.battery_fn()
            self._battery_at = now
        return self._battery

    def state(self):
        return {"battery": self._battery_state(), "ping": self.ping.state() if self.ping else {},
                "media": self.media.snapshot() if self.media else {}}

    # -- Ausgabe ------------------------------------------------------------
    def tick(self):
        cfg, widgets = self._cfg()
        instances = dict(getattr(self.player, "instances", {}) or {})
        running = bool(instances)
        active = self.wanted() and running
        paused = bool(getattr(self.player, "paused_manual", False) or
                      getattr(self.player, "_paused", False))
        if not active or paused:
            if not self._cleared:
                self.clear()
            return
        self._cleared = False
        allowed = self._monitors(widgets)
        state = self.state()
        font = "Segoe UI"
        for idx, inst in instances.items():
            if allowed is not None and idx not in allowed:
                if idx in self._sent:
                    self.player.set_overlay(idx, [], *inst["rect"][2:])
                    self._sent.pop(idx, None)
                continue
            w, h = inst["rect"][2], inst["rect"][3]
            events = build_widget_events(widgets, state, w, h, font)
            sig = "\n".join(events)
            if self._sent.get(idx) == sig:
                continue
            self._sent[idx] = sig
            self.player.set_overlay(idx, events, w, h)

    def clear(self):
        for idx in list(self._sent):
            inst = (getattr(self.player, "instances", {}) or {}).get(idx)
            try:
                if inst is not None:
                    self.player.set_overlay(idx, [], inst["rect"][2], inst["rect"][3])
            except Exception as exc:
                if self.on_error:
                    self.on_error(f"Widget-Overlay: {exc}")
        self._sent.clear()
        self._cleared = True

    def invalidate(self):
        """Nach Konfigurationsänderungen neu zeichnen."""
        self._sent.clear()
        self._cleared = False
