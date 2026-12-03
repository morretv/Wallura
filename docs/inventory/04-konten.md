# Inventur 2.3.0 – Konten, Premium, Admin-Oberfläche

Stand: Tag `v2.3.0`, Branch `rust`. Alle Zeilenangaben beziehen sich auf
`wallura.py` bzw. `wallura_admin.py`. Nur Code-Fakten, keine Vorschläge.

---

## 1. Lokale Konten

### 1.1 Dateien und Konstanten

| Was | Wert | Beleg |
| --- | --- | --- |
| Datenordner | `%APPDATA%\Wallura` (`DATA_DIR`) | 72 |
| Konten | `%APPDATA%\Wallura\accounts.json` | 107 |
| Sitzung („Angemeldet bleiben“) | `%APPDATA%\Wallura\session.json` | 108 |
| Einstellungen (u. a. `admin_token`) | `%APPDATA%\Wallura\config.json` | 106, 279 |
| Passwort-Runden | `PASSWORD_ROUNDS = 200_000` | 109 |
| Mindest-Passwortlänge | `MIN_PW_LEN = 4` | 110 |
| Namensregel | `^[A-Za-z0-9._-]{2,32}$` | 111 |
| Rollen | `{"admin": "Administrator", "user": "Nutzer"}` | 112 |
| Admin-Name | `ADMIN_NAME = "MorreTv"` (aus `wallura_admin.py`) | 113, `wallura_admin.py`:30 |
| Gastname | `GAST = "Gast"` | 114 |
| Server | `https://wallura-konten-1jomkz.freebuff.site` | 68 |

### 1.2 Aufbau von `accounts.json`

Geschrieben von `save_accounts` (563–568), gelesen von `load_accounts` (532–556).
Struktur: `{"users": {"<name-kleingeschrieben>": {...}}}`.

| Feld | Typ | Bedeutung | Beleg |
| --- | --- | --- | --- |
| `name` | String | Anzeigename, wie eingegeben | 545 |
| `pw` | String | Passwort-Hash, s. 1.3 | 546 |
| `role` | String | wird beim Laden **immer** auf `"user"` gesetzt | 547–549 |
| `premium` | Bool | lokal gesetztes Premium | 550 |
| `created` | Int | Unix-Zeit | 551 |

Beim Laden werden Einträge ohne `pw`-String verworfen; der Schlüssel wird
`strip().lower()` normalisiert (538–544). **Rollen aus der Datei werden
ausdrücklich ignoriert** (Kommentar 547–548), zusätzlich setzt
`App._migrate_admin` (2975–2996) alle Rollen auf `user` zurück und löscht das
frühere `cloud_token` aus der Config (2988–2993).

### 1.3 Passwort-Hash

`_hash_password` (515–518):

```
pbkdf2_sha256$<Runden>$<Salt-Hex 16 Byte>$<Digest-Hex 32 Byte>
```

- PBKDF2-HMAC-SHA256, 200 000 Runden, 16 Byte Zufallssalt je Konto (515–518).
- Prüfung `_password_ok` (521–529): zerlegt in genau vier Teile, akzeptiert nur
  `algo == "pbkdf2_sha256"`, vergleicht mit `hmac.compare_digest`. Jede Ausnahme
  ergibt `False`.
- Kein Pepper, kein Keychain: der Hash steht im Klartext in `accounts.json`.

### 1.4 Konto anlegen – `create_account` (575–598)

| Prüfung | Regel | Meldung (wörtlich) | Zeile |
| --- | --- | --- | --- |
| Name | `USER_NAME_RE`, 2–32 Zeichen, nur `A-Za-z0-9._-` | `Name: 2–32 Zeichen, nur Buchstaben, Zahlen, Punkt, _ und -` | 578–579 |
| Passwort | `len >= MIN_PW_LEN` (4) | `Das Passwort braucht mindestens 4 Zeichen.` | 580–581 |
| **Reserviert** | `admin_mod.is_reserved(name)` | `„<Name>“ ist dem Administrator vorbehalten. Administrator wird man über die Server-Anmeldung als „MorreTv“, nicht über ein lokales Konto.` | 582–585 |
| Doppelt | `name.lower() in acc["users"]` | `Diesen Benutzernamen gibt es schon.` | 586–587 |
| Rolle | **hart** `role = "user"` (Parameter wird überschrieben) | – | 588 |
| Speichern | `save_accounts`, bei Fehler Rücknahme | `Die Konten-Datei ließ sich nicht speichern.` | 592–597 |

Das Argument `role` wird ab Zeile 588 ignoriert; ein lokales Konto **kann keine
Admin-Rolle bekommen**, auch nicht über den Aufruf mit `"admin"`.

### 1.5 Anmelden, Sitzung, Gastmodus

| Vorgang | Verhalten | Beleg |
| --- | --- | --- |
| Anmelden | `authenticate` sucht per `name.strip().lower()`, prüft `_password_ok` | 600–604 |
| Kein Konto / falsches Passwort | derselbe Text: `Name oder Passwort ist falsch.` | 2357 |
| „Angemeldet bleiben“ | `save_session` schreibt `{"user": <name-klein>, "fp": <Fingerabdruck>}` | 681–694 |
| Fingerabdruck | `sha256(pw-Hash)[:16]` – erkennt Passwortänderung/Zurücksetzung | 668–670 |
| Sitzung laden | `load_session` prüft Konto **und** `fp`; sonst `clear_session()` und Gastmodus | 696–711 |
| Gastmodus | Start ohne Sitzung ist normal (`self.guest = session is None`) | 2854–2855 |
| Abmelden | löscht `session.json`, zurück in den Gastmodus, Wallpaper laufen weiter | 5194–5203 |
| Anmelden im Betrieb | `LoginDialog`, danach `save_session` nur bei Häkchen | 5173–5192 |
| Keine Fehlversuchsbremse | `authenticate` zählt nichts; kein Sperren, kein Delay | 600–604 |

Rollenanzeige in der Seitenleiste: `ROLES.get(role, "Nutzer")`, bei Premium ohne
Admin zusätzlich `"Premium"` (3210–3214). Ohne Konto steht dort `"Ohne Konto"`
und oben `GASTMODUS` (3206–3212).

### 1.6 Anmelde-Dialog (`LoginDialog`, 2253–2398)

Zwei Betriebsarten: **Einrichtung** (noch kein Konto in `accounts.json`,
`setup_mode`, 2258–2260) und **Anmelden**.

| Element | Einrichtung | Anmelden | Zeile |
| --- | --- | --- | --- |
| Fenstertitel | `Wallura – Konto einrichten` | `Wallura – Anmelden` | 2263 |
| Kopf | Logo 38 px + `Wallura` (20 pt bold) | dito | 2277–2282 |
| Überschrift | `Willkommen bei Wallura` | `Anmelden` | 2284 |
| Untertitel | `Das Konto ist ein normaler Nutzer. Administratorrechte hat nur das Besitzerkonto „MorreTv“ (bzw. wer von ihm zum Administrator gemacht wird).` | `Bitte mit Name und Passwort anmelden. Wallpaper und Bibliothek bleiben beim Anmelden erhalten.` | 2286–2291 |
| Felder | `Benutzername` (Platzhalter `z. B. Admin`), `Passwort`, `Passwort wiederholen` | `Benutzername`, `Passwort` | 2293–2295 |
| Häkchen | – | `Angemeldet bleiben (beim nächsten Start nicht erneut anmelden)` (Standard: an) | 2299–2305 |
| Hauptknopf | `Konto erstellen` | `Anmelden` | 2307–2309 |
| Zweitknopf | `Abbrechen` | `Abbrechen` | 2311–2313 |
| Tasten | Enter = absenden, Escape = abbrechen | dito | 2315–2316 |
| Fehler leer | `Bitte Name und Passwort eingeben.` | dito | 2334 |
| Fehler Wiederholung | `Die Passwörter sind nicht gleich.` | – | 2338 |

Rollenvergabe im Einrichtungsmodus (2340–2342):

```python
role = "admin" if name.lower() == ADMIN_NAME.lower() else "user"
ok, err = create_account(self.acc, name, pw, role)
```

Der Zweig ist **nicht erreichbar**: `create_account` lehnt jeden Namen ab, der
`is_admin_name` erfüllt (582–585). `MorreTv` kann also nie als lokales Konto
entstehen – auch nicht über diesen Dialog.

---

## 2. Sichtbare Oberfläche: Einstellungen → Konto

Abschnitt `Konto`, Untertitel `Anmeldung, Rolle und Passwort auf diesem PC.`
(3336). Kopf der Seite: `Einstellungen` (28 pt bold), darunter
`Alles, was Wallura auf diesem PC tut – ohne Umwege.` (3331–3334).

| Zustand | Zeile | Text | Knopf |
| --- | --- | --- | --- |
| Gast | 3337–3342 | Titel `Nicht angemeldet`, Text: `Wallura läuft ohne Anmeldung. System, Tools und Updates sind frei nutzbar. Anmelden für die Benutzerverwaltung und dauerhaftes Angemeldetbleiben – Bibliothek und laufende Wallpaper bleiben dabei erhalten.` | `Anmelden` (primary, 130×32) |
| Angemeldet | 3344–3349 | Titel `«Name»  ·  «Rolle»`, Text: `Angemeldet auf diesem PC – Bibliothek und Wallpaper laufen weiter.` | `Abmelden` (secondary) |
| Angemeldet | 3350–3352 | `Passwort ändern`, `Für das eigene Konto (aktuelles Passwort nötig).` | `Ändern` |
| immer | 3353–3355 | `Administrator`, `Adminfunktionen gibt es nur mit der Server-Anmeldung als „MorreTv“ – auf jedem PC, jederzeit.` | `Abmelden` wenn `_admin.has_token`, sonst `Anmelden` (primary) |
| Hinweis nach Migration | 3362–3365 | `Die frühere Administrator-Rolle auf diesem PC wurde entfernt. Administrator ist nur noch „MorreTv“ über die Server-Anmeldung.` (ACCENT, 11 pt) | – |
| wenn **nicht** `is_admin` | 3366–3370 | `System, Tools und Updates sind ohne Konto nutzbar – die Benutzerverwaltung braucht ein Administratorkonto.` (MUTED) | – |

Der Administrator-Knopf ist **nicht** durch `is_admin` gesperrt; er hängt nur an
`_admin.has_token` (3356–3361). Deshalb ist die Server-Anmeldung auch dann
erreichbar, wenn die Adminbereiche unsichtbar sind.

### 2.1 Passwort ändern (eigenes Konto, 5232–5262)

| Element | Text | Zeile |
| --- | --- | --- |
| Dialogtitel | `Passwort ändern` | 5244 |
| Untertitel | `Bestätige zuerst dein aktuelles Passwort und lege dann ein neues fest.` | 5245 |
| Felder | `Aktuelles Passwort`, `Neues Passwort`, `Neues Passwort wiederholen` | 5246–5248 |
| Knopf | `Passwort speichern` | 5249 |
| Fehler | `Das aktuelle Passwort ist falsch.` | 5240–5241 |
| Fehler | `Das neue Passwort braucht mindestens 4 Zeichen.` | 5242–5243 |
| Fehler | `Die neuen Passwörter sind nicht gleich.` | 5244 |
| Erfolg | Status `Passwort geändert.`, Toast `Passwort geändert` | 5257–5261 |

---

## 3. Sichtbare Oberfläche: Einstellungen → Benutzer (lokale Konten)

Nur aufgebaut, wenn `self.is_admin` (3585). Abschnitt `Benutzer`,
Untertitel `Konten auf diesem PC – nur für Administratoren.` (3586).

| Element | Text | Zeile |
| --- | --- | --- |
| Zeile | `Konten` / `Wer sich anmelden darf und wer Adminrechte hat (nur Administratoren).` | 3588–3589 |
| Knopf | `Neues Konto` (140×32) | 3590–3591 |
| Liste | je Konto eine Karte (`SURFACE2`, Radius 12, Rand `BORDER`), Name + `  (du)` beim eigenen Konto | 5355–5383 |
| Rolle | `Administrator` in ACCENT, sonst `Nutzer` in MUTED | 5367–5369 |
| Abzeichen | `PREMIUM` (9 pt bold, ACCENT, 62×16, Radius 6), wenn `premium` oder Rolle `admin` | 5370–5374 |
| Knopf 1 | Beschriftung zeigt den **Zustand**: `Premium` wenn bereits Premium, sonst `Kein Premium`; Schaltet um | 5376–5379, 5311–5321 |
| Knopf 2 | `Passwort` | 5380–5381 |
| Knopf 3 | `Löschen` (danger) | 5382–5383 |
| Status Premium | `„«Name»“ ist jetzt Premium.` | 5321 |
| Status Löschen | `Konto „«Name»“ gelöscht.` | 5341 |
| Eigene Löschung | `Das eigene Konto lässt sich nicht löschen.` | 5327–5329 |
| Dialog löschen | Titel `Konto löschen`, Text `„«Name»“ endgültig löschen? Das Konto kann sich danach nicht mehr anmelden.`, Knopf `Löschen` | 5336–5338 |
| Dialog Passwort | Titel `Passwort zurücksetzen`, Text `Neues Passwort für „«Name»“.`, Felder `Neues Passwort`, `Neues Passwort wiederholen` (min. 4, gleich), Knopf `Speichern` | 5281–5305 |
| Rollenwechsel | entfernt; Meldung: `Administrator ist nur „MorreTv“ – über die Server-Anmeldung.` | 5307–5309 |
| Neues Konto | Dialog `Neues Konto`, Felder `Benutzername`/`Passwort`, Text `Das Konto kann sich ab sofort bei Wallura anmelden. Administrator wird man nur über die Server-Anmeldung als „MorreTv“.`, Knopf `Konto anlegen`; Erfolg `Konto „«Name»“ angelegt.` | 5264–5279 |

`admin_count` (607–608) und `set_role` (631–641) existieren weiter, werden von
der Oberfläche aber nicht mehr aufgerufen (nur `toggle_role` verweist darauf,
5330–5332).

---

## 4. Sichtbare Oberfläche: Einstellungen → Konten auf allen PCs

Ebenfalls nur bei `self.is_admin` (3585 ff.). Abschnittstitel
`Konten auf allen PCs`, Untertitel `Alle Konten, die auf PCs mit Wallura
angelegt wurden – nur sichtbar, wenn der Server „MorreTv“ bestätigt hat.`
(3597–3599).

| Element | Text / Verhalten | Zeile |
| --- | --- | --- |
| Zeile | `Konten-Übersicht` / `Premium, Sperre, Passwort und Löschen wirken auf dem Server und damit auf allen Geräten.` | 3603–3605 |
| Knopf | `Aktualisieren` (130×32) | 3603–3604 |
| Knopf | `Als Administrator anmelden` (primary, 190×32) bzw. `Abmelden` (secondary) je nach Token | 3605–3612 |
| Zusatzzeile (mit Token) | `Admin-Passwort ändern` (176×28 ghost), `Alle Tokens widerrufen` (176×28 ghost) | 3613–3617 |
| Statuszeile | leer, dann `Lade Konten …` / Fehlertext / `Noch keine Konten gemeldet.` / `«n» Konto/Konten gemeldet (zuletzt aktive zuerst).` | 3618–3620, 5391–5394, 5599–5601 |
| Liste | Karten wie bei den lokalen Konten | 5603–5645 |

Karte je Server-Konto:

| Teil | Inhalt | Zeile |
| --- | --- | --- |
| Name | `name` (13 pt bold) | 5610–5613 |
| Abzeichen | `PREMIUM` (ACCENT, 62×16) | 5618 |
| Abzeichen | `GESPERRT` (Hintergrund `#5a2a2e`, Text `DANGER_TEXT`, 68×16) | 5622–5624 |
| Metazeile | `«platform»  ·  «device»  ·  zuletzt TT.MM.JJJJ HH:MM`, sonst `unbekannt` | 5625–5633 |
| Knopf 1 | `Kein Premium` wenn Premium, sonst `Premium` | 5635–5638 |
| Knopf 2 | `Entsperren` wenn gesperrt, sonst `Sperren` | 5638–5641 |
| Knopf 3 | `Passwort` | 5641–5642 |
| Knopf 4 | `Löschen` (danger) | 5643–5645 |

---

## 5. Administrator-Dialoge und -Texte (wörtlich)

| Aktion | Titel | Text | Knopf | Zeile |
| --- | --- | --- | --- | --- |
| Anmelden | `Als Administrator anmelden` | `Nur „MorreTv“ ist Administrator. Das Passwort wird auf dem Server geprüft und auf diesem PC nie gespeichert – nur das Token, verschlüsselt mit DPAPI.` | `Anmelden` | 5439–5446 |
| Anmelden, Felder | `Name` (vorbelegt `MorreTv`), `Passwort` | | | 5440–5443 |
| Anmelden, läuft | Status `Prüfe Administrator-Anmeldung …` | | | 5447 |
| Anmelden, Erfolg | Status `Als Administrator angemeldet.`, Toast `Administrator angemeldet` | | | 5465–5467 |
| Anmelden, bereits | `Bereits als Administrator angemeldet.` | | | 5437 |
| Abmelden | – (kein Dialog) | Status `Als Administrator abgemeldet – das Token wurde widerrufen.` | | 5487 |
| Tokens widerrufen | `Alle Anmeldungen widerrufen` | `Meldet alle Administrator-Tokens ab – auch auf anderen PCs. Jeder PC muss sich danach neu als MorreTv anmelden.` | `Widerrufen` | 5492–5494 |
| Tokens widerrufen, Erfolg | Status `Alle Administrator-Tokens wurden widerrufen.` | | | 5506 |
| Admin-Passwort | `Admin-Passwort ändern` | `Das Passwort gilt auf dem Server für alle PCs. Andere Admin-Tokens werden dabei abgemeldet, dieser PC bleibt angemeldet.` | `Passwort speichern` | 5514–5519 |
| Admin-Passwort, zu kurz | `Das neue Passwort braucht mindestens 10 Zeichen.` | | | 5523 |
| Admin-Passwort, ungleich | `Die neuen Passwörter sind nicht gleich.` | | | 5526 |
| Admin-Passwort, Erfolg | `Admin-Passwort geändert.` | | | 5531 |
| Premium umschalten | kein Dialog; Status `„«Name»“ ist jetzt Premium.` / `„«Name»“ ist jetzt kein Premium.` | | | 5542–5547 |
| Sperren | `Konto sperren` | `„«Name»“ sperren? Das Konto kann sich danach auf keinem Gerät mehr anmelden.` | `Sperren` | 5549–5556 |
| Entsperren | `Konto entsperren` | `„«Name»“ wieder entsperren?` | `Entsperren` | 5549–5556 |
| Sperren, Erfolg | `„«Name»“ ist jetzt gesperrt.` / `… entsperrt.` | | | 5558 |
| Löschen | `Konto löschen` | `„«Name»“ endgültig vom Server löschen? Sitzungen, Bibliothek und hochgeladene Dateien werden mit entfernt.` | `Löschen` | 5564–5567 |
| Löschen, Erfolg | `Konto „«Name»“ gelöscht.` | | | 5569 |
| Passwort zurücksetzen | `Passwort zurücksetzen` | `Neues Passwort für „«Name»“ auf dem Server. Das Konto wird dabei abgemeldet.` | `Speichern` | 5576–5586 |
| Passwort zurückgesetzt | `Passwort von „«Name»“ geändert.` | | | 5593 |
| Nicht angemeldet | `Nur „MorreTv“ darf das ändern – bitte in den Einstellungen als Administrator anmelden.` | | | 3068–3073 |
| Token abgelaufen | `Die Administrator-Anmeldung ist abgelaufen – bitte neu anmelden.` | | | 5412 |
| Konto gesperrt | `Dieses Konto wurde vom Administrator gesperrt.` | | | 5419–5421 |

---

## 6. Premium

| Punkt | Regel | Beleg |
| --- | --- | --- |
| Definition | `is_premium = is_admin or user["premium"]` | 3060–3062 |
| Lokale Quelle | `accounts.json` → `premium` (beim Laden übernommen) | 550 |
| Server-Quelle | `GET /api/status?name=…&device=…` beim Start und **alle 180 s**; `premium` wird in die Sitzung übernommen und die Oberfläche neu gebaut | 5407–5434 |
| Anzeige | Seitenleiste zeigt statt der Rolle `Premium` (ACCENT) | 3211–3214 |
| Feature „Eigener Desktop“ | eigener Eintrag `DESK_ID`, gesperrt ohne Premium | 3020, 4392–4395 |
| Text bei Sperre | `„Eigener Desktop“ ist ein Premium-Feature – ein Administrator kann dein Konto unter Einstellungen → Benutzer freischalten.` | 4442–4444 |
| Seite „Eigener Desktop“ | Abzeichen `PREMIUM`; ohne Premium Abschnitt `Nur mit Premium oder Admin` mit `Premium-Features sind für Premium-Konten und Administratoren freigeschaltet.` | 4588–4600 |
| Gast-Text | `Du bist nicht angemeldet. Melde dich an – ein Administrator kann dein Konto anschließend auf Premium stellen.` | 4596–4598 |
| Konto-Text | `Das Konto „«Name»“ ist kein Premium-Konto. Ein Administrator kann es unter Einstellungen → Benutzer mit einem Klick freischalten.` | 4599–4601 |
| Notch/Widgets/Seitenleiste | eigenes Merkmal, derzeit für alle frei: `NEW_FEATURES_PREMIUM = False`, `_extras_allowed()` | 203, 6386–6388 |
| Sperre | gesperrtes Konto: Statusmeldung + `clear_session()` (Abmeldung) | 5419–5422 |

Premium wird lokal **nur** über `set_premium` (646–657) im Editor geändert
(Aufruf aus `toggle_premium`, 5317). Der Serverwert überschreibt ihn beim
nächsten Abruf.

---

## 7. Server-Aufrufe des Clients

Basis: `CLOUD_URL` (68). Alle Admin-Aufrufe über `AdminClient`
(`wallura_admin.py`:153–311), Token als `Authorization: Bearer <Token>`.

| Methode | Pfad | Body | Erwartet | Funktion | Beleg |
| --- | --- | --- | --- | --- | --- |
| POST | `/api/admin/login` | `{"name","password"}` | `{ok, token, expires, admin{name,role}}` | `login` | 239–251 |
| POST | `/api/admin/logout` | `{}` | `{ok}` | `logout` | 253–258 |
| GET | `/api/admin/me` | – | `{ok, admin{…}}` | `check` (Start/Aufwachen) | 260–274 |
| GET | `/api/admin/accounts` | – | `{accounts:[{name,device,platform,version,created,last_seen,premium,locked}]}` | `accounts` | 276–277 |
| GET | `/api/admin/users` | – | `{users:[…]}` | `users` – **im Client ungenutzt** | 279–280 |
| GET | `/api/status?name=&device=` | – | `{name,role,premium,locked,updated}` | `status`, **ohne Token** | 282–285 |
| POST | `/api/admin/premium` | `{"name","premium":bool}` | `{ok,name,premium}` | `set_premium` | 288–289 |
| POST | `/api/admin/lock` | `{"name","locked":bool}` | `{ok,name,locked}` | `set_locked` | 291–292 |
| POST | `/api/admin/delete` | `{"name"}` | `{ok,name}` | `delete_account` | 294–295 |
| POST | `/api/admin/password` | `{"name","password"}` | `{ok,name}` | `reset_password` | 297–299 |
| POST | `/api/admin/devices/remove` | `{"name","device"}` | `{ok}` | `remove_device` – **im Client ungenutzt** | 301–303 |
| POST | `/api/admin/tokens/revoke` | `{"sessions":bool}` | `{ok,…}` | `revoke_tokens` | 305–306 |
| POST | `/api/admin/password/self` | `{"old","new"}` | `{ok}` | `change_password` | 308–310 |
| POST | `/api/register` | `{"name","device","platform":"Windows","version"}` | `{ok}` | Gerät melden, **ohne Token, Fehler still** | 830–839 |

Zeitlimits: 20 s je Admin-Anfrage (`timeout=20`, 199), 10 s für
`/api/register` (`_cloud_json`-Standard, 822). `login` prüft **vor** dem Aufruf
lokal `is_admin_name` (240–241) – ein anderer Name wird nie gesendet.

`_request` (199–237): baut JSON, setzt `Content-Type`, hängt den Bearer-Token an,
wertet `HTTPError` aus und wirft `AdminError` mit deutschem Text und
`status`. Bei `401` mit `auth=True` wird das Token verworfen (226–228).

---

## 8. Token-Speicherung (DPAPI)

| Punkt | Verhalten | Beleg |
| --- | --- | --- |
| Schlüssel | `admin_token` in `config.json` | `wallura_admin.py`:31, `wallura.py`:279 |
| Format | `dpapi:<base64>` | 32, 66–77 |
| Verschlüsselung | `win32crypt.CryptProtectData(token, "Wallura Admin-Token", None, None, None, 0)` | 70–75 |
| Entschlüsselung | `win32crypt.CryptUnprotectData(raw, None, None, None, 0)[1]` | 84–89 |
| Ohne DPAPI | Token bleibt **nur im Speicher**, `admin_token` wird aus der Config entfernt, Log: `DPAPI nicht verfügbar – Admin-Token bleibt nur im Speicher.` | 172–179 |
| Abmelden | `logout` ruft Server, `forget()` löscht lokal | 253–258, 186–188 |
| 401 | Token wird verworfen (`discard`) | 226–228, 260–274 |
| Laufzeit | Server gibt `expires` (30 Tage) zurück; Client speichert nur das Token | 249–251 |
| Übertragung | nur HTTPS mit Zertifikatsprüfung, kein `allow_unverified` für Token-Anfragen | `wallura.py`:770–826 |

`AdminClient` ist ein Singleton je Prozess (`_ADMIN_CLIENT`, 846–857); `cfg` ist
die laufende Config des Fensters, `save` schreibt sie über `save_config`.

---

## 9. Fehlertexte (wörtlich, `wallura_admin.py`:133–151)

| Fall | Text |
| --- | --- |
| 401 mit Token | `Die Administrator-Anmeldung ist abgelaufen. Bitte erneut als „MorreTv“ anmelden.` |
| 401 ohne Token | `Name oder Passwort ist falsch.` |
| 403 `reserved_name` | `Dieser Name ist reserviert.` |
| 429 mit `retry_after` | `Zu viele Fehlversuche. Bitte in etwa «N» Minuten erneut versuchen.` |
| 429 ohne | `Zu viele Fehlversuche. Bitte später erneut versuchen.` |
| 503 | `Der Server hat noch kein Administrator-Passwort. Auf dem Server muss ADMIN_PASSWORD_HASH gesetzt und neu deployt werden.` |
| sonstiger Fehlercode | `Der Server hat die Anfrage abgelehnt («code»).` |
| sonstiger Status | `Der Server hat die Anfrage abgelehnt (HTTP «status»).` |
| kein Server eingestellt | `Für die Konten-Übersicht ist kein Server eingestellt.` |
| kein Token | `Nicht als Administrator angemeldet.` |
| Netzwerk/Ausnahme | `Server nicht erreichbar («Ausnahme»).` |
| falscher Name bei `login` | `Nur „MorreTv“ ist Administrator.` |
| kein Token in Antwort | `Der Server hat kein Token geliefert.` |

---

## 10. Namensnormalisierung und reservierte Namen

| Punkt | Regel | Beleg |
| --- | --- | --- |
| Normalform | NFKC → `casefold()` → alle Whitespace, `.`, `_`, `-` entfernt | `wallura_admin.py`:40–46 |
| Reserviert | `MorreTv`, `admin`, `administrator`, `root`, `system`, `wallura`, `support` | 37 |
| Admin-Name | `name_key(name) == name_key("MorreTv")` → `morretv` | 53–54 |
| Wirkung lokal | `create_account` lehnt alle reservierten Namen ab | `wallura.py`:582–585 |
| Wirkung Server | `reportAccount` und `register` lehnen sie mit `403 reserved_name` ab (Ausnahme: `MorreTv` selbst bei `/api/register`) | `cloud/worker.js`: `isReservedName`, `reportAccount` |
| Leerer Name | `is_reserved("")` ist `False` (leere Normalform wird nicht als reserviert gewertet) | 49–50 |

---

## 11. Diagnose: Warum die Admin-Oberfläche in 2.3.0 nicht erscheint

### 11.1 Die Bedingung

```python
# wallura.py 3053-3057
@property
def is_admin(self):
    """Administrator ist nur MorreTv – und nur mit gültiger Server-Anmeldung."""
    admin = getattr(self, "_admin", None)
    return (admin_mod.is_admin_name(self.user.get("name", ""))
            and bool(admin is not None and admin.has_token))
```

`is_admin` verlangt **beides**: einen gültigen Server-Token **und** dass der
Name des **lokal angemeldeten Kontos** `MorreTv` ist (`self.user["name"]`).

`self.user` stammt ausschließlich aus `accounts.json`:
`load_session` (696–711), `LoginDialog` (2340–2362), `App.login` (5185–5187).

### 11.2 Warum dieser Name nie eintreten kann

1. `create_account` (575–598) prüft in Zeile 582 `admin_mod.is_reserved(name)`
   und lehnt mit `403`-ähnlicher Meldung ab (582–585).
2. `is_reserved` (49–51) enthält `"MorreTv"` in `RESERVED_NAMES` (37) und
   normalisiert auf `morretv` (40–46).
3. Damit lassen sich `MorreTv`, `Morre.Tv`, `morre_tv`, `MORRETV` **nicht** als
   lokales Konto anlegen – weder über „Neues Konto“ (5264–5279) noch über den
   Einrichtungsdialog (2337–2341). Der dortige `role = "admin"`-Zweig ist toter
   Code, weil `create_account` vorher abbricht.
4. `load_accounts` setzt zusätzlich jede Rolle auf `"user"` (547–549),
   `_migrate_admin` schreibt das in die Datei zurück (2975–2989).

### 11.3 Folge für den Ablauf „Admin anmelden“

1. Der Nutzer öffnet Einstellungen → Konto → `Administrator` → `Anmelden`
   (3353–3361) und gibt `MorreTv` + Server-Passwort ein (5442–5449).
2. `POST /api/admin/login` gelingt, `AdminClient.login` speichert das Token
   DPAPI-verschlüsselt (239–251), `_admin_logged_in` setzt
   `self.user["role"] = "admin"` **nur im Arbeitsspeicher** und baut die
   Oberfläche neu (5460–5466).
3. `is_admin` bleibt trotzdem `False`, weil der lokale Kontoname nicht
   `MorreTv` ist (3053–3057). `self.user["role"]` wird von `is_admin`
   **nicht** ausgewertet – die Zuweisung ist wirkungslos.
4. Deshalb wird der gesamte Abschnitt `Konten auf allen PCs` gar nicht erst
   gebaut (`if self.is_admin:`, 3585), `refresh_cloud` kehrt sofort zurück
   (5386–5388), und jede Aktion scheitert an `_require_admin` (3068–3073) mit
   `Nur „MorreTv“ darf das ändern – bitte in den Einstellungen als
   Administrator anmelden.`
5. Der Nutzer sieht: „Als Administrator angemeldet.“ (5465), aber keine
   Konten-Übersicht und keine Admin-Knöpfe.

### 11.4 Der einzige (unbeabsichtigte) Weg, auf dem es heute funktioniert

Existiert in `accounts.json` noch ein Konto, dessen `name` exakt `MorreTv`
lautet (aus einer älteren Version, vor Einführung der Reservierung – `load_accounts`
filtert Namen nicht, 532–556), und meldet sich der Nutzer lokal mit diesem
Konto an, dann ist `is_admin` mit gültigem Token `True`. Das ist genau
umgekehrt zur Absicht: Die Admin-Fähigkeit hängt dann an einer **lokalen Datei**,
die der Nutzer bearbeiten kann – laut Entwurf darf die Rolle nie aus einer
lokalen Datei kommen (Kommentar 547–548).

### 11.5 Server ist nicht die Ursache

Gegen den echten Server geprüft (read-only, 3. Dezember 2026):

| Anfrage | Antwort |
| --- | --- |
| `GET /api/health` | `200 {"ok":true,"service":"wallura-accounts","storage":"r2"}` |
| `POST /api/admin/login` mit falschem Passwort | `401 {"error":"bad_credentials"}` → Endpunkt vorhanden, `ADMIN_PASSWORD_HASH` gesetzt (kein `503 admin_not_configured`) |
| `POST /api/claim` | `404 {"error":"not_found"}` → alter Claim-Weg ist entfernt |
| `GET /api/status?name=Mauro` | `200 {"role":"user","premium":false,"locked":false}` |

Der Fehler liegt damit ausschließlich im Client (`is_admin`, 3053–3057).

### 11.6 Weitere Befunde ohne Bezug zur Ursache

| Befund | Beleg |
| --- | --- |
| `_refresh_admin_state` verschluckt jede Ausnahme (`except Exception: pass`) – Premium-/Sperr-Abgleich scheitert still | 5428–5432 |
| `refresh_cloud` zeigt Serverfehler an (`_cloud_status`), aber nur wenn `is_admin` – sonst stiller Abbruch | 5386–5397 |
| Lokale Anmeldung hat keine Fehlversuchsbremse; nur der Admin-Login ist serverseitig gebremst | 600–604 vs. `cloud/worker.js` `throttle` |
| Client erzwingt 10 Zeichen für das Admin-Passwort, der Server nur 8 (`ADMIN_PASSWORD_MIN`) | 5530–5532 vs. `cloud/worker.js`:32 |
| `AdminClient.users()` und `remove_device()` werden nirgends aufgerufen | `wallura_admin.py`:279, 301 |
| `/api/register` ist unauthentifiziert: beliebige Namen landen in der Liste, die der Admin sieht | 830–839 |
| Gastmodus hat vollen Funktionsumfang außer Benutzerverwaltung, Adminbereichen und „Eigener Desktop“ | 2854–2855, 3020, 3585 |
