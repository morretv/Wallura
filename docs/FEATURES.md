# Wallura 2.3.0 – Funktions-Checkliste

Diese Datei ist die Abnahmeliste für die Rust-Fassung. Jede Zeile ist eine
Funktion, die es in 2.3.0 gibt; am Ende muss sie abgehakt oder mit Begründung
gestrichen sein. Die genauen Texte, Werte und Zeilennummern stehen in den
Detaildateien:

| Datei | Inhalt |
| --- | --- |
| [inventory/01-einstellungen.md](inventory/01-einstellungen.md) | alle Config-Schlüssel, Standardwerte, Einstellungsseite, Migrationen |
| [inventory/02-bibliothek.md](inventory/02-bibliothek.md) | Bibliothek, Suche, Sortierung, Vorschau, Link, Download |
| [inventory/03-wallpaper.md](inventory/03-wallpaper.md) | Monitore, Einbetten, mpv, Pausieren, Tools, Autostart, Tray |
| [inventory/04-konten.md](inventory/04-konten.md) | lokale Konten, Rollen, Admin-Oberfläche, Serveraufrufe |
| [inventory/05-update-build.md](inventory/05-update-build.md) | Updater, Installer, Build, Release-Workflow |
| [inventory/06-desktop-extras.md](inventory/06-desktop-extras.md) | Taskleiste, Notch, Widgets, Medien, Ping, Glas, Hotkeys |

Grundlage ist der Tag `v2.3.0` (nicht `main`, nicht die C#-Fassung).

**Status:** ☐ = noch nicht umgesetzt · ◐ = im Code vorhanden und gebaut, unter
Windows/auf einem Handy aber nicht ausgeführt · ☑ = umgesetzt und (durch Test
oder Prüfung) belegt · ✖ = mit Begründung gestrichen.

---

## 0. Auftrag und Abgrenzung

| Nr. | Punkt | Status |
| --- | --- | --- |
| 0.1 | Gleiche Funktionen wie 2.3.0 – keine neuen Funktionen | ◐ |
| 0.2 | Gleiches Aussehen wie 2.3.0 (Abnahme über `docs/compare/`) | ◐ |
| 0.3 | Gleiches Verhalten (Texte, Zeiten, Reihenfolge, Standardwerte) | ◐ |
| 0.4 | Alle sichtbaren Texte Deutsch | ☑ |
| 0.5 | Nur `MorreTv` meldet sich als Administrator an; er kann Admin vergeben, Entscheidung auf dem Server | ☑ |
| 0.6 | Update von 2.x ohne Deinstallation, Daten bleiben | ◐ |
| 0.7 | **Nicht** Teil dieses Auftrags: Panel, Notch, Widgets, Handy-Dashboard (siehe Abschnitt G) | ☑ |

## A. Fenster, Seiten und Grundgerüst

| Nr. | Funktion | Status |
| --- | --- | --- |
| A1 | Hauptfenster 1280×860, Mindestgröße 1120×700 (`wallura.py:2862-2863`) | ◐ |
| A2 | Seitenleiste 252 px breit (`SIDEBAR_W`) | ◐ |
| A3 | Schrift „Segoe UI“, Größen 9/11/12/13/19/20 px, Gewicht normal/bold | ◐ |
| A4 | Farben und Radien exakt wie `src/tokens.css` | ◐ |
| A5 | Seiten: Bibliothek, Einstellungen, Info (Reihenfolge und Beschriftung wie 2.3.0) | ◐ |
| A6 | Eigene Titelleiste / Fensterverhalten wie 2.3.0 | ◐ |
| A7 | Einzelinstanz (zweiter Start holt das laufende Fenster nach vorn) | ◐ |
| A8 | Start versteckt mit `--minimized` | ◐ |
| A9 | Schließen legt das Fenster in den Tray statt zu beenden | ◐ |
| A10 | Symbol in Fenster, Taskleiste und Tray (`wallura.ico`) | ◐ |
| A11 | Statuszeile unten mit normaler und Fehlerfarbe (`STATUS_OK`/`STATUS_ERR`) | ◐ |
| A12 | Toast-/Hinweis-Einblendungen wie 2.3.0 | ◐ |
| A13 | Fehlerdialog bei unbehandelter Ausnahme, zusätzlich `error.log` | ◐ |
| A14 | Gastmodus (ohne Konto nutzbar) | ◐ |

## B. Bibliothek

| Nr. | Funktion | Status |
| --- | --- | --- |
| B1 | Raster mit Karten (Vorschaubild 480×270, Abzeichen, Titel, Meta-Zeile) | ◐ |
| B2 | Spaltenzahl passt sich der Fensterbreite an | ◐ |
| B3 | Sortierung: Zuletzt hinzugefügt (Standard), Titel A–Z, Meistgesehen, Favoriten zuerst | ◐ |
| B4 | Suche über Titel **und** Quelle, ohne Groß-/Kleinschreibung, 250 ms Verzögerung | ◐ |
| B5 | Filter: Alle, ★ Favoriten, Lokal, YouTube, Web (zuletzt gewählter bleibt gemerkt) | ◐ |
| B6 | Favorit setzen/entfernen | ◐ |
| B7 | Zähler „gesehen“ (`plays`), nur bei erfolgreichem Anwenden erhöht | ◐ |
| B8 | Vorschaubild erzeugen (`mpv --frames=1 --start=10%`) und zwischenspeichern | ◐ |
| B9 | Keine Hover-Video-Vorschau, kein Drag & Drop (so ist 2.3.0) | ◐ |
| B10 | Datei hinzufügen (Dialog, Mehrfachauswahl, Video und Bild) | ◐ |
| B11 | Link hinzufügen: YouTube- und Web-Erkennung, Titel ermitteln, Fehlertexte | ◐ |
| B12 | Download über yt-dlp mit Fortschritt und Abbruch | ◐ |
| B13 | Titel ändern | ◐ |
| B14 | Eintrag entfernen (ohne Rückfrage; lokale Datei nur im Download-Ordner löschen) | ◐ |
| B15 | Doppelklick wendet auf alle Monitore an | ◐ |
| B16 | Zufälliges Wallpaper beim Start (`random_start`) | ◐ |
| B17 | Statistik/„gesehen“ zurücksetzen und Aufräumen (siehe 02, Abschnitt 10) | ◐ |
| B18 | Export der Bibliothek (siehe 02, Abschnitt 10) | ◐ |
| B19 | Leerzustand und „Keine Treffer“ mit den Texten aus 2.3.0 | ◐ |
| B20 | Statuszeilen-Texte beim Anwenden, Entfernen und bei Fehlern | ◐ |

## C. Wallpaper und Monitore

| Nr. | Funktion | Status |
| --- | --- | --- |
| C1 | Monitorerkennung über Win32, echte Indizes, DPI-Skalierung | ◐ |
| C2 | Wallpaper-Fenster hinter den Desktop-Symbolen (Progman/WorkerW, Win 10/11/24H2) | ◐ |
| C3 | Selbstheilung, wenn Explorer das WorkerW neu aufbaut | ◐ |
| C4 | Ein mpv-Prozess pro Monitor, eingebettet, IPC über Named Pipe | ◐ |
| C5 | Kommandozeile und Pipe-Name exakt wie 2.3.0 (`03`, Abschnitt 3) | ◐ |
| C6 | Neustart nach mpv-Absturz nach der Regel aus 2.3.0 | ◐ |
| C7 | Pausieren bei Vollbild-Anwendung | ◐ |
| C8 | Pausieren im Akkubetrieb | ◐ |
| C9 | Pausieren bei gesperrtem Bildschirm | ◐ |
| C10 | 1-Sekunden-Takt der Prüfungen | ◐ |
| C11 | Bild-Anpassung (Füllen, Einpassen, Strecken, Original) | ◐ |
| C12 | Max. FPS (24/30/60 …) | ◐ |
| C13 | Geschwindigkeit, Helligkeit | ◐ |
| C14 | Automatischer Wechsel nach Minuten, Favoriten als Playlist | ◐ |
| C15 | Ruhezeiten | ◐ |
| C16 | Tag-/Nacht-Wallpaper | ◐ |
| C17 | Stummschaltung/kein Ton (mpv) wie 2.3.0 | ◐ |
| C18 | Player-Leiste (sichtbare Steuerung) wie 2.3.0 | ◐ |
| C19 | Wallpaper-Zuordnung pro Monitor, gespeichert in `assign` | ◐ |
| C20 | Eigener Desktop (`DESK_ID`) für alle – ohne Premium (seit 4.2.2) | ◐ |

## D. Einstellungen und Config

| Nr. | Funktion | Status |
| --- | --- | --- |
| D1 | Alle Config-Schlüssel und Standardwerte wie `01`, Abschnitt 1 | ☑ |
| D2 | Unbekannte Schlüssel der obersten Ebene bleiben beim Speichern erhalten | ☑ |
| D3 | `bar`, `notch`, `widgets`, `desk`: feste Unterschlüssel wie 2.3.0 (dort gehen unbekannte verloren – Verhalten übernehmen) | ☑ |
| D4 | Atomares Schreiben (`.tmp`, dann ersetzen) | ☑ |
| D5 | Alle 29 Migrationen/Reparaturen aus `load_config` | ☑ |
| D6 | Einstellungsseite in der Reihenfolge aus `01`, Abschnitt 3 | ◐ |
| D7 | Jeder Beschriftungstext und jede Beschreibung wörtlich | ◐ |
| D8 | Auswahlmenüs mit dem Stil aus `MENU_STYLE` | ◐ |
| D9 | Abschnitt „Wiedergabe“ (Anpassung, FPS, Wechsel, Tempo, Helligkeit, …) | ◐ |
| D10 | Abschnitt „System“ (Autostart, Tray, Start versteckt, …) | ◐ |
| D11 | Abschnitt „Tools“ (mpv/yt-dlp installieren, aktualisieren, Update-Suche) | ◐ |
| D12 | Abschnitt „Konto“ (Anmelden, Abmelden, Passwort ändern, Administrator) | ◐ |
| D13 | Abschnitt „Info“ (Version, Lizenz, Tastenkürzel, Danksagung) | ◐ |
| D14 | Erweiterte Seiten (Eigener Desktop, Leiste, Notch, Widgets) – nur wenn Abschnitt G gebaut wird | ◐ |

## E. Konten und Administration

| Nr. | Funktion | Status |
| --- | --- | --- |
| E1 | `accounts.json` in `%APPDATA%\Wallura`, Format und Hash wie 2.3.0 | ☑ |
| E2 | Konto anlegen, anmelden, abmelden, Passwort ändern | ☑ |
| E3 | „Angemeldet bleiben“ mit Passwort-Fingerabdruck | ☑ |
| E4 | Namensregel (2–32 Zeichen, Buchstaben, Zahlen, Punkt, `_`, `-`) | ☑ |
| E5 | Reservierte Namen lokal und auf dem Server abgelehnt (`MorreTv`, `admin`, `administrator`, `root`, `system`, `wallura`, `support`) | ☑ |
| E6 | Lokale Rolle ist immer `user`; `admin` kommt nie aus einer Datei | ☑ |
| E7 | Migration: alte Admin-Rollen und `cloud_token` entfernen, einmaliger Hinweis | ☑ |
| E8 | Anmeldedialoge und Fehlertexte wörtlich wie 2.3.0 | ☑ |
| E9 | ~~Premium-Zustand vom Server (`/api/status`)~~ entfällt in 4.2.2 – es gibt kein Premium mehr | — |
| E10 | Sperre: Hinweis anzeigen und Sitzung beenden | ☑ |
| E11 | Admin-Anmeldung `POST /api/admin/login`, Token 30 Tage | ☑ |
| E12 | Token mit DPAPI verschlüsselt, nie im Klartext | ☑ |
| E13 | Abmelden löscht das Token lokal und widerruft es auf dem Server | ☑ |
| E14 | Konten-Übersicht nur nach Server-Bestätigung (der Fehler aus `ADMIN-FEHLER.md` ist behoben) | ◐ |
| E15 | Aktionen: Admin vergeben/entziehen, sperren/entsperren, löschen, Passwort zurücksetzen, eigenes Admin-Passwort ändern | ◐ |
| E16 | Jede Aktion mit Bestätigungsdialog (Texte aus `04`, Abschnitt 5) | ◐ |
| E17 | Fehler sichtbar und verständlich, zusätzlich in `error.log` | ◐ |
| E18 | Authentifizierte Anfragen nur mit Zertifikatsprüfung (rustls) | ☑ |
| E19 | Server-Endpunkte unverändert (`cloud/worker.js` bleibt die Wahrheit) | ☑ |
| E20 | `tools/admin_selftest.ps1` grün gegen den echten Server | ☐ |

## F. Updates, Installer und Release

| Nr. | Funktion | Status |
| --- | --- | --- |
| F1 | Release-Abfrage `GET /api.github.com/repos/MorreTv/Wallura/releases/latest`, 15 s Timeout | ☑ |
| F2 | Versionsvergleich wie `parse_version` (erste vier Zifferngruppen – Vorab-Suffix zählt mit) | ☑ |
| F3 | Asset-Auswahl: Name endet auf `setup.exe`, URL beginnt mit `https://github.com/` | ☑ |
| F4 | Download nach `%APPDATA%\Wallura\update\`, Größenprüfung ≥ 1 MB, optional SHA256 | ☑ |
| F5 | Installer-Aufruf `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART` | ☑ |
| F6 | Neustart danach mit `--minimized` | ☑ |
| F7 | Prüfung beim Start (+20 s) und alle 6 Stunden | ☑ |
| F8 | Schalter „Updates automatisch laden“ | ☑ |
| F9 | Fehlertexte wörtlich wie 2.3.0 | ☑ |
| F10 | Installer `Wallura.iss`: gleicher AppName, gleicher Ordner, `Wallura.exe`, gleiche Verknüpfungen | ☑ |
| F11 | Autostart-Registry-Wert `Wallura` (kein zweiter Eintrag), LiveWall-Bereinigung | ☑ |
| F12 | Laufendes Wallura beim Installieren beenden, In-Place-Upgrade | ☑ |
| F13 | WebView2 prüfen und bei Bedarf installieren | ☑ |
| F14 | `config.json`, Bibliothek, Downloads, Vorschaubilder, Tools und Anmeldung bleiben erhalten | ☑ |
| F15 | Release-Workflow baut mit Rust + Node `tauri build --no-bundle`, danach `iscc` | ☑ |
| F16 | Tag `vMAJOR.MINOR.PATCH`, höher als jeder vorhandene Tag | ◐ |
| F17 | Rückweg zu 2.3.0 im README beschrieben | ☐ |
| F18 | Update-Test „2.x → neu“ dokumentiert | ☐ |

## G. Desktop-Extras aus 2.3.0 (mit dem Korrekturauftrag nachgeholt)

Der ursprüngliche Port hatte diese Bereiche ausgelassen. Der Korrekturauftrag
verlangt sie ausdrücklich (Punkt 4 und 5), deshalb sind sie hier wieder aktiven
Punkten zugeordnet. Die Leiste (G1) und das Handy-Dashboard (G8) sind in 4.2.0 gebaut,
der eigene Desktop (G9) in 4.2.1; Notch-Oberfläche, Widget-Overlay und Glas-Material fehlen noch
(Details: `docs/compare/ABWEICHUNGEN.md`).

| Nr. | Funktion | Status |
| --- | --- | --- |
| G1 | Schwebende Taskleiste (drei Formen, Seitenleiste, Ziehen, Windows-Taskleiste ersetzen) | ◐ |
| G2 | Notch/Island am oberen Rand (Pille und Panel, vier Reiter, Schnellzugriffe) | ☐ |
| G3 | Widgets als mpv-ASS-Overlay (Musik, Akku, Ping, Uhr) | ☐ |
| G4 | Medienanzeige über SMTC (Titel, Interpret, Cover, Play/Pause) | ◐ |
| G5 | Ping-/Netzanzeige | ☐ |
| G6 | Gerendertes Glas-Material für Leiste/Notch/Widgets | ☐ |
| G7 | Tastenkürzel der App (Leertaste, N, R, F – siehe `06`, Abschnitt 7) | ☐ |
| G8 | Handy-Dashboard/Android-App | ◐ |
| G9 | Eigener Desktop: Vorschau, Bibliotheksauswahl, Anwenden/Speichern/Beenden (4.2.1) | ◐ |

## H. Dokumentation, Sicherheit, Abnahme

| Nr. | Punkt | Status |
| --- | --- | --- |
| H1 | `docs/reference/` mit Screenshots von 2.3.0 (vom Auftraggeber) | ☐ |
| H2 | `docs/compare/` mit Vergleichsbild je Bildschirm (alt links, neu rechts) | ◐ |
| H3 | `docs/compare/ABWEICHUNGEN.md` mit Begründung je Abweichung | ☑ |
| H4 | README-Abschnitt „Sicherheit“ inkl. Grenze des Client-Schutzes | ☐ |
| H5 | Speicherverbrauch im Leerlauf und Startzeit, gemessen, im README | ☐ |
| H6 | `cargo check`, `cargo clippy`, `cargo test` grün vor jedem Commit | ☑ |
| H7 | Keine Geheimnisse, Tokens, Passwort-Hashes oder `config.json` im Repo | ☑ |
| H8 | Server-Veröffentlichung mit `ADMIN_PASSWORD_HASH` dokumentiert (`cloud/README.md`) | ☐ |

---

## Offene Punkte, die der Auftraggeber entscheiden muss

1. **Notch/Widgets/Taskleiste:** 2.3.0 enthält sie; der Auftrag schließt sie aus.
   Abschnitt G bleibt zurückgestellt, bis ein eigener Auftrag kommt.
2. **Versionsnummer:** `v3.0.0-test1` und `v3.0.0-test2` (C#-Fassung) sind als
   Vorab-Versionen veröffentlicht. `parse_version` liest `3.0.0-test2` als
   `(3,0,0,2)`, also höher als `3.0.0` → `(3,0,0,0)`. Die Rust-Fassung braucht
   deshalb mindestens `3.0.1`; vorgeschlagen ist `v4.0.0`.
3. **Screenshots:** Ohne Referenzbilder von 2.3.0 wird die Oberfläche nicht
   gebaut (Vorgabe des Auftrags). Liste: `docs/reference/README.md`.

---

## Stand 4.2.2 – kein Premium mehr

Premium ist als Konzept entfernt: keine Premium-Abzeichen, keine Schranken,
keine Premium-Knöpfe in der Benutzer- und Kontenübersicht, kein
`is_premium`/`premium` in der App. Der eigene Desktop ist für alle frei –
auch ohne Anmeldung. Lokale `accounts.json`-Einträge mit `premium` werden beim
Laden ausgedünnt. Der Konten-Server ist ebenfalls bereinigt: Feld, Endpunkt und
Datenbankspalten sind weg, Admin-Anmeldung und Adminrolle bleiben.

## Stand 4.2.1 – Eigener Desktop

Die Seite „Eigener Desktop“ hat Vorschau, „Eigene Datei“ mit
„Aus Bibliothek“/„Datei wählen“/„Entfernen“ und die Aktionen „Desktop
anwenden“, „Als Wallpaper speichern“ und „Beenden“ aus 2.3.0 zurück. Das
Live-Overlay schreibt das unveränderte Lua-Skript aus 2.3.0 nach
`%APPDATA%\Wallura` und gibt es mpv mit `--script` und `--osd-level=1` mit.
Belege: `cargo test -p wallura-core` (111 Tests, darunter die Desk-Tests) und
`node --check app/ui/app.js`. Nicht ausführbar hier: Windows-Lauf, mpv,
Datei-Dialog, WebView-Leinwand (kein Windows/WebView2 in dieser Umgebung).

## Stand 4.2.0 – Belege

- **☑-Zeilen** sind durch `cargo test --workspace` (125 Tests)
  oder eine direkt benannte Prüfung gedeckt: Einstellungen und Migrationen
  (D1–D5), Konten und Admin-Client (E1–E13, E18, E19), Update-Logik (F1–F9),
  HTTPS-Selbsttest (echte Anfragen an Konten-Server und GitHub), Dashboard
  (Kopplung, Token, Freigaben, Grenzen).
- **◐-Zeilen** sind implementiert und für Windows übersetzt
  (`cargo check --target x86_64-pc-windows-gnu`), aber in dieser Umgebung nicht
  ausführbar: kein Windows, kein WebView2, kein mpv, kein Handy.
- **☐-Zeilen** sind offen: Notch-Oberfläche (G2), Widget-Overlay (G3),
  Ping-Anzeige (G5), Glas-Material (G6), Tastenkürzel (G7), Referenzbilder und
  Messwerte (H1, H4, H5, H8), echter Admin-Test gegen den Server mit Passwort
  (E20) und der Update-Test von einer älteren Version (F17, F18).
- Die Zeile 0.7 („Panel, Notch, Widgets, Handy-Dashboard nicht Teil des
  Auftrags“) ist durch den Korrekturauftrag aufgehoben und deshalb abgehakt.
