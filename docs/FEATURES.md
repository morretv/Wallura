# Wallura – Funktionsinventur (Python-Stand 2.3.0)

Diese Datei ist die **Abgleich-Checkliste** für den Umstieg auf C#/.NET (Wallura 3.0).
Sie beschreibt jede Funktion der Python-Fassung so, wie sie im Code steht – mit den
echten Schlüsselnamen, Vorgabewerten und Texten. Grundlage sind:

- `wallura.py` (6 790 Zeilen, `APP_VERSION = "2.3.0"`)
- `wallura_admin.py`, `wallura_layout.py`, `wallura_media.py`, `wallura_notch.py`,
  `wallura_theme.py`, `wallura_widgets.py`, `wallura_glass.py`
- `Wallura.iss`, `build_installer.bat`, `get_version.py`, `fetch_tools.py`, `README.md`
- `android/app/src/main/java/de/wallura/app/*.java`
- `cloud/worker.js` (nur für den Server-Vertrag, nicht Teil der App-Inventur)

**Legende:** `[ ]` = im C#-Port noch nicht nachgewiesen · `[x]` = im C#-Port vorhanden
und geprüft. Zu Beginn der Umstellung ist nichts abgehakt.

> **Hinweis zum Server:** Der Auftrag ging davon aus, dass `cloud/` im Repo nicht zu
> finden ist. Er **ist** vorhanden (`cloud/worker.js`, `cloud/wrangler.jsonc`,
> `cloud/manifest.json`, `cloud/README.md`) und enthält bereits die
> Admin-Umstellung aus 2.3.0. Für den C#-Client ändert sich am Server nichts.

---

## 1. Dateien: Python-Stand und geplante C#-Orte

| Python | Aufgabe | Geplanter C#-Ort |
| --- | --- | --- |
| `wallura.py` (6 790 Zeilen) | gesamte App: UI, Player, Bibliothek, Konten, Updater, Taskleiste | aufgeteilt in `src/Wallura.App/` (WPF) und `src/Wallura.Core/` |
| `wallura_layout.py` | zentrale, überlappungsfreie Platzierung | `src/Wallura.Core/Layout/OverlayLayoutService.cs` |
| `wallura_theme.py` | gerendertes Glas-Material (Pillow) | `src/Wallura.App/Theme/Theme.xaml` + `Glass/` |
| `wallura_glass.py` | Win32: Acrylic, runde Ecken, `WS_EX_NOACTIVATE`, Topmost | `src/Wallura.App/Interop/WindowEffects.cs` |
| `wallura_media.py` | SMTC, Akku, Ping, Day-Clock-Stile | `src/Wallura.App/Services/MediaService.cs`, `SystemStatusService.cs`, `ClockText.cs` |
| `wallura_notch.py` | Notch-Pille + aufgeklapptes Panel (4 Reiter) | `src/Wallura.App/Overlays/NotchWindow.xaml` |
| `wallura_widgets.py` | Widgets als mpv-ASS-Overlay | `src/Wallura.App/Overlays/WidgetOverlay.cs` |
| `wallura_admin.py` | Admin-Client (Login, Token, DPAPI) | `src/Wallura.Core/Accounts/AdminClient.cs` + `TokenStore` (DPAPI) |
| `Wallura.iss` | Inno-Setup-Skript | bleibt `Wallura.iss` (Vertrag, siehe §15) |
| `build_installer.bat` | lokaler Build | `build.ps1` / `build_installer.bat` neu für `dotnet publish` |
| `get_version.py` | Version aus `APP_VERSION` lesen | `Directory.Build.props` / `-p:Version` |
| `fetch_tools.py` | `mpv.exe`, `yt-dlp.exe` laden | `src/Wallura.App/Tools/ToolInstaller.cs` |
| `tests/test_layout.py` | 7 Layout-Tests | `tests/Wallura.Core.Tests/OverlayLayoutTests.cs` (xUnit) |
| `android/` | native Android-App 2.2.5 | unverändert (siehe §17) |

---

## 2. Pfade, Datenordner, Migrationen

- [ ] Datenordner `%APPDATA%\Wallura` (`DATA_DIR`), beim Start angelegt.
- [ ] Unterordner: `downloads\` (`LIB_DIR`), `thumbs\` (`THUMB_DIR`), `tools\`
      (`TOOLS_USER`), `update\` (`UPDATE_DIR`).
- [ ] Dateien: `config.json`, `accounts.json`, `session.json`, `error.log`,
      `mpv_*.log` (mpv-Protokolle), heruntergeladene Wallpaper in `downloads\`.
- [ ] Mitgelieferte Assets: `assets\` (u. a. `desktop\anime.jpg`, `auto.jpg`,
      `natur.jpg`, `neon.jpg`), im PyInstaller-Build über `sys._MEIPASS`.
- [ ] Werkzeuge: zuerst `%APPDATA%\Wallura\tools`, dann `<App>\tools` (`find_tool`).
- [ ] Migration `%APPDATA%\LiveWall` → `%APPDATA%\Wallura` (Move beim Start, nur wenn
      Ziel noch nicht existiert; danach werden gespeicherte `src`-Pfade umgebogen).
- [ ] Migration Autostart-Eintrag `LiveWall` → `Wallura` (`migrate_autostart`).
- [ ] Migration `current` (ein Wallpaper für alle) → `assign` pro Monitor
      (`_migrate_config`); `current` wird danach auf `None` gesetzt.
- [ ] Migration alter Admin-Rollen: alle lokalen Konten `role = "user"`;
      `cloud_token` wird aus der Config entfernt (`_migrate_admin`).
- [ ] Schreiben atomar: `_write_json` schreibt `<datei>.tmp` und ersetzt dann
      (Lock `_CONFIG_LOCK`), damit kein halbe Datei zurückbleibt.
- [ ] Unbekannte Config-Schlüssel bleiben erhalten (`cfg.update(data)`), weil die
      geladene Config vollständig zurückgeschrieben wird.

---

## 3. Config: jeder Schlüssel mit Vorgabe

`DEFAULTS` in `wallura.py`; `load_config()` repariert jeden Wert gegen Allowlists.
Ein kaputter Eintrag verhindert nie den Start.

### 3.1 Bibliothek und Wiedergabe

| Schlüssel | Vorgabe | Bedeutung |
| --- | --- | --- |
| `items` | `[]` | Bibliothek; jeder Eintrag siehe §4 |
| `current` | `None` | veraltet (vor 1.1), wird zu `assign` migriert |
| `assign` | `{}` | Monitor-Index als Text → Wallpaper-ID; Sonderwert `"desk"` |
| `monitor` | `"all"` | Ziel für Klicks in der Bibliothek: `"all"` oder Monitor-Index |
| `volume` | `0` | Lautstärke 0–100; 0 = stumm und ohne Audiospur |
| `fit` | `"cover"` | `cover` / `contain` / `stretch` (Labels: „Füllen (zuschneiden)“, „Einpassen (Balken)“, „Strecken“) |
| `quality` | `"1080"` | max. Stream-Höhe: `720`, `1080`, `1440`, `2160` |
| `fps_limit` | `30` | 0 = Original, sonst 60/30/24 (Lua-Skript) |
| `speed` | `1.0` | 0,5 / 0,75 / 1,0 / 1,25 / 1,5 / 2,0 |
| `brightness` | `100` | 100 / 85 / 70 / 50 % (mpv `--brightness` = Wert−100) |
| `flip` | `False` | horizontal spiegeln (Lua-Skript) |
| `rotate180` | `False` | `--video-rotate=180` |
| `grayscale` | `False` | `--saturation=-100` |
| `sort` | `"new"` | `new` / `az` / `plays` / `fav` |
| `last_kind` | `"Alle"` | zuletzt gewählter Filter: Alle, ★ Favoriten, Lokal, YouTube, Web |
| `rotate_min` | `0` | automatischer Wechsel: 0/5/15/30/60/180 Minuten |
| `fav_playlist` | `False` | automatischer Wechsel nur mit Favoriten |
| `quiet_hours` | `False` | 22–7 Uhr nicht automatisch wechseln |
| `pause_battery` | `False` | im Akkubetrieb pausieren |
| `random_start` | `False` | beim Start zufälliges Wallpaper auf alle Monitore |
| `notify_rotate` | `True` | Tray-Hinweis beim automatischen Wechsel |
| `night_id` | `""` | Wallpaper für die Nacht (20–7 Uhr) |

### 3.2 Darstellung, Taskleiste, Notch, Widgets, Desktop

| Schlüssel | Vorgabe | Bedeutung |
| --- | --- | --- |
| `appearance` | `"Glas"` | `Glas` oder `Einfach (schnell)` (in `DEFAULTS`, siehe Hinweis unten) |
| `icon` | `"Blau"` | App-Symbol: Blau, Neon, Violett, Gold, Mint, Anthrazit |
| `look` | `"Standard"` | Preset: Standard, Mitternacht, Neon, Ruhig |
| `bar.on` | `False` | schwebende Taskleiste an |
| `bar.style` | `"Blase"` | Blase, Leiste, Kreis |
| `bar.side` | `"Aus"` | Aus, Links, Rechts (seitliche Leiste) |
| `bar.apps` | `True` | Symbole offener Programme |
| `bar.media` | `True` | Mini-Player mit Cover/Titel/Pause |
| `bar.status` | `True` | Netzwerk-, Lautstärke-, Glocken-Symbol |
| `bar.taskbar` | `True` | Windows-Taskleiste ausblenden, solange die Leiste läuft |
| `bar.monitor` | `0` | Monitor der Leiste |
| `bar.x`, `bar.y` | `None` | gemerkte Position (None = unten mittig) |
| `notch.on` | `False` | Notch-Pille oben mittig |
| `notch.monitor` | `0` | Monitor der Notch |
| `notch.glass` | `True` | Glasmaterial statt deckender Fläche |
| `widgets.music` | `False` | Musik-Widget (mpv-ASS) |
| `widgets.battery` | `False` | Akku-Widget |
| `widgets.ping` | `False` | Ping-Widget |
| `widgets.clock_style` | `"Gestapelt"` | Day-Clock: Gestapelt, Uhr groß, Kompakt, Nur Uhrzeit |
| `widgets.monitors` | `[]` | leer = alle Monitore, sonst Liste von Indizes |
| `widgets.ping_host` | `"1.1.1.1:443"` | Ziel für die Latenzmessung (max. 120 Zeichen) |
| `widgets.clock_24h` | `True` | 24-Stunden-Format |
| `desk.bg` | `""` | eigener Hintergrund (Bild/Video), leer = Thema |
| `desk.theme` | `"Anime-Dämmerung"` | Anime-Dämmerung, Neon-Auto, Bergmorgen, Neon-Wellen |
| `desk.clock` | `True` | Uhr im Overlay |
| `desk.date` | `True` | Datum im Overlay |
| `desk.text` | `""` | eigener Text, Whitespace-normalisiert, max. 80 Zeichen |
| `desk.pos` | `"Unten links"` | Unten links/rechts/mitte, Oben links/rechts |
| `desk.color` | `"Weiß"` | Weiß, Anthrazit, Akzent, Gold, Mint, Rosé |
| `desk.font` | `"Segoe UI"` | 24 Schriftfamilien (siehe §8) |
| `desk.size` | `72` | 32–140 px |

> `appearance` steht in `DEFAULTS`, wird von `load_config()` aber **nicht** gegen eine
> Allowlist geprüft und im gezeigten Python-Code von keinem Widget gelesen. Der
> Schalter „Glas/Einfach“ ist damit vorbereitet, aber nicht verdrahtet – im C#-Port
> muss er echte Wirkung bekommen (Teil 5 des Auftrags).

### 3.3 System und Konto

| Schlüssel | Vorgabe | Bedeutung |
| --- | --- | --- |
| `pause_fullscreen` | `True` | pausieren, wenn eine Vollbild-App vorne ist |
| `autostart` | `False` | mit Windows starten (HKCU `…\Run`, Wertname `Wallura`) |
| `auto_update` | `True` | beim Start und alle 6 h nach Updates suchen und laden |
| `update_repo` | `""` | überschreibt `GITHUB_REPO` (Muster `name/repo`) |
| `admin_token` | `""` | Admin-Token, **nur** DPAPI-verschlüsselt (`dpapi:<base64>`) |

Konstanten: `APP_NAME = "Wallura"`, `APP_VERSION = "2.3.0"`,
`GITHUB_REPO = "MorreTv/Wallura"`,
`CLOUD_URL = "https://wallura-konten-1jomkz.freebuff.site"`,
`NEW_FEATURES_PREMIUM = False`, `SIDEBAR_W = 252`, `CARD_RADIUS = 18`,
`BTN_RADIUS = 11`, `BAR_MAX_APPS = 8`, `PASSWORD_ROUNDS = 200_000`, `MIN_PW_LEN = 4`,
`USER_NAME_RE = ^[A-Za-z0-9._-]{2,32}$`.

---

## 4. Bibliothek

- [ ] Eintrag: `id` (10 Hex-Zeichen), `src`, `kind` (`local`/`youtube`/`web`),
      `title`, `added` (Unix-Zeit), `plays`, optional `fav`.
- [ ] Formate: Video `.mp4 .webm .mkv .mov .avi .m4v .gif`, Bild
      `.jpg .jpeg .png .webp .bmp` (`MEDIA_EXT`).
- [ ] „＋ Link“ öffnet `FormDialog` „Link hinzufügen“ mit Feld
      „YouTube-, Video- oder Web-Link“ (Platzhalter `https://…`, `paste: True`).
- [ ] Link-Prüfung: Whitespace zusammenfassen, fehlendes Schema bei
      `host.tld/...` zu `https://` ergänzen, sonst Meldung
      „Das sieht nicht nach einem Link aus (https://…).“; Duplikate werden mit
      „Dieser Link ist schon in der Bibliothek.“ abgelehnt.
- [ ] „＋ Datei“ importiert lokale Dateien (Kopie/Referenz) in die Bibliothek.
- [ ] YouTube-Erkennung: `youtube.com`, `youtu.be`, `/shorts/`, `/embed/`, `/live/`.
- [ ] Metadaten für Links im Hintergrund (`fetch_meta` über yt-dlp), Titel und Cover
      werden nachgetragen; `kind` wird neu erkannt.
- [ ] Vorschaubilder in `thumbs\<id>.jpg`: Bilder direkt, Videos per mpv
      (`--vo=image --start=10% --frames=1 --no-audio --hwdec=no`), 45 s Timeout.
- [ ] Kartenansicht mit Bild, Titel (gekürzt), Meta-Zeile.
- [ ] Karte anklicken = anwenden (`apply`), Doppelklick = auf **alle** Monitore
      (`apply_all`).
- [ ] Kartenknöpfe: „▶ Anwenden“/„Aktiv“, „✎“ (Titel ändern), „★/☆“ (Favorit),
      „⬇“ (Download bei YouTube/Web), „✕“ (entfernen).
- [ ] Filter: Alle, ★ Favoriten, Lokal, YouTube, Web; Sortierung wie §3.1;
      Suchfeld (verzögert, `_on_search`).
- [ ] Zufall: „🎲 Zufällig“ (alle) und „★ Zufall“ (nur Favoriten), ohne direkte
      Wiederholung (`_recent_random`).
- [ ] Automatischer Wechsel (`rotate_min`), Ruhezeiten, Favoriten-Playlist,
      Tag/Nacht-Wallpaper (`night_id`, 20–7 Uhr), Pause im Akkubetrieb.
- [ ] Statistik: Anzahl, Favoriten, meistgesehene (`plays`).
- [ ] „Sichern & Teilen“: Bibliotheksliste als JSON exportieren/importieren
      (ohne Videodateien).
- [ ] „Aufräumen“: Duplikate entfernen, Favoriten löschen, Vorschauen neu bauen.
- [ ] „Screenshot“: laufendes Bild jedes Monitors als PNG in den Datenordner
      (mpv `screenshot-to-file`).
- [ ] Downloads: yt-dlp mit `--no-playlist --newline --no-warnings`, Qualitätsformat
      `bv*[height<=?<q>]+ba/b[height<=?<q>]/b`, Fortschritt in der Statusleiste.
- [ ] „Nächstes Wallpaper“ wechselt die Zuordnung weiter; „Wallpaper stoppen“ beendet
      alle mpv-Prozesse und stellt das Windows-Hintergrundbild wieder her.

---

## 5. Fenster, Seiten, Dialoge

### Hauptfenster
- [ ] Größe 1280×860, Mindestgröße 1120×700, Titel
      `Wallura 2.3.0 – <Name>` bzw. `Wallura 2.3.0` im Gastmodus.
- [ ] Seitenleiste (252 px): Logo, „Wallura“ + „LIVE-WALLPAPER-ENGINE“,
      Überschrift „MENÜ“, Navigation **Bibliothek · Eigener Desktop · Einstellungen**,
      Kontokarte (GASTMODUS/ANGEMELDET, Rolle/Premium, Anmelden/Abmelden),
      Monitor-Vorschau mit Klick-Auswahl, „Alle Monitore gleich“,
      „Version 2.3.0“, Copyright.
- [ ] Kopfbereich mit zwei Hinweisen: fehlende Tools („Tools installieren“) und
      fertiges Update („Update v… ist bereit.“ + „Jetzt installieren“).
- [ ] Untere Player-Leiste: „JETZT LÄUFT“, Titel, Status, Fortschrittsbalken,
      **Pause/Fortsetzen**, **Nächstes**, **■ Alle stoppen**, Lautstärkeregler 0–100.
- [ ] Statuszeile mit deutschen Meldungen (auch Fehler in Rot).
- [ ] Schließen (X) legt Wallura in den Infobereich (`hide_to_tray`).

### Seite „Bibliothek“
- [ ] Überschrift, Zähler, Suchfeld, „＋ Link“, „＋ Datei“, Filterleiste,
      Sortierung, „★ Zufall“, „🎲 Zufällig“, Kartenraster (responsiv, `_on_resize`).

### Seite „Eigener Desktop“ (Premium/Admin)
- [ ] Wird bei jedem Öffnen neu gebaut (Premium kann sich ändern).
- [ ] Abschnitte „Nur mit Premium oder Admin“, „Hintergrund“, „Overlay“;
      Zeilen: Motiv, Eigene Datei, Hintergrund aus der Bibliothek
      (`LibraryPickerDialog`), Position, Farbe, Schriftart, Schriftgröße,
      Uhrzeit, Datum, Eigener Text, Day-Clock-Stil, Screenshot, Sichern & Teilen,
      „Mein Desktop anwenden“, „Beenden“.

### Seite „Einstellungen“
Abschnitte in dieser Reihenfolge, jeweils als Karte mit Akzentbalken:

1. **Konto** – „Anmeldung, Rolle und Passwort auf diesem PC.“ (Gast: „Nicht angemeldet“;
   angemeldet: Name · Rolle, „Passwort ändern“, „Abmelden“).
2. **Wiedergabe** – „Anpassung, Tempo, Effekte und Tag/Nacht.“ Zeilen: Anpassung,
   Max. FPS, Geschwindigkeit, Helligkeit, Schwarzweiß, Bild spiegeln,
   Bild um 180° drehen, Max. Qualität (Streams, p), Tag/Nacht-Wallpaper,
   Automatisch wechseln.
3. **Darstellung** – „…“ Zeilen: App-Symbol, Schwebende Taskleiste, Form der
   Taskleiste, Side-Taskbar, Monitor für die Leiste, Notch-Monitor,
   Widgets auf, Day-Clock-Stil, Ping-Ziel, Pick a look, 24-Stunden-Format,
   Share my setup, New wallpaper.
4. **Desktop-Extras** – Schalter für die drei Widgets und die Notch.
5. **System** – „Start, Ruhezeiten und Verhalten im Hintergrund.“ Zeilen:
   Mit Windows starten, Pause, wenn der Desktop verdeckt ist, Ruhezeiten (22–7 Uhr),
   Im Akkubetrieb pausieren, Zufällig beim Start, Hinweis beim Wechsel.
6. **Tools & Updates** – „Player, Downloader und Aktualisierung.“ Zeilen: Tools
   (mpv + yt-dlp, „Installieren / aktualisieren“), „Wallura 2.3.0“
   („Nach Updates suchen“), „Updates automatisch laden“.
7. **Benutzer** – nur wenn `is_admin`: „Konten auf diesem PC – nur für
   Administratoren.“, „Neues Konto“, Liste mit Passwort/Premium/Löschen.
8. **Konten auf allen PCs** – nur wenn `is_admin`: „Aktualisieren“,
   „Als Administrator anmelden“/„Abmelden“, „Admin-Passwort ändern“,
   „Alle Tokens widerrufen“, Liste der Serverkonten mit Premium/Sperre/Passwort/Löschen.
9. **Bibliothek** – Sortierung, Statistik, „Sichern & Teilen“
   (Exportieren/Importieren), „Aufräumen“ (Duplikate, Favoriten löschen,
   Vorschauen), „Screenshot“ („Aufnehmen“).
10. **Daten** – „Datenordner“ mit Pfad, „Ordner öffnen“.

### Dialoge
- [ ] `LoginDialog`: „Anmelden“ bzw. „Konto erstellen“ (setup_mode), Felder
      Benutzername/Passwort/(Passwort wiederholen), „Angemeldet bleiben“,
      Hinweis „Das Konto ist ein normaler Nutzer. Administratorrechte hat nur das
      Konto MorreTv über die Server-Anmeldung.“, Enter/Esc.
- [ ] `PasswordDialog`: Passwortabfrage mit Fokusrahmen, Enter/Esc.
- [ ] `FormDialog`: generischer Dialog (Titel, Untertitel, Felder, OK/Abbrechen,
      Paste-Knopf, Rechtsklick-Menü, Strg+V/Strg+A, Enter/Esc, `topmost` + `grab_set`).
      Verwendete Titel: „Link hinzufügen“, „Titel ändern“, „Neues Konto“,
      „Konto löschen“, „Konto sperren“, „Als Administrator anmelden“,
      „Admin-Passwort ändern“, „Alle Anmeldungen widerrufen“.
- [ ] `LibraryPickerDialog`: „Hintergrund aus der Bibliothek“.
- [ ] Update-Toast unten rechts: „Wallura <ver> ist bereit“, „Später“ /
      „Jetzt installieren“, einmal pro Version und Sitzung, nicht über Vollbild-Apps.

---

## 6. Bedienung: Maus, Tastatur, Infobereich

- [ ] Dialoge: `Return` = OK, `Escape` = Abbrechen, `Strg+V`/`Strg-V` = Einfügen,
      `Strg+A` = Alles auswählen, Rechtsklick = Menü „Einfügen“/„Alles auswählen“.
- [ ] Karten: Klick = anwenden, Doppelklick = auf alle Monitore.
- [ ] Monitor-Vorschau: Klick wählt den Monitor unter dem Mauszeiger.
- [ ] Taskleisten-Pille/Notch: Klick klappt das Panel auf/zu; Reiter per Klick.
- [ ] Globale Kürzel über `_bind_shortcuts` (nur wenn kein Eingabefeld den Fokus
      hat, `_hotkey`): `Leertaste` = Pause/Fortsetzen, `N` = nächstes Wallpaper,
      `R` = zufälliges Wallpaper, `F` = aktives Wallpaper als Favorit.
- [ ] **Kein** Hotkey zum Öffnen von Notch/Panel und kein Ausklappen an der oberen
      Bildschirmkante – beides ist neu (Teil 7 des Auftrags).
- [ ] Infobereich (`pystray`), Menü in dieser Reihenfolge:
      „Wallura öffnen“ (Doppelklick-Standard), „Anmelden“/„Abmelden“,
      „Fortsetzen“/„Pause“, „Update v… installieren“ (nur wenn geladen),
      „Nächstes Wallpaper“, „★ Nächstes Favorit“, „🎲 Zufälliges Wallpaper“,
      „Wallpaper stoppen“, Trenner, „Beenden“.
- [ ] Beim Beenden: mpv-Prozesse beenden, Windows-Taskleiste zurücksetzen,
      Tray-Symbol entfernen (`quit_app`).

---

## 7. Wiedergabe: mpv-Vertrag

- [ ] **Ein mpv-Prozess pro Monitor** (`Player.instances`: Index → Instanz).
- [ ] Fenstertitel `Wallura-<pid>-<index>`; IPC über
      `--input-ipc-server=<pipe>` (Named Pipe, JSON-Kommandos).
- [ ] Job-Objekt mit `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`: mpv stirbt mit Wallura,
      auch bei einem Kill über den Task-Manager.
- [ ] Einbettung hinter die Desktop-Symbole: `Progman` + `0x052C` senden,
      `WorkerW` hinter `SHELLDLL_DefView` suchen; Windows 11 24H2: direkt in
      `Progman` einbetten (`get_wallpaper_parent`, `place`, `embed`).
- [ ] Startflags (Auszug, exakt): `--no-config --force-window=immediate --no-border
      --no-osc --osd-level=0|1 --no-input-default-bindings --window-dragging=no
      --input-cursor=no --loop-file=inf --keep-open=yes --image-display-duration=inf
      --stop-screensaver=no --hwdec=auto-safe --audio-display=no --scale=bilinear
      --cscale=bilinear --dscale=bilinear --dither=no --correct-downscaling=no
      --interpolation=no --deband=no --framedrop=vo --sub-auto=no --sid=no
      --demuxer-max-bytes=32MiB --demuxer-max-back-bytes=8MiB --volume=<v>
      --mute=yes|no --ytdl=yes --ytdl-format=… --ytdl-raw-options=no-playlist=
      --no-terminal --msg-level=all=warn`.
- [ ] Stumm: `--aid=no --ao=null --video-sync=desync`; mit Ton:
      `--video-sync=audio`.
- [ ] `fit`: `cover` → `--panscan=1.0`, `stretch` → `--keepaspect=no`,
      `contain` → keine Zusatzflag.
- [ ] FPS/Spiegelung über ein erzeugtes Lua-Skript
      (`--script=… --script-opts-append=wallura-fps=… --script-opts-append=wallura-hflip=…`).
- [ ] Pause: manuell (`paused_manual`), bei Vollbild-App (`fullscreen_app_active`),
      bei Akkubetrieb, bei gesperrter Sitzung, bei verdecktem Monitor
      (`covered_monitor_rects`); Umschalten per `set_property pause`.
- [ ] Watchdog startet abgestürzte mpv-Prozesse neu (mit Zähler/Backoff) und
      aktualisiert die Oberfläche.
- [ ] „Beenden“/„Stoppen“ stellt das normale Windows-Hintergrundbild wieder her
      (`refresh_wallpaper`).
- [ ] Start mit Windows wartet auf die Shell (`wait_for_shell`, bis 120 s) und
      versucht das Anwenden mehrfach.

---

## 8. Eigener Desktop (Premium)

- [ ] Vier Themen aus `assets\desktop\` (Anime-Dämmerung, Neon-Auto, Bergmorgen,
      Neon-Wellen) oder eigene Bild-/Videodatei.
- [ ] Overlay mit Uhr, Datum und Text, gezeichnet als mpv-Lua-Overlay
      (`desk_lua_source`, auf die Monitorauflösung zugeschnitten), Overlay-ID 27.
- [ ] Day-Clock-Stile: `Gestapelt`, `Uhr groß`, `Kompakt`, `Nur Uhrzeit`; deutsche
      Wochentage und Monate; 12h/24h.
- [ ] 27 Schriftfamilien in `DESK_FONTS` (Segoe UI, Segoe UI Semibold/Light,
      Segoe UI Variable, Arial, Arial Black, Verdana, Tahoma, Trebuchet MS,
      Calibri, Georgia, Times New Roman, Consolas, Courier New, Impact,
      Comic Sans MS, Bahnschrift, Cambria, Candara, Corbel, Constantia,
      Franklin Gothic, Palatino Linotype, Rockwell, Century Gothic, Cascadia Mono,
      Gabriola).
- [ ] Farben: Weiß, Anthrazit, Akzent, Gold, Mint, Rosé (RGB-Tabelle
      `DESK_COLOR_RGB`).
- [ ] Position: unten links/mitte/rechts, oben links/rechts; weicht der Leiste aus
      (unten mitte → unten rechts, wenn die Leiste an ist).
- [ ] Vorschaubild und Export als PNG (`render_desk_image`, `export_desk`).
- [ ] Premium-Prüfung: `is_premium` = Admin **oder** Server-Premium; sonst Hinweis
      „Nur mit Premium oder Admin“.

---

## 9. Taskleiste, Notch

### Taskleiste (`bar`)
- [ ] Drei Formen: **Blase**, **Leiste**, **Kreis**.
- [ ] Seitliche Leiste (`bar.side` = Links/Rechts): 72 px breit, Höhe dynamisch aus
      dem Inhalt (`_bar_side_height`), senkrechte Anordnung von Mini-Player,
      Pause/Weiter/Stopp, App-Symbolen, Status und Home/Schließen.
- [ ] Symbole offener Programme über `EnumWindows`/`dock_windows`, maximal
      `BAR_MAX_APPS = 8`, Symbol aus der Programmdatei (`hicon_to_image`),
      Ersatzbuchstabe (`app_letter_icon`).
- [ ] Mini-Player: Cover, Titel, Play/Pause, Tooltip mit Songtitel.
- [ ] Status: Netzwerk, Lautstärke, Glocke (Klick öffnet das Windows-Panel).
- [ ] Ziehen verschiebt die Leiste; Position wird als `bar.x`/`bar.y` gemerkt.
- [ ] Windows-Taskleiste ausblenden über `SHAppBarMessage`
      (`ABM_GETSTATE`/`ABM_SETSTATE`, `ABS_AUTOHIDE | ABS_ALWAYSONTOP`);
      beim Beenden wird der gemerkte Zustand zurückgesetzt.
- [ ] Monitorwahl (`bar.monitor`), Hover-Gruppen, Trefferflächen (`_bar_hitmap`).

### Notch (`notch`)
- [ ] Zugeklappt 252×40, aufgeklappt 600×452, oben mittig, 8 px von der Kante.
- [ ] Reiter: **Musik**, **Widgets**, **Schnellzugriff**, **Info**.
- [ ] Musik: Cover, Titel, Künstler, Wellen-Fortschritt, Zurück/Play-Pause/Weiter.
- [ ] Schnellzugriff: YouTube, Ordner (`shell:Downloads`), Einstellungen, Sound,
      Netzwerk, Mitteilungen, Zwischenablage, Telefon, Bluetooth,
      „Wallura öffnen“, „Desktop-Extras“.
- [ ] Fenster ohne Fokusklau (`WS_EX_NOACTIVATE`), Topmost, Transparenzschlüssel
      `#010203`; versteckt sich bei Vollbild-Apps.

---

## 10. Widgets (mpv-ASS-Overlay)

- [ ] Overlay-IDs: **27** = Desk-Uhr (wallura.py), **28** = Widgets
      (`wallura_widgets.OVL_ID`), damit sie sich nicht überschreiben.
- [ ] Musik-Widget unten links: Glaskarte, Vinyl-Scheibe (ASS-Kreise), „JETZT LÄUFT“,
      Titel, Künstler, Fortschritt, Zeit/Restzeit, Play/Pause-Symbol; Leerzustand
      „Keine Wiedergabe“ + „Musik starten – das Widget zeigt Titel und Künstler.“
- [ ] Akku-Widget unten rechts: Prozent (grün > 30, gelb > 12, sonst rot),
      Ladehinweis, Balken; ohne Akku „Kein Akku erkannt“.
- [ ] Ping-Widget: `PING`, Wert in ms, Farbcodierung < 60 grün, < 150 gelb,
      sonst rot, ohne Verbindung „–“ und „keine Verbindung“, Host rechts.
- [ ] Schalter pro Element und Monitorliste (`widgets.monitors`, leer = alle).
- [ ] Ausblenden bei Pause/Vollbild/fehlendem Premium; Neuzeichnen nur bei
      Änderung (`tick()` vergleicht Signatur).
- [ ] Akku alle 5 s abgefragt (Cache), Ping alle 3 s (Minimum 2 s, Timeout 2 s),
      Medien alle 1,5 s über SMTC; ohne SMTC Fallback auf Medientasten.

---

## 11. Looks, App-Symbol, Setup teilen

- [ ] Presets (`LOOKS`): **Standard**, **Mitternacht**, **Neon**, **Ruhig** – jeweils
      mit Icon, Leistenform, Notch, Widgets, Desk-Position/-Farbe/-Schrift/-Größe und
      24h-Schalter (Werte siehe `wallura.py`, Zeilen 210–290).
- [ ] App-Symbol (`ICON_STYLES`): Blau, Neon, Violett, Gold, Mint, Anthrazit –
      erzeugt zur Laufzeit (`make_icon`), auch für Tray und Taskleiste.
- [ ] „Share my setup“ exportiert `{"wallura_setup": 1, "version", "look", "icon",
      "bar" (ohne x/y), "notch", "widgets", "desk" (ohne bg)}` als JSON –
      **keine** Konten, Tokens oder Pfade.
- [ ] Import prüft `wallura_setup == 1`, validiert jeden Wert gegen die Allowlists
      (Booleans, Stile, Positionen, Farben, Schrift, Größe 32–140,
      Ping-Host max. 120 Zeichen, Text max. 80 Zeichen) und wendet danach Leiste,
      Taskleiste und Oberfläche neu an.
- [ ] „New wallpaper“ springt in die Bibliothek.

---

## 12. Lokale Konten

- [ ] `accounts.json`: `{"users": {"<name-klein>": {"name", "pw", "role",
      "premium", "created"}}}`; Einträge ohne `pw` werden ignoriert.
- [ ] Passwort: PBKDF2-HMAC-SHA256, `PASSWORD_ROUNDS = 200_000`,
      Format `pbkdf2_sha256$<runden>$<salt-hex>$<hash-hex>`, Vergleich mit
      `hmac.compare_digest`.
- [ ] Name: `^[A-Za-z0-9._-]{2,32}$`; Passwort mindestens 4 Zeichen.
- [ ] Rollen: `admin`/`user` existieren im Code, **werden beim Laden aber immer auf
      `user` gesetzt**; neue Konten sind immer `user`. Reservierte Namen werden
      abgelehnt (`MorreTv`, `admin`, `administrator`, `root`, `system`, `wallura`,
      `support`, normalisiert NFKC/ohne `. _ -`/Leerzeichen).
- [ ] „Angemeldet bleiben“: `session.json` mit `{"user": <name-klein>,
      "fp": <16 Hex aus SHA-256 des Passwort-Hashs>}`; bei geändertem Passwort oder
      gelöschtem Konto wird die Sitzung verworfen.
- [ ] Gastmodus: Start ohne Anmeldung, System/Tools/Updates frei nutzbar,
      „Anmelden“ jederzeit möglich.

---

## 13. Server und Admin

- [ ] Beim Start und nach Anmeldung: `POST /api/register` mit
      `{"name", "device" (COMPUTERNAME, max. 64), "platform": "Windows",
      "version": APP_VERSION}` (asynchron, Fehler nur im Log).
- [ ] Admin-Client (`wallura_admin.AdminClient`) gegen `CLOUD_URL`:
      `POST /api/admin/login` (Name + Passwort → Token, 30 Tage),
      `POST /api/admin/logout`, `GET /api/admin/me`,
      `GET /api/admin/accounts`, `GET /api/admin/users`,
      `GET /api/status?name=…&device=…`,
      `POST /api/admin/premium`, `POST /api/admin/lock`, `POST /api/admin/delete`,
      `POST /api/admin/password`, `POST /api/admin/devices/remove`,
      `POST /api/admin/tokens/revoke`, `POST /api/admin/password/self`.
- [ ] Token nur als `dpapi:<base64>` in der Config; ohne DPAPI bleibt es im
      Speicher. Keine Anfrage ohne Zertifikatsprüfung (kein `allow_unverified`).
- [ ] Statusabgleich **alle 180 000 ms** (3 Minuten): Token prüfen, `premium` und
      `locked` holen; gesperrt → Sitzung löschen und Hinweis; abgelaufenes
      Admin-Token → Rolle `user`, Hinweis „Die Administrator-Anmeldung ist
      abgelaufen – bitte neu anmelden.“
- [ ] Adminfunktionen nur bei `is_admin` (Name `MorreTv` **und** gültiges Token).
- [ ] Fehlertexte des Servers auf Deutsch (401, 403 `reserved_name`, 429 mit
      `retry_after`, 503 `admin_not_configured`).

---

## 14. Updater-Vertrag (exakt, für den In-Place-Umstieg)

- [ ] Abfrage: `GET https://api.github.com/repos/<update_repo oder GITHUB_REPO>/releases/latest`,
      Header `User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) Wallura`, Timeout 15 s.
- [ ] Versionsvergleich: alle Zahlengruppen des Tags, **maximal vier**, mit Nullen
      aufgefüllt; Update nur wenn `tag_version > APP_VERSION`.
- [ ] Asset: Name endet (klein geschrieben) auf `setup.exe` **und** URL beginnt mit
      `https://github.com/` → `{"version": tag ohne führendes v/V, "url", "digest",
      "page": html_url}`.
- [ ] Prüfsumme: `digest` im Format `sha256:<hex>`; fehlt sie, wird der Download
      akzeptiert. Datei muss mindestens **1 000 000 Byte** haben, sonst
      „Download beschädigt (Prüfsumme stimmt nicht)“.
- [ ] Ziel: `%APPDATA%\Wallura\update\Wallura-Setup-<version>.exe`, erst `.part`,
      dann umbenennen; vorhandene gültige Datei wird wiederverwendet.
- [ ] Aufräumen: `.part`-Dateien und Installer mit Version ≤ aktuell werden gelöscht.
- [ ] Zeitplan: 20 s nach Start und danach alle **6 Stunden** (nur wenn
      `auto_update`); manuell über „Nach Updates suchen“.
- [ ] Im Quellcode-Modus (nicht `frozen`) wird nur gemeldet, nicht installiert.
- [ ] Installation: `Wallura-Setup-<version>.exe /VERYSILENT /SUPPRESSMSGBOXES
      /NORESTART`, `creationflags = DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP`;
      Wallura beendet sich 800 ms später selbst und startet der Installer per
      `[Run] --minimized` neu.
- [ ] **Wichtig für den Update-Test:** `/releases/latest` liefert nur das neueste
      **veröffentlichte, nicht als Pre-Release markierte** Release. Ein
      Pre-Release-Tag wird vom alten Updater nie gesehen. Der Test aus Etappe 2
      braucht deshalb entweder ein volles Release in einem Test-Repo oder ein
      vorübergehend geändertes `update_repo`.

### Installer-Vertrag (`Wallura.iss`)
- [ ] `AppName=Wallura` (daraus folgt die Inno-`AppId` „Wallura“), `AppPublisher=MorreTv`,
      `DefaultDirName={autopf}\Wallura`, `PrivilegesRequired=lowest` (installiert
      nach `%LOCALAPPDATA%\Programs\Wallura`), `OutputBaseFilename=Wallura-Setup`,
      `Compression=lzma2`, `SolidCompression=yes`, `WizardStyle=modern`,
      `ArchitecturesInstallIn64BitMode=x64compatible`.
- [ ] `UninstallDisplayIcon={app}\Wallura.exe`; Verknüpfungen
      `{autoprograms}\Wallura` und optional `{autodesktop}\Wallura`.
- [ ] Autostart: `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, Wertname
      `Wallura`, Wert `"{app}\Wallura.exe" --minimized`, `uninsdeletevalue`,
      Task `autostart` – **kein** zweiter Eintrag.
- [ ] `[Code] KillApp`: `taskkill /F /IM Wallura.exe` und `/F /IM LiveWall.exe`
      in `InitializeSetup` und `InitializeUninstall`.
- [ ] Stiller Lauf startet `{app}\Wallura.exe --minimized` neu; normaler Lauf bietet
      „Wallura jetzt starten“ an.
- [ ] Deinstallation fragt (nicht still) „Auch Einstellungen, Downloads und
      Vorschaubilder löschen?“ und entfernt dann `{userappdata}\Wallura`.
- [ ] Alte „LiveWall“-Installation wird still entfernt (Einstellungen bleiben).
- [ ] Mitgeliefert: `dist\Wallura\*` und `tools\*` (mpv, yt-dlp) nach `{app}\tools`.

---

## 15. Autostart, Einzelinstanz, DPI, Prozessverhalten

- [ ] Einzelinstanz über Mutex `Local\Wallura_SingleInstance`; ein zweiter Start
      beendet sich sofort.
- [ ] DPI-Bewusstsein: `SetProcessDpiAwarenessContext(-4)` (per Monitor v2).
- [ ] `--minimized` startet ohne sichtbares Hauptfenster (Autostart/Update).
- [ ] Autostart-Wert zeigt auf `Wallura.exe --minimized` (bzw. `pythonw.exe …` im
      Quellcode-Modus); alter Wert `LiveWall` wird migriert.
- [ ] Tray-Symbol bleibt auch bei verstecktem Fenster; ohne Tray darf das Schließen
      das Fenster nicht unerreichbar machen.

---

## 16. Fehlerprotokoll

- [ ] `sys.excepthook` und `App.report_callback_exception` schreiben nach
      `%APPDATA%\Wallura\error.log`: Zeitstempel `%Y-%m-%d %H:%M:%S`, Traceback,
      Leerzeile; Schreibfehler werden verschluckt.
- [ ] mpv-Protokolle `mpv_*.log` im Datenordner (im Daten-Abschnitt erwähnt).
- [ ] **Keine Rotation, keine Größenbegrenzung** im Python-Code gefunden – der
      C#-Port sollte hier eine Begrenzung ergänzen (bewusste Abweichung, §19).

---

## 17. Android-App (Bestand)

- [ ] Native Java-App `de.wallura.app`, Version 2.2.5 (versionCode 20205),
      minSdk 24 / targetSdk 34, feste Signatur über `android/wallura-release.jks`.
- [ ] Bestandteile: `MainActivity` (1103 Zeilen), `Notch` (990), `Library` (517),
      `VideoWallpaperService` (371), `Glass` (294), `Ui` (174), `Thumbs` (75),
      `Updater` (116).
- [ ] Funktionen: eigenes Video-Live-Wallpaper, eigene Bibliothek, Notch,
      Glas-Optik, App-Symbol-Varianten (activity-alias), Update über
      `https://api.github.com/repos/morretv/Wallura/releases/latest` mit Asset
      `Wallura.apk`.
- [ ] **Die App spricht nicht mit dem Wallura-Server.** Es gibt keinen Aufruf von
      `CLOUD_URL`, keinen Pairing-Code, keine WebSocket- oder Dashboard-Endpunkte –
      nur GitHub (Update) und TCP-Ping (Notch).
- [ ] Folge für Teil 8: Das bestehende APK kann als Steueroberfläche für ein
      PC-Dashboard **nicht** ohne neue APK dienen. Die Vorgabe „mit dieser APK ohne
      neue APK“ ist mit dem vorhandenen Stand nicht erfüllbar; die mobile
      Web-App (Browser, „Zum Startbildschirm hinzufügen“) ist der Weg ohne neues
      APK, oder es braucht eine neue APK mit Kopplung.

---

## 18. Ursache: Einfügen im Link-Dialog

Der Fehler war **nicht** die Zwischenablage selbst, sondern die Bedienoberfläche:

1. Im 2.x-Dialog gab es **keinen Einfügen-Knopf**. Einfügen war nur über
   Rechtsklick-Menü oder Strg+V möglich – beides ist auf einem Dialog, der den Fokus
   nicht zuverlässig bekommt, praktisch unauffindbar.
2. Der Dialog wurde ohne Bildschirmbegrenzung zentriert (`_center`). Bei kleinem
   Bildschirm oder hoher Skalierung lag die Knopfzeile („Hinzufügen“) **unterhalb
   des sichtbaren Bereichs**; der Dialog wirkte dadurch „kaputt“, obwohl der Code lief.
3. Zusätzlich blieb der Dialog hinter anderen Fenstern (u. a. der immer sichtbaren
   Wallura-Taskleiste), weil `topmost`/`focus_force`/`grab_set` fehlten.

Behoben in 2.3.0 und für den C#-Port verbindlich:

- [ ] Eigene Zeile „Eingabefeld + **Einfügen**“ (Knopf bleibt sichtbar, weil beide
      nebeneinander liegen).
- [ ] `paste()`: Zwischenablage lesen, `TclError`/leer abfangen, Whitespace
      normalisieren (`" ".join(text.split())`), Feld leeren, einfügen, Cursor ans Ende.
- [ ] Rechtsklick-Menü „Einfügen“/„Alles auswählen“, Strg+V (auch `Control-V`),
      Strg+A, Enter = OK, Escape = Abbrechen.
- [ ] Dialog auf den Bildschirm begrenzen (`min(x, screenwidth - w)`,
      `min(y, screenheight - h - 48)`), Mindestgröße setzen.
- [ ] `topmost`, `lift`, `focus_force`, `grab_set` (mit Wiederholung nach 180/260 ms),
      erstes Feld fokussieren und markieren.
- [ ] Link-Prüfung wie §4 (Schema ergänzen, sonst verständliche Meldung).

Im C#-Port zusätzlich: `Clipboard.GetText()` mit Wiederholung (die Zwischenablage
kann kurz gesperrt sein), `Clipboard.ContainsText()` prüfen, Fehler abfangen.

---

## 19. Bewusste Abweichungen

| Bereich | Python-Stand | Abweichung / Begründung |
| --- | --- | --- |
| Server-Passwort-Hash | Argon2id oder PBKDF2 (Auftrag) | **PBKDF2-HMAC-SHA256**, weil Cloudflare Workers kein Argon2id eingebaut hat und WASM zusätzlicher Ballast wäre |
| Admin-Entscheidung | — | Ausschließlich serverseitig; der Client zeigt Adminfunktionen nur mit gültigem Token. Manipulierte Clients lassen sich nicht verhindern (Open Source) – so in `README.md`/`cloud/README.md` dokumentiert |
| Lokale Rollen | Rollen `admin`/`user` im Code | Beim Laden werden **alle** lokalen Rollen auf `user` gesetzt; lokale Konten sind nie Administrator |
| Adminübernahme | früher `/api/claim` („Erster wird Admin“) | ersatzlos entfernt; `/api/claim` antwortet 404, `cloud_token` wird migriert/gelöscht |
| Oberfläche | tkinter/customtkinter | C#/WPF (Teil 1 des Auftrags), native Fenster, Acrylic/Mica |
| Glas | in Pillow gerendertes Material | C#: `DwmSetWindowAttribute`/`SetWindowCompositionAttribute` mit Rücksprung auf gerenderte Flächen |
| Layout | verstreute Positionierung + `wallura_layout.py` | zentraler `OverlayLayoutService` für alle Overlays (Teil 4) |
| Neue Funktionen | `NEW_FEATURES_PREMIUM = False` | bleibt abschaltbar; bei `True` gilt dasselbe Premium-Merkmal wie der eigene Desktop |
| Fehlerprotokoll | `error.log` ohne Rotation | C#: Größenbegrenzung/Rotation ergänzen |
| Taskleisten-Zustand | nur im Arbeitsspeicher (`_taskbar_state`) | C#: Zustand zusätzlich persistieren, damit auch nach einem Absturz beim nächsten Start wiederhergestellt wird |

---

## 20. Im Python-Code nicht gefunden / offene Punkte

Diese Punkte sind **neu** und haben im Python-Stand keine Entsprechung (nicht
versehentlich als „vorhanden“ abhaken):

- Kein globaler Hotkey, kein Ausklappen an der oberen Bildschirmkante.
- Kein Panel mit den sieben Reitern (Steuerung, Heute, Statistik, Zwischenablage,
  Apps, Wallpaper, Energie) – die Notch hat vier andere Reiter.
- Keine Zwischenablage-Historie, keine RAM/CPU-Ringe, keine Top-Apps,
  kein Geschwindigkeitstest, kein Wetter, keine Aufgaben/Timer.
- Kein Handy-Dashboard, kein lokaler HTTP-/WebSocket-Server, kein QR-Pairing.
- Keine Lautstärke-/WLAN-/Bluetooth-/Nachtlicht-Steuerung aus der App.
- Keine Mini-Player-Steuerung in der Leiste über SMTC (nur Anzeige/Symbol).
- Leiste und Notch gibt es je **einmal** (`bar.monitor`/`notch.monitor` sind einzelne
  Indizes); nur die Widgets verteilen sich über `widgets.monitors` auf mehrere
  Monitore. Pro Monitor schaltbare Leisten sind neu.
- `appearance` („Glas“/„Einfach“) ist nur ein Config-Wert ohne Verdrahtung.
- Die APK enthält kein Dashboard-Protokoll (§17).
- Der Python-Updater sieht keine Pre-Releases (§14).

---

## 21. Abhak-Regel für den Port

1. Jede Zeile in §3–§16 wird erst abgehakt, wenn die Funktion im C#-Port läuft und
   auf Windows 10, Windows 11 und Windows 11 24H2 geprüft wurde (mindestens einmal
   je Monitor-Setup).
2. Abweichungen werden **hier** in §19 begründet, nicht stillschweigend eingebaut.
3. `docs/FEATURES.md` ist die Grundlage für die Abnahme: vollständig abgehakt oder
   mit begründeter Abweichung versehen.
