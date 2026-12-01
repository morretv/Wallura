# -*- coding: utf-8 -*-
"""
Wallura – Notch (schwebende Insel oben in der Mitte)

Der Notch ist ein schmales, abgerundetes Fenster am oberen Bildschirmrand. Ein
Klick klappt ihn zu einem Panel mit Tabs auf:

* **Musik** – Cover, Titel, Künstler, Fortschritt und Wiedergabetasten
* **Widgets** – Akku, Ping und die Day-Clock in der gewählten Schrift
* **Schnellzugriff** – Ordner, Windows-Einstellungen, Sound, Netzwerk, Mitteilungen
* **Info** – Version und kurze Hinweise

Technisch ist der Notch ein ``tk.Toplevel`` wie die bestehende Taskleiste:
``overrideredirect``, ``-topmost``, Schlüsselfarbe ``BAR_KEY`` als Transparenz,
abgerundet über ``round_points``-artige Canvas-Polygone. Zusätzlich bekommt das
Fenster ``WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW`` – Klicks kommen an, aber der
Notch stiehlt keiner Anwendung den Fokus und taucht nicht in Alt+Tab auf.

Es gibt bewusst keine Mausbedienung auf dem *Wallpaper* (das ist mpv und kann
keine Klicks): alles Bedienbare sitzt in diesem Fenster.

Glas-Optik: tkinter kann keine per-Pixel-Transparenz und deshalb keinen echten
Blur hinter seinem Canvas zeigen – ein Acrylic-Aufruf wäre unsichtbar, weil der
Canvas deckend darüber malt. Die „Glas“-Optik ist daher eine halbtransparente
Fläche mit feinem Rand (Fenster-Alpha + Farbkey), was zuverlässig mit ``BAR_KEY``
zusammenspielt. ``wallura_glass.acrylic`` bleibt für Fenster ohne Canvas-Inhalt
verfügbar.
"""

from __future__ import annotations

import math
import time
import tkinter as tk

try:
    from PIL import ImageTk
except Exception:  # pragma: no cover
    ImageTk = None

import wallura_glass as glass

BAR_KEY = "#010203"
SURFACE = "#111319"
SURFACE2 = "#191c24"
SURFACE3 = "#20242e"
BORDER = "#262b36"
TEXT = "#f3f5f9"
MUTED = "#8d96a8"
ACCENT = "#5cc8ff"
ON_ACCENT = "#041e2a"
DANGER = "#ff8f94"
FONT = "Segoe UI"

TABS = (("musik", "♪", "Musik"),
        ("widgets", "◷", "Widgets"),
        ("links", "⌂", "Schnellzugriff"),
        ("info", "ⓘ", "Info"))

WEEK = ("Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag")
MONTH = ("Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August",
         "September", "Oktober", "November", "Dezember")


def round_points(x1, y1, x2, y2, r, steps=14):
    """Punkte für ein abgerundetes Rechteck (wie in wallura.py für die Leiste)."""
    points = []
    corners = (((x1 + r, y1 + r), 180, 270), ((x2 - r, y1 + r), 270, 360),
               ((x2 - r, y2 - r), 0, 90), ((x1 + r, y2 - r), 90, 180))
    for (cx, cy), start, end in corners:
        for i in range(steps + 1):
            angle = (start + (end - start) * i / steps) * math.pi / 180.0
            points.extend((cx + r * math.cos(angle), cy + r * math.sin(angle)))
    return points


def fmt_time(seconds):
    try:
        seconds = max(0, int(float(seconds)))
    except (TypeError, ValueError):
        seconds = 0
    return f"{seconds // 60}:{seconds % 60:02d}"


class NotchWindow:
    COLLAPSED_W, COLLAPSED_H = 236, 38
    PANEL_W, PANEL_H = 560, 424

    def __init__(self, parent, cfg, media, ping, battery_fn, monitors_fn,
                 open_uri, show_app, fullscreen_fn, on_error=None, version=""):
        self.parent = parent
        self.cfg = cfg
        self.media = media
        self.ping = ping
        self.battery_fn = battery_fn
        self.monitors_fn = monitors_fn
        self.open_uri = open_uri
        self.show_app = show_app
        self.fullscreen_fn = fullscreen_fn
        self.on_error = on_error
        self.version = version
        self.win = None
        self.canvas = None
        self.expanded = False
        self.tab = "musik"
        self._cover_ref = None
        self._cover_key = None
        self._collapsed_text = ""
        self._hidden_by_fullscreen = False
        self._battery = None
        self._battery_at = 0.0

    # -- Lebenszyklus -------------------------------------------------------
    def show(self):
        if self.win is not None:
            self._place()
            return
        try:
            win = tk.Toplevel(self.parent)
            win.overrideredirect(True)
            win.attributes("-topmost", True)
            try:
                win.attributes("-transparentcolor", BAR_KEY)
            except Exception:
                pass
            win.configure(bg=BAR_KEY)
            self.win = win
            self.canvas = tk.Canvas(win, bg=BAR_KEY, highlightthickness=0, bd=0)
            self.canvas.pack(fill="both", expand=True)
            glass.no_activate(win)
            glass.topmost(win)
            self._size(self.COLLAPSED_W, self.COLLAPSED_H)
            self._place()
            self.draw()
        except Exception as exc:
            self.win = None
            if self.on_error:
                self.on_error(f"Notch ließ sich nicht öffnen: {exc}")

    def destroy(self):
        win, self.win = self.win, None
        self.canvas = None
        self._cover_ref = None
        if win is not None:
            try:
                win.destroy()
            except Exception:
                pass

    def set_cfg(self, cfg):
        self.cfg = cfg
        if self.win is not None:
            self._place()
            self.draw()

    # -- Fenster ------------------------------------------------------------
    def _size(self, w, h):
        if self.win is None:
            return
        self.win.geometry(f"{w}x{h}")
        if self.canvas is not None:
            self.canvas.configure(width=w, height=h)

    def _monitor_rect(self):
        notch = self.cfg.get("notch") if isinstance(self.cfg.get("notch"), dict) else {}
        try:
            monitors = self.monitors_fn() or []
        except Exception:
            monitors = []
        index = notch.get("monitor", 0)
        if not monitors:
            return 0, 0, 1920, 1080
        index = index if isinstance(index, int) and 0 <= index < len(monitors) else 0
        return monitors[index]["rect"]

    def _place(self):
        if self.win is None:
            return
        w = self.PANEL_W if self.expanded else self.COLLAPSED_W
        h = self.PANEL_H if self.expanded else self.COLLAPSED_H
        self._size(w, h)
        mx, my, mw, mh = self._monitor_rect()
        x = mx + max(0, (mw - w) // 2)
        y = my + 8
        self.win.geometry(f"{w}x{h}+{x}+{y}")

    # -- Zeichnen -----------------------------------------------------------
    def draw(self):
        if self.win is None or self.canvas is None:
            return
        try:
            self.canvas.delete("all")
            if self.expanded:
                self._draw_panel()
            else:
                self._draw_pill()
        except Exception as exc:
            if self.on_error:
                self.on_error(f"Notch zeichnen: {exc}")

    def _rounded(self, x1, y1, x2, y2, r, fill, outline=None):
        self.canvas.create_polygon(round_points(x1, y1, x2, y2, r), smooth=True,
                                   fill=fill, outline=outline or fill, width=1)

    def _draw_pill(self):
        w, h = self.COLLAPSED_W, self.COLLAPSED_H
        self._rounded(1, 1, w - 1, h - 1, h // 2 - 1, SURFACE2, BORDER)
        now = time.localtime()
        clock = time.strftime("%H:%M", now)
        self.canvas.create_text(20, h // 2, text=clock, anchor="w", fill=TEXT,
                                font=(FONT, 12, "bold"))
        media = self.media.snapshot() if self.media else {}
        title = (media.get("title") or "").strip()
        if media.get("active") and title:
            label = ("♪ " + title)[:26]
            self.canvas.create_text(w // 2 + 4, h // 2, text=label, anchor="center",
                                    fill=ACCENT if media.get("playing") else MUTED,
                                    font=(FONT, 10))
        else:
            self.canvas.create_text(w // 2 + 4, h // 2, text="Wallura", anchor="center",
                                    fill=MUTED, font=(FONT, 10))
        self.canvas.create_text(w - 18, h // 2, text="⌄", anchor="center", fill=MUTED,
                                font=(FONT, 12, "bold"))
        for item in self.canvas.find_all():
            self.canvas.tag_bind(item, "<Button-1>", lambda e: self.toggle(True))

    def _draw_panel(self):
        w, h = self.PANEL_W, self.PANEL_H
        self._rounded(1, 1, w - 1, h - 1, 26, SURFACE2, BORDER)
        # Kopf: Uhr, Datum, Schließen
        now = time.localtime()
        self.canvas.create_text(26, 30, text=time.strftime("%H:%M", now), anchor="w",
                                fill=TEXT, font=(FONT, 26, "bold"))
        self.canvas.create_text(112, 32, text=f"{WEEK[now.tm_wday]}, {now.tm_mday}. "
                                              f"{MONTH[now.tm_mon - 1]}", anchor="w",
                                fill=MUTED, font=(FONT, 11))
        close = self.canvas.create_text(w - 28, 28, text="✕", anchor="center", fill=MUTED,
                                        font=(FONT, 14, "bold"))
        self.canvas.tag_bind(close, "<Button-1>", lambda e: self.toggle(False))
        self.canvas.create_line(20, 60, w - 20, 60, fill=BORDER)

        # Tab-Leiste
        x = 26
        for key, icon, label in TABS:
            active = key == self.tab
            box = self.canvas.create_polygon(
                round_points(x, 72, x + 120, 106, 12), smooth=True,
                fill=SURFACE3 if active else SURFACE2, outline=BORDER if not active else ACCENT)
            icon_item = self.canvas.create_text(x + 20, 89, text=icon, anchor="center",
                                                fill=ACCENT if active else MUTED,
                                                font=(FONT, 12, "bold"))
            label_item = self.canvas.create_text(
                x + 36, 89, text=label, anchor="w", fill=TEXT if active else MUTED,
                font=(FONT, 11, "bold" if active else "normal"))
            for item in (box, icon_item, label_item):
                self.canvas.tag_bind(item, "<Button-1>", lambda e, k=key: self.set_tab(k))
            x += 128

        area = (20, 118, w - 20, h - 16)
        if self.tab == "musik":
            self._draw_music(*area)
        elif self.tab == "widgets":
            self._draw_widgets(*area)
        elif self.tab == "links":
            self._draw_links(*area)
        else:
            self._draw_info(*area)

    # -- Tabs ---------------------------------------------------------------
    def _draw_music(self, x1, y1, x2, y2):
        media = self.media.snapshot() if self.media else {}
        cover_size = 150
        cx, cy = x1 + 20, y1 + 30
        self._rounded(cx, cy, cx + cover_size, cy + cover_size, 18, SURFACE3, BORDER)
        cover = media.get("cover")
        key = (media.get("title"), media.get("artist"))
        if key != self._cover_key:
            self._cover_key = key
            self._cover_ref = None
            if cover is not None and ImageTk is not None:
                try:
                    thumb = cover.copy()
                    thumb.thumbnail((cover_size - 8, cover_size - 8))
                    self._cover_ref = ImageTk.PhotoImage(thumb)
                except Exception:
                    self._cover_ref = None
        if self._cover_ref is not None:
            self.canvas.create_image(cx + cover_size // 2, cy + cover_size // 2,
                                     image=self._cover_ref)
        if self._cover_ref is None:
            self.canvas.create_text(cx + cover_size // 2, cy + cover_size // 2, text="♪",
                                    fill=MUTED, font=(FONT, 44, "bold"))
        tx = cx + cover_size + 24
        if media.get("active"):
            title = (media.get("title") or "Unbekannter Titel").strip()
            artist = (media.get("artist") or "Unbekannter Künstler").strip()
            self.canvas.create_text(tx, cy + 6, text=title[:34] + ("…" if len(title) > 34 else ""),
                                    anchor="nw", fill=TEXT, font=(FONT, 18, "bold"),
                                    width=306)
            self.canvas.create_text(tx, cy + 56, text=artist[:40], anchor="nw", fill=ACCENT,
                                    font=(FONT, 12))
            pos = media.get("position") or 0
            dur = media.get("duration") or 0
            bar_y = cy + 96
            fraction = max(0.0, min(1.0, pos / dur)) if dur > 0 else 0.0
            # Wellen-Fortschritt: kleine Sinuswelle, links in Akzentfarbe.
            step, total, amp = 10, 300, 4
            for offset in range(0, total, step):
                x1 = tx + offset
                x2 = tx + min(total, offset + step)
                y1 = bar_y + int(amp * math.sin(offset / 14.0))
                y2 = bar_y + int(amp * math.sin((offset + step) / 14.0))
                done = fraction > 0 and offset <= total * fraction
                self.canvas.create_line(x1, y1, x2, y2, fill=ACCENT if done else BORDER,
                                        width=3)
            self.canvas.create_text(tx, bar_y + 14, text=fmt_time(pos), anchor="nw",
                                    fill=MUTED, font=(FONT, 10))
            self.canvas.create_text(tx + 300, bar_y + 14, text=fmt_time(dur), anchor="ne",
                                    fill=MUTED, font=(FONT, 10))
        else:
            self.canvas.create_text(tx, cy + 20, text="Keine Wiedergabe", anchor="nw",
                                    fill=TEXT, font=(FONT, 17, "bold"))
            self.canvas.create_text(tx, cy + 54, text="Starte Musik in einer App – Titel, "
                                                      "Künstler und Cover erscheinen hier.",
                                    anchor="nw", fill=MUTED, font=(FONT, 11), width=290)

        # Steuerung
        buttons = (("⏮", "previous", 40), ("⏯", "play_pause", 0), ("⏭", "next", -40))
        base_x, base_y = (x1 + x2) // 2 - 128, y2 - 70
        for label, action, offset in buttons:
            bx = base_x + 76 + offset
            circle = self.canvas.create_oval(bx - 26, base_y - 26, bx + 26, base_y + 26,
                                             fill=ACCENT if action == "play_pause" else SURFACE3,
                                             outline=BORDER)
            icon = self.canvas.create_text(bx, base_y, text=label, fill=ON_ACCENT if
                                           action == "play_pause" else TEXT,
                                           font=("Segoe UI Symbol", 17))
            for item in (circle, icon):
                self.canvas.tag_bind(item, "<Button-1>", lambda e, a=action: self.control(a))
        self.canvas.create_text(x1 + 4, y2 - 36, text="Klick auf die Tasten steuert den "
                                                     "aktiven Player.", anchor="w",
                                fill=MUTED, font=(FONT, 10))

    def _draw_widgets(self, x1, y1, x2, y2):
        battery = self._battery_state()
        ping = self.ping.state() if self.ping else {}
        rows = []
        if battery is None:
            rows.append(("Akku", "Kein Akku erkannt", MUTED))
        else:
            percent = battery.get("percent")
            label = "wird geladen" if battery.get("charging") else "im Akkubetrieb"
            rows.append(("Akku", f"{'–' if percent is None else str(percent) + ' %'} · {label}",
                         ACCENT if battery.get("charging") else TEXT))
        ms = ping.get("ms")
        if ms is None:
            rows.append(("Netz", "keine Verbindung", MUTED))
        else:
            color = ACCENT if ms < 60 else ("#f5bf3f" if ms < 150 else DANGER)
            rows.append(("Ping", f"{int(round(ms))} ms", color))
        now = time.localtime()
        rows.append(("Uhr", time.strftime("%H:%M:%S", now), TEXT))
        rows.append(("Datum", f"{WEEK[now.tm_wday]}, {now.tm_mday}. {MONTH[now.tm_mon - 1]}", MUTED))
        y = y1 + 18
        for name, value, color in rows:
            self.canvas.create_text(x1 + 20, y, text=name, anchor="w", fill=MUTED,
                                    font=(FONT, 11))
            self.canvas.create_text(x1 + 150, y, text=value, anchor="w", fill=color,
                                    font=(FONT, 13, "bold"))
            y += 40
        widgets = self.cfg.get("widgets") if isinstance(self.cfg.get("widgets"), dict) else {}
        state = []
        for key, label in (("music", "Musik"), ("battery", "Akku"), ("ping", "Ping")):
            state.append(f"{label}: {'an' if widgets.get(key) else 'aus'}")
        self.canvas.create_text(x1 + 20, y + 6, text=" · ".join(state), anchor="w",
                                fill=MUTED, font=(FONT, 10))
        self.canvas.create_text(x1 + 20, y + 32, text=f"Day-Clock: "
                                                     f"{widgets.get('clock_style', 'Gestapelt')}",
                                anchor="w", fill=MUTED, font=(FONT, 10))
        self.canvas.create_text(x1 + 20, y + 58, text="Alles einzeln in Wallura → Einstellungen "
                                                      "→ Desktop-Extras.", anchor="w", fill=MUTED,
                                font=(FONT, 10))

    def _draw_links(self, x1, y1, x2, y2):
        entries = (("Ordner", "shell:Downloads"),
                   ("Einstellungen", "ms-settings:"),
                   ("Sound", "ms-settings:sound"),
                   ("Netzwerk", "ms-settings:network"),
                   ("Mitteilungen", "ms-settings:notifications"),
                   ("Zwischenablage", "ms-settings:clipboard"),
                   ("Telefon", "ms-settings:mobile-devices"),
                   ("Bluetooth", "ms-settings:bluetooth"),
                   ("Wallura öffnen", ""),
                   ("Desktop-Extras", ""))
        gap = 10
        col_w = (x2 - x1 - 12 - gap) // 2
        for index, (label, uri) in enumerate(entries):
            col, row = index % 2, index // 2
            x = x1 + 8 + col * (col_w + gap)
            y = y1 + 2 + row * 56
            box = self.canvas.create_polygon(round_points(x, y, x + col_w, y + 48, 12),
                                             smooth=True, fill=SURFACE3, outline=BORDER)
            text = self.canvas.create_text(x + 16, y + 24, text=label, anchor="w", fill=TEXT,
                                           font=(FONT, 11))
            if uri:
                handler = lambda e, u=uri: self._open(u)
            elif label.startswith("Wallura"):
                handler = lambda e: self._app()
            else:
                handler = lambda e: self._extras()
            for item in (box, text):
                self.canvas.tag_bind(item, "<Button-1>", handler)

    def _draw_info(self, x1, y1, x2, y2):
        lines = [f"Wallura {self.version}".strip(),
                 "Notch, Taskleiste und Widgets sind eigene Designs von Wallura.",
                 "Taskleiste: eigener Infobereich mit Netzwerk, Lautstärke und Mitteilungen.",
                 "Der Notch stiehlt keiner Anwendung den Fokus (NOACTIVATE).",
                 "Bei Vollbild-Apps und im Akkubetrieb blenden sich die Elemente aus.",
                 "Alles lässt sich in den Einstellungen einzeln abschalten."]
        y = y1 + 18
        for i, line in enumerate(lines):
            self.canvas.create_text(x1 + 20, y, text=line, anchor="nw", fill=TEXT if i == 0 else MUTED,
                                    font=(FONT, 14 if i == 0 else 11, "bold" if i == 0 else "normal"),
                                    width=(x2 - x1) - 40)
            y += 46 if i == 0 else 34

    # -- Aktionen -----------------------------------------------------------
    def _battery_state(self):
        now = time.time()
        if now - self._battery_at >= 5.0:
            self._battery = self.battery_fn()
            self._battery_at = now
        return self._battery

    def _open(self, uri):
        try:
            self.open_uri(uri)
        except Exception as exc:
            if self.on_error:
                self.on_error(f"Öffnen fehlgeschlagen: {exc}")
        self.toggle(False)

    def _app(self):
        try:
            self.show_app()
        except Exception:
            pass
        self.toggle(False)

    def _extras(self):
        """Wallura öffnen; die Desktop-Extras stehen in den Einstellungen."""
        self._app()

    def control(self, action):
        try:
            if self.media is not None:
                self.media.control(action)
        except Exception as exc:
            if self.on_error:
                self.on_error(f"Mediensteuerung: {exc}")
        self.after_refresh()

    def after_refresh(self):
        if self.win is not None:
            self.win.after(250, self.draw)

    def set_tab(self, key):
        if key not in [t[0] for t in TABS]:
            return
        self.tab = key
        self.draw()

    def toggle(self, expanded):
        self.expanded = bool(expanded)
        if self.win is not None:
            self._place()
            self.draw()

    # -- Takt ---------------------------------------------------------------
    def tick(self):
        """Wird von der App jede Sekunde aufgerufen (nur wenn der Notch an ist)."""
        if self.win is None:
            return
        try:
            if not self.win.winfo_exists():
                self.win = None
                return
            hide = bool(self.fullscreen_fn())
            if hide and not self._hidden_by_fullscreen:
                self._hidden_by_fullscreen = True
                self.win.withdraw()
                return
            if not hide and self._hidden_by_fullscreen:
                self._hidden_by_fullscreen = False
                self.win.deiconify()
                self.win.attributes("-topmost", True)
            if hide:
                return
            if self.expanded:
                self.draw()
            else:
                media = self.media.snapshot() if self.media else {}
                now = time.strftime("%H:%M")
                signature = (now, media.get("title") if media.get("active") else "",
                             media.get("playing"))
                if signature != self._collapsed_text:
                    self._collapsed_text = signature
                    self.draw()
        except Exception as exc:
            if self.on_error:
                self.on_error(f"Notch-Takt: {exc}")
