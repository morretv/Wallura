# Inventur 2.3.0 – Einstellungen und Config

Stand: Tag `v2.3.0`, Branch `rust`. Alle Angaben aus dem Code, keine Bewertung.
Dateien: `wallura.py` (Hauptprogramm), `wallura_theme.py` (Farben des Glas-Materials).

- `DEFAULTS`: `wallura.py:252-320`
- `_write_json`: `wallura.py:337-345`
- `load_config`: `wallura.py:371-504`
- `save_config`: `wallura.py:506-511`
- Einstellungsseite: `wallura.py:3326-3664`
- Player-Leiste unten: `wallura.py:3666-3712`

## 1. Alle Config-Schlüssel

Speicherort: `%APPDATA%\Wallura\config.json` (`DATA_DIR`/`CONFIG_FILE`, `wallura.py:72-73`, `106`).
Datei wird als UTF-8-JSON mit Einrückung 2 geschrieben (`ensure_ascii=False`).

### 1.1 Oberste Ebene

| Schlüssel | Typ | Default | Bedeutung | Zeile |
| --- | --- | --- | --- | --- |
| `items` | Liste von Objekten | `[]` | Bibliothekseinträge (siehe 1.3) | 253 |
| `current` | String/`null` | `None` | Alt (vor 1.1): ein Wallpaper für alle; wird zu `assign` migriert | 254 |
| `assign` | Objekt `str -> str` | `{}` | Monitor-Index als Text -> Wallpaper-ID | 255 |
| `volume` | Zahl 0–100 | `0` | Lautstärke (0 = stumm, Audiospur aus) | 256 |
| `fit` | String | `"cover"` | `cover`, `contain`, `stretch` | 257 |
| `monitor` | String | `"all"` | Zielfilter der Bibliothek: `"all"` oder Monitor-Index als Text | 258 |
| `quality` | String | `"1080"` | Höchste Stream-/Download-Qualität in p | 259 |
| `fps_limit` | Zahl | `30` | 0 (Original), 60, 30, 24 | 260 |
| `rotate_min` | Zahl | `0` | Automatischer Wechsel in Minuten, 0 = aus | 261 |
| `sort` | String | `"new"` | `new`, `az`, `plays`, `fav` | 262 |
| `fav_playlist` | Bool | `False` | Automatischer Wechsel nur mit Favoriten (nur Config, kein Bedienelement) | 263 |
| `quiet_hours` | Bool | `False` | Ruhezeiten 22–7 Uhr: kein automatischer Wechsel | 264 |
| `pause_battery` | Bool | `False` | Im Akkubetrieb pausieren | 265 |
| `random_start` | Bool | `False` | Beim Start zufälliges Wallpaper | 266 |
| `notify_rotate` | Bool | `True` | Tray-Hinweis beim automatischen Wechsel | 267 |
| `speed` | Zahl | `1.0` | 0.5, 0.75, 1.0, 1.25, 1.5, 2.0 | 268 |
| `flip` | Bool | `False` | Bild horizontal spiegeln | 269 |
| `rotate180` | Bool | `False` | Bild um 180° drehen | 270 |
| `brightness` | Zahl | `100` | 100, 85, 70, 50 (Prozent) | 271 |
| `grayscale` | Bool | `False` | Schwarzweiß | 272 |
| `night_id` | String | `""` | Wallpaper-ID für 20–7 Uhr, leer = aus | 273 |
| `last_kind` | String | `"Alle"` | Zuletzt gewählter Bibliotheksfilter | 274 |
| `pause_fullscreen` | Bool | `True` | Pause bei Vollbild/verdecktem Desktop/sperrem Windows | 275 |
| `autostart` | Bool | `False` | Mit Windows starten (Anzeige kommt aus der Registry, `is_autostart()`) | 276 |
| `auto_update` | Bool | `True` | Beim Start und alle 6 Stunden nach Updates suchen und laden | 277 |
| `update_repo` | String | `""` | Überschreibt `GITHUB_REPO` (`wallura.py:4914`) | 278 |
| `admin_token` | String | `""` | Administrator-Token, DPAPI-verschlüsselt (`dpapi:…`) | 279 |
| `appearance` | String | `"Glas"` | `Glas` oder `Einfach` (nur Config, kein Bedienelement) | 280 |
| `icon` | String | `"Blau"` | Farbe des App-Symbols, siehe `ICON_STYLES` | 281 |
| `bar` | Objekt | siehe 1.2 | Eigene Taskleiste | 282-293 |
| `notch` | Objekt | siehe 1.2 | Insel oben in der Mitte | 294-298 |
| `widgets` | Objekt | siehe 1.2 | Anzeigen auf dem Wallpaper (mpv-ASS-Overlay) | 299-307 |
| `look` | String | `"Standard"` | Zuletzt angewendeter Look aus `LOOKS` | 308 |
| `desk` | Objekt | siehe 1.2 | Premium: eigener Desktop mit Uhr/Datum/Text | 309-319 |

### 1.2 Verschachtelte Schlüssel

| Schlüssel | Typ | Default | Bedeutung | Zeile |
| --- | --- | --- | --- | --- |
| `bar.on` | Bool | `False` | Taskleiste an | 283 |
| `bar.style` | String | `"Blase"` | `Blase`, `Leiste`, `Kreis` | 284 |
| `bar.side` | String | `"Aus"` | `Aus`, `Links`, `Rechts` | 285 |
| `bar.apps` | Bool | `True` | Symbole offener Programme | 286 |
| `bar.media` | Bool | `True` | Mini-Player mit Cover/Titel/Pause | 287 |
| `bar.status` | Bool | `True` | Netzwerk, Lautstärke, Glocke | 288 |
| `bar.taskbar` | Bool | `True` | Windows-Taskleiste ausblenden, solange die Leiste läuft | 289 |
| `bar.monitor` | Zahl | `0` | Monitor der Leiste (0-basiert) | 290 |
| `bar.x` | Zahl/`null` | `None` | Gemerkte X-Position, `None` = unten mittig | 291 |
| `bar.y` | Zahl/`null` | `None` | Gemerkte Y-Position | 292 |
| `notch.on` | Bool | `False` | Insel an | 295 |
| `notch.monitor` | Zahl | `0` | Monitor der Insel (0-basiert) | 296 |
| `notch.glass` | Bool | `True` | Halbtransparente Glas-Optik (nur Config, kein Bedienelement) | 297 |
| `widgets.music` | Bool | `False` | Music-Widget | 300 |
| `widgets.battery` | Bool | `False` | Battery-Widget | 301 |
| `widgets.ping` | Bool | `False` | Ping-Widget | 302 |
| `widgets.clock_style` | String | `"Gestapelt"` | Wert aus `DAY_CLOCK_STYLES` (`wallura_media.py`) | 303 |
| `widgets.monitors` | Liste von Zahlen | `[]` | Leer = alle Monitore | 304 |
| `widgets.ping_host` | String | `"1.1.1.1:443"` | Ping-Ziel, max. 120 Zeichen | 305 |
| `widgets.clock_24h` | Bool | `True` | 24-Stunden-Format, `False` = 12 h mit AM/PM | 306 |
| `desk.bg` | String | `""` | Eigener Hintergrund (Bild/Video), leer = Thema | 310 |
| `desk.theme` | String | `"Anime-Dämmerung"` | Wert aus `DESK_THEMES` | 311 |
| `desk.clock` | Bool | `True` | Uhr anzeigen | 312 |
| `desk.date` | Bool | `True` | Datum anzeigen | 313 |
| `desk.text` | String | `""` | Freitext, auf 80 Zeichen gekürzt, Mehrfach-Leerzeichen zusammengefasst | 314 |
| `desk.pos` | String | `"Unten links"` | Wert aus `DESK_POS` | 315 |
| `desk.color` | String | `"Weiß"` | Wert aus `DESK_COLORS` | 316 |
| `desk.font` | String | `"Segoe UI"` | Wert aus `DESK_FONTS` | 317 |
| `desk.size` | Zahl | `72` | 32–140 | 318 |

### 1.3 Bibliothekseintrag (`items[]`)

Bereinigt durch `_clean_item` (`wallura.py:355-369`), Pflichtfelder `id` (String) und `src` (String).
Weitere Felder bleiben erhalten (`clean = dict(item)`).

| Feld | Typ | Bedeutung |
| --- | --- | --- |
| `id` | String | Eindeutige ID; `"desk"` ist der Premium-Desktop (`DESK_ID`, Zeile 149) |
| `src` | String | Dateipfad oder URL |
| `kind` | String | `local`, `youtube`, `web`; fehlt/ungültig -> aus `src` erraten (`detect_kind`) |
| `title` | String | Anzeigename; leer -> `src` |
| `plays` | Zahl | Zähler „×“ auf der Vorschau |
| `fav` | Bool | Favorit |
| übrige | beliebig | z. B. Zeitstempel des Hinzufügens; werden unverändert mitgeschrieben |

## 2. Fest verdrahtete Auswahlwerte (Beschriftung -> Wert)

| Konstante | Inhalt | Zeile |
| --- | --- | --- |
| `FIT_MAP` | `Füllen (zuschneiden)`->`cover`, `Einpassen (Balken)`->`contain`, `Strecken`->`stretch` | 144 |
| `QUALITIES` | `720`, `1080`, `1440`, `2160` | 145 |
| `FPS_MAP` | `Original`->0, `60 FPS`->60, `30 FPS`->30, `24 FPS (sparsam)`->24 | 146 |
| `ROTATE_MAP` | `Aus`->0, `Alle 5 Minuten`->5, `Alle 15 Minuten`->15, `Alle 30 Minuten`->30, `Jede Stunde`->60, `Alle 3 Stunden`->180 | 216-218 |
| `SORTS` | `Zuletzt hinzugefügt`->`new`, `Titel A–Z`->`az`, `Meistgesehen`->`plays`, `Favoriten zuerst`->`fav` | 220-221 |
| `SPEED_MAP` | `0,5×`->0.5, `0,75×`->0.75, `Normal`->1.0, `1,25×`->1.25, `1,5×`->1.5, `2×`->2.0 | 222-223 |
| `BRIGHT_MAP` | `100 %`->100, `85 %`->85, `70 %`->70, `50 %`->50 | 224 |
| `ICON_STYLES` | `Blau`, `Neon`, `Violett`, `Gold`, `Mint`, `Anthrazit` (je Akzent- und Textfarbe) | 188-195 |
| `BAR_STYLES` | `Blase`, `Leiste`, `Kreis` | 197 |
| `BAR_SIDES` | `Aus`, `Links`, `Rechts` | 198 |
| `KIND_FILTER` | `Alle`->None, `★ Favoriten`->`fav`, `Lokal`->`local`, `YouTube`->`youtube`, `Web`->`web` | 250 |
| `LOOKS` | `Standard`, `Mitternacht`, `Neon`, `Ruhig` (je Icon, Bar, Notch, Widgets, Desk, `clock_24h`) | 205-241 |
| `DESK_THEMES` | `Anime-Dämmerung`, `Neon-Auto`, `Bergmorgen`, `Neon-Wellen` | 150-151 |
| `DESK_POS` | `Unten links`, `Unten rechts`, `Unten mitte`, `Oben links`, `Oben rechts` | 152-153 |
| `DESK_COLORS` | `Weiß`, `Anthrazit`, `Akzent`, `Gold`, `Mint`, `Rosé` | 154-155 |
| `DESK_FONTS` | 28 Schriftarten (Segoe UI … Gabriola), je Datei normal/fett und Anzeigename | 158-186 |

`NEW_FEATURES_PREMIUM = False` (Zeile 202): Notch/Widgets/Side-Taskbar sind damit für alle frei;
bei `True` nur für Premium/Admin (`_extras_allowed`, Zeile 6386-6389).

## 3. Einstellungsseite – Reihenfolge der Bedienelemente

Seitenleiste (`wallura.py:3162-3260`): Logo + „Wallura“ / „LIVE-WALLPAPER-ENGINE“,
Überschrift „MENÜ“, Navigation `Bibliothek`, `Eigener Desktop`, `Einstellungen`,
Kontokarte (`GASTMODUS`/`ANGEMELDET`, Name, Rolle bzw. `Premium`, Knopf `Anmelden`/`Abmelden`),
Fußzeile `© 2026 MorreTv. Open Source (MIT)` und `Version 2.3.0`,
Monitor-Karte (`MONITORE`, Vorschau, „Monitor anklicken, dann ein Wallpaper wählen.“, Knopf `Alle Monitore gleich`).

Seite `Einstellungen`: Titel „Einstellungen“, Untertitel
„Alles, was Wallura auf diesem PC tut – ohne Umwege.“ (3326-3335).
Abschnitte in dieser Reihenfolge:

| # | Abschnitt (Beschreibung) | Zeile | Element | Beschriftung | Typ | Schlüssel |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | Konto – „Anmeldung, Rolle und Passwort auf diesem PC.“ | 3336 | Zeile | „Nicht angemeldet“ + Erklärtext | Text + Knopf `Anmelden` | – (nur Gastmodus) |
| 2 | Konto | 3343 | Zeile | „{Name}  ·  {Rolle}“ | Text + Knopf `Abmelden` | – |
| 3 | Konto | 3351 | Zeile | „Passwort ändern“ / „Für das eigene Konto (aktuelles Passwort nötig).“ | Knopf `Ändern` | – |
| 4 | Konto | 3353 | Zeile | „Administrator“ / „Adminfunktionen gibt es nur mit der Server-Anmeldung als „MorreTv“ – auf jedem PC, jederzeit.“ | Knopf `Anmelden` bzw. `Abmelden` | `admin_token` |
| 5 | Konto | 3362/3366 | Hinweis | frühere Admin-Rolle entfernt / „System, Tools und Updates sind ohne Konto nutzbar …“ | Label | – |
| 6 | Wiedergabe – „Anpassung, Tempo, Effekte und Tag/Nacht.“ | 3373 | Zeile | „Anpassung“ / „Wie das Video auf den Monitor gelegt wird.“ | Auswahl `FIT_MAP` | `fit` |
| 7 | Wiedergabe | 3378 | Zeile | „Max. FPS“ / Hinweis auf 24 FPS | Auswahl `FPS_MAP` | `fps_limit` |
| 8 | Wiedergabe | 3383 | Zeile | „Automatisch wechseln“ / „… mit Favoriten als Playlist.“ | Auswahl `ROTATE_MAP` | `rotate_min` |
| 9 | Wiedergabe | 3389 | Zeile | „Geschwindigkeit“ | Auswahl `SPEED_MAP` | `speed` |
| 10 | Wiedergabe | 3394 | Zeile | „Helligkeit“ | Auswahl `BRIGHT_MAP` | `brightness` |
| 11 | Wiedergabe | 3399 | Schalter | „Bild spiegeln“ | Switch | `flip` |
| 12 | Wiedergabe | 3401 | Schalter | „Bild um 180° drehen“ | Switch | `rotate180` |
| 13 | Wiedergabe | 3403 | Schalter | „Schwarzweiß“ | Switch | `grayscale` |
| 14 | Wiedergabe | 3405 | Zeile | „Tag/Nacht-Wallpaper“ / „Zwischen 20 und 7 Uhr …“ | Auswahl: `Aus` + erste 60 Titel (je 28 Zeichen) | `night_id` |
| 15 | Wiedergabe | 3424 | Zeile | „Max. Qualität (Streams, p)“ | Auswahl `QUALITIES` | `quality` |
| 16 | Darstellung – „App-Symbol und deine eigene Taskleiste.“ | 3431 | Zeile | „App-Symbol“ | Auswahl `ICON_STYLES` | `icon` |
| 17 | Darstellung | 3437 | Schalter | „Schwebende Taskleiste“ / „Kleine Leiste über allen Fenstern … Mit der Maus verschiebbar.“ | Switch | `bar.on` |
| 18 | Darstellung | 3441 | Zeile | „Form der Taskleiste“ | Auswahl `BAR_STYLES` | `bar.style` |
| 19 | Darstellung | 3445 | Schalter | „Programm-Symbole anzeigen“ | Switch | `bar.apps` |
| 20 | Darstellung | 3449 | Schalter | „Windows-Taskleiste ersetzen“ | Switch | `bar.taskbar` |
| 21 | Desktop-Extras – „Notch, Seiten-Taskleiste und Widgets auf dem Wallpaper – alles einzeln und pro Monitor schaltbar.“ | 3461 | Schalter | „Island-Taskbar (Notch)“ | Switch | `notch.on` |
| 22 | Desktop-Extras | 3467 | Zeile | „Notch-Monitor“ | Auswahl `Monitor 1…n` | `notch.monitor` |
| 23 | Desktop-Extras | 3473 | Zeile | „Side-Taskbar“ | Auswahl `BAR_SIDES` | `bar.side` |
| 24 | Desktop-Extras | 3480 | Schalter | „Mini-Player in der Taskleiste“ | Switch | `bar.media` |
| 25 | Desktop-Extras | 3484 | Schalter | „Netzwerk, Lautstärke, Mitteilungen“ | Switch | `bar.status` |
| 26 | Desktop-Extras | 3488 | Zeile | „Monitor für die Leiste“ | Auswahl `Monitor 1…n` | `bar.monitor` |
| 27 | Desktop-Extras | 3495 | Schalter | „Music-Widget“ | Switch | `widgets.music` |
| 28 | Desktop-Extras | 3498 | Schalter | „Battery-Widget“ | Switch | `widgets.battery` |
| 29 | Desktop-Extras | 3501 | Schalter | „Ping-Widget“ | Switch | `widgets.ping` |
| 30 | Desktop-Extras | 3504 | Zeile | „Ping-Ziel“ / „Host oder Host:Port – Standard 1.1.1.1:443.“ | Eingabe (Return/FocusOut) | `widgets.ping_host` |
| 31 | Desktop-Extras | 3511 | Zeile | „Widgets auf“ / „Ein Monitor oder alle – pro Monitor schaltbar.“ | Auswahl `Alle Monitore`/`Monitor n` | `widgets.monitors` |
| 32 | Desktop-Extras | 3518 | Zeile | „Day-Clock-Stil“ | Auswahl `DAY_CLOCK_STYLES` | `widgets.clock_style` |
| 33 | Desktop-Extras | 3523 | Schalter | „24-Stunden-Format“ / „Aus = 12-Stunden-Format mit AM/PM.“ | Switch | `widgets.clock_24h` |
| 34 | Desktop-Extras | 3525 | Zeile | „Pick a look“ | Auswahl `LOOKS` | `look` (+ Icon/Bar/Notch/Widgets/Desk) |
| 35 | Desktop-Extras | 3531 | Zeile | „Share my setup“ / „Exportiert nur die Darstellung als JSON – keine Konten, Tokens oder Pfade.“ | Knöpfe `Exportieren`, `Laden` | – (Datei) |
| 36 | Desktop-Extras | 3541 | Zeile | „New wallpaper“ / „Springt in die Bibliothek …“ | Knopf `Zur Bibliothek` | – |
| 37 | Desktop-Extras | 3544 | Hinweis | „Notch und Widgets sind Premium-Features …“ | Label (nur wenn `_extras_allowed()` falsch) | – |
| 38 | System – „Start, Ruhezeiten und Verhalten im Hintergrund.“ | 3551 | Schalter | „Pause, wenn der Desktop verdeckt ist“ | Switch | `pause_fullscreen` |
| 39 | System | 3555 | Schalter | „Mit Windows starten“ | Switch (Anzeige `is_autostart()`) | `autostart` + Registry |
| 40 | System | 3558 | Schalter | „Ruhezeiten (22–7 Uhr)“ | Switch | `quiet_hours` |
| 41 | System | 3561 | Schalter | „Im Akkubetrieb pausieren“ | Switch | `pause_battery` |
| 42 | System | 3564 | Schalter | „Zufällig beim Start“ | Switch | `random_start` |
| 43 | System | 3567 | Schalter | „Hinweis beim Wechsel“ | Switch | `notify_rotate` |
| 44 | Tools & Updates – „Player, Downloader und Aktualisierung.“ | 3572 | Zeile | „Tools“ / „mpv (Player) und yt-dlp (Downloads)“ | Knopf `Installieren / aktualisieren` | – |
| 45 | Tools & Updates | 3577 | Zeile | „Wallura 2.3.0“ / „Sucht bei GitHub nach einer neuen Version.“ | Knopf `Nach Updates suchen` | – |
| 46 | Tools & Updates | 3580 | Schalter | „Updates automatisch laden“ / „Prüft beim Start und alle 6 Stunden …“ | Switch | `auto_update` |
| 47 | Benutzer (nur Admin) – „Konten auf diesem PC – nur für Administratoren.“ | 3585 | Zeile | „Konten“ / „Wer sich anmelden darf und wer Adminrechte hat (nur Administratoren).“ | Knopf `Neues Konto` + Kontenliste | `accounts.json` |
| 48 | Konten auf allen PCs (nur Admin) | 3599 | Zeile | „Konten-Übersicht“ | Knöpfe `Aktualisieren`, `Als Administrator anmelden`/`Abmelden` | `admin_token` |
| 49 | Konten auf allen PCs | 3609 | Knöpfe | `Admin-Passwort ändern`, `Alle Tokens widerrufen` (nur mit Token) | Buttons | – |
| 50 | Konten auf allen PCs | 3614 | Status/Liste | Freitext-Status + Serverliste | Label + Zeilen | Server |
| 51 | Bibliothek – „Sortierung, Statistik und Aufräumen.“ | 3626 | Zeile | „Sortierung“ | Auswahl `SORTS` | `sort` |
| 52 | Bibliothek | 3631 | Zeile | „Statistik“ | Label (wird von `_update_stats` gefüllt) | – |
| 53 | Bibliothek | 3633 | Zeile | „Sichern & Teilen“ | Knöpfe `Exportieren`, `Importieren` | – (Datei) |
| 54 | Bibliothek | 3643 | Zeile | „Aufräumen“ | Knöpfe `Duplikate`, `Favoriten löschen`, `Vorschauen` | `items` |
| 55 | Bibliothek | 3653 | Zeile | „Screenshot“ / „Speichert das laufende Wallpaper als PNG im Datenordner.“ | Knopf `Aufnehmen` | – |
| 56 | Daten – „Speicherort von Einstellungen, Downloads und Vorschaubildern.“ | 3657 | Zeile | „Datenordner“ + `%APPDATA%\Wallura` | Knopf `Ordner öffnen` | – |

### Seiten außerhalb der Einstellungen, die Config schreiben

- **Bibliothek** (`3236-3324`): Suchfeld „Suchen …“, Filter `KIND_FILTER` -> `last_kind` (3951),
  Sortierung -> `sort`, Knöpfe `＋ Link`, `＋ Datei`, `★  Zufall`, `🎲  Zufällig`,
  Abschnitt „Keine Treffer“ mit `Filter zurücksetzen`.
- **Player-Leiste unten** (`3666-3712`): „JETZT LÄUFT“, Statuszeile, Fortschrittsbalken,
  Knöpfe `Pause`/`Fortsetzen`, `Nächstes`, `■  Alle stoppen`, Regler „Lautstärke“ 0–100 -> `volume`
  (Speichern 400 ms nach der letzten Änderung, `on_volume`/`_save_volume`, `5025-5037`).
- **Eigener Desktop** (`wallura.py:4448` ff.): eigener Aufbau, schreibt `desk.*` und `assign["desk"]`.

### Nur in der Config, ohne Bedienelement

`items`, `current`, `assign`, `monitor`, `fav_playlist`, `update_repo`, `appearance`,
`bar.x`, `bar.y`, `notch.glass`, `desk.bg`, `desk.text` (Text nur über „Eigener Desktop“),
`widgets.monitors` (nur als Einzelauswahl „Widgets auf“).

## 4. Migrationen und Reparaturen beim Laden

| Was | Verhalten | Zeile |
| --- | --- | --- |
| Ordnerumzug | Existiert `%APPDATA%\LiveWall` und noch kein `%APPDATA%\Wallura`, wird der Ordner beim Start verschoben (`shutil.move`), Fehler still | 74-79 |
| Pfade in `items[].src` | Zeigen sie auf den alten `LiveWall`-Ordner, werden sie auf `Wallura` umgeschrieben, sofern der neue Ordner existiert | 382-388 |
| `current` -> `assign` | `_migrate_config`: fehlt `assign` und ist `current` gesetzt, wird `assign` für den gewählten bzw. alle Monitore gefüllt; danach `current = None`; `monitor` von Nicht-Index auf `"all"`; speichert immer | 2999-3011 |
| Admin-Altlasten | `_migrate_admin`: alle Rollen in `accounts.json` auf `user`, `cloud_token` aus der Config entfernt, einmaliger Hinweistext | 2975-2997 |
| `items` | Nur Einträge mit String-`id` und nicht-leerem String-`src`; `kind`/`title` werden ergänzt | 371-381 |
| `assign` | Nur Schlüssel, die Ziffern sind, und String-Werte | 389-391 |
| `fit` | Ungültig -> `cover` | 392-393 |
| `volume` | Ganzzahl, auf 0–100 begrenzt | 394-397 |
| `quality` | Nicht in `QUALITIES` -> `1080` | 398-400 |
| `fps_limit` | Ganzzahl, nicht in `FPS_MAP.values()` -> `30` | 401-406 |
| `rotate_min` | Ganzzahl, nicht in `ROTATE_MAP.values()` -> `0` | 407-411 |
| `monitor` | `str(...)` oder `"all"` | 412 |
| `update_repo` | Nicht-String -> `""` | 413 |
| `pause_fullscreen`, `autostart`, `auto_update` | über `_as_bool` normalisiert | 414-415 |
| `sort` | Nicht in `SORTS.values()` -> `new` | 416 |
| `speed` | Float, nicht in `SPEED_MAP.values()` -> `1.0` | 417-422 |
| `brightness` | Ganzzahl, nicht in `BRIGHT_MAP.values()` -> `100` | 423-428 |
| `desk` | Neu aufgebaut, `size` auf 32–140 begrenzt, `text` auf 80 Zeichen normalisiert | 429-443 |
| `icon` | Nicht in `ICON_STYLES` -> `Blau` | 444 |
| `bar` | Neu aufgebaut, `monitor >= 0`, `x`/`y` nur Ganzzahl oder `None` | 445-459 |
| `notch` | Neu aufgebaut, `monitor >= 0` | 460-468 |
| `widgets` | Neu aufgebaut, `monitors` nur eindeutige Zahlen >= 0, `ping_host` getrimmt auf 120 Zeichen | 469-493 |
| `look` | Nicht in `LOOKS` -> `Standard` | 494 |
| `night_id` | Nicht-String -> `""` | 495 |
| `last_kind` | Nicht in `KIND_FILTER` -> `Alle` | 496 |
| `fav_playlist`, `quiet_hours`, `pause_battery`, `random_start`, `notify_rotate`, `flip`, `rotate180`, `grayscale` | über `_as_bool` normalisiert | 497-501 |

`_as_bool` (Zeile 350-357): `True`/`False` direkt, Zahlen über `bool()`,
Strings `"1"`, `"true"`, `"yes"`, `"on"`, `"ja"` (getrimmt, kleingeschrieben) -> `True`, sonst Default.

## 5. Was beim Speichern passiert

1. `save_config(cfg)` (`506-511`) ruft `_write_json(CONFIG_FILE, cfg)` und gibt `True`/`False` zurück;
   jeder Fehler wird verschluckt (`except Exception: return False`). Aufrufer prüfen den Rückgabewert
   in der Regel nicht.
2. `_write_json` (`337-345`): schreibt zuerst `config.json.tmp` mit
   `json.dumps(data, indent=2, ensure_ascii=False)`, dann `tmp.replace(path)` (atomar).
   Schutz durch `_CONFIG_LOCK` (ein `threading.Lock`, Zeile 335).
3. Geschrieben wird **immer das ganze Dict**, also auch Schlüssel, die das Programm nicht kennt.
   Beim Laden wird `cfg = dict(DEFAULTS)` mit dem Dateiinhalt überschrieben (`cfg.update(data)`,
   Zeile 373-377); unbekannte **oberste** Schlüssel bleiben dadurch erhalten.
4. **Ausnahme:** `bar`, `notch`, `widgets` und `desk` werden beim Laden aus festen Schlüssellisten
   neu aufgebaut. Unbekannte Unterschlüssel in diesen vier Objekten gehen beim nächsten Speichern verloren.
5. Reihenfolge der Schreibvorgänge: Die meisten Handler ändern genau einen Schlüssel, rufen
   `save_config` und danach die nötige Aktion (`restart_current`, `_schedule_rotate`, `_build_bar`,
   `_sync_extras`, `_apply_taskbar`, `_apply_icon`, `_rebuild_ui`). Beim Lautstärkeregler wird
   erst 400 ms nach der letzten Bewegung geschrieben.

## 6. Offene Unsicherheiten

- `wallura_media.DAY_CLOCK_STYLES` wurde nicht geöffnet; die erlaubten Werte für
  `widgets.clock_style` stehen dort (Default `Gestapelt`).
- `_desk_cfg` (`4448`) und der Aufbau der Seite „Eigener Desktop“ wurden nur angeschnitten;
  `desk.*`-Bedienelemente sind nicht Teil dieser Teilinventur.
- `data`-Abschnitt: Der Text zeigt `DATA_DIR`; ein zweiter Pfad (Downloads) erscheint dort nicht.

Gelesen: `wallura.py` Zeilen 55-511, 2320-2345, 2860-3100, 3097-3836, 4119-4178,
4448-4470, 5018-5067, 5668-5722, 6386-6420, 6470-6709; `wallura_theme.py` vollständig.
