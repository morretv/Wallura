# -*- coding: utf-8 -*-
"""Wallura – Administration über den Server

Wer Administrator ist, entscheidet allein der Server. Dieses Modul kennt nur den
Weg dorthin und die Aufrufe danach:

* Anmeldung als ``MorreTv`` gegen ``POST /api/admin/login`` – nur mit dem
  Passwort, dessen Hash als ``ADMIN_PASSWORD_HASH`` auf dem Server liegt.
* Das Token (30 Tage) wird unter Windows mit DPAPI verschlüsselt
  (``win32crypt.CryptProtectData``) und nie im Klartext gespeichert. Fehlt
  DPAPI, bleibt das Token nur im Arbeitsspeicher – lieber einmal neu anmelden
  als ein Token in einer Datei.
* Jede Anfrage mit Token läuft mit vollständiger Zertifikatsprüfung. Es gibt
  hier bewusst keinen Schalter, der sie abschaltet.

Der Client kann die Anzeige von Adminfunktionen manipulieren (Open Source), die
Serverdaten aber nicht: Ohne gültiges Token antwortet jeder Admin-Endpunkt 401.
"""

from __future__ import annotations

import base64
import json
import ssl
import unicodedata
import urllib.error
import urllib.parse
import urllib.request

ADMIN_NAME = "MorreTv"
TOKEN_KEY = "admin_token"
TOKEN_PREFIX = "dpapi:"
UA = {"User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Wallura"}

# Namen, die nie ein normales Konto werden dürfen. Vergleich normalisiert:
# NFKC, Kleinschreibung, ohne Leerzeichen, Punkte, Unterstriche, Bindestriche.
RESERVED_NAMES = ("MorreTv", "admin", "administrator", "root", "system", "wallura", "support")


def name_key(name):
    """Vergleichsform eines Namens (``Morre.Tv`` == ``morre_tv`` == ``MORRETV``)."""
    text = unicodedata.normalize("NFKC", str(name or "")).casefold()
    return "".join(ch for ch in text if not ch.isspace() and ch not in "._-")


_RESERVED_KEYS = frozenset(name_key(n) for n in RESERVED_NAMES)


def is_reserved(name):
    return bool(name_key(name)) and name_key(name) in _RESERVED_KEYS


def is_admin_name(name):
    return name_key(name) == name_key(ADMIN_NAME)


def has_admin_access(admin):
    """Dürfen auf diesem PC Adminfunktionen angezeigt werden?

    Ja – und nur dann – wenn ein Admin-Token vorliegt. Dieses Token stellt
    ausschließlich ``POST /api/admin/login`` mit dem Passwort von ``MorreTv``
    aus, und der Server prüft es bei jeder Anfrage erneut.

    Der Name des *lokal* angemeldeten Kontos wird bewusst nicht geprüft: Ein
    lokales Konto kann nie „MorreTv“ heißen (``create_account`` lehnt reservierte
    Namen ab), deshalb wäre die Konten-Übersicht sonst auf keinem neuen PC
    erreichbar (siehe docs/ADMIN-FEHLER.md).
    """
    return bool(admin is not None and getattr(admin, "has_token", False))


# ----------------------------------------------------------------------------- DPAPI
def _dpapi():
    try:
        import win32crypt
        return win32crypt
    except Exception:
        return None


def protect(text):
    """Token verschlüsseln -> ``dpapi:<base64>`` oder ``""`` (kein DPAPI)."""
    api = _dpapi()
    if api is None or not text:
        return ""
    try:
        blob = api.CryptProtectData(str(text).encode("utf-8"), "Wallura Admin-Token",
                                    None, None, None, 0)
        return TOKEN_PREFIX + base64.b64encode(blob).decode("ascii")
    except Exception:
        return ""


def unprotect(value):
    """``dpapi:<base64>`` -> Token. Leerer String, wenn es nicht geht."""
    if not isinstance(value, str) or not value.startswith(TOKEN_PREFIX):
        return ""
    api = _dpapi()
    if api is None:
        return ""
    try:
        raw = base64.b64decode(value[len(TOKEN_PREFIX):])
        return api.CryptUnprotectData(raw, None, None, None, 0)[1].decode("utf-8")
    except Exception:
        return ""


# ----------------------------------------------------------------------------- HTTPS
class AdminError(Exception):
    """Fehler mit lesbarem deutschen Text und optionalem HTTP-Status."""

    def __init__(self, text, status=0):
        super().__init__(text)
        self.status = int(status or 0)


def _contexts():
    contexts = []
    try:
        contexts.append(("System", ssl.create_default_context()))
    except Exception:
        pass
    try:
        import certifi
        contexts.append(("certifi", ssl.create_default_context(cafile=certifi.where())))
    except Exception:
        pass
    if not contexts:
        contexts.append(("Standard", ssl.create_default_context()))
    return contexts


def _fetch(req, timeout):
    """HTTPS-Anfrage mit Zertifikatsprüfung. Ohne Prüfung wird nie gesendet."""
    errors = []
    for _label, ctx in _contexts():
        opener = urllib.request.build_opener(urllib.request.HTTPSHandler(context=ctx))
        try:
            with opener.open(req, timeout=timeout) as response:
                return response.read()
        except urllib.error.HTTPError:
            raise  # der Server hat geantwortet, TLS war in Ordnung
        except Exception as exc:
            errors.append(exc)
    raise errors[-1] if errors else OSError("Keine HTTPS-Verbindung")


def _error_text(status, code, data, auth):
    retry = data.get("retry_after") if isinstance(data, dict) else None
    if status == 401:
        return ("Die Administrator-Anmeldung ist abgelaufen. Bitte erneut als "
                f"„{ADMIN_NAME}“ anmelden.") if auth else "Name oder Passwort ist falsch."
    if status == 403 and code == "reserved_name":
        return "Dieser Name ist reserviert."
    if status == 429:
        if retry:
            minutes = max(1, int(retry) // 60 + (1 if int(retry) % 60 else 0))
            return f"Zu viele Fehlversuche. Bitte in etwa {minutes} Minuten erneut versuchen."
        return "Zu viele Fehlversuche. Bitte später erneut versuchen."
    if status == 503:
        return ("Der Server hat noch kein Administrator-Passwort. Auf dem Server muss "
                "ADMIN_PASSWORD_HASH gesetzt und neu deployt werden.")
    if code:
        return f"Der Server hat die Anfrage abgelehnt ({code})."
    return f"Der Server hat die Anfrage abgelehnt (HTTP {status})."


class AdminClient:
    """Dünner Client für die Admin-Endpunkte des Wallura-Servers."""

    def __init__(self, base_url, cfg=None, save=None, log=None):
        self.base_url = str(base_url or "").rstrip("/")
        self.cfg = cfg if isinstance(cfg, dict) else {}
        self._save = save or (lambda: None)
        self._log = log or (lambda _text: None)
        self._token = ""
        self._checked = False

    # -- Token ------------------------------------------------------------
    @property
    def token(self):
        if not self._token:
            self._token = unprotect(self.cfg.get(TOKEN_KEY))
        return self._token

    @token.setter
    def token(self, value):
        self._token = str(value or "")
        if self._token:
            blob = protect(self._token)
            if blob:
                self.cfg[TOKEN_KEY] = blob
            else:
                # Ohne DPAPI kein Token in der Datei: dann lieber nur im Speicher.
                self.cfg.pop(TOKEN_KEY, None)
                self._log("DPAPI nicht verfügbar – Admin-Token bleibt nur im Speicher.")
        else:
            self.cfg.pop(TOKEN_KEY, None)
        self._save()

    @property
    def has_token(self):
        return bool(self.token)

    def forget(self):
        """Token lokal löschen (ohne Server-Aufruf)."""
        self.token = ""

    def discard(self):
        """Gespeichertes Token verwerfen, wenn der Server es nicht mehr akzeptiert."""
        self.forget()

    # -- Anfragen ---------------------------------------------------------
    def _request(self, path, payload=None, method=None, auth=True, timeout=20):
        if not self.base_url:
            raise AdminError("Für die Konten-Übersicht ist kein Server eingestellt.")
        data = None
        headers = dict(UA)
        if payload is not None:
            data = json.dumps(payload).encode("utf-8")
            headers["Content-Type"] = "application/json"
        if auth:
            token = self.token
            if not token:
                raise AdminError("Nicht als Administrator angemeldet.", 401)
            headers["Authorization"] = f"Bearer {token}"
        req = urllib.request.Request(self.base_url + path, data=data, headers=headers,
                                     method=method or ("POST" if data is not None else "GET"))
        try:
            raw = _fetch(req, timeout)
        except urllib.error.HTTPError as exc:
            try:
                body = exc.read().decode("utf-8")
                parsed = json.loads(body or "{}")
                if not isinstance(parsed, dict):
                    parsed = {}
            except Exception:
                parsed = {}
            code = str(parsed.get("error") or "")
            if auth and exc.code == 401:
                self.discard()
            raise AdminError(_error_text(exc.code, code, parsed, auth), exc.code)
        except Exception as exc:
            raise AdminError(f"Server nicht erreichbar ({exc}).")
        try:
            parsed = json.loads(raw.decode("utf-8") or "{}")
        except Exception:
            parsed = {}
        if isinstance(parsed, dict) and parsed.get("error"):
            raise AdminError(str(parsed.get("error")))
        return parsed if isinstance(parsed, dict) else {}

    # -- Anmeldung --------------------------------------------------------
    def login(self, name, password):
        """Als MorreTv anmelden. -> expires (Unix-Zeit)."""
        if not is_admin_name(name):
            raise AdminError(f"Nur „{ADMIN_NAME}“ ist Administrator.")
        data = self._request("/api/admin/login",
                             {"name": str(name).strip(), "password": str(password)},
                             auth=False)
        token = str(data.get("token") or "")
        if not token:
            raise AdminError("Der Server hat kein Token geliefert.")
        self.token = token
        self._checked = True
        return int(data.get("expires") or 0)

    def logout(self):
        try:
            if self.has_token:
                self._request("/api/admin/logout", {}, method="POST")
        finally:
            self.forget()

    def check(self):
        """Token beim Server prüfen (beim Start und nach dem Aufwachen)."""
        if not self.has_token:
            self._checked = True
            return False
        try:
            self._request("/api/admin/me")
            self._checked = True
            return True
        except AdminError as exc:
            if exc.status == 401:
                self.forget()
            self._checked = True
            return False

    # -- Lesen ------------------------------------------------------------
    def accounts(self):
        return self._request("/api/admin/accounts").get("accounts") or []

    def users(self):
        return self._request("/api/admin/users").get("users") or []

    def status(self, name, device=""):
        """Öffentlicher Stand eines Kontos (Premium, Sperre, Rolle)."""
        query = urllib.parse.urlencode({"name": str(name), "device": str(device)})
        return self._request("/api/status?" + query, auth=False)

    # -- Verwalten --------------------------------------------------------
    def set_premium(self, name, on):
        return self._request("/api/admin/premium", {"name": str(name), "premium": bool(on)})

    def set_locked(self, name, on):
        return self._request("/api/admin/lock", {"name": str(name), "locked": bool(on)})

    def delete_account(self, name):
        return self._request("/api/admin/delete", {"name": str(name)})

    def reset_password(self, name, password):
        return self._request("/api/admin/password",
                             {"name": str(name), "password": str(password)})

    def remove_device(self, name, device):
        return self._request("/api/admin/devices/remove",
                             {"name": str(name), "device": str(device)})

    def revoke_tokens(self, sessions=False):
        return self._request("/api/admin/tokens/revoke", {"sessions": bool(sessions)})

    def change_password(self, old, new):
        return self._request("/api/admin/password/self", {"old": str(old), "new": str(new)})
