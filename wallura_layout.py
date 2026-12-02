# -*- coding: utf-8 -*-
"""Wallura – zentrales Layout für alle Desktop-Elemente eines Monitors

Notch, Leiste, Desktop-Overlay und Widgets waren bisher unabhängig positioniert.
Auf kleinen Bildschirmen, bei 150 % Skalierung oder im Hochformat lagen sie
dadurch übereinander. Hier entscheidet eine einzige Stelle, wo jedes Element
sitzt:

* Jedes Element hat einen Anker (oben/mittig/unten, links/mittig/rechts), eine
  Größe in Pixeln und eine Priorität.
* Gerechnet wird immer im **Arbeitsbereich** des Monitors (ohne Windows-Leiste).
* Elemente werden mit Mindestabstand (Standard 16 px, DPI-skaliert) platziert.
  Passt die Wunschposition nicht, sucht der Verteiler die nächste freie Stelle –
  erst entlang der Ankerkante, dann an den übrigen Ankern.
* Das Ergebnis ist ein einfaches Rechteck pro Element; die Oberfläche setzt es
  nur noch per ``geometry`` um.

Das Modul ist absichtlich frei von tkinter, ctypes und Windows-Aufrufen, damit
``tests/test_layout.py`` es ohne Bildschirm prüfen kann.
"""

from __future__ import annotations

from dataclasses import dataclass

GAP = 16                       # Mindestabstand zwischen Elementen (px bei 100 %)
ANCHORS = ("tc", "bc", "tl", "tr", "bl", "br", "ml", "mr", "mc")

# Standardgrößen (px bei 100 %). Die Oberfläche darf abweichende Größen übergeben.
ELEMENT_SIZES = {
    "notch": (600, 452),       # aufgeklappte Insel
    "notch_pill": (180, 36),   # eingeklappte Insel
    "bar": (420, 56),          # schwebende Taskleiste unten
    "bar_side": (68, 320),     # seitliche Taskleiste
    "desk": (360, 160),        # Uhr/Datum/Text des eigenen Desktops
    "music": (320, 92),
    "battery": (220, 60),
    "ping": (200, 60),
    "clock": (260, 120),
}


@dataclass(frozen=True)
class Rect:
    x: int
    y: int
    w: int
    h: int

    @property
    def right(self):
        return self.x + self.w

    @property
    def bottom(self):
        return self.y + self.h

    def moved(self, dx, dy):
        return Rect(self.x + int(dx), self.y + int(dy), self.w, self.h)

    def intersects(self, other, pad=0):
        return not (self.right + pad <= other.x or other.right + pad <= self.x
                    or self.bottom + pad <= other.y or other.bottom + pad <= self.y)

    def inside(self, area):
        return (self.x >= area.x and self.y >= area.y
                and self.right <= area.right and self.bottom <= area.bottom)

    def clamped(self, area):
        w = min(self.w, area.w)
        h = min(self.h, area.h)
        x = max(area.x, min(self.x, area.right - w))
        y = max(area.y, min(self.y, area.bottom - h))
        return Rect(x, y, w, h)

    def as_tuple(self):
        return (self.x, self.y, self.w, self.h)


def scale_px(value, scale=1.0, minimum=0):
    """Pixel bei 100 % -> Pixel bei ``scale`` (0,5 bis 3,0 begrenzt)."""
    try:
        factor = float(scale)
    except (TypeError, ValueError):
        factor = 1.0
    factor = max(0.5, min(3.0, factor))
    return max(int(minimum), int(round(float(value) * factor)))


def gap_px(scale=1.0):
    return scale_px(GAP, scale, 8)


def monitor_area(rect):
    """``(x, y, w, h)`` eines Arbeitsbereichs -> :class:`Rect`."""
    x, y, w, h = (int(v) for v in rect)
    if w <= 0 or h <= 0:
        raise ValueError("Arbeitsbereich braucht Breite und Höhe")
    return Rect(x, y, w, h)


def _preferred(anchor, area, size, gap):
    w, h = int(size[0]), int(size[1])
    vertical = anchor[0]     # t / m / b
    horizontal = anchor[1]   # l / c / r
    x = {"l": area.x + gap, "c": area.x + max(0, (area.w - w) // 2),
         "r": area.right - w - gap}[horizontal]
    y = {"t": area.y + gap, "m": area.y + max(0, (area.h - h) // 2),
         "b": area.bottom - h - gap}[vertical]
    return Rect(int(x), int(y), w, h)


def _candidates(anchor, area, size, gap, steps=12):
    """Wunschposition, dann entlang der Ankerkante nach innen, dann andere Anker."""
    w, h = int(size[0]), int(size[1])
    base = _preferred(anchor, area, size, gap)
    out = [base]
    if anchor[0] in "tb":       # oben/unten: nach innen schieben
        direction = 1 if anchor[0] == "t" else -1
        for i in range(1, steps + 1):
            out.append(base.moved(0, direction * i * (h + gap)))
            if anchor[1] == "c":  # mittig zusätzlich seitlich ausweichen
                for sign in (-1, 1):
                    out.append(base.moved(sign * i * (w + gap),
                                          direction * i * (h + gap)))
    else:                        # seitlich: in die Gegenrichtung schieben
        direction = 1 if anchor[0] == "l" else -1
        for i in range(1, steps + 1):
            out.append(base.moved(direction * i * (w + gap), 0))
            out.append(base.moved(direction * i * (w + gap), i * (h + gap)))
            out.append(base.moved(direction * i * (w + gap), -i * (h + gap)))
    for other in ANCHORS:
        if other == anchor:
            continue
        alt = _preferred(other, area, size, gap)
        out.append(alt)
        if other[0] in "tb":
            direction = 1 if other[0] == "t" else -1
            for i in range(1, steps + 1):
                out.append(alt.moved(0, direction * i * (h + gap)))
        else:
            direction = 1 if other[0] == "l" else -1
            for i in range(1, steps + 1):
                out.append(alt.moved(direction * i * (w + gap), 0))
    return out


def resolve(items, area, gap=GAP):
    """Elemente überlappungsfrei platzieren.

    ``items``: Folge von ``{"key", "anchor", "w", "h", "priority"}`` (Priorität
    optional, höher zuerst). Rückgabe: ``{key: Rect}``.
    """
    area = area if isinstance(area, Rect) else monitor_area(area)
    gap = max(0, int(gap))
    order = sorted(items, key=lambda item: (-int(item.get("priority", 5)),
                                            str(item.get("key", ""))))
    placed = {}
    for item in order:
        key = str(item.get("key"))
        size = (max(1, int(item.get("w", 1))), max(1, int(item.get("h", 1))))
        anchor = item.get("anchor") if item.get("anchor") in ANCHORS else "tc"
        choice = None
        for candidate in _candidates(anchor, area, size, gap):
            if not candidate.inside(area):
                continue
            if any(candidate.intersects(other) for other in placed.values()):
                continue
            choice = candidate
            break
        if choice is None:
            choice = _scan_free(area, placed, size, gap)
        if choice is None:
            # Nichts passt (extrem kleiner Arbeitsbereich): wenigstens im Bereich halten.
            choice = _preferred(anchor, area, size, gap).clamped(area)
        placed[key] = choice
    return placed


def _scan_free(area, placed, size, gap, factors=(1.0, 0.85, 0.7, 0.55, 0.4, 0.3, 0.2)):
    """Letzter Ausweg: Raster absuchen, zur Not das Element verkleinern.

    Lieber ein kleineres Element als zwei, die sich überdecken – auf sehr
    kleinen Arbeitsbereichen (Hochformat, 200 %) ist das der einzige Ausweg.
    """
    step = max(8, int(gap))
    for factor in factors:
        w = max(1, int(size[0] * factor))
        h = max(1, int(size[1] * factor))
        if w > area.w or h > area.h:
            continue
        for y in range(area.y, area.bottom - h + 1, step):
            for x in range(area.x, area.right - w + 1, step):
                candidate = Rect(x, y, w, h)
                if not any(candidate.intersects(other) for other in placed.values()):
                    return candidate
        if not placed:  # gar kein Platz frei: das kleinste Element genügt
            return Rect(area.x, area.y, w, h)
    return None


def element_items(cfg, scale=1.0, notch_expanded=False, monitor=0):
    """Elemente aus der Wallura-Config für einen Monitor bauen.

    Liest nur die Schalter, die es wirklich gibt: Notch, Leiste, eigener Desktop
    (Premium) und die drei Widgets. Fehlende Werte bedeuten „aus“.
    """
    cfg = cfg if isinstance(cfg, dict) else {}
    items = []

    def size(name):
        w, h = ELEMENT_SIZES[name]
        return scale_px(w, scale, 1), scale_px(h, scale, 1)

    notch = cfg.get("notch") if isinstance(cfg.get("notch"), dict) else {}
    bar = cfg.get("bar") if isinstance(cfg.get("bar"), dict) else {}
    desk = cfg.get("desk") if isinstance(cfg.get("desk"), dict) else {}
    widgets = cfg.get("widgets") if isinstance(cfg.get("widgets"), dict) else {}

    if notch.get("on") and int(notch.get("monitor", 0) or 0) == int(monitor):
        w, h = size("notch" if notch_expanded else "notch_pill")
        items.append({"key": "notch", "anchor": "tc", "w": w, "h": h, "priority": 9})
    if bar.get("on") and int(bar.get("monitor", 0) or 0) == int(monitor):
        side = str(bar.get("side") or "Aus")
        if side in ("Links", "Rechts"):
            w, h = size("bar_side")
            items.append({"key": "bar", "anchor": "ml" if side == "Links" else "mr",
                          "w": w, "h": h, "priority": 8})
        else:
            w, h = size("bar")
            items.append({"key": "bar", "anchor": "bc", "w": w, "h": h, "priority": 8})
    if desk and desk.get("clock", True) or desk.get("date") or str(desk.get("text") or "").strip():
        w, h = size("desk")
        anchor = {"bl": "bl", "br": "br", "bc": "bc", "tl": "tl", "tr": "tr"}.get(
            str(desk.get("pos") or ""), "bl")
        if anchor == "bc" and bar.get("on"):
            anchor = "br"  # der eigene Desktop weicht der Leiste aus
        items.append({"key": "desk", "anchor": anchor, "w": w, "h": h, "priority": 4})
    spots = {"music": ("bl", 3), "battery": ("br", 2), "ping": ("tr", 1)}
    for name, (anchor, priority) in spots.items():
        if widgets.get(name):
            w, h = size(name)
            items.append({"key": name, "anchor": anchor, "w": w, "h": h,
                          "priority": priority})
    if widgets.get("clock_style"):
        w, h = size("clock")
        items.append({"key": "clock", "anchor": "tl", "w": w, "h": h, "priority": 3})
    return items


def layout_for(cfg, work_rect, scale=1.0, notch_expanded=False, monitor=0):
    """Fertiges Layout für einen Monitor: ``{key: Rect}``."""
    area = work_rect if isinstance(work_rect, Rect) else monitor_area(work_rect)
    return resolve(element_items(cfg, scale, notch_expanded, monitor), area, gap_px(scale))
