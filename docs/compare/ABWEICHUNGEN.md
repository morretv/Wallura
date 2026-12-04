# Rust-Fassung 4.2.0 – was gleich ist und was abweicht

Ausgangspunkt ist Tag `v2.3.0` (Python). Die Rust-Fassung liegt auf dem Branch
`rust`. Die Python-Fassung bleibt unverändert: `git switch v2.3.0` und
`build_installer.bat` baut weiterhin genau die 2.3.0.

4.1.0 enthielt Punkt 1–3 des Korrekturauftrags (HTTPS, Logo, Politur) und ist
als Zwischen-Release veröffentlicht; 4.2.0 ergänzt Leiste, Desktop-Elemente und
das Handy-Dashboard (Punkt 4 und 5).

## Aufbau

| Teil | Ort | Inhalt |
| --- | --- | --- |
| Gemeinsame Logik | `crates/wallura-core` | Einstellungen, Bibliothek, Konten, Admin-Client, Update, Werkzeuge, mpv-Argumente, Zeitpläne, **HTTPS-Client**, Layout-Dienst, Medien, Notch-/Widget-Logik |
| Windows-Schicht | `crates/wallura-win` | Monitore, Einbetten ins Desktop-Fenster, DPAPI, Autostart, Job-Objekt, **Taskleiste (`SHAppBarMessage`), offene Programme, SMTC, Akku, Glas** |
| Handy-Dashboard | `crates/wallura-dash`, `app/dash` | lokaler Server (axum/WebSocket) und mobile Web-App |
| Oberfläche + Shell | `app/ui`, `app/src-tauri` | Tauri 2, WebView2, Tray, Einzelinstanz, Befehle, Leisten-Fenster |
| Installer | `Wallura-Rust.iss`, `build_rust.bat` | `tauri build`-Ersatz: `cargo build --release` + Inno Setup |

Die Oberfläche (`app/ui/index.html`, `app.css`, `tokens.css`, `app.js`) ist aus dem
Python-Programm übernommen; `tokens.css` ist byte-identisch zu `src/tokens.css`.

## 1. HTTPS (Admin-Anmeldung, Konten, Updater, Downloads, Tools)

Die Meldung „Unknown Scheme: cannot make HTTPS request because no TLS backend is
configured“ kam vom Client: `ureq` war mit `default-features = false` und nur
`native-tls` gebaut, ohne `.tls_config()` benutzt es `NoTlsConfig`. Jetzt läuft
**jeder** Netzwerkzugriff über `wallura_core::http` (ein Client, rustls +
`rustls-platform-verifier`, also der Windows-Zertifikatsspeicher). Alle zwölf
Stellen, die Ursache und die Prüfungen stehen in `docs/ADMIN-FEHLER.md`,
Abschnitt 7. Der Dialog zeigt nur noch „Der Server ist nicht erreichbar. Prüfe
deine Internetverbindung.“; Technik landet in `error.log`.

## 2. Logo aus 2.3.0

`tools/make_icons.py` bildet beide Routinen aus 2.3.0 nach (`make_icon.py` für
EXE/Installer, `wallura.py:917 make_icon()` für App, Fenster und Tray) und
erzeugt eine mehrgrößige `.ico` (16–256 px) plus alle PNGs. Verwendet in
`bundle.icon`, `Wallura-Rust.iss` (`SetupIconFile`, Verknüpfungen), Tray,
Fenster-/Aufgabensymbol und als Logo in Kopfbereich, Dialogen und Favicon.
Vorher/Nachher: `docs/compare/logo/`.

## 3. Politur

Nur `app/ui/app.css`: sichtbare Fokusringe, 160–180 ms Übergänge, ruhigere
Zahlen (`tabular-nums`), kein Springen beim Scrollen (`scrollbar-gutter`),
`prefers-reduced-motion`. Keine Layout-, Farb-, Text- oder Funktionsänderung –
Details in `docs/compare/POLITUR.md`.

## 4. Schwebende Taskleiste und Desktop-Elemente

Die Leiste aus 2.3.0 ist als eigenes Tauri-Fenster umgesetzt
(`app/src-tauri/src/bar.rs`, `app/ui/bar.*`): drei Formen (Blase, Leiste,
Kreis), Seiten-Leiste links/rechts, Programmsymbole mit Klick/Minimieren,
Mini-Player, Status-Symbole, Ziehen mit gemerkter Position (`bar.x`/`bar.y`),
Monitor- und DPI-Wahl. Die Windows-Taskleiste wird per `SHAppBarMessage`
ausgeblendet; der vorherige Zustand liegt in `bar_taskbar.json` und wird beim
Beenden **und beim nächsten Start nach einem Absturz** wiederhergestellt. Das
Fenster ist rahmenlos, immer vorne, ohne Fokusklau (`WS_EX_NOACTIVATE`,
`WS_EX_TOOLWINDOW`) und versteckt sich bei Vollbild-Apps. Die Positionen kommen
aus dem Layout-Dienst (`crates/wallura-core/src/layout.rs`) mit
Überlappungstests für 1280×720, 1920×1080, 2560×1440, 3840×2160 und 1080×1920.

## 5. Handy-Dashboard

Mobile Web-App plus lokaler Server, standardmäßig aus, Kopplung per QR/
Einmal-Code, Token je Gerät, Freigabeliste, Bestätigung, Rate-Limit, Protokoll.
Die vorhandene Android-App ist ein eigenständiger Wallpaper-Client und kein
Dashboard – deshalb keine neue APK. Details: `docs/HANDY-DASHBOARD.md`.

## Technische Unterschiede

- **TLS:** rustls mit `rustls-platform-verifier` (Windows-Zertifikatsspeicher)
  in **einem** gemeinsamen Client (`wallura_core::http`). Der Windows-Build
  braucht dafür NASM; der Release-Workflow installiert es.
- **Config:** Unbekannte Schlüssel auf oberster Ebene bleiben erhalten,
  unbekannte Unterschlüssel innerhalb bekannter Objekte werden verworfen (wie in
  2.3.0). `current` wird beim Laden zu `assign` migriert, `cloud_token` entfernt.
- **Admin:** Adminrechte hängen ausschließlich am Server-Token
  (`docs/ADMIN-FEHLER.md`); die lokale Rolle ist immer `user`.
- **Update:** gleicher Ablauf und gleiche Installer-Argumente
  (`/VERYSILENT /SUPPRESSMSGBOXES /NORESTART`), gleicher Dateiname
  `Wallura-Setup-<version>.exe`.
- **Version:** 4.2.0 in `Cargo.toml`, `app/src-tauri/Cargo.toml`,
  `tauri.conf.json`, `APP_VERSION`, `Wallura-Rust.iss`, `build_rust.bat`.
- **Leiste:** eigenes WebView2-Fenster statt tkinter-Overlay. Aussehen, Maße,
  Texte und Verhalten stammen aus 2.3.0 (`_build_bar`, `_place_bar`,
  `_bar_poll`); die Symbole der offenen Programme liefert Windows als RGBA.

## Geprüft (in dieser Linux-Umgebung möglich)

- `cargo test --workspace`: **125 Tests grün** – Kern (Einstellungen, Konten,
  Bibliothek, Admin, Update, Werkzeuge, mpv, Zeitpläne, Layout, Medien,
  Notch/Widgets, HTTP) und Dashboard (Kopplung, Token, Freigaben, Grenzen).
- `cargo run -p wallura-core --bin wallura-selftest`: **beide HTTPS-Ziele 200**
  (`wallura-konten-1jomkz.freebuff.site/api/health` und
  `api.github.com/repos/MorreTv/Wallura/releases/latest`), „ALLES GRÜN“, Exit 0.
- `cargo check --target x86_64-pc-windows-gnu --manifest-path
  app/src-tauri/Cargo.toml`: grün – komplette Shell inklusive Leiste,
  Dashboard, aller Befehle und der Windows-Schicht.
- `node --check app/ui/app.js`, `app/ui/bar.js`, `app/dash/dash.js`: Syntax ok.
- `python3 tools/make_icons.py --check`: alle Symboldateien vorhanden;
  `file assets/icons/wallura.ico` meldet sieben Größen (16–256).
- Logo-Dateien visuell geprüft (`docs/compare/logo/nachher-16/24/32`,
  `tray-blau-64`, `wallura-80`): Motiv und Rand stimmen, kein leeres 16-px-Bild.

Der Windows-Check beweist, dass alles typprüft und linkt. Er beweist **nicht**,
dass die App unter Windows startet, die Leiste erscheint, die Taskleiste
ausgeblendet wird oder das Tray-Symbol korrekt ist – dafür fehlt in dieser
Umgebung Windows.

## Nicht geprüft (braucht einen echten Windows-PC / ein Handy)

1. Start, Tray-Menü, Einzelinstanz, `--minimized`, Autostart-Eintrag.
2. mpv pro Monitor, Einbetten in Progman/WorkerW, Pause bei Vollbild/Sperre/Akku,
   Absturz-Neustart, Screenshot.
3. Oberfläche in WebView2 (DPI 100–175 %), Leiste in allen drei Formen, Ziehen,
   Position je Monitor, Ausblenden/Wiederherstellen der Windows-Taskleiste –
   auch nach einem echten Absturz.
4. Anmeldung als `MorreTv` und `tools/admin_selftest.ps1 -Full` (Passwort nötig).
5. Update: Download, Prüfsumme, stiller Installer, Neustart.
6. Installer: Icon in Setup, Verknüpfungen, Deinstallation, Datenübernahme.
7. Handy-Dashboard: Kopplung mit einem echten Handy, QR-Scan, Wiederverbinden,
   Firewall-Dialog, Sperren/Herunterfahren.

## Verbleibende Unterschiede zu 2.3.0

Diese Punkte sind **noch nicht** umgesetzt und stehen so auch in
`docs/FEATURES.md` (Abschnitt G):

- **Notch/Island:** Logik (`crates/wallura-core/src/notch.rs`) und Fensterstile
  sind vorhanden, es gibt aber noch kein Notch-Fenster in der Oberfläche.
- **Widgets auf dem Wallpaper** (Musik, Akku, Ping, Day-Clock) als mpv-Overlay:
  Logik und Messung vorhanden, Einblendung fehlt.
- ~~**Desk-Overlay** (Uhr/Datum/Text auf dem Wallpaper): Einstellungen vorhanden,
  Anzeige fehlt.~~ In 4.2.1 gebaut – siehe „Stand 4.2.1“ unten.
- **Glas-Material** für Leiste/Notch/Widgets: Windows-Aufrufe vorhanden, von der
  Leiste noch nicht benutzt.
- **Tastenkürzel der App** (Leertaste, N, R, F) sind nicht angebunden.
- **Referenz-Screenshots der Leiste** (100 %/150 %, alle Formen) fehlen – ohne
  Windows und Browser in dieser Umgebung nicht erzeugbar.
- Startzeit und Leerlaufverbrauch sind nicht gemessen (kein Windows-Start
  möglich); im README stehen deshalb weiterhin keine Zahlen.

## Stand 4.2.1 – Eigener Desktop

Die Seite „Eigener Desktop“ hat wieder alles aus 2.3.0 (`wallura.py:4579-4751`):

- **Vorschau** (960×540) direkt in der Seite. Sie zeichnet Hintergrund,
  Abdunklung, Uhr, Datum und eigenen Text mit derselben Rechnung wie
  `render_desk_image` und aktualisiert die Uhr jede Sekunde.
- **Eigene Datei**: Zeile mit dem Titel des gewählten Wallpapers aus der
  Bibliothek, dazu „Aus Bibliothek“, „Datei wählen“ und „Entfernen“. Die
  Auswahl zeigt alle bereits hinzugefügten Wallpaper mit Vorschaubild.
- **Aktionen**: „Desktop anwenden“, „Als Wallpaper speichern“, „Beenden“
  (letzteres nur, wenn der Desktop läuft) und der Tipp-Text aus 2.3.0.
- **Anwenden** legt den Eintrag `desk` an bzw. aktualisiert ihn und startet ihn
  auf allen Monitoren. Das Lua-Overlay (`crates/wallura-core/src/desk_lua.rs`,
  unverändert aus 2.3.0) zeichnet Uhr, Datum und Text live; mpv bekommt dafür
  `--script=…` und `--osd-level=1` wie im Original (wallura.py:1878). Beim
  erneuten Anwenden wird der Desk neu gestartet, damit Hintergrund und
  Einstellungen greifen.
- **Speichern** rendert die Vorschau in 1920×1080 auf der Leinwand der WebView
  (echte Windows-Schriften), schickt das PNG an die App und legt es in
  `downloads` und in der Bibliothek ab.
- **Motive**: Die vier Bilder aus `assets/desktop` sind in die App eingebettet
  (`app/src-tauri/src/desk_assets.rs`), weil der Installer den Ordner nicht
  mitkopiert; beim ersten Gebrauch landen sie in `%APPDATA%\Wallura\desk`.

In dieser Umgebung nicht prüfbar: Windows-Lauf, mpv-Overlay auf dem Desktop,
Datei-Dialog und die WebView-Leinwand. `cargo test -p wallura-core` deckt die
Lua-Konfiguration, die Skriptpfade je Auflösung, `--script`/`--osd-level` und
die Farb-/Positionszuordnung ab (111 Tests).

## Stand 4.2.2 – kein Premium

Premium ist als Konzept entfernt (Auftrag: „es soll kein Premium mehr geben“):

- Keine Premium-Abzeichen, keine Premium-Schranken und keine Premium-Knöpfe
  mehr in der Oberfläche (Benutzerliste, Konten-Übersicht, Kopfzeile).
- Der eigene Desktop ist für alle frei – auch ohne Anmeldung. Die Schranke
  `desk_allowed` und das `is_premium` im App-Zustand sind gelöscht.
- `accounts.json`: Das Feld `premium` wird beim Laden ausgedünnt und nicht mehr
  geschrieben. Alte Server-Antworten mit `premium` werden ignoriert.
- `AdminClient::set_premium` und der Admin-Befehl `premium` sind entfernt; die
  Adminrolle bleibt (sie steuert nur noch die Benutzerverwaltung).
- Der Konten-Server führt das Feld `premium` und den Endpunkt
  `/api/admin/premium` weiter, damit alte Clients nichts kaputt machen. Die
  App ruft ihn nicht mehr auf; wer den Server ebenfalls bereinigen will, braucht
  dafür einen eigenen Deploy.
