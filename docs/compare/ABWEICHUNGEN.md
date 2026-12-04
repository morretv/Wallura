# Rust-Fassung 4.0.0 – was gleich ist und was abweicht

Ausgangspunkt ist Tag `v2.3.0` (Python). Die Rust-Fassung liegt auf dem Branch `rust`.
Die Python-Fassung bleibt unverändert: `git switch v2.3.0` und `build_installer.bat`
baut weiterhin genau die 2.3.0.

## Aufbau

| Teil | Ort | Inhalt |
| --- | --- | --- |
| Gemeinsame Logik | `crates/wallura-core` | Einstellungen, Bibliothek, Konten, Admin-Client, Update, Werkzeuge, mpv-Argumente, Zeitpläne |
| Windows-Schicht | `crates/wallura-win` | Monitore, Einbetten ins Desktop-Fenster, DPAPI, Autostart, Job-Objekt |
| Oberfläche + Shell | `app/ui`, `app/src-tauri` | Tauri 2, WebView2, Tray, Einzelinstanz, Befehle |
| Installer | `Wallura-Rust.iss`, `build_rust.bat` | `tauri build`-Ersatz: `cargo build --release` + Inno Setup |

Die Oberfläche (`app/ui/index.html`, `app.css`, `tokens.css`, `app.js`) ist aus dem
Python-Programm übernommen; `tokens.css` ist byte-identisch zu `src/tokens.css`.

## Bewusst nicht übernommen (Vorgabe)

- Island-Taskbar (Notch), eigene Taskleiste, Seiten-Taskleiste
- Widgets auf dem Wallpaper (Musik, Akku, Ping), Day-Clock, Desk-Overlay
- Handy-Dashboard / Android-App

Diese Bereiche waren ausdrücklich nicht Teil des Ports. Ihre Einstellungen sind in
`app/ui/app.js` noch sichtbar (die Oberfläche sollte ja gleich aussehen), haben in der
Rust-Fassung aber **keine Wirkung**. Die Werte bleiben in `config.json` erhalten und
gehen beim Zurückwechseln zu 2.3.0 nicht verloren.

## Technische Unterschiede

- **TLS:** Netzwerkzugriffe laufen unter Windows über Schannel (Windows-Zertifikats-
  speicher) statt über rustls/ring. Damit braucht der Windows-Build weder NASM noch
  einen C-Compiler; die Linux-Tests benutzen weiter rustls.
- **Config:** Unbekannte Schlüssel auf oberster Ebene bleiben erhalten, unbekannte
  Unterschlüssel innerhalb bekannter Objekte werden verworfen (wie in 2.3.0).
  `current` wird beim Laden zu `assign` migriert, `cloud_token` entfernt.
- **Admin:** Adminrechte hängen ausschließlich am Server-Token
  (`docs/ADMIN-FEHLER.md`); die lokale Rolle ist immer `user`.
- **Update:** gleicher Ablauf und gleiche Installer-Argumente
  (`/VERYSILENT /SUPPRESSMSGBOXES /NORESTART`), gleicher Dateiname
  `Wallura-Setup-<version>.exe`.
- **Version:** 4.0.0 in `Cargo.toml`, `tauri.conf.json` und `APP_VERSION`.

## Werte-Abgleich mit dem Repo (Tag v2.3.0)

`app/ui/tokens.css` und `app/ui/app.css` wurden programmatisch gegen die Werte in
`wallura.py` geprüft (nicht gegen Screenshots):

- **14 Farben** (`ACCENT`, `ACCENT_HOVER`, `ACCENT_DIM`, `ON_ACCENT`, `BG`, `SURFACE`,
  `SURFACE2`, `SURFACE3`, `BORDER`, `TEXT`, `MUTED`, `DANGER_TEXT`, `STATUS_OK`,
  `STATUS_ERR`): alle gleich.
- **Fenster:** `geometry("1280x860")`, `minsize(1120, 700)` – gleich.
- **Maße:** `SIDEBAR_W = 252`, `CARD_RADIUS = 18`, `BTN_RADIUS = 11` – gleich.
- **Schriftgrößen:** 9, 10, 11, 12, 13, 14, 18, 19, 20, 22, 28 px – jetzt alle als
  Token vorhanden bzw. verwendet.

Dabei korrigiert (waren vorher geschätzt):

| Stelle | vorher | 2.3.0 |
| --- | --- | --- |
| Überschrift einer Einstellungs-Box | 15 px | `ui_font(18, "bold")` – 18 px |
| Knopf im Konto-/Monitor-Kasten | 36 px | `height=30` |
| Schriftgröße 10 px (Version, Quellzeile) | fehlte als Token | eigener Token `--font-size-tiny` |
| Seitenüberschrift | 28 px fest | Token `--font-size-page` |

Außerdem fehlten die **Vorschaubilder in der Bibliothek**: `app.js` liest `item.thumb`,
`state_json()` lieferte das Feld aber nie. Neuer Befehl `thumb(id)` gibt das JPEG als
data-URI zurück (WebView2 lädt keine Dateipfade), `app.js` holt es je Karte einmal und
cacht es.

## Geprüft (in dieser Linux-Umgebung möglich)

- `cargo test -p wallura-core`: 66 Tests grün (Einstellungen, Konten, Bibliothek,
  Admin, Update, Werkzeuge, mpv-Argumente, Zeitpläne).
- `cargo clippy -p wallura-core --all-targets -- -D warnings`: ohne Befund.
- `cargo check -p wallura-core -p wallura-win --target x86_64-pc-windows-gnu`: grün.
- `cargo check --manifest-path app/src-tauri/Cargo.toml --target x86_64-pc-windows-gnu`:
  grün – die komplette Shell inklusive aller 34 `invoke`-Befehle typprüft.
- `node --check app/ui/app.js`: Syntax in Ordnung.
- **Release-Build für Windows**: `cargo build --release --target x86_64-pc-windows-gnu`
  mit MinGW 16 (Cross-Toolchain auf Linux) → `Wallura.exe`, PE32+ GUI x86-64, 4,0 MB,
  `.rsrc` mit Icon und Manifest, Oberfläche als Ressource eingebettet.
- **Oberfläche gerendert** (Chromium, Fenster 1280×860, `app/ui` unverändert, nur
  `invoke()` gegen Beispieldaten aus `Config::default()` getauscht): Bibliothek mit
  8 Karten in 3 Spalten, Einstellungen mit 8 Abschnitten und 47 Zeilen, „Eigener
  Desktop“ im Gastmodus, Anmelde- und Administrator-Dialog. Titel 28 px, kein
  waagerechter Überlauf. Bilder: `docs/compare/vorschau-1280-*.png`.
- **WebView2-Loader**: `webview2-com-sys` verlinkt ihn bei `target_env = "gnu"`
  dynamisch (nur MSVC linkt statisch). `build_rust.bat` kopiert `app\win64\WebView2Loader.dll`
  deshalb mit nach `dist\rust\`, der Installer nimmt sie über `dist\rust\*` mit.

Der Windows-Build beweist, dass Linken, Ressourcen und Einbetten funktionieren. Er
beweist nicht, dass die App unter Windows startet, das Tray-Symbol erscheint und mpv
eingebettet wird – dafür fehlt in dieser Umgebung Windows selbst.

## Noch nicht geprüft (braucht einen echten Windows-PC)

1. Start, Tray-Menü, Einzelinstanz, `--minimized`, Autostart-Eintrag.
2. mpv pro Monitor, Einbetten in Progman/WorkerW, Pause bei Vollbild/Sperre/Akku,
   Absturz-Neustart, Screenshot.
3. Oberfläche in WebView2 selbst: Die HTML-Fassung ist bei 1280×860 gerendert und
   geprüft, das Fenster unter Windows (WebView2, DPI-Skalierung) nicht.
4. Anmeldung, Konten, Admin-Anmeldung gegen den echten Server, `tools/admin_selftest.ps1 -Full`.
5. Update: Download, Prüfsumme, stiller Installer, Neustart.
6. Installer: `build_rust.bat` → `installer\Wallura-Setup.exe`, Installation,
   Deinstallation, Übernahme der Daten aus `%APPDATA%\Wallura`.

## Bekannte Lücken

- Die unter „Bewusst nicht übernommen“ genannten Einstellungen sind wirkungslos.
- `tests/` und `src/Wallura.*` im Arbeitsbaum stammen nicht aus diesem Port
  (C#-Reste) und gehören nicht zum Rust-Build.
