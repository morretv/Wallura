# -*- coding: utf-8 -*-
"""
Wallura – Glas-Material für Notch, Leiste und Widgets

Warum ein eigenes Material?
---------------------------
tkinter kann keine per-Pixel-Transparenz und keinen echten Blur hinter seinem
Canvas zeigen: ein Acrylic-Aufruf wäre unsichtbar, weil der Canvas deckend
darüber malt (siehe ``wallura_glass.py``). Ein Screenshot des Desktops als
„eingefrorener Blur“ würde fremde Fenster und private Inhalte dauerhaft in der
Leiste zeigen – das ist weder schön noch sicher.

Deshalb wird das Glas hier **gerendert**: ein tiefer Farbverlauf, zwei weiche
Lichtblobs (Akzent und Violett), feines Korn, eine gebrochene Kante und ein
Hauch von Höhenlicht. Das ergibt dieselbe Anmutung wie Milchglas, ist
reproduzierbar, kostet nichts zur Laufzeit (einmal rendern, cachen) und zeigt
nie Inhalte von anderen Fenstern.

Die Oberfläche selbst (Chips, Hover, Symbole) zeichnet der Canvas mit
abgerundeten Flächen in Farben, die zum Material passen – dadurch wirkt alles
aus einem Guss statt wie aufgeklebte Rechtecke.
"""

from __future__ import annotations

import math

from PIL import Image, ImageChops, ImageDraw, ImageFilter

# ----------------------------------------------------------------------------- Farben
ACCENT = (92, 200, 255)
ACCENT_SOFT = (52, 120, 160)
VIOLET = (150, 116, 255)
TEXT = (243, 245, 249)
MUTED = (152, 163, 181)
DIM = (110, 120, 136)
OK = (126, 240, 192)
WARN = (245, 191, 63)
BAD = (255, 111, 126)
BLACK = (0, 0, 0)

# Flächen innerhalb des Glases (deckend, damit sie auf dem Canvas sauber sitzen)
CHIP = "#1A2130"
CHIP_HOVER = "#232C3E"
CHIP_ACTIVE = "#12344A"
CHIP_BORDER = "#2C374A"
CHIP_BORDER_ACTIVE = "#3E7FA8"
PANEL_KEY = "#0A0C11"   # Schlüsselfarbe knapp unter dem dunkelsten Materialton

SUPERSAMPLE = 3
_CACHE = {}
_CACHE_LIMIT = 48


def hexc(rgb, alpha=None):
    """(r,g,b) -> '#rrggbb' (optional mit Alpha als '#rrggbbaa', tkinter kennt nur 6 Stellen)."""
    rgb = tuple(max(0, min(255, int(c))) for c in rgb[:3])
    return "#%02x%02x%02x" % rgb


def mix(a, b, t):
    t = max(0.0, min(1.0, t))
    return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3))


def _gradient(w, h, top, bottom, ease=True):
    img = Image.new("RGB", (w, h))
    draw = ImageDraw.Draw(img)
    for y in range(h):
        t = y / max(1, h - 1)
        if ease:
            t = t * t * (3.0 - 2.0 * t)
        draw.line([(0, y), (w, y)], fill=mix(top, bottom, t))
    return img


def _blob(w, h, cx, cy, radius, color, alpha):
    layer = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    ImageDraw.Draw(layer).ellipse((cx - radius, cy - radius, cx + radius, cy + radius),
                                  fill=color + (alpha,))
    return layer.filter(ImageFilter.GaussianBlur(max(2, radius * 0.55)))


def _mask(w, h, radius):
    big = Image.new("L", (w * SUPERSAMPLE, h * SUPERSAMPLE), 0)
    ImageDraw.Draw(big).rounded_rectangle(
        (0, 0, w * SUPERSAMPLE - 1, h * SUPERSAMPLE - 1),
        radius=max(1, int(radius)) * SUPERSAMPLE, fill=255)
    return big.resize((w, h), Image.LANCZOS)


def _grain(base, strength):
    if strength <= 0:
        return base
    noise = Image.effect_noise(base.size, 26).convert("RGB")
    return Image.blend(base, noise, 0.010 * strength)


def material(w, h, radius=22, variant="panel", grain=4.0):
    """Glasfläche als RGBA-Bild.

    ``variant``: ``panel`` (Notch, ruhig und tief), ``bar`` (Taskleiste, etwas
    heller) oder ``pill`` (kleine Insel, stärkerer Akzent).
    """
    w, h = max(2, int(w)), max(2, int(h))
    radius = max(1, min(int(radius), w // 2, h // 2))   # nie größer als die halbe Fläche
    key = (w, h, int(radius), variant, round(float(grain), 2))
    cached = _CACHE.get(key)
    if cached is not None:
        return cached

    if variant == "bar":
        top, bottom = (32, 40, 55), (12, 15, 22)
    elif variant == "pill":
        top, bottom = (40, 49, 66), (16, 20, 29)
    else:
        top, bottom = (35, 43, 60), (11, 14, 21)

    base = _gradient(w, h, top, bottom)

    # Frost: von oben einfallendes Streulicht, das die obere Hälfte aufhellt.
    frost = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    fd = ImageDraw.Draw(frost)
    for y in range(min(h, int(h * 0.55))):
        t = y / max(1.0, h * 0.55)
        a = int(30 * (1.0 - t) ** 2.2)
        if a:
            fd.line([(0, y), (w, y)], fill=(255, 255, 255, a))
    base = Image.alpha_composite(base.convert("RGBA"), frost).convert("RGB")

    ambient = 62 if variant == "pill" else (44 if variant == "bar" else 46)
    glow = _blob(w, h, w * 0.16, -h * 0.05, max(w, h) * 0.62, ACCENT, ambient)
    glow = Image.alpha_composite(glow, _blob(w, h, w * 0.92, h * 1.02,
                                             max(w, h) * 0.52, VIOLET, 30))
    glow = Image.alpha_composite(glow, _blob(w, h, w * 0.5, h * 0.42,
                                             max(w, h) * 0.42, (40, 60, 90), 26))
    base = Image.alpha_composite(base.convert("RGBA"), glow).convert("RGB")

    # Zwei weiche Lichtbahnen wie eine Spiegelung der Umgebung.
    streaks = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    sd = ImageDraw.Draw(streaks)
    sd.polygon([(-w * 0.1, h * 0.02), (w * 0.55, -h * 0.25),
                (w * 0.78, h * 0.10), (w * 0.05, h * 0.55)], fill=(160, 210, 255, 10))
    sd.polygon([(w * 0.62, -h * 0.1), (w * 1.1, h * 0.35),
                (w * 0.72, h * 0.42), (w * 0.38, h * 0.02)], fill=(255, 255, 255, 7))
    streaks = streaks.filter(ImageFilter.GaussianBlur(max(3.0, h * 0.05)))
    base = Image.alpha_composite(base.convert("RGBA"), streaks).convert("RGB")

    # Vignette unten hält den Blick in der Mitte.
    vig = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    ImageDraw.Draw(vig).rectangle((0, int(h * 0.68), w, h), fill=(0, 0, 0, 34))
    vig = vig.filter(ImageFilter.GaussianBlur(max(2.0, h * 0.09)))
    base = Image.alpha_composite(base.convert("RGBA"), vig).convert("RGB")

    base = _grain(base, grain + 2.0)
    rgba = base.convert("RGBA")
    rgba.putalpha(_mask(w, h, radius))

    # Kante: außen eine feine dunkle Linie, innen ein heller Hairline-Rahmen.
    edging = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(edging)
    d.rounded_rectangle((-1, -1, w, h), radius=radius, outline=(0, 0, 0, 120), width=2)
    d.rounded_rectangle((0, 0, w - 1, h - 1), radius=radius,
                        outline=(255, 255, 255, 26), width=1)
    d.rounded_rectangle((1, 1, w - 2, h - 2), radius=max(1, radius - 1),
                        outline=(255, 255, 255, 12), width=1)
    d.rounded_rectangle((2, 2, w - 3, h - 3), radius=max(1, radius - 2),
                        outline=(140, 190, 235, 16), width=1)

    # Höhenlicht oben: ein weich gezeichneter Lichtstreifen, der die Kante bricht.
    light = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    ImageDraw.Draw(light).rounded_rectangle(
        (max(2, radius // 2), 1, w - max(2, radius // 2), 3),
        radius=2, fill=(255, 255, 255, 46))
    light = light.filter(ImageFilter.GaussianBlur(1.2))

    # Innenliegender Schatten unten (Tiefe, ohne Schlagschatten-Fenster).
    depth = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    ImageDraw.Draw(depth).rounded_rectangle((1, h - 4, w - 2, h - 1), radius=radius // 2,
                                            fill=(0, 0, 0, 60))
    depth = depth.filter(ImageFilter.GaussianBlur(2.4))

    out = Image.alpha_composite(rgba, edging)
    out = Image.alpha_composite(out, depth)
    out = Image.alpha_composite(out, light)
    # Alles außerhalb der Rundung wieder abschneiden.
    out.putalpha(ImageChops.multiply(out.getchannel("A"), _mask(w, h, radius)))

    if len(_CACHE) > _CACHE_LIMIT:
        _CACHE.clear()
    _CACHE[key] = out
    return out


def cover(img, size, radius=12, ring=True):
    """Cover quadratisch zuschneiden, runden und mit feinem Ring versehen."""
    size = max(8, int(size))
    if img is None:
        return None
    try:
        work = img.convert("RGB")
        side = min(work.size)
        left = (work.width - side) // 2
        top = (work.height - side) // 2
        work = work.crop((left, top, left + side, top + side)).resize((size, size), Image.LANCZOS)
    except Exception:
        return None
    work = work.convert("RGBA")
    work.putalpha(_mask(size, size, radius))
    if ring:
        layer = Image.new("RGBA", (size, size), (0, 0, 0, 0))
        ImageDraw.Draw(layer).rounded_rectangle((0, 0, size - 1, size - 1), radius=radius,
                                                outline=(255, 255, 255, 34), width=1)
        work = Image.alpha_composite(work, layer)
    return work


def dot(size, rgb, alpha=255):
    """Weicher Leuchtpunkt (Statusanzeige)."""
    size = max(4, int(size))
    img = Image.new("RGBA", (size * 3, size * 3), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.ellipse((size, size, size * 2, size * 2), fill=rgb + (alpha,))
    img = img.filter(ImageFilter.GaussianBlur(size * 0.35))
    d = ImageDraw.Draw(img)
    d.ellipse((size * 1.1, size * 1.1, size * 1.9, size * 1.9), fill=rgb + (alpha,))
    return img.resize((size * 2, size * 2), Image.LANCZOS)


def wave_points(x, y, width, progress, step=8, amplitude=3.5, phase=0.0):
    """Punkte einer flachen Sinuswelle für die Fortschrittsanzeige."""
    points = []
    for offset in range(0, int(width) + step, step):
        yy = y + amplitude * math.sin((offset / 16.0) + phase)
        points.append((x + offset, yy))
    return points, progress


def rounded_points(x1, y1, x2, y2, r, steps=16):
    """Punkte für ein abgerundetes Rechteck (Canvas-Polygon mit smooth=True)."""
    r = max(0, min(r, (x2 - x1) / 2, (y2 - y1) / 2))
    points = []
    corners = (((x1 + r, y1 + r), 180, 270), ((x2 - r, y1 + r), 270, 360),
               ((x2 - r, y2 - r), 0, 90), ((x1 + r, y2 - r), 90, 180))
    for (cx, cy), start, end in corners:
        for i in range(steps + 1):
            angle = math.radians(start + (end - start) * i / steps)
            points.extend((cx + r * math.cos(angle), cy + r * math.sin(angle)))
    return points
