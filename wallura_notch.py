# -*- coding: utf-8 -*-
"""
Wallura – Notch (schwebende Insel oben in der Mitte)

Ein Klick auf die Pille klappt ein Panel mit vier Tabs auf:

* **Musik** – Cover, Titel, Künstler, Wellen-Fortschritt, runde Steuerung
* **Widgets** – Akku, Ping, Uhr und Widget-Status als Glaskarten
* **Schnellzugriff** – Ordner, Windows-Seiten, Wallura selbst
* **Info** – Version und Hinweise

Optik
-----
Das Panel ist kein flaches Rechteck mehr: ``wallura_theme.material`` rendert
einen echten Glas-Verlauf mit Frost, zwei weichen Lichtblobs, feiner Körnung,
Höhenlicht und gebrochener Kante. Alles im Panel (Chips, Karten, Kreise) sitzt
auf abgerundeten Flächen in Farben, die zum Material passen – dadurch wirkt es
wie eine Fläche statt wie aufgeklebte Kästen.

Warum kein echtes Acrylic? tkinter kann keine per-Pixel-Transparenz zeigen und
ein Desktop-Screenshot als „Blur“ würde fremde Fenster dauerhaft in der Insel
abbilden. Details stehen in ``wallura_theme`` und ``wallura_glass``.

Technik: ``tk.Toplevel`` mit ``overrideredirect``, ``-topmost``,
``WS_EX_NOACTIVATE`` (stiehlt keinen Fokus) und ``BAR_KEY`` als Transparenz für
die Ecken.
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
import wallura_theme as th

BAR_KEY = "#010203"
TEXT = th.hexc(th.TEXT)
MUTED = th.hexc(th.MUTED)
ACCENT = th.hexc(th.ACCENT)
DANGER = th.hexc(th.BAD)
WARN = th.hexc(th.WARN)
OK = th.hexc(th.OK)
FONT = "Segoe UI"
ICON = "Segoe MDL2 Assets"

TABS = (("musik", "Musik"),
        ("widgets", "Widgets"),
        ("links", "Schnellzugriff"),
        ("info", "Info"))

WEEK = ("Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag")
MONTH = ("Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August",
         "September", "Oktober", "November", "Dezember")

LINKS = (("YouTube", "\uE714", "https://www.youtube.com"),
         ("Ordner", "\uE8B7", "shell:Downloads"),
         ("Einstellungen", "\uE713", "ms-settings:"),
         ("Sound", "\uE767", "ms-settings:sound"),
         ("Netzwerk", "\uE774", "ms-settings:network"),
         ("Mitteilungen", "\uEA8F", "ms-settings:notifications"),
         ("Zwischenablage", "\uE77F", "ms-settings:clipboard"),
         ("Telefon", "\uE8EA", "ms-settings:mobile-devices"),
         ("Bluetooth", "\uE702", "ms-settings:bluetooth"),
         ("Wallura öffnen", "\uE71D", ""),
         ("Desktop-Extras", "\uE790", ""))


def round_points(x1, y1, x2, y2, r, steps=14):
    """Kompatibilität: abgerundete Punkte (jetzt aus wallura_theme)."""
    return th.rounded_points(x1, y1, x2, y2, r, steps)


def fmt_time(seconds):
    try:
        seconds = max(0, int(float(seconds)))
    except (TypeError, ValueError):
        seconds = 0
    return f"{seconds // 60}:{seconds % 60:02d}"


class NotchWindow:
    COLLAPSED_W, COLLAPSED_H = 252, 40
    PANEL_W, PANEL_H = 600, 452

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
        self._chrome = {}
        self._collapsed_text = ""
        self._hidden_by_fullscreen = False
        self._battery = None
        self._battery_at = 0.0
        self._groups = []
        self._hit_rows = []
        self._paused = False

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
            # Klicks für ganze Zeilen (Link-Reiter) laufen über den Canvas: so wird
            # auch der Rand und der Abstand zwischen Symbol und Text erkannt.
            self.canvas.bind("<Button-1>", self._on_click, add="+")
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
        self._chrome.clear()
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

    # -- Zeichnen ------------------------------------------------------------
    def draw(self):
        if self.win is None or self.canvas is None:
            return
        try:
            self.canvas.delete("all")
            self._groups = []
            self._hit_rows = []
            if self.expanded:
                self._draw_panel()
            else:
                self._draw_pill()
        except Exception as exc:
            if self.on_error:
                self.on_error(f"Notch zeichnen: {exc}")

    # -- Bausteine -----------------------------------------------------------
    def _material(self, w, h, radius, variant):
        key = (w, h, radius, variant)
        ref = self._chrome.get(key)
        if ref is None:
            if ImageTk is None:
                return None
            ref = ImageTk.PhotoImage(th.material(w, h, radius, variant))
            self._chrome[key] = ref
        return ref

    def _chip(self, x1, y1, x2, y2, r=12, kind="normal", tags=(), width=1):
        fills = {"normal": th.CHIP, "hover": th.CHIP_HOVER,
                 "active": th.CHIP_ACTIVE, "ghost": "#141A24"}
        outline = th.CHIP_BORDER_ACTIVE if kind == "active" else th.CHIP_BORDER
        return self.canvas.create_polygon(
            th.rounded_points(x1, y1, x2, y2, r, steps=20), smooth=False,
            fill=fills.get(kind, th.CHIP), outline=outline, width=width, tags=tags)

    def _group(self, ids, action=None, hover=None, accent_texts=()):
        """Gruppe mit Hover; ``action`` bindet den Linksklick, ``hover`` ist an/aus."""
        ids = [i for i in ids if i]
        if not ids:
            return
        for item in ids:
            if action is not None:
                self.canvas.tag_bind(item, "<Button-1>", lambda e, a=action: a())
            self.canvas.tag_bind(item, "<Enter>", lambda e, f=hover: f(True) if f else None)
            self.canvas.tag_bind(item, "<Leave>", lambda e, f=hover: f(False) if f else None)
            try:
                self.canvas.itemconfigure(item, activefill="")
            except Exception:
                pass
        self._groups.append(ids)

    def _hover_chip(self, chip, texts, normal=th.CHIP, hot=th.CHIP_HOVER,
                    normal_fg=MUTED, hot_fg=TEXT):
        def toggle(state):
            self.canvas.itemconfigure(chip, fill=hot if state else normal)
            for item in texts:
                self.canvas.itemconfigure(item, fill=hot_fg if state else normal_fg)
        return toggle

    # -- Pille (zugeklappt) --------------------------------------------------
    def _draw_pill(self):
        w, h = self.COLLAPSED_W, self.COLLAPSED_H
        ref = self._material(w, h, h // 2, "pill")
        if ref is not None:
            self.canvas.create_image(0, 0, image=ref, anchor="nw")
        else:
            self._chip(1, 1, w - 1, h - 1, h // 2, "normal")
        now = time.localtime()
        clock = time.strftime("%H:%M", now)
        self.canvas.create_text(20, h // 2, text=clock, anchor="w", fill=TEXT,
                                font=(FONT, 13, "bold"))
        self.canvas.create_oval(74, h // 2 - 3, 80, h // 2 + 3, fill=ACCENT, outline="")
        media = self.media.snapshot() if self.media else {}
        title = (media.get("title") or "").strip()
        if media.get("active") and title:
            label = title if len(title) <= 24 else title[:23] + "…"
            color = TEXT if media.get("playing") else MUTED
        else:
            label = "Wallura"
            color = MUTED
        self.canvas.create_text(88, h // 2, text=label, anchor="w", fill=color,
                                font=(FONT, 10))
        self.canvas.create_text(w - 20, h // 2, text="\uE70D", anchor="center", fill=MUTED,
                                font=(ICON, 9))
        self._group([i for i in self.canvas.find_all() if i != self.canvas.find_all()[0]],
                    lambda: self.toggle(True))
        try:
            self.canvas.configure(cursor="hand2")
        except Exception:
            pass

    # -- Panel ---------------------------------------------------------------
    def _draw_panel(self):
        w, h = self.PANEL_W, self.PANEL_H
        ref = self._material(w, h, 30, "panel")
        if ref is not None:
            self.canvas.create_image(0, 0, image=ref, anchor="nw")
        else:
            self._chip(1, 1, w - 1, h - 1, 30, "normal")

        now = time.localtime()
        self.canvas.create_text(32, 30, text=time.strftime("%H:%M", now), anchor="nw",
                                fill=TEXT, font=(FONT, 34, "bold"))
        self.canvas.create_text(34, 78, text=f"{WEEK[now.tm_wday]}, {now.tm_mday}. "
                                             f"{MONTH[now.tm_mon - 1]}", anchor="nw",
                                fill=MUTED, font=(FONT, 11))

        # Schließen
        close_chip = self._chip(w - 66, 26, w - 30, 62, 18, "normal")
        close_txt = self.canvas.create_text(w - 48, 43, text="\uE711", anchor="center",
                                            fill=MUTED, font=(ICON, 11))
        hover = self._hover_chip(close_chip, [close_txt], normal=th.CHIP,
                                 hot="#2A1C22", normal_fg=MUTED, hot_fg=DANGER)
        self._group([close_chip, close_txt], lambda: self.toggle(False), hover)

        self.canvas.create_line(30, 104, w - 30, 104, fill="#252F3F")

        # Tabs
        x = 30
        for key, label in TABS:
            active = key == self.tab
            f = (FONT, 10, "bold" if active else "normal")
            width = 42 + len(label) * 7 + (10 if active else 0)
            chip = self._chip(x, 118, x + width, 152, 17, "active" if active else "normal")
            dot = None
            if active:
                dot = self.canvas.create_oval(x + 15, 132, x + 21, 138, fill=ACCENT, outline="")
            txt = self.canvas.create_text(x + (29 if active else 22), 135, text=label,
                                          anchor="w", fill=ACCENT if active else MUTED, font=f)
            if not active:
                hover = self._hover_chip(chip, [txt], normal=th.CHIP, hot=th.CHIP_HOVER,
                                         normal_fg=MUTED, hot_fg=TEXT)
                self._group([chip, txt], lambda k=key: self.set_tab(k), hover)
            else:
                self._group([chip, txt, dot], lambda k=key: self.set_tab(k))
            x += width + 10

        area = (30, 170, w - 30, h - 22)
        if self.tab == "musik":
            self._draw_music(*area)
        elif self.tab == "widgets":
            self._draw_widgets(*area)
        elif self.tab == "links":
            self._draw_links(*area)
        else:
            self._draw_info(*area)

    # -- Musik ---------------------------------------------------------------
    def _draw_music(self, x1, y1, x2, y2):
        media = self.media.snapshot() if self.media else {}
        size = 166
        cx, cy = x1, y1 + 8

        key = (media.get("title"), media.get("artist"), bool(media.get("active")))
        if key != self._cover_key:
            self._cover_key = key
            self._cover_ref = None
            cover = media.get("cover") if media.get("active") else None
            if cover is not None and ImageTk is not None:
                try:
                    rounded = th.cover(cover, size, 22)
                    if rounded is not None:
                        self._cover_ref = ImageTk.PhotoImage(rounded)
                except Exception:
                    self._cover_ref = None
            if self._cover_ref is None:
                self._cover_ref = self._placeholder_cover(size)

        if self._cover_ref is not None:
            self.canvas.create_image(cx, cy, image=self._cover_ref, anchor="nw")

        tx = cx + size + 26
        col_w = x2 - tx

        if media.get("active"):
            title = (media.get("title") or "Unbekannter Titel").strip()
            artist = (media.get("artist") or "Unbekannter Künstler").strip()
            self.canvas.create_text(tx, cy + 2, text="JETZT LÄUFT", anchor="nw",
                                    fill=th.hexc(th.DIM), font=(FONT, 8, "bold"))
            self.canvas.create_text(tx, cy + 20, text=title, anchor="nw", fill=TEXT,
                                    font=(FONT, 19, "bold"), width=col_w)
            self.canvas.create_text(tx, cy + 58, text=artist[:44], anchor="nw", fill=ACCENT,
                                    font=(FONT, 11))

            pos = media.get("position") or 0
            dur = media.get("duration") or 0
            fraction = max(0.0, min(1.0, pos / dur)) if dur > 0 else 0.0
            wave_y = cy + 100
            amplitude = 3.4
            phase = (time.time() % 6.0) * 0.5
            step = 6
            for offset in range(0, int(col_w) - step, step):
                done = dur > 0 and offset <= (col_w - step) * fraction
                y_a = wave_y + amplitude * math.sin(offset / 13.0 + phase)
                y_b = wave_y + amplitude * math.sin((offset + step) / 13.0 + phase)
                self.canvas.create_line(tx + offset, y_a, tx + offset + step, y_b,
                                        fill=ACCENT if done else "#33405A", width=2)
            self.canvas.create_text(tx, wave_y + 14, text=fmt_time(pos), anchor="nw",
                                    fill=MUTED, font=(FONT, 9))
            self.canvas.create_text(tx + col_w, wave_y + 14, text=fmt_time(dur), anchor="ne",
                                    fill=MUTED, font=(FONT, 9))
        else:
            self.canvas.create_text(tx, cy + 2, text="MUSIK", anchor="nw",
                                    fill=th.hexc(th.DIM), font=(FONT, 8, "bold"))
            self.canvas.create_text(tx, cy + 22, text="Keine Wiedergabe", anchor="nw",
                                    fill=TEXT, font=(FONT, 19, "bold"))
            self.canvas.create_text(tx, cy + 58, text="Starte Musik in einer App – Titel, "
                                                      "Künstler und Cover erscheinen hier.",
                                    anchor="nw", fill=MUTED, font=(FONT, 10), width=col_w)

        # Steuerung: zwei Glas-Kreise und ein Akzent-Kreis
        base_y = y2 - 74
        center_x = (cx + x2) // 2
        controls = (("\uE892", "previous", 24, False),
                    ("\uE769" if media.get("playing") else "\uE768", "play_pause", 29, True),
                    ("\uE893", "next", 24, False))
        offsets = (-84, 0, 84)
        for (glyph, action, radius, primary), offset in zip(controls, offsets):
            bx = center_x + offset
            if primary:
                self.canvas.create_oval(bx - radius - 5, base_y - radius - 5,
                                        bx + radius + 5, base_y + radius + 5,
                                        fill="", outline="#1E4C63", width=1)
                circle = self.canvas.create_oval(bx - radius, base_y - radius,
                                                 bx + radius, base_y + radius,
                                                 fill=ACCENT, outline="")
                icon = self.canvas.create_text(bx, base_y, text=glyph, fill="#071722",
                                               font=(ICON, 15))
            else:
                circle = self.canvas.create_oval(bx - radius, base_y - radius,
                                                 bx + radius, base_y + radius,
                                                 fill=th.CHIP, outline=th.CHIP_BORDER)
                icon = self.canvas.create_text(bx, base_y, text=glyph, fill=TEXT,
                                               font=(ICON, 12))
            self._group([circle, icon], lambda a=action: self.control(a))
            self.canvas.tag_bind(icon, "<Enter>", lambda e: self.canvas.configure(cursor="hand2"))
            self.canvas.tag_bind(icon, "<Leave>", lambda e: self.canvas.configure(cursor=""))
        self.canvas.create_text(x1 + 2, y2 - 6, text="Die Tasten steuern den aktiven Player "
                                                     "– Leertaste pausiert ebenfalls.",
                                anchor="sw", fill=th.hexc(th.DIM), font=(FONT, 9))

    def _placeholder_cover(self, size):
        """Ohne Cover: gerundete Fläche mit Schallplatte statt leerem Kasten."""
        try:
            from PIL import Image, ImageDraw
        except Exception:
            return None
        img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
        draw = ImageDraw.Draw(img)
        for y in range(size):
            t = y / max(1, size - 1)
            draw.line([(0, y), (size, y)], fill=th.mix((36, 52, 78), (18, 24, 36), t) + (255,))
        center = size / 2
        for radius in (size * 0.38, size * 0.33, size * 0.28):
            draw.ellipse((center - radius, center - radius, center + radius, center + radius),
                         outline=(60, 74, 98, 160), width=1)
        label_r = size * 0.12
        draw.ellipse((center - label_r, center - label_r, center + label_r, center + label_r),
                     fill=th.ACCENT + (210,))
        draw.ellipse((center - 3, center - 3, center + 3, center + 3), fill=(10, 16, 24, 255))
        rounded = th.cover(img, size, 22)
        if rounded is None or ImageTk is None:
            return None
        return ImageTk.PhotoImage(rounded)

    # -- Widgets -------------------------------------------------------------
    def _draw_widgets(self, x1, y1, x2, y2):
        battery = self._battery_state()
        ping = self.ping.state() if self.ping else {}
        widgets = self.cfg.get("widgets") if isinstance(self.cfg.get("widgets"), dict) else {}
        now = time.localtime()

        percent = None if battery is None else battery.get("percent")
        if battery is None:
            battery_value, battery_sub, battery_color = "–", "Kein Akku erkannt", MUTED
        else:
            battery_value = "–" if percent is None else f"{percent} %"
            battery_sub = "wird geladen" if battery.get("charging") else "im Akkubetrieb"
            battery_color = OK if battery.get("charging") else TEXT

        ms = ping.get("ms")
        if ms is None:
            ping_value, ping_sub, ping_color = "–", "keine Verbindung", MUTED
        else:
            ping_value = f"{int(round(ms))} ms"
            ping_sub = (ping.get("host") or "Ping")[:26]
            ping_color = OK if ms < 60 else (WARN if ms < 150 else DANGER)

        on = [label for key, label in (("music", "Musik"), ("battery", "Akku"), ("ping", "Ping"))
              if widgets.get(key)]

        cards = ((0, 0, "AKKU", battery_value, battery_sub, battery_color, percent),
                 (1, 0, "PING", ping_value, ping_sub, ping_color, None),
                 (0, 1, "UHRZEIT", time.strftime("%H:%M", now),
                  f"{WEEK[now.tm_wday]}, {now.tm_mday}. {MONTH[now.tm_mon - 1]}", TEXT, None),
                 (1, 1, "WIDGETS", f"{len(on)} von 3",
                  (" · ".join(on) if on else "alle aus")
                  + f"\nDay-Clock: {widgets.get('clock_style', 'Gestapelt')}",
                  TEXT if on else MUTED, None))
        card_w = (x2 - x1 - 14) // 2
        card_h = 122
        for col, row, label, value, sub, color, fill_percent in cards:
            cx = x1 + col * (card_w + 14)
            cy = y1 + row * (card_h + 12)
            self._chip(cx, cy, cx + card_w, cy + card_h, 16, "normal")
            self.canvas.create_rectangle(cx + 1, cy + 18, cx + 4, cy + card_h - 18,
                                         fill=ACCENT, outline="")
            self.canvas.create_text(cx + 20, cy + 18, text=label, anchor="nw",
                                    fill=th.hexc(th.DIM), font=(FONT, 8, "bold"))
            self.canvas.create_text(cx + 20, cy + 36, text=value, anchor="nw", fill=color,
                                    font=(FONT, 24, "bold"))
            self.canvas.create_text(cx + 20, cy + 78, text=sub, anchor="nw", fill=MUTED,
                                    font=(FONT, 9), width=card_w - 40)
            if fill_percent is not None:
                segs = 16
                usable = card_w - 40
                seg_w = usable / segs
                filled = int(round(segs * max(0, min(100, fill_percent)) / 100.0))
                for i in range(segs):
                    sx = cx + 20 + i * seg_w
                    self.canvas.create_rectangle(sx, cy + 100, sx + seg_w - 3, cy + 106,
                                                 fill=ACCENT if i < filled else "#2A3448",
                                                 outline="")



    # -- Schnellzugriff -------------------------------------------------------
    def _draw_links(self, x1, y1, x2, y2):
        gap = 12
        col_w = (x2 - x1 - gap) // 2
        v_gap = 8
        rows = max(1, (len(LINKS) + 1) // 2)
        # Zeilenhöhe so verkleinern, dass alle Einträge im Panel Platz haben.
        row_h = min(46, max(30, (y2 - y1 - 2 - v_gap * (rows - 1)) // rows))
        for index, (label, glyph, uri) in enumerate(LINKS):
            col, row = index % 2, index // 2
            cx = x1 + col * (col_w + gap)
            cy = y1 + 2 + row * (row_h + v_gap)
            chip = self._chip(cx, cy, cx + col_w, cy + row_h, 14, "normal")
            icon = self.canvas.create_text(cx + 22, cy + row_h // 2, text=glyph,
                                           anchor="center", fill=ACCENT, font=(ICON, 12))
            text = self.canvas.create_text(cx + 44, cy + row_h // 2, text=label, anchor="w",
                                           fill=TEXT, font=(FONT, 10))
            if uri:
                action = lambda u=uri: self._open(u)
            elif label.startswith("Wallura"):
                action = self._app
            else:
                action = self._extras
            hover = self._hover_chip(chip, [text], normal=th.CHIP, hot=th.CHIP_HOVER,
                                     normal_fg=TEXT, hot_fg=ACCENT)
            # Ganze Zeile als Klickfläche – auch Ränder und der Platz zwischen
            # Symbol und Text bestätigen den Eintrag.
            self._hit_rows.append((cx, cy, cx + col_w, cy + row_h, action))
            self._group([chip, icon, text], None, hover)

    # -- Info ----------------------------------------------------------------
    def _draw_info(self, x1, y1, x2, y2):
        self._chip(x1, y1 + 2, x2, y1 + 96, 16, "normal")
        self.canvas.create_text(x1 + 22, y1 + 18, text="Wallura", anchor="nw", fill=TEXT,
                                font=(FONT, 17, "bold"))
        self.canvas.create_text(x1 + 22, y1 + 46, text=f"Version {self.version}".strip(),
                                anchor="nw", fill=ACCENT, font=(FONT, 10))
        self.canvas.create_text(x1 + 22, y1 + 66, text="Notch, Taskleiste und Widgets sind "
                                                      "eigene Designs von Wallura.",
                                anchor="nw", fill=MUTED, font=(FONT, 9), width=x2 - x1 - 44)
        lines = ("Klicks erreichen den Notch, ohne der laufenden App den Fokus zu nehmen.",
                 "Bei Vollbild-Apps blenden sich Leiste und Notch automatisch aus.",
                 "Der Infobereich öffnet Netzwerk, Sound und Mitteilungen in Windows.",
                 "Alles lässt sich unter Einstellungen → Desktop-Extras abschalten.")
        y = y1 + 116
        for line in lines:
            self.canvas.create_oval(x1 + 24, y + 4, x1 + 29, y + 9, fill=ACCENT, outline="")
            self.canvas.create_text(x1 + 40, y, text=line, anchor="nw", fill=MUTED,
                                    font=(FONT, 9), width=x2 - x1 - 60)
            y += 34

    # -- Aktionen -------------------------------------------------------------
    def _on_click(self, event):
        """Linksklick auf eine ganze Zeile (Link-Reiter) auslösen."""
        for x1, y1, x2, y2, action in reversed(self._hit_rows):
            if x1 <= event.x <= x2 and y1 <= event.y <= y2:
                try:
                    action()
                except Exception as exc:
                    if self.on_error:
                        self.on_error(f"Link: {exc}")
                return None
        return None

    def pause(self, on=True):
        """Während eines modalen Dialogs ausblenden (sonst liegt die Insel über den Knöpfen)."""
        self._paused = bool(on)
        if self.win is None:
            return
        try:
            if on:
                # Zuklappen, damit nach dem Dialog wieder nur die Pille dasteht.
                self.expanded = False
                self._place()
                self.win.withdraw()
            else:
                if not self._hidden_by_fullscreen:
                    self.win.deiconify()
                    self.win.attributes("-topmost", True)
                self.draw()
        except Exception:
            pass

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
            self.win.after(300, self.draw)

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

    # -- Takt ----------------------------------------------------------------
    def tick(self):
        if self.win is None:
            return
        if self._paused:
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
                signature = (time.strftime("%H:%M"),
                             media.get("title") if media.get("active") else "",
                             media.get("playing"))
                if signature != self._collapsed_text:
                    self._collapsed_text = signature
                    self.draw()
        except Exception as exc:
            if self.on_error:
                self.on_error(f"Notch-Takt: {exc}")
