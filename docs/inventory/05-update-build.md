# Inventur 2.3.0 – Updater, Installer, Build, Release

Quelle: Tag `v2.3.0` (Branch `rust`). Alle Zeilenangaben beziehen sich auf `wallura.py`
bzw. die genannte Datei in diesem Stand. Nur belegte Fakten, keine Bewertung.

## 1. Update-Ablauf (GitHub-Releases)

### Beteiligte Werte

| Wert | Ort | Inhalt |
| --- | --- | --- |
| `APP_VERSION` | `wallura.py:63` | `"2.3.0"` – Kommentar: „wird vom Build / GitHub-Workflow aus dem Release-Tag gesetzt“ |
| `GITHUB_REPO` | `wallura.py:66` | `"MorreTv/Wallura"` – Kommentar: pro Version muss ein Release mit `Wallura-Setup.exe` existieren, Repo/Releases öffentlich |
| `update_repo` | `wallura.py:278` (Default `""`), gelesen `4914` | optionaler Override; leer = `GITHUB_REPO` |
| `auto_update` | `wallura.py:277` (Default `True`), koerziert `411-412` | Schalter „Updates automatisch laden“ |
| `UPDATE_DIR` | `wallura.py:105` | `DATA_DIR / "update"`, mit `DATA_DIR = %APPDATA%\Wallura` (`72`) |
| `UA` | `wallura.py` (HTTP-Kopf) | `Mozilla/5.0 (Windows NT 10.0; Win64; x64) Wallura` |

### Zeitplan

- **20 s nach Programmstart**: `self.after(20000, self._auto_check)` (`2963`).
- `_auto_check` (`4890-4893`): wenn `cfg["auto_update"]` wahr → Thread `_update_worker(False)`;
  danach immer `self.after(6 * 3600 * 1000, self._auto_check)`, also **alle 6 Stunden**.
- Zusätzlich manuell: Einstellungen → Abschnitt „Tools & Updates“ (`3572`), Knopf
  **„Nach Updates suchen“** (`3578`) → `check_updates(True)`.
- Der Text unter dem Schalter lautet wörtlich: „Prüft beim Start und alle 6 Stunden,
  lädt neue Versionen herunter.“ (`3581`).

### Schritt für Schritt

1. `check_updates(manual)` (`4895-4897`) setzt Status „Suche nach Updates …“ und startet
   `_update_worker` in einem Daemon-Thread.
2. `_update_worker` (`4899-4907`) nimmt ein nicht-blockierendes Lock
   (`self._update_lock`). Ist es belegt und `manual`, erscheint
   „Eine Update-Prüfung läuft bereits.“ (Fehlerfarbe).
3. `_check_update(manual)` (`4909`):
   - `repo = (cfg["update_repo"] or GITHUB_REPO).strip()` (`4914`).
   - Prüfung `re.fullmatch(r"[\w.-]+/[\w.-]+", repo)` und `repo` darf nicht mit
     `DEIN-` beginnen (`4915`). Sonst Meldung: „Update-Quelle nicht eingestellt: in
     wallura.py GITHUB_REPO auf „name/repo“ setzen.“ (`4916`).
   - `check_update(repo)` (`1209-1220`):
     - `GET https://api.github.com/repos/{repo}/releases/latest`, Timeout **15 s**
       (`1211`) über `http_get` (`882`).
     - `tag = data["tag_name"]`.
     - **Versionsvergleich**: `parse_version(tag) <= parse_version(APP_VERSION)` →
       `None` (kein Update) (`1213`).
     - Asset-Auswahl (`1215-1219`): erstes Asset, dessen Name (klein geschrieben) auf
       **`setup.exe`** endet **und** dessen `browser_download_url` mit
       `https://github.com/` beginnt. Rückgabe:
       `{"version": tag ohne führendes v/V, "url":…, "digest": asset["digest"] or "",
       "page": data["html_url"]}`.
     - Kein passendes Asset → `None`.
   - `parse_version` (`1204-1206`): **alle Zifferngruppen** des Strings, maximal 4,
     auf 4 Stellen mit Nullen aufgefüllt. Beispiele:
     `"v2.3.0"` → `(2,3,0,0)`; `"v2.2.5"` → `(2,2,5,0)`;
     `"v3.0.0-test2"` → `(3,0,0,2)`; `"v3.0.0"` → `(3,0,0,0)`.
     Folge: In diesem Vergleich ist `3.0.0-test2` **größer** als `3.0.0`;
     `"2.3.0-beta"` ergibt `(2,3,0,0)` und ist damit **nicht** größer als 2.3.0.
   - `None` → Status „Du hast die neueste Version (v{APP_VERSION}).“ (`4924`).
   - Sonst `self.update_info = info` (`4926`).
4. **Quellcode-Modus** (`not sys.frozen`, `4927-4929`): nur Meldung
   „Neue Version v{info[version]} verfügbar (Quellcode-Modus: Installer neu bauen).“ –
   kein Download.
5. **Installierte App** (`frozen`):
   - Ist der Aufruf nicht manuell **und** `auto_update` falsch → Abbruch (`4930`).
   - Status „Lade Update v…“ (`4932`), dann `download_update(info, progress)` (`4933`).
6. `download_update` (`1233-1254`):
   - Ziel: `%APPDATA%\Wallura\update\Wallura-Setup-{version}.exe` (`1235`).
   - Existiert die Datei schon **und** stimmt die Prüfsumme → wird wiederverwendet (`1236`).
   - Sonst Download nach `<ziel>.part` mit `urllib.request.urlopen`, Timeout **30 s**,
     Blöcke zu 64 KiB (`1243`), Fortschritt = `done*100/total`, nur wenn
     `Content-Length` vorhanden (`1248-1249`).
   - Prüfung (`1250`): Datei **< 1 000 000 Byte** ⇒ Fehler; `_sha256_ok` nur, wenn
     `digest` mit `sha256:` beginnt (`1223-1230`; sonst gilt sie als in Ordnung).
     Bei Fehler: `.part` löschen und
     `RuntimeError("Download beschädigt (Prüfsumme stimmt nicht)")`.
   - `tmp.replace(dest)` = atomares Umbenennen (`1253`).
7. Erfolg: `progress.set(1)` und `_show_update_bar(info, path)` (`4939`):
   - `self.update_file = path` (`4942`).
   - Label `upd_label`: „Update v{version} ist bereit.“ (`4943`).
   - Knopf `upd_btn`: „Jetzt installieren“ → `install_update` (`4944`).
   - Rahmen `upd_frame` wird sichtbar (`pack`, `4945`); Status
     „Update v{version} heruntergeladen.“ (`4946`).
   - Danach `_show_update_toast(info)` (`4947`).
8. **Toast** (`4949-5003`): einmal pro Version je Sitzung (`_toast_ver`, `4952-4953`);
   bei aktiver Vollbild-App wird er um 60 s verschoben (`4955-4957`).
   Fenster: randlos (`overrideredirect`), `-topmost`, 380×156, Rahmenfarbe `ACCENT_DIM`,
   Titel „Wallura {ver} ist bereit“, Text „Das Update ist heruntergeladen. Nach der
   Installation startet Wallura von selbst neu.“, Knöpfe „Jetzt installieren“ (primary)
   und „Später“ (ghost). Position: 16 px Abstand zur rechten unteren Ecke der
   **Arbeitsfläche** des Primärmonitors (`4994-5001`).
9. Tray-Eintrag (`6710-6712`): „Update v{version} installieren“, **nur sichtbar**, wenn
   `self.update_file` gesetzt ist.
10. Nach einem UI-Neuaufbau wird die Leiste erneut gezeigt, wenn `update_file` und
    `update_info` gesetzt sind (`5230-5231`).
11. `install_update` (`5005-5016`):
    - Ohne vorhandene Datei: stiller Abbruch (`5007-5008`).
    - Status „Installiere Update – Wallura startet danach neu …“ (`5009`).
    - Start: `subprocess.Popen([installer, "/VERYSILENT", "/SUPPRESSMSGBOXES",
      "/NORESTART"], creationflags=0x00000008 | 0x00000200, close_fds=True)`
      (`5011-5012`); `0x8` = `DETACHED_PROCESS`, `0x200` = `CREATE_NEW_PROCESS_GROUP`.
    - Fehler: „Update-Installer ließ sich nicht starten: {e}“ (`5014`).
    - 800 ms später `self.quit_app` (`5016`).
12. Neustart nach stiller Installation übernimmt der Installer: `[Run]`-Eintrag
    `{app}\Wallura.exe` mit `Parameters: "--minimized"` und `Check: WizardSilent`
    (`Wallura.iss:57`).
13. Aufräumen: `cleanup_old_updates()` (`1257-1267`), aufgerufen beim Start (`2960`).
    Löscht im Update-Ordner alle `*.part` sowie `Setup-<version>.exe`, deren Version
    `<= APP_VERSION` ist; Unterordner werden übersprungen; `OSError` wird geschluckt.

### Fehlertexte (wörtlich)

| Situation | Text | Zeile |
| --- | --- | --- |
| Suche läuft schon (manuell) | „Eine Update-Prüfung läuft bereits.“ | 4902 |
| Repo nicht konfiguriert | „Update-Quelle nicht eingestellt: in wallura.py GITHUB_REPO auf „name/repo“ setzen.“ | 4916 |
| Abfrage wirft | „Update-Suche fehlgeschlagen: {e}“ | 4921 |
| Nichts Neueres | „Du hast die neueste Version (v{APP_VERSION}).“ | 4924 |
| Quellcode-Modus | „Neue Version v{version} verfügbar (Quellcode-Modus: Installer neu bauen).“ | 4928 |
| Download wirft | „Update-Download fehlgeschlagen: {e}“ (Fortschritt auf 0) | 4936-4937 |
| Installer startet nicht | „Update-Installer ließ sich nicht starten: {e}“ | 5014 |
| Erfolg | „Update v{version} ist bereit.“ / „Update v{version} heruntergeladen.“ | 4943/4946 |

Wichtig: `say()` (`4910-4912`) gibt Meldungen **nur bei manueller Prüfung** aus.
Automatische Prüfungen und deren Fehler bleiben für den Nutzer unsichtbar.

## 2. Sonderfälle

| Fall | Verhalten |
| --- | --- |
| Gleiche Version | `parse_version(tag) <= parse_version(APP_VERSION)` → `None` → „Du hast die neueste Version …“ |
| Niedrigere Version | dito |
| Neueres Release, aber **kein** `*setup.exe`-Asset mit github.com-URL | `check_update` liefert `None` → Meldung „Du hast die neueste Version …“ (obwohl ein neueres Release existiert) |
| Netzwerk-/HTTP-Fehler (auch 403-Rate-Limit) | Exception → „Update-Suche fehlgeschlagen: {e}“ mit rohem Fehlertext, nur bei manueller Prüfung |
| Schon heruntergeladen und Prüfsumme passt | kein erneuter Download |
| Prüfsumme fehlt im Release (`digest` leer/nicht `sha256:`) | Prüfung wird übersprungen, nur Größe ≥ 1 MB geprüft |
| Download beschädigt | `.part` gelöscht, Fehler „Download beschädigt (Prüfsumme stimmt nicht)“ |
| Nicht installiert (`sys.frozen` falsch) | nur Hinweis, kein Download, keine Installation |
| `auto_update` aus | automatische Prüfung lädt nichts; manuelle Prüfung lädt weiterhin |
| Netzwerkzugriff | `http_get` (`882`) nutzt `urllib.request.urlopen` mit `UA`; **kein** certifi-/
  Proxy-Rückfall wie im Cloud-Pfad (`_cloud_open`) |
| Signatur | keine Code-Signatur-Prüfung; nur optionale GitHub-`digest`-SHA256 |

## 3. Installer (`Wallura.iss`)

| Eintrag | Wert | Zeile |
| --- | --- | --- |
| `AppName` | `Wallura` | 8 |
| `AppId` | **nicht gesetzt** → Inno leitet die Identität aus `AppName` ab; damit ist die
  stabile App-Identität `Wallura` | – |
| `AppVersion` | `{#AppVer}`, Vorgabe `1.1.0` falls nicht per `/DAppVer` gesetzt | 3-9 |
| `AppPublisher` / `AppCopyright` | `MorreTv` / `Copyright (C) 2026 MorreTv. MIT-Lizenz.` | 10-11 |
| `DefaultDirName` | `{autopf}\Wallura` | 14 |
| `PrivilegesRequired` | `lowest` → `{autopf}` ist der Benutzerbereich
  (`%LOCALAPPDATA%\Programs\Wallura`) | 17 |
| `DefaultGroupName` / `DisableProgramGroupPage` | `Wallura` / `yes` | 15-16 |
| `OutputDir` / `OutputBaseFilename` | `installer` / `Wallura-Setup` | 18-19 |
| `Compression` | `lzma2`, `SolidCompression=yes` | 20-21 |
| `WizardStyle` | `modern` | 22 |
| `SetupIconFile` / `UninstallDisplayIcon` | `wallura.ico` / `{app}\Wallura.exe` | 23-24 |
| `ArchitecturesInstallIn64BitMode` | `x64compatible` | 25 |
| Sprache | `german` (`compiler:Languages\German.isl`), nur wenn vorhanden | 27-30 |
| Tasks | `desktopicon` („Desktop-Verknüpfung erstellen“), `autostart`
  („Wallura mit Windows starten“), `ffmpeg` („Optional: ffmpeg installieren …
  ca. 100 MB“, `unchecked`) | 32-35 |
| Abbruchbedingung | `#error`, wenn `tools\mpv.exe` oder `tools\yt-dlp.exe` fehlt | 37-39 |
| Dateien | `dist\Wallura\*` → `{app}`; `tools\*` → `{app}\tools` (jeweils `ignoreversion
  recursesubdirs createallsubdirs`) | 41-44 |
| Verknüpfungen | `{autoprograms}\Wallura`, `{autodesktop}\Wallura` (Task `desktopicon`) | 46-48 |
| Autostart | `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, **ValueName `Wallura`**,
  `"{app}\Wallura.exe" --minimized`, `uninsdeletevalue`, Task `autostart` | 50-51 |
| ffmpeg-Task | `powershell … winget install -e --id Gyan.FFmpeg --silent …`,
  `runhidden waituntilterminated` | 54 |
| Start nach Installation | `{app}\Wallura.exe`, `postinstall skipifsilent` | 55 |
| Start nach **stiller** Installation | `{app}\Wallura.exe` mit `--minimized`, `nowait`,
  `Check: WizardSilent` | 57 |
| Laufende App beenden | `InitializeSetup` und `InitializeUninstall` rufen `KillApp()`:
  `taskkill /F /IM Wallura.exe` **und** `/IM LiveWall.exe` | 60-78 |
| Deinstallation | Fragt (nur nicht-still) „Auch Einstellungen, Downloads und Vorschaubilder
  löschen?“ und löscht dann `{userappdata}\Wallura` | 80-86 |
| Alte „LiveWall“-Installation | nach `ssPostInstall`: alter Uninstaller aus
  `HKCU\…\Uninstall\LiveWall_is1` wird mit `/SILENT /SUPPRESSMSGBOXES /NORESTART`
  ausgeführt; Einstellungen/Downloads bleiben | 88-97 |

## 4. Build (`build_installer.bat`)

Ablauf (Zeilen 20-50):

1. `py -m pip install --upgrade pip`, `py -m pip install -r requirements.txt pyinstaller`.
2. `py make_icon.py`.
3. `py fetch_tools.py`.
4. PyInstaller-Aufruf (Zeile 36), identisch im Workflow (release.yml:33):
   ```
   py -m PyInstaller --noconfirm --clean --onedir --windowed --name Wallura \
     --icon wallura.ico --add-data "assets;assets" \
     --collect-all customtkinter --hidden-import pystray._win32 \
     --hidden-import winsdk --collect-submodules winsdk \
     --hidden-import winrt.windows.media.control \
     --hidden-import winrt.windows.storage.streams \
     --hidden-import winrt.windows.foundation \
     --hidden-import winrt.windows.foundation.collections wallura.py
   ```
   Ergebnis: `dist\Wallura\` (`--onedir`, `--windowed`, also ohne Konsole).
5. Version: `for /f "delims=" %%v in ('py get_version.py') do set "APPVER=%%v"`,
   dann `"%ISCC%" /DAppVer=%APPVER% Wallura.iss`.
6. Ergebnis: `installer\Wallura-Setup.exe`; Explorer wird geöffnet.
7. Fehlt Python: `winget install -e --id Python.Python.3.12`; fehlt Inno Setup:
   `winget install -e --id JRSoftware.InnoSetup`. `ISCC.exe` wird gesucht in
   `%LOCALAPPDATA%\Programs\Inno Setup 6`, `%ProgramFiles(x86)%\Inno Setup 6`,
   `%ProgramFiles%\Inno Setup 6` (Zeilen 66-71).

`get_version.py` (1-7): liest `APP_VERSION` per Regex
`^APP_VERSION\s*=\s*"([^"]+)"` aus `wallura.py` und gibt sie aus.

`make_icon.py` (1-9): 256×256 RGBA, abgerundetes Quadrat `(76,194,255,255)` mit Radius
`size//4`, weißes Play-Dreieck, gespeichert als `wallura.ico` in den Größen
16, 32, 48, 64, 128, 256.

`fetch_tools.py`:
- `yt-dlp.exe` von `https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe`.
- `mpv.exe` aus dem neuesten Release von `shinchiro/mpv-winbuild-cmake`, Asset-Regex
  `mpv-x86_64-\d{8}-git-[0-9a-f]+\.7z`, entpackt mit `7zr.exe` von `7-zip.org`;
  zusätzliche `*.dll` neben `mpv.exe` werden mitkopiert.
- Überspringt vorhandene Dateien, außer `--force`; nutzt `GITHUB_TOKEN` für den API-Aufruf;
  Ziel `tools\`.

## 5. Release-Workflows

### `.github/workflows/release.yml`

- Trigger: `push` auf Tags `v*` (Zeile 4-6); `permissions: contents: write`.
- `runs-on: windows-latest`, Python 3.12.
- Version aus dem Tag (20-25): `VER="${GITHUB_REF_NAME#v}"`, dann
  `sed -i "s/^APP_VERSION = .*/APP_VERSION = \"$VER\"/" wallura.py`;
  `APPVER` landet in `$GITHUB_ENV`. Die Version steht also **nicht** im Repo, sondern
  entsteht aus dem Tag.
- PyInstaller-Build wie oben (27-33).
- `python fetch_tools.py` mit `GITHUB_TOKEN` (35-39).
- `choco install innosetup -y` (41-42).
- `ISCC.exe /DAppVer=$env:APPVER Wallura.iss` aus `%ProgramFiles(x86)%` (44-46).
- `softprops/action-gh-release@v2` mit `files: installer/Wallura-Setup.exe` (48-50).
  **Kein** `prerelease`, **kein** `name`, **kein** `body`, **kein**
  `generate_release_notes` → das Release ist regulär, Titel = Tag, Beschreibung leer.

### `.github/workflows/android.yml`

- Trigger: Tags `v*` und `workflow_dispatch`.
- Setzt in `android/app/build.gradle` `versionName` = Tag ohne `v` und
  `versionCode = MA*10000 + MI*100 + PA`; dabei werden Nicht-Ziffern je Teil
  abgeschnitten (`MA=${MA%%[!0-9]*}` usw., Zeilen 28-39).
  Folge: `v3.0.0-test2` ergibt `versionCode 30002`.
- Baut `assembleRelease`, prüft die Signatur mit `apksigner`, lädt `Wallura.apk` als
  Artifact und hängt sie bei Tags an das Release (wartet bis zu 600 s, dass das Release
  veröffentlicht ist; 5 Upload-Versuche).

## 6. Versionsstand (nur genannt, nicht geändert)

- `APP_VERSION` im Tag `v2.3.0`: **2.3.0**.
- Lokale Tags enden bei `v2.3.0` (davor u. a. `v2.2.5`, `v2.2.3`, `v2.2.2`, `v2.1.1`,
  `v2.0.9`, …). Die Tags `v3.0.0-test1`/`v3.0.0-test2` sind lokal **nicht** vorhanden.
- GitHub-Releases (absteigend): `v3.0.0-test2` (prerelease, Assets `Wallura-Setup.exe`,
  `Wallura.apk`), `v3.0.0-test1` (prerelease, gleiche Assets), `v2.3.0`
  (kein Prerelease, gleiche Assets), `v2.2.5`, `v2.2.4`, `v2.2.3`.
- `GET /releases/latest` liefert **`v2.3.0`** → ein 2.3.0-Client wird über die
  Vorab-Releases nicht informiert (GitHub schließt Prereleases aus `latest` aus).

## 7. Widersprüche und Beobachtungen

1. **`docs/UPDATE-CONTRACT.md` existiert im Tag `v2.3.0` nicht.** Der Tag hat überhaupt
   keinen `docs/`-Ordner (Baum: `.github`, `android`, `assets`, `cloud`, `tests`, die
   `*.py`-Dateien, `Wallura.iss`, `build_installer.bat`, `README.md`, `LICENSE`).
   Die Datei liegt nur auf dem Branch `dotnet`. Ein Abgleich Code ↔ Dokument ist für
   2.3.0 daher nicht möglich.
2. **`release.yml` setzt kein `prerelease`.** Ein Tag mit Bindestrich (`v3.0.0-test2`)
   würde als **reguläres** Release veröffentlicht und von `/releases/latest` ausgeliefert.
   Dass die beiden Test-Releases als Prerelease markiert sind, wurde nicht vom Workflow
   gemacht (vermutlich nachträglich per API). Für ein Vorab-Release der neuen Fassung
   muss das ausdrücklich gesetzt werden.
3. **`Wallura.iss` hat kein `AppId`.** Die Identität hängt an `AppName=Wallura`;
   Änderungen an `AppName` oder `DefaultDirName` würden ein In-Place-Upgrade brechen
   (neuer Uninstall-Eintrag, zweite Installation).
4. **Meldung „Du hast die neueste Version“ auch bei fehlendem Asset.** Existiert ein
   neueres Release, aber ohne `*setup.exe`, liefert `check_update` `None` und der Nutzer
   bekommt dieselbe Meldung wie bei aktuellem Stand.
5. **Versionsvergleich zählt Ziffern aus Vorab-Suffixen.** `v3.0.0-test2` → `(3,0,0,2)`
   ist größer als `v3.0.0` → `(3,0,0,0)`. Relevant, sobald ein Client bereits
   `3.0.0-test2` installiert hat.
6. **Gleiche Nummer mit Buchstabensuffix ist kein Update.** `v2.3.0-beta` → `(2,3,0,0)`
   ist nicht größer als `2.3.0`; ein Vorab-Release mit derselben Nummer wird nie
   angeboten.
7. **Kein Signatur-/Herausgeber-Nachweis** beim Update; geprüft werden nur die Größe
   (≥ 1 MB) und – falls vorhanden – der GitHub-SHA256.
8. **Autostart-Name und Prozessname sind Vertragsteile**: Registry-Wert `Wallura`,
   `taskkill /IM Wallura.exe`, Installer startet `{app}\Wallura.exe --minimized`.
9. **`http_get` ohne Zertifikats-/Proxy-Rückfall**: Der Update-Pfad nutzt einen
   einfacheren HTTPS-Aufruf als der Konten-Pfad (`_cloud_open` mit Windows-/certifi-
   Speicher und Proxy-Umgehung).
10. **Keine Update-Prüfung beim Aufwachen aus dem Ruhezustand**; nur Start + 6-h-Takt.

## 8. Vertrag, den eine neue Fassung exakt erfüllen muss (abgeleitet)

Aus den Punkten oben, damit der bestehende 2.x-Client die neue Version findet und
installiert:

1. Release über `GET /releases/latest` erreichbar, also **kein** Prerelease und nicht
   als Entwurf; Tag-Muster `vMAJOR.MINOR.PATCH` mit höherer Zahl als `2.3.0`, wobei
   `parse_version` (erste vier Zifferngruppen) größer sein muss.
2. Asset-Name endet auf `setup.exe` (exakt: `Wallura-Setup.exe`) und liegt unter
   `https://github.com/…`.
3. Installer ≥ 1 000 000 Byte; wenn möglich `digest` `sha256:…` am Asset.
4. Installer akzeptiert still `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART`.
5. Nach stiller Installation startet Wallura selbst mit `--minimized`.
6. Gleiche App-Identität (`AppName=Wallura`), gleicher Ordner
   (`{autopf}\Wallura`), gleiche EXE (`Wallura.exe`), gleicher Autostart-Wert
   (`HKCU\…\Run` → `Wallura` = `"…\Wallura.exe" --minimized`, `uninsdeletevalue`).
7. Beim Installieren laufendes `Wallura.exe` beenden (In-Place-Upgrade, keine
   Deinstallation).
8. `%APPDATA%\Wallura` bleibt unangetastet (Config, Bibliothek, Downloads, Thumbnails,
   Tools, Anmeldung).
