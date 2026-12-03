# Inventur 2.3.0 — Wallpaper, Monitore, Tools, Autostart, Tray

Quelle: `wallura.py` auf Branch `rust` (Stand Tag `v2.3.0`, 6789 Zeilen). Alle Zeilenangaben
beziehen sich auf diese Datei. Nur Code-Fakten; nichts ergänzt.

## 1. Monitor-Erkennung

| Thema | Verhalten | Zeilen |
| --- | --- | --- |
| Erfassung | `win32api.EnumDisplayMonitors()`, je Monitor `win32api.GetMonitorInfo()`; Rechteck `Monitor = (l, t, r, b)` wird zu `{"rect": (l, t, r-l, b-t), "primary": bool(Flags & 1)}` | 1271–1278 |
| Reihenfolge | Sortierung `(not primary, rect[0], rect[1])` – Hauptmonitor zuerst, danach links→rechts, oben→unten. Der Index in dieser Liste ist die Monitor-Nummer in der Oberfläche („Monitor 1“ = Index 0) | 1279 |
| Einheiten | Prozess ist per-Monitor-DPI-fähig: `SetProcessDpiAwarenessContext(-4)` (PER_MONITOR_AWARE_V2) in `main()`; Koordinaten sind damit physische Pixel. Bei Fehler still ignoriert | 6775–6778 |
| Fallback | Kein eigener Fallback: ohne Monitor meldet `get_monitors()` eine leere Liste; `Player._apply` filtert Zuweisungen auf `0 <= i < len(mons)` und startet dann nichts | 2001–2002 |
| Monitor-Auswahl | `cfg["monitor"]`: `"all"` oder Index als Text. `_target_indices()` → `[int(sel)]` bzw. alle Indizes | 3027–3034 |

## 2. Wallpaper hinter die Desktop-Symbole

| Schritt | Verhalten | Zeilen |
| --- | --- | --- |
| Elternfenster | `FindWindow("Progman")`, dann `SendMessageTimeout(progman, 0x052C, wparam, lparam, SMTO_NORMAL, 1000)` für `(0,0)`, `(0xD,0)`, `(0xD,1)` – startet/aktualisiert den WorkerW | 1283–1290 |
| Klassisch (Win10/11) | `EnumWindows`: Fenster mit Kind `SHELLDLL_DefView` suchen, dann `FindWindowEx(0, hwnd, "WorkerW")` als Geschwister → dieses WorkerW ist der Elternrahmen (`progman_mode=False`) | 1291–1305 |
| Windows 11 24H2 | Wird kein WorkerW gefunden, wird direkt in `Progman` eingebettet (`progman_mode=True`); das mpv-Fenster kommt dann direkt unter `SHELLDLL_DefView` | 1306–1307, 1359–1362 |
| Stil | `GWL_STYLE`: entfernt `WS_POPUP, WS_CAPTION, WS_THICKFRAME, WS_SYSMENU, WS_MINIMIZEBOX, WS_MAXIMIZEBOX, WS_BORDER, WS_DLGFRAME`; setzt `WS_CHILD | WS_VISIBLE` | 1311–1314 |
| Ex-Stil | setzt `WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`, entfernt `WS_EX_APPWINDOW, WS_EX_WINDOWEDGE, WS_EX_CLIENTEDGE` | 1315–1318 |
| Einbetten | `SetParent(hwnd, parent)`; danach Prüfung `GetParent(hwnd) != parent` → `RuntimeError("SetParent hat nicht gegriffen")` | 1319–1322 |
| Position | `ScreenToClient(parent, (x, y))`, dann `SetWindowPos` mit `HWND_TOP` – im Progman-Modus als `hWndInsertAfter` das `SHELLDLL_DefView`-Fenster (unter den Icons, über dem Standard-Hintergrundbild); Flags `SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED` | 1354–1371 |
| Fehlerfall | Kein `Progman` → `RuntimeError("Desktop (Progman) nicht gefunden")` | 1310–1311 |
| Zurück zum Standbild | `refresh_wallpaper()` = `SystemParametersInfoW(0x0014, 0, None, 0x03)` – wird aufgerufen, wenn ein Monitor geleert wird oder ein Prozess endgültig aufgegeben wird | 902–907, 2009, 2104 |
| Explorer-Neustart | `wait_for_shell(timeout=120)`: wartet, bis `Progman`, `Shell_TrayWnd` und `SHELLDLL_DefView` (direkt oder über `EnumWindows`) da sind; 1-s-Schritte; Rückgabe bool | 1329–1352 |
| Selbstheilung | Watchdog prüft jedes 3. Tick (~3 s), ob Elternfenster/`WS_CHILD` noch stimmen; sonst `embed()` erneut; Positionsabweichung > 2 px → `place()` | 2186–2208 |
| Taskleiste | Wird vom Wallpaper nicht angefasst. Nur der optionale „Taskleisten“-Ersatz (`bar`, eigenes Fenster) blendet die Windows-Taskleiste aus (`_apply_taskbar`) – Teil der Desktop-Extras, nicht des Wallpaper-Kerns | 5716 ff. |

## 3. mpv

| Thema | Verhalten | Zeilen |
| --- | --- | --- |
| Prozessmodell | **Ein mpv-Prozess pro Monitor**, `self.instances[idx]`; `_apply()` startet/beendet nur geänderte Monitore | 1844, 1999–2090 |
| Start | `subprocess.Popen(cmd, stdout=DEVNULL, stderr=DEVNULL, creationflags=CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY)`; `BELOW_NORMAL_PRIORITY = 0x00004000`, `CREATE_NO_WINDOW = 0x08000000` | 2056–2057, 120, 248 |
| Aufräumen | Windows-Job-Objekt mit `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`; jeder mpv wird dem Job zugeordnet → mpv stirbt auch bei hartem Wallura-Ende | 1861–1869, 1875–1879 |
| Fenster finden | `EnumWindows`, gleiche PID (`GetWindowThreadProcessId`), Klasse exakt `"mpv"`, sichtbar; Poll alle 0,15 s, Frist **30 s** | 1972–1992, 2062 |
| Einbetten | bis **6 Versuche**, je 1 s Abstand | 2079–2086 |
| IPC | Named Pipe `\\.\pipe\wallura_<PID>_<MonitorIndex>` (`--input-ipc-server`), Schreiben als JSON-Zeile `{"command": …}` | 2049, 1936–1941 |
| Titel | `--title=Wallura-<PID>-<Index>` | 2054 |
| Log | `--log-file=%APPDATA%\Wallura\mpv_<Index>.log`; bei Startfehler werden die letzten 3 Zeilen in die Meldung gehängt | 2055, 2064–2068 |
| Fehlertexte | `mpv konnte auf Monitor {i+1} nicht starten. <Log-Tail>` · `Einbetten in den Desktop fehlgeschlagen: {err}` · `mpv fehlt – bitte unter Einstellungen auf „Tools installieren“ klicken.` · `yt-dlp fehlt (für YouTube nötig) – …` · `Datei nicht gefunden: {src}` | 2028, 2046, 2070, 2085, 2042 |
| Absturz | Watchdog (1-s-Takt): Prozess beendet → bis **3 Neustarts in 120 s**; darüber `_drop()` und Meldung `Wallpaper auf Monitor {i+1} ist mehrfach abgestürzt und wurde gestoppt.` | 2155–2172, 2099–2107 |
| Manuell beenden | `terminate()`, `wait(3)`, sonst `kill()` | 2108–2116 |
| Pause-Befehl | IPC `set_property pause <bool>`; global zusätzlich `--pause` beim Start, wenn pausiert | 1928–1929, 2146–2151 |
| Lautstärke | IPC `volume` + `mute`; 0 ⇒ stumm | 2125–2128 |

### Exakte Grundkommandozeile (`_base_cmd`, 1887–1935)

```
mpv --no-config --force-window=immediate --no-border --no-osc
    --osd-level=<0|1> --no-input-default-bindings --window-dragging=no
    --input-cursor=no --loop-file=inf --keep-open=yes
    --image-display-duration=inf --stop-screensaver=no --hwdec=auto-safe
    --audio-display=no --scale=bilinear --cscale=bilinear --dscale=bilinear
    --dither=no --correct-downscaling=no --interpolation=no --deband=no
    --framedrop=vo --sub-auto=no --sid=no --demuxer-max-bytes=32MiB
    --demuxer-max-back-bytes=8MiB --volume=<0..100> --mute=<yes|no> --ytdl=yes
    --ytdl-format=<siehe unten> --ytdl-raw-options=no-playlist=
    --no-terminal --msg-level=all=warn
```

| Zusatz | Bedingung | Zeilen |
| --- | --- | --- |
| `--video-sync=audio` | Lautstärke > 0 | 1913–1914 |
| `--aid=no --ao=null --video-sync=desync` | Lautstärke = 0 (keine Audiospur laden) | 1915–1917 |
| `--script-opts=ytdl_hook-ytdl_path=<pfad>` | yt-dlp gefunden; Backslashes → `/` | 1918–1919 |
| `--script=<FPS-Lua>` + `--script-opts-append=wallura-fps=<n>` + `…wallura-hflip=<yes|no>` | `fps_limit > 0` oder `flip` | 1920–1926 |
| `--speed=<0.5…2.0>` | ≠ 1.0 | 1927–1928 |
| `--video-rotate=180` | `rotate180` | 1929–1930 |
| `--saturation=-100` | `grayscale` | 1931–1932 |
| `--brightness=<dim-100>` | `0 < brightness < 100` | 1933–1935 |
| `--panscan=1.0` | `fit == "cover"` (Standard) | 1936–1937 |
| `--keepaspect=no` | `fit == "stretch"` | 1938–1939 |
| *(nichts)* | `fit == "contain"` („Einpassen (Balken)“) | – |
| `--cache=no` | lokale Datei | 2053 |
| `--pause` | manuell pausiert oder Auto-Pause aktiv | 1940–1941 |

`--ytdl-format`: mit Ton `bv*[height<=?<q>]+ba/b[height<=?<q>]/b`, ohne Ton `bv*[height<=?<q>]/b[height<=?<q>]/b`; `q` aus `cfg["quality"]` (Standard `"1080"`). (1905–1912)

`--osd-level`: `1`, wenn ein Widget aktiv ist (`music`, `battery`, `ping`), sonst `0`. (1895, 1943–1946)

FPS-Lua (`FPS_LUA`, 1459–1479): setzt `vf` auf `fps=<limit>` nur wenn `container-fps > limit + 1` (kein Ruckeln bei 24/30 fps), kombiniert mit `hflip`; bei `limit = 0` keine Begrenzung.

## 4. Pausieren

| Auslöser | Erkennung | Zeilen |
| --- | --- | --- |
| Manuell | `Player.set_manual_pause()`; Tray/Knopf/Hotkey Leertaste | 2130–2132, 4759–4768 |
| Vollbild-App | Vordergrundfenster sichtbar, nicht minimiert, Klasse nicht in `{Progman, WorkerW, Shell_TrayWnd, Shell_SecondaryTrayWnd, mpv, XamlExplorerHostIslandWindow, Windows.UI.Core.CoreWindow}`, Fensterrechteck deckt das Monitorrechteck vollständig ab | 1373–1387 |
| Windows gesperrt | `OpenInputDesktop(0, False, DESKTOP_READOBJECTS)`; kein Handle ⇒ gesperrt/UAC | 1406–1416 |
| Akku | `GetSystemPowerStatus`; `ACLineStatus == 0` ⇒ Akkubetrieb | 1389–1404 |
| Nur verdeckter Monitor | Vordergrundfenster **maximiert** (`IsZoomed`) und nicht in Skip-Liste → nur der betroffene Monitor wird pausiert; beim Verlassen weiter | 1418–1433, 2172–2180 |
| Config-Schalter | `pause_fullscreen` (Standard **True**), `pause_battery` (Standard **False**) | 259, 265 |
| Intervall | Watchdog-Takt **1 s** | 2153–2155 |
| Texte | „Pause, wenn der Desktop verdeckt ist“ / „Spart Leistung bei Spielen, Vollbild-Apps und gesperrtem Windows.“ / „Im Akkubetrieb pausieren“ / „Spart Strom, sobald das Netzteil nicht angeschlossen ist.“ | 3552–3563 |
| Statusmeldungen | „Pausiert.“ / „Läuft weiter.“ / „Kein Wallpaper aktiv – zuerst eines anwenden.“ | 4762–4768 |

## 5. Automatischer Wechsel, Ruhezeiten, Tag/Nacht

| Thema | Verhalten | Zeilen |
| --- | --- | --- |
| Auswahl `rotate_min` | `Aus=0`, `Alle 5 Minuten`, `Alle 15 Minuten`, `Alle 30 Minuten`, `Jede Stunde=60`, `Alle 3 Stunden=180`; nur diese Werte werden akzeptiert | 242–243, 405–408 |
| Ablauf | `after(minutes*60*1000)` → `_rotate_tick`: **übersprungen**, wenn Vollbild-App aktiv oder Ruhezeit; sonst nächstes Element der Playlist; danach neu planen | 4051–4083 |
| Playlist | sichtbare Bibliothek (Filter/Suche); mit `fav_playlist=True` nur Favoriten (falls vorhanden) | 4030–4038 |
| Auswahlregel | Index des aktuell auf dem ersten Zielmonitor laufenden Eintrags + 1, sonst erster Eintrag | 4075–4084 |
| Ruhezeiten | `quiet_hours=True` ⇒ 22–7 Uhr kein automatischer Wechsel | 4061–4064 |
| Hinweis | `notify_rotate=True` ⇒ Tray-Hinweis `Wechsel: <Titel, 40 Zeichen>` | 4080–4082 |
| Nacht-Wallpaper | `night_id`; aktiv **20–7 Uhr**; prüft alle **5 Minuten**; nur wenn überhaupt ein Wallpaper läuft; sichert `assign`, setzt Zielmonitore auf das Nacht-Wallpaper, stellt beim Ende die Sicherung wieder her; Status „Nacht-Wallpaper aktiv: …“ / „Tag-Wallpaper wieder aktiv.“ | 4086–4113 |
| Nacht-Auswahl | Dropdown „Tag/Nacht-Wallpaper“ mit „Aus“ + ersten 60 Bibliothekseinträgen (Titel auf 28 Zeichen gekürzt, bei Doppelung 22 Zeichen + ID-Präfix) | 3411–3423, 4156–4161 |
| Zufall beim Start | `random_start` ⇒ in `__init__` ein zufälliges Element allen Monitoren zuweisen und speichern | 2902–2910 |
| Zufall manuell | `random_wallpaper()` aus sichtbarer Auswahl, `random_favorite()` nur Favoriten; ohne Treffer „Keine Wallpaper in der aktuellen Auswahl.“ / „Keine Favoriten in der aktuellen Auswahl.“ | 3987–4010 |
| „Nächstes“ | Playlist, sonst ganze Bibliothek; bei leerer Liste passiert nichts | 4748–4757 |

## 6. Tools (mpv, yt-dlp)

| Thema | Verhalten | Zeilen |
| --- | --- | --- |
| Suchreihenfolge | `%APPDATA%\Wallura\tools\<name>.exe`, dann `<Programmordner>\tools\<name>.exe`, dann Programmordner, dann `%LOCALAPPDATA%\Microsoft\WinGet\Links`, zuletzt `shutil.which(name)` | 866–874, 66–68 |
| yt-dlp-Installation | Download `https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe` (Timeout 180 s) → `tools/yt-dlp.exe.tmp` → atomar ersetzen; Meldung „yt-dlp aktualisiert“ / „yt-dlp-Download fehlgeschlagen (…)“ | 1175–1191 |
| mpv-Installation | Nur wenn mpv fehlt: `winget install -e --id shinchiro.mpv …`, sonst `winget install -e --name mpv …`, Timeout 900 s, jeweils `--accept-source-agreements --accept-package-agreements`; nach jedem Versuch erneut suchen, Erfolg bricht ab | 1192–1203 |
| mpv-Fehlertext | „mpv konnte nicht installiert werden – mpv.exe bitte manuell nach `<tools>` kopieren“ | 1202–1204 |
| Sammelmeldung | Rückgabe als ` · `-verbundene Liste (z. B. „yt-dlp aktualisiert · mpv installiert“); wird als Statuszeile gesetzt | 1204, 5069–5073 |
| Werkzeugzeile | „mpv: gefunden · yt-dlp: fehlt“ | 5123–5124 |
| Banner | Nur wenn etwas fehlt: „Fehlt noch: mpv, yt-dlp“ mit Knopf „Tools installieren“; sonst ausgeblendet | 5114–5121, 3251–3258 |
| Knopf | Einstellungen → „Tools & Updates“ → „Installieren / aktualisieren“; läuft im Hintergrund-Thread | 3577–3580, 5067–5073 |
| ffmpeg | Wird nicht installiert, nur gesucht (`find_tool("ffmpeg")`); vorhanden ⇒ yt-dlp darf Video+Audio zusammenführen und `--merge-output-format mp4` | 1147–1156 |

## 7. Autostart

| Thema | Verhalten | Zeilen |
| --- | --- | --- |
| Ort | `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run` (`RUN_KEY`) | 2208–2209 |
| Wertname | `Wallura` (= `APP_NAME`), Typ `REG_SZ` | 2221 |
| Kommando (gebaut) | `"<Wallura.exe>" --minimized` | 2213–2215 |
| Kommando (Quellcode) | `"<pythonw.exe>" "<wallura.py>" --minimized` (pythonw, falls vorhanden) | 2216–2219 |
| Ausschalten | `DeleteValue(APP_NAME)`, `FileNotFoundError` wird ignoriert | 2223–2227 |
| Migration | Existiert der alte Wert `LiveWall`, wird er gelöscht und `set_autostart(True)` neu gesetzt (zeigt auf die aktuelle Version) | 2228–2240 |
| Anzeige | Schalter „Mit Windows starten“ liest `is_autostart()` (nur Existenz des Werts), Beschreibung „Wallura startet im Hintergrund (Tray-Symbol).“ | 2242–2251, 3556–3559 |
| Fehler | „Autostart ging nicht: …“ als Fehlerstatus; `cfg["autostart"]` wird nur bei Erfolg gespeichert | 5060–5066 |
| Startverhalten | `--minimized` ⇒ Fenster wird nach dem Aufbau `withdraw()`; Wallpaper startet trotzdem. Bei `boot` (Autostart) wartet der Start-Thread `wait_for_shell(120)` + 3 s und versucht bis zu 4× im 10-s-Abstand | 6782, 2956, 2965–2974 |

## 8. Tray

Einträge in genau dieser Reihenfolge (`_setup_tray`, 6703–6725):

| # | Text | Aktion | Bedingung |
| --- | --- | --- | --- |
| 1 | „Wallura öffnen“ | Fenster zeigen (`deiconify`, `lift`, `focus_force`) | Standardeintrag (Doppelklick) |
| 2 | „Anmelden“ / „Abmelden“ | `login` bzw. `logout` | Text je nach Gastmodus |
| 3 | „Pause“ / „Fortsetzen“ | `toggle_pause` | Text je nach `player.paused_manual` |
| 4 | „Update v<Version> installieren“ | `install_update` | nur sichtbar, wenn `update_file` gesetzt |
| 5 | „Nächstes Wallpaper“ | `next_wallpaper` | – |
| 6 | „★ Nächstes Favorit“ | `rotate_favorite` | – |
| 7 | „🎲 Zufälliges Wallpaper“ | `random_wallpaper` | – |
| 8 | „Wallpaper stoppen“ | `stop_wallpaper` | – |
| 9 | *(Trenner)* | – | – |
| 10 | „Beenden“ | `quit_app` | – |

- Symbol: `pystray.Icon(APP_NAME, make_icon(), "Wallura", menu)` – Tooltip **„Wallura“**, Icon in der gewählten Farbe (`cfg["icon"]`). (6720)
- Schließen des Fensters (`WM_DELETE_WINDOW`) → `hide_to_tray()`; ohne Tray-Symbol wird stattdessen beendet, damit das Fenster nicht unerreichbar bleibt. (2950, 6728–6733)
- Hinweise über Tray: `tray.notify(text, APP_NAME)` (Wechsel-Hinweis); Fehler bleiben still. (4069–4074)

## 9. Einzelinstanz, Priorität, Protokolle

| Thema | Verhalten | Zeilen |
| --- | --- | --- |
| Einzelinstanz | `CreateMutex(None, False, "Local\\Wallura_SingleInstance")`; bei `ERROR_ALREADY_EXISTS` kehrt `main()` sofort zurück – **ohne** das laufende Fenster zu aktivieren | 6771–6774 |
| Priorität | mpv startet mit `BELOW_NORMAL_PRIORITY` (`0x00004000`) | 2056–2057, 248 |
| Fehlerprotokoll | `sys.excepthook = log_exception` → `%APPDATA%\Wallura\error.log`, Zeitstempel + Traceback; zusätzlich normaler stderr-Output | 85–99, 102 |
| Server-Hinweise | `cloud_log()` schreibt „Kontenliste: …“ in dieselbe `error.log` | 723–730 |
| Datenordner | `%APPDATA%\Wallura` mit `downloads`, `thumbs`, `tools`, `update`; einmaliger Umzug von `%APPDATA%\LiveWall`, falls Ziel noch fehlt | 71–84, 103–107 |
| Screenshots | mpv-IPC `screenshot-to-file <Pfad> window` → `%APPDATA%\Wallura\screenshots\Wallura-<JJJJMMTT-HHMMSS>-Monitor<n>.png`, danach Ordner öffnen; ohne laufendes Wallpaper: „Kein Wallpaper aktiv – Screenshot nicht möglich.“ | 2134–2144, 4284–4292 |
| Stoppen | `stop_wallpaper()`: gewählter Monitor oder alle; `assign` wird entsprechend geleert, danach Standbild zurück | 4420–4434 |

## 10. Sichtbare Steuerung (für den Nachbau relevant)

| Ort | Inhalt | Zeilen |
| --- | --- | --- |
| Untere Leiste | „JETZT LÄUFT“ + Titel bzw. „Nichts aktiv“, Statuszeile („Bereit.“), Fortschrittsbalken (nur beim Download sichtbar) | 3669–3682 |
| Knöpfe | „Pause“/„Weiter“ (80×32), „Nächstes“ (88×32), „■  Alle stoppen“ (140×32, Danger) | 3683–3691 |
| Lautstärke | Schieber 0–100 + „<n> %“; Speichern 400 ms verzögert; Wechsel stumm↔Ton startet das Wallpaper neu | 3693–3700, 5023–5037 |
| Startmeldung | „Starte „<Titel>“ …“ → „Aktiv: <Titel>“ (+ „ (Monitor n)“) und Hinweis „▶  Läuft jetzt: <Titel>“; Trefferzähler `plays` +1 bei Erfolg | 4393–4419 |
| Stoppen | „Wallpaper gestoppt.“ bzw. „Monitor n gestoppt.“ | 4420–4434 |
| Sektion „Wiedergabe“ (3373) | Anpassung (`Füllen (zuschneiden)`/`Einpassen (Balken)`/`Strecken`), Max. FPS, Automatisch wechseln, Geschwindigkeit, Helligkeit, Bild spiegeln, Bild um 180° drehen, Schwarzweiß, Tag/Nacht-Wallpaper, Max. Qualität (720/1080/1440/2160) | 3374–3427 |
| Sektion „System“ | Pause bei verdecktem Desktop, Mit Windows starten, Ruhezeiten (22–7 Uhr), Im Akkubetrieb pausieren, Zufällig beim Start, Hinweis beim Wechsel | 3551–3570 |
| Premium-Sperre | `DESK_ID = "desk"` („Eigener Desktop“) nur für Premium/Admin; sonst „„Eigener Desktop“ ist ein Premium-Feature – ein Administrator kann dein Konto unter Einstellungen → Benutzer freischalten.“ | 149, 4394–4397, 4443–4448 |
