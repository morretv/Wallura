# -*- coding: utf-8 -*-
"""
Wallura – Glas-Optik und Fenster-Feinschliff für die Desktop-Elemente

tkinter kann von sich aus weder blurren noch runde Fenster. Deshalb hier die
drei Windows-Tricks, die Wallura benutzt:

* ``SetWindowCompositionAttribute`` mit ``ACCENT_ENABLE_ACRYLICBLURBEHIND``
  (Windows 10 1803+) für echtes Acrylic hinter der Fläche.
* ``DwmSetWindowAttribute(DWMWA_WINDOW_CORNER_PREFERENCE)`` für die
  Windows-11-Rundung.
* ``WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW``, damit Notch und Leiste niemals den
  Fokus des Vordergrundprogramms stehlen.

Alles ist best effort: Schlägt ein Aufruf fehl (älteres Windows, andere
DPI-Skalierung), läuft Wallura mit der Rückfalloptik weiter – halbtransparente
Fläche mit Rand, gezeichnet über die Schlüsselfarbe ``BAR_KEY``.

Wichtig: Acrylic und die tkinter-Schlüsselfarbe (``-transparentcolor``) schließen
sich gegenseitig aus. Ein Fenster mit Farbkey-Transparenz kann nicht blurren;
umgekehrt überlebt die Farbkey-Transparenz den Blur-Aufruf nicht. Deshalb
entscheidet der Aufrufer: ``apply_glass()`` schaltet die Transparenz ab und
rundet stattdessen das echte Fenster per Region.
"""

from __future__ import annotations

import ctypes
from ctypes import wintypes

GWL_EXSTYLE = -20
GWL_STYLE = -16
WS_POPUP = 0x80000000
WS_EX_TOOLWINDOW = 0x00000080
WS_EX_NOACTIVATE = 0x08000000
WS_EX_APPWINDOW = 0x00040000

DWMWA_WINDOW_CORNER_PREFERENCE = 33
DWMWCP_ROUND = 2

ACCENT_DISABLED = 0
ACCENT_ENABLE_BLURBEHIND = 3
ACCENT_ENABLE_ACRYLICBLURBEHIND = 4
WCA_ACCENT_POLICY = 19

_user32 = ctypes.windll.user32 if hasattr(ctypes, "windll") else None
_dwm = None
if hasattr(ctypes, "windll"):
    try:
        _dwm = ctypes.windll.dwmapi
    except Exception:
        _dwm = None


class _ACCENT_POLICY(ctypes.Structure):
    _fields_ = [("AccentState", ctypes.c_int), ("AccentFlags", ctypes.c_int),
                ("GradientColor", ctypes.c_uint), ("AnimationId", ctypes.c_int)]


class _WINDOWCOMPOSITIONATTRIBDATA(ctypes.Structure):
    _fields_ = [("Attribute", ctypes.c_int), ("Data", ctypes.c_void_p),
                ("SizeOfData", ctypes.c_size_t)]


# Farben liegen als 0xAABBGGRR vor (Alpha zuerst), wie Windows sie erwartet.
GLASS_TINT_DARK = 0xC0141119
GLASS_TINT_LIGHT = 0xB0F2F5F9
GLASS_TINT_ACCENT = 0xB02A1C0E


def _set_accent(hwnd, state, tint):
    if _user32 is None or not hwnd:
        return False
    try:
        policy = _ACCENT_POLICY(state, 2, tint, 0)
        data = _WINDOWCOMPOSITIONATTRIBDATA(WCA_ACCENT_POLICY, ctypes.cast(ctypes.byref(policy),
                                                                          ctypes.c_void_p),
                                            ctypes.sizeof(policy))
        fn = _user32.SetWindowCompositionAttribute
        fn.argtypes = [wintypes.HWND, ctypes.POINTER(_WINDOWCOMPOSITIONATTRIBDATA)]
        fn.restype = ctypes.c_bool
        return bool(fn(hwnd, ctypes.byref(data)))
    except Exception:
        return False


def acrylic(hwnd, tint=GLASS_TINT_DARK):
    """Acrylic anschalten. -> True, wenn Windows den Aufruf angenommen hat."""
    if _set_accent(hwnd, ACCENT_ENABLE_ACRYLICBLURBEHIND, tint):
        return True
    # Windows 10 ohne Acrylic kann wenigstens den weicheren Blur.
    return _set_accent(hwnd, ACCENT_ENABLE_BLURBEHIND, tint)


def no_acrylic(hwnd):
    return _set_accent(hwnd, ACCENT_DISABLED, 0)


def round_corners(hwnd, radius=18):
    """Windows-11-Rundung; auf Windows 10 passiert nichts (Rückfall bleibt rund gezeichnet)."""
    if _dwm is None or not hwnd:
        return False
    try:
        value = ctypes.c_int(DWMWCP_ROUND)
        _dwm.DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE,
                                   ctypes.byref(value), ctypes.sizeof(value))
        return True
    except Exception:
        return False


def round_region(hwnd, width, height, radius=18):
    """Schneidet das Fenster per Region rund zu (nötig, wenn Acrylic aktiv ist)."""
    if _user32 is None or not hwnd:
        return False
    try:
        rgn = ctypes.windll.gdi32.CreateRoundRectRgn(0, 0, int(width) + 1, int(height) + 1,
                                                    int(radius) * 2, int(radius) * 2)
        if not rgn:
            return False
        _user32.SetWindowRgn(hwnd, rgn, True)
        return True
    except Exception:
        return False


def no_activate(win):
    """Fokus nicht stehlen und nicht in Alt+Tab auftauchen.

    Muss nach dem ersten ``update_idletasks()`` laufen, damit das Fenster schon
    eine echte HWND hat. Gibt die HWND zurück (oder 0).
    """
    try:
        win.update_idletasks()
        hwnd = int(win.winfo_id())
        if _user32 is None or not hwnd:
            return hwnd
        # Bei dekorierten Fenstern sitzt Tk in einer Wrapper-HWND; die Erweiterungsstile
        # müssen auf das äußere Popup-Fenster, sonst aktiviert Windows weiter den Wrapper.
        parent = _user32.GetParent(hwnd)
        if parent and (_user32.GetWindowLongW(parent, GWL_STYLE) & WS_POPUP):
            hwnd = parent
        style = _user32.GetWindowLongW(hwnd, GWL_EXSTYLE)
        style = (style | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) & ~WS_EX_APPWINDOW
        _user32.SetWindowLongW(hwnd, GWL_EXSTYLE, style)
        return hwnd
    except Exception:
        return 0


def topmost(win, on=True):
    try:
        win.attributes("-topmost", bool(on))
    except Exception:
        pass


def prepare(win, width, height, radius=18, glass=True, tint=GLASS_TINT_DARK):
    """Wendet die gewünschte Optik an und liefert (hwnd, acrylic_aktiv).

    ``glass=True``: Acrylic + runde Region, Farbkey-Transparenz wird abgeschaltet.
    ``glass=False``: nichts tun – das Fenster behält seine Farbkey-Transparenz
    und wird von tkinter selbst rund gezeichnet.
    """
    hwnd = no_activate(win)
    if not glass:
        return hwnd, False
    ok = acrylic(hwnd, tint)
    if ok:
        try:
            win.attributes("-transparentcolor", "")
        except Exception:
            pass
        try:
            win.configure(bg="#000000")
        except Exception:
            pass
        round_corners(hwnd)
        round_region(hwnd, width, height, radius)
    return hwnd, ok
