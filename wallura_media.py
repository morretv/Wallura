# -*- coding: utf-8 -*-
"""
Wallura – Medien, Akku und Netzwerk

Sammelt die Daten, die die neuen Widgets und der Notch anzeigen:

* Medien (Titel, Künstler, Cover, Position, Steuerung) über die Windows-Session-
  API ``Windows.Media.Control`` (SMTC). Dafür wird zuerst ``winsdk`` benutzt
  (unterstützt Python 3.8–3.12), danach ``winrt`` (PyWinRT, Python 3.11+).
  Ist beides nicht installiert oder läuft kein Player, bleiben alle Werte leer
  und Wallura zeigt einen ruhigen Leerzustand – nie einen Fehler.
* Akku über ``GetSystemPowerStatus`` (ctypes) – dieselbe Quelle, die Wallura
  schon für „Im Akkubetrieb pausieren“ benutzt.
* Ping als TCP-Verbindungszeit in einem eigenen Thread.

Das Modul ist absichtlich unabhängig von wallura.py und lässt sich auch auf
einem System ohne Windows-Bibliotheken importieren (dann liefern die Funktionen
einfach leere Werte). So bleiben Tests und der Start robust.
"""

from __future__ import annotations

import asyncio
import ctypes
import datetime
import importlib
import io
import socket
import threading
import time

try:  # Pillow ist in Wallura ohnehin Pflicht – hier nur optional, damit das Modul allein läuft
    from PIL import Image
except Exception:  # pragma: no cover - Pillow fehlt nur in einem nackten Test-Setup
    Image = None

# ----------------------------------------------------------------------------- Medien
MEDIA_ACTIONS = ("play_pause", "next", "previous", "play", "pause")

# Windows Virtual-Key-Codes für die Medientasten (Rückfall ohne SMTC)
_VK_MEDIA = {
    "play_pause": 0xB3,
    "next": 0xB0,
    "previous": 0xB1,
    "stop": 0xB2,
}


def empty_media():
    """Leerer Zustand – gleiche Schlüssel wie ein echter Snapshot."""
    return {"active": False, "title": "", "artist": "", "album": "", "app": "",
            "playing": False, "position": 0.0, "duration": 0.0, "cover": None,
            "stamp": 0.0}


_backend_cache = {"loaded": False, "value": None}


def smtc_backend():
    """Liefert die SMTC-Klassen oder None.

    Reihenfolge: ``winsdk`` (Python 3.8–3.12) vor ``winrt`` (PyWinRT, ab 3.11).
    Beide Pakete stellen dieselben Klassen bereit, nur unter anderem Namen.
    """
    if _backend_cache["loaded"]:
        return _backend_cache["value"]
    _backend_cache["loaded"] = True
    backend = None
    for root in ("winsdk.windows", "winrt.windows"):
        try:
            control = importlib.import_module(root + ".media.control")
            streams = importlib.import_module(root + ".storage.streams")
            backend = {
                "manager": control.GlobalSystemMediaTransportControlsSessionManager,
                "DataReader": streams.DataReader,
                "root": root,
            }
            break
        except Exception:
            continue
    _backend_cache["value"] = backend
    return backend


def smtc_available():
    return smtc_backend() is not None


def media_keys(action):
    """Rückfall: Medientaste an Windows senden (ohne SMTC-Bibliothek)."""
    vk = _VK_MEDIA.get(action)
    if vk is None:
        return False
    try:
        import win32api
        import win32con
        win32api.keybd_event(vk, 0, 0, 0)
        win32api.keybd_event(vk, 0, win32con.KEYEVENTF_KEYUP, 0)
        return True
    except Exception:
        return False


def _seconds(value):
    """TimeSpan -> Sekunden. winsdk liefert timedelta, PyWinRT teils 100-ns-Schritte."""
    if value is None:
        return 0.0
    if isinstance(value, datetime.timedelta):
        return max(0.0, value.total_seconds())
    try:
        return max(0.0, float(value) / 10_000_000.0)
    except (TypeError, ValueError):
        return 0.0


def _enum_value(value):
    try:
        return int(value)
    except Exception:
        return -1


class MediaWatcher(threading.Thread):
    """Fragt im Hintergrund den aktuellen Windows-Mediaplayer ab.

    ``snapshot()`` ist threadsicher und darf jederzeit aus der UI kommen.
    ``control("play_pause" | "next" | "previous")`` steuert den Player; ohne
    SMTC werden stattdessen die Medientasten gesendet.
    """

    PLAYING = 4

    def __init__(self, interval=1.5, on_change=None):
        super().__init__(daemon=True, name="WalluraMedia")
        self.interval = max(0.8, float(interval))
        self.on_change = on_change
        self._stop = threading.Event()
        self._lock = threading.Lock()
        self._snap = empty_media()
        self._loop = None
        self._cover_key = None
        self._cover_tried = None

    # -- öffentliche API -----------------------------------------------------
    def snapshot(self):
        with self._lock:
            snap = dict(self._snap)
        return snap

    def stop(self):
        self._stop.set()

    def control(self, action):
        """Player steuern. Läuft im UI-Thread, deshalb mit kurzem Timeout."""
        if action not in MEDIA_ACTIONS:
            return False
        if not smtc_available() or self._loop is None:
            return media_keys("play_pause" if action == "play_pause" else action)
        try:
            future = asyncio.run_coroutine_threadsafe(self._a_control(action), self._loop)
            return bool(future.result(timeout=2.0))
        except Exception:
            return media_keys("play_pause" if action == "play_pause" else action)

    # -- Thread --------------------------------------------------------------
    def run(self):
        loop = asyncio.new_event_loop()
        asyncio.set_event_loop(loop)
        self._loop = loop
        try:
            while not self._stop.wait(self.interval):
                try:
                    snap = loop.run_until_complete(self._a_read())
                except Exception:
                    snap = empty_media()
                self._publish(snap)
        finally:
            self._loop = None
            try:
                loop.close()
            except Exception:
                pass

    def _publish(self, snap):
        snap["stamp"] = time.time()
        with self._lock:
            before = self._snap
            self._snap = snap
        changed = (before.get("title"), before.get("artist"), before.get("playing"),
                   before.get("active"), before.get("duration")) != (
                   snap.get("title"), snap.get("artist"), snap.get("playing"),
                   snap.get("active"), snap.get("duration"))
        if changed and self.on_change is not None:
            try:
                self.on_change(snap)
            except Exception:
                pass

    async def _a_read(self):
        backend = smtc_backend()
        if backend is None:
            return empty_media()
        manager = await backend["manager"].request_async()
        session = manager.get_current_session() if manager is not None else None
        if session is None:
            self._cover_key = None
            return empty_media()
        props = await session.try_get_media_properties_async()
        title = (props.title or "").strip() if props is not None else ""
        artist = (props.artist or "").strip() if props is not None else ""
        album = (props.album_title or "").strip() if props is not None else ""
        app_id = ""
        try:
            app_id = (session.source_app_user_model_id or "").split("!")[0]
        except Exception:
            pass
        playing = False
        try:
            playing = _enum_value(session.get_playback_info().playback_status) == self.PLAYING
        except Exception:
            pass
        position = duration = 0.0
        try:
            timeline = session.get_timeline_properties()
            position = _seconds(timeline.position)
            duration = _seconds(timeline.end_time)
            if playing and duration > 0:
                updated = getattr(timeline, "last_updated_time", None)
                if isinstance(updated, datetime.datetime):
                    now = datetime.datetime.now(datetime.timezone.utc)
                    if updated.tzinfo is None:
                        updated = updated.replace(tzinfo=datetime.timezone.utc)
                    position += max(0.0, (now - updated).total_seconds())
            position = min(position, duration) if duration > 0 else position
        except Exception:
            pass
        cover = None
        key = (title, artist, album)
        if props is not None and title and backend is not None:
            if key != self._cover_key:
                self._cover_key = key
                cover = await self._a_cover(props, backend)
                self._cover_tried = time.time() if cover is None else None
            if cover is None:
                with self._lock:
                    cover = self._snap.get("cover")
        return {"active": bool(title), "title": title, "artist": artist, "album": album,
                "app": app_id, "playing": playing, "position": position,
                "duration": duration, "cover": cover, "stamp": time.time()}

    async def _a_cover(self, props, backend):
        if Image is None:
            return None
        try:
            ref = props.thumbnail
            if ref is None:
                return None
            stream = await ref.open_read_async()
            size = int(stream.size)
            if size <= 0 or size > 8_000_000:
                return None
            reader = backend["DataReader"](stream)
            await reader.load_async(size)
            data = bytes(reader.read_buffer(size))
            img = Image.open(io.BytesIO(data)).convert("RGB")
            img.thumbnail((320, 320))
            return img.copy()
        except Exception:
            return None

    async def _a_control(self, action):
        backend = smtc_backend()
        if backend is None:
            return False
        manager = await backend["manager"].request_async()
        session = manager.get_current_session() if manager is not None else None
        if session is None:
            return False
        if action == "next":
            return bool(await session.try_skip_next_async())
        if action == "previous":
            return bool(await session.try_skip_previous_async())
        return bool(await session.try_toggle_play_pause_async())


# ----------------------------------------------------------------------------- Akku
class _POWER_STATUS(ctypes.Structure):
    _fields_ = [("ACLineStatus", ctypes.c_ubyte), ("BatteryFlag", ctypes.c_ubyte),
                ("BatteryLifePercent", ctypes.c_ubyte), ("Reserved1", ctypes.c_ubyte),
                ("BatteryLifeTime", ctypes.c_ulong), ("BatteryFullLifeTime", ctypes.c_ulong)]


BATTERY_FLAG_NO_BATTERY = 128
BATTERY_FLAG_UNKNOWN = 255
BATTERY_PERCENT_UNKNOWN = 255


def battery_state():
    """Akkuzustand oder None, wenn der PC keinen Akku hat.

    -> {"percent": 0-100, "charging": bool, "minutes": int|None}
    """
    try:
        status = _POWER_STATUS()
        if not ctypes.windll.kernel32.GetSystemPowerStatus(ctypes.byref(status)):
            return None
        if status.BatteryFlag in (BATTERY_FLAG_NO_BATTERY, BATTERY_FLAG_UNKNOWN):
            return None
        if status.BatteryLifePercent == BATTERY_PERCENT_UNKNOWN:
            percent = None
        else:
            percent = max(0, min(100, int(status.BatteryLifePercent)))
        minutes = None
        if status.BatteryLifeTime not in (0, 0xFFFFFFFF):
            minutes = int(status.BatteryLifeTime) // 60
        if percent is None and minutes is None:
            return None
        return {"percent": percent, "charging": status.ACLineStatus == 1, "minutes": minutes}
    except Exception:
        return None


# ----------------------------------------------------------------------------- Ping
def split_host(target):
    """``"1.1.1.1:443"`` oder ``"example.com"`` -> (host, port)."""
    target = str(target or "").strip() or "1.1.1.1"
    if target.count(":") == 1:
        host, port = target.rsplit(":", 1)
        if port.isdigit():
            return host.strip(), int(port)
    return target, 443


class PingMonitor(threading.Thread):
    """Misst die Zeit bis zum Verbindungsaufbau (TCP) in einem eigenen Thread."""

    def __init__(self, host="1.1.1.1:443", interval=3.0, timeout=2.0):
        super().__init__(daemon=True, name="WalluraPing")
        self.host, self.port = split_host(host)
        self.interval = max(2.0, float(interval))  # Vorgabe: höchstens alle 2 s messen
        self.timeout = max(0.5, float(timeout))
        self._stop = threading.Event()
        self._lock = threading.Lock()
        self._ms = None
        self._ok = False
        self._error = ""

    def set_target(self, host):
        host, port = split_host(host)
        if (host, port) != (self.host, self.port):
            self.host, self.port = host, port
            with self._lock:
                self._ms, self._ok, self._error = None, False, ""

    def state(self):
        with self._lock:
            return {"ms": self._ms, "ok": self._ok, "host": f"{self.host}:{self.port}",
                    "error": self._error}

    def stop(self):
        self._stop.set()

    def probe(self):
        start = time.perf_counter()
        try:
            with socket.create_connection((self.host, self.port), timeout=self.timeout):
                ms = (time.perf_counter() - start) * 1000.0
            with self._lock:
                self._ms, self._ok, self._error = round(ms, 1), True, ""
            return ms
        except Exception as exc:
            with self._lock:
                self._ms, self._ok, self._error = None, False, str(exc)[:80]
            return None

    def run(self):
        while not self._stop.is_set():
            self.probe()
            self._stop.wait(self.interval)


# ----------------------------------------------------------------------------- Uhr
DAY_CLOCK_STYLES = ("Gestapelt", "Uhr groß", "Kompakt", "Nur Uhrzeit")
DAY_CLOCK_HINT = {
    "Gestapelt": "Wochentag, Datum und Uhrzeit untereinander – drei große Zeilen.",
    "Uhr groß": "Uhrzeit sehr groß, Datum klein darunter.",
    "Kompakt": "Uhrzeit und Datum in einer Zeile.",
    "Nur Uhrzeit": "Nur die Uhr, ohne Datum – ruhig und minimalistisch.",
}

WEEK = ("Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag")
MONTH = ("Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August",
         "September", "Oktober", "November", "Dezember")


def clock_lines(style="Gestapelt", when=None, use_24h=True):
    """Zeilen für die Day-Clock in der App-Vorschau.

    -> [(Text, Größenfaktor, fett)] – dieselben Stile zeichnet das mpv-Overlay.
    """
    t = when or time.localtime()
    hour = t.tm_hour
    if use_24h:
        clock = f"{hour:02d}:{t.tm_min:02d}"
    else:
        suffix = "AM" if hour < 12 else "PM"
        clock = f"{(hour % 12) or 12}:{t.tm_min:02d} {suffix}"
    short = f"{WEEK[t.tm_wday]}, {t.tm_mday}. {MONTH[t.tm_mon - 1]}"
    if style == "Uhr groß":
        return [(clock, 1.0, True), (short, 0.28, False)]
    if style == "Kompakt":
        return [(f"{clock}  ·  {short}", 0.62, True)]
    if style == "Nur Uhrzeit":
        return [(clock, 1.0, True)]
    return [(WEEK[t.tm_wday], 0.34, False), (f"{t.tm_mday}. {MONTH[t.tm_mon - 1]}", 0.44, True),
            (clock, 1.0, True)]
