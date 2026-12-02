# Update-Vertrag Wallura 2.x → 3.0

Dieses Dokument hält den **vollständigen, exakten** Update-Weg der ausgelieferten
Python-App fest. Es ist die Vorgabe für die C#-Fassung: Wer heute 2.x installiert hat,
muss über den eingebauten Updater auf 3.0 kommen – ohne Deinstallation, ohne
Datenverlust und ohne zweiten Autostart-Eintrag.

Alle Zeilenangaben beziehen sich auf `wallura.py` (Stand `v2.3.0`) und `Wallura.iss`.

---

## 0. Auslöser und Zeitplan

| Regel | Code |
| --- | --- |
| Erste Prüfung **20 s** nach dem Start, danach alle **6 h** | `wallura.py:2963` `self.after(20000, self._auto_check)`; `wallura.py:4890-4893` `self.after(6 * 3600 * 1000, self._auto_check)` |
| Automatisch nur bei `cfg["auto_update"]` (Standard `True`, `wallura.py:276`) | `wallura.py:4891` |
| Manuell über den Knopf „Nach Updates suchen“ | `wallura.py:4895-4898` → Thread `_update_worker` |
| Parallele Prüfungen werden über `_update_lock` verhindert | `wallura.py:4900-4909` |
| Im Quellcode-Modus (`sys.frozen` falsch) wird **nicht** heruntergeladen | `wallura.py:4930-4932` |
| Repo: `cfg["update_repo"]` oder `GITHUB_REPO = "MorreTv/Wallura"` | `wallura.py:66`, `wallura.py:278`, `wallura.py:4914` |
| Repo-Format `name/repo`, `DEIN-…` wird abgelehnt | `wallura.py:4915-4917` |

Die Erstprüfung nach 20 s ist Absicht: Der Desktop muss erst stehen. Die C#-Fassung
soll dieselbe Verzögerung und dasselbe Intervall verwenden, damit ein Rechner, der
nur kurz läuft, sich genauso verhält.

---

## 1. Release-Abfrage

**Anfrage**

```
GET https://api.github.com/repos/<owner>/<repo>/releases/latest
User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) Wallura
Timeout: 15 s
```

- URL: `wallura.py:1195`
- Header: `UA` aus `wallura.py:137`, gesetzt in `http_get` (`wallura.py:882-886`)
- Kein `Accept`-Header, keine Authentifizierung, kein Token. Das Repo und seine
  Releases müssen öffentlich sein (`wallura.py:64-65`).

**Gelesene JSON-Felder** (`wallura.py:1194-1208`)

| Feld | Verwendung |
| --- | --- |
| `tag_name` | Version; führendes `v`/`V` wird entfernt (`tag.lstrip("vV")`, Z. 1206) |
| `assets[].name` | Asset-Auswahl |
| `assets[].browser_download_url` | Download-URL |
| `assets[].digest` | optionale SHA-256-Prüfsumme (`"sha256:<hex>"`), fehlt sie, wird nicht geprüft |
| `html_url` | nur für die Release-Seite (`page`) |

**Versionsvergleich** (`parse_version`, `wallura.py:1189-1191`)

```python
nums = [int(x) for x in re.findall(r"\d+", str(v))][:4]
return tuple(nums + [0] * (4 - len(nums)))
```

- Es werden **alle** Ziffernfolgen gelesen, maximal **4**, mit Nullen auf 4 Stellen
  aufgefüllt. `v10.0` → `(10, 0, 0, 0)`.
- Update genau dann, wenn `parse_version(tag) > parse_version(APP_VERSION)`
  (`wallura.py:1197-1198`: `if parse_version(tag) <= parse_version(APP_VERSION): return None`).
- **Stolperfalle:** Ziffern im Suffix zählen als weitere Versionsstelle.
  `v3.0.0-rc1` ergibt `(3, 0, 0, 1)` und ist damit **größer** als `3.0.0`
  (nachgerechnet mit dem Original-Code). Ein Pre-Release-Tag mit Ziffernsuffix wird
  von einem 2.x-Client also als neuer angesehen, sobald es über
  `/releases/latest` sichtbar ist. Pre-Release-Tags für Tests deshalb **ohne**
  Ziffernsuffix im Namen anlegen oder – besser – ein Test-Repo verwenden
  (siehe Prüfplan).
- Kein SemVer-Sonderfall: `+build`, `-beta` usw. werden nicht interpretiert.

**Asset-Auswahl** (`wallura.py:1200-1207`)

```python
for a in data.get("assets", []):
    url = a.get("browser_download_url", "")
    if a.get("name", "").lower().endswith("setup.exe") and url.startswith("https://github.com/"):
```

- Endung: **`setup.exe`**, case-insensitiv, per `endswith`. `Wallura-Setup.exe`
  passt, ebenso `irgendwasSetup.exe`. `Wallura-Setup.exe.sig` passt nicht.
- URL muss mit `https://github.com/` beginnen (kein `http`, kein Fremd-Host).
- Das **erste** passende Asset in der Reihenfolge der API gewinnt.
- Fehlt ein passendes Asset, gilt „kein Update“ – ohne Fehlermeldung.

**Rückgabe** (`wallura.py:1206-1207`): `{version, url, digest, page}`; `version` ohne
führendes `v`.

---

## 2. Download

| Regel | Wert | Code |
| --- | --- | --- |
| Zielordner | `%APPDATA%\Wallura\update` | `wallura.py:105` (`UPDATE_DIR`) |
| Dateiname | `Wallura-Setup-<version>.exe` | `wallura.py:1235` |
| Wiederverwendung | existiert die Datei **und** stimmt die Prüfsumme, wird sie benutzt | `wallura.py:1236-1237` |
| Teildatei | `<ziel>.part`, danach `Path.replace` | `wallura.py:1239-1255` |
| Mindestgröße | **1 000 000 Byte**, sonst Fehler „Download beschädigt“ | `wallura.py:1256-1258` |
| Prüfsumme | nur wenn `digest` mit `sha256:` beginnt, sonst `True` | `wallura.py:1210-1217` |
| Abbruch | `.part` wird gelöscht, `RuntimeError("Download beschädigt (Prüfsumme stimmt nicht)")` | `wallura.py:1257-1258` |
| Fortschritt | aus `Content-Length`, optional | `wallura.py:1244-1252` |
| User-Agent | derselbe `UA` wie bei der Abfrage | `wallura.py:1242` |

**Aufräumen** (`cleanup_old_updates`, `wallura.py:1262-1272`): Im Update-Ordner werden
alle `.part`-Dateien gelöscht und alle Dateien, deren Name auf
`Setup-([\d.]+)\.exe$` passt und deren Version `<= APP_VERSION` ist. Unterordner
werden übersprungen. Andere Dateien bleiben liegen.

Wichtig für C#: Die Datei **muss** `Wallura-Setup-<version>.exe` heißen und im
Update-Ordner liegen, sonst räumt ein späteres 2.x/3.x-Aufräumen sie nicht weg (nur
kosmetisch), und ein Wiederaufsetzen nach Absturz findet sie nicht.

---

## 3. Installation

`install_update`, `wallura.py:5005-5019`:

```python
subprocess.Popen([str(path), "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"],
                 creationflags=0x00000008 | 0x00000200, close_fds=True)
...
self.after(800, self.quit_app)
```

- Kommandozeile: `<Pfad>\Wallura-Setup-<version>.exe` `/VERYSILENT` `/SUPPRESSMSGBOXES` `/NORESTART`
  – in dieser Reihenfolge, je Argument ein eigenes Token, Pfad in Anführungszeichen
  (macht `Popen` über die Liste selbst).
- Kein `shell=True`. Flags: `DETACHED_PROCESS` (0x8) | `CREATE_NEW_PROCESS_GROUP` (0x200).
- Es wird **nicht** auf den Installer gewartet.
- Die App beendet sich selbst **800 ms** nach dem Start des Installers
  (`quit_app`, `wallura.py:6734-6768`). Regulär stellt `quit_app` dabei die
  Windows-Taskleiste zurück (`wallura.py:6760-6765`).
- Der Installer beendet Reste zusätzlich hart: `KillApp()` in `InitializeSetup`
  (`Wallura.iss:60-72`).

**Neustart danach:** Der Installer startet Wallura selbst neu, und zwar **still** mit
`--minimized`:

```
Wallura.iss:57  Filename: "{app}\Wallura.exe"; Parameters: "--minimized"; Flags: nowait; Check: WizardSilent
```

`WizardSilent` ist bei `/SILENT` und `/VERYSILENT` wahr. Die interaktive
Start-Zeile (`Wallura.iss:55`) hat `skipifsilent` und greift beim Update daher nicht.
Die App muss also `--minimized` verstehen und in den Infobereich starten
(`wallura.py:6782`).

**Reihenfolge in der Praxis:** Installer startet → nach 800 ms beendet sich die alte
App → `InitializeSetup` killt Reste → Dateien werden ersetzt → `[Run]` startet die
neue `Wallura.exe --minimized`. Weil die alte App ggf. **hart** beendet wird, kann
`quit_app` ausbleiben; ein ausgeblendeter Taskleisten-Zustand bleibt dann zurück. Die
C#-Fassung muss den Autohide-Zustand deshalb beim Start **immer** zurücksetzen, nicht
nur beim sauberen Beenden.

**Einzelinstanz:** `win32event.CreateMutex(None, False, "Local\\Wallura_SingleInstance")`,
bei `ERROR_ALREADY_EXISTS` beendet sich der neue Prozess sofort
(`wallura.py:6771-6774`). Die C#-Fassung sollte denselben Mutex-Namen verwenden
(damit ein vergessener 2.x-Prozess nicht parallel läuft), aber beim Start einige
Sekunden auf die Freigabe warten – sonst kann der vom Installer gestartete Prozess
gewinnen und der sterbende alte Prozess den Mutex noch halten.

---

## 4. Inno-Setup-Vertrag (In-Place-Upgrade)

**Es gibt keinen `AppId`-Eintrag in `Wallura.iss`** (geprüft: `grep -n AppId`
findet nichts). Inno Setup verwendet dann `AppName` als `AppId`, hier also
`AppId=Wallura`. Genau daran erkennt der Installer die vorhandene Installation und
macht ein Upgrade statt einer Zweitinstallation. **Ein `AppId` darf auch in der
C#-Fassung nicht neu gesetzt werden** (auch nicht als GUID) – sonst entstehen zwei
Einträge in „Apps & Features“, zwei Installationsordner und ein doppelter Autostart.

Unverändert bleiben müssen:

| Einstellung | Wert | Zeile |
| --- | --- | --- |
| `AppName` | `Wallura` (= implizite AppId) | 8 |
| `AppVersion` | `{#AppVer}` aus `/DAppVer` (nur Anzeige, kein Vergleich) | 9 |
| `DefaultDirName` | `{autopf}\Wallura` | 14 |
| `PrivilegesRequired` | `lowest` → `{autopf}` = `%LOCALAPPDATA%\Programs` | 17 |
| `OutputBaseFilename` | `Wallura-Setup` | 19 |
| `ArchitecturesInstallIn64BitMode` | `x64compatible` (self-contained x64) | 25 |
| `UninstallDisplayIcon` | `{app}\Wallura.exe` | 24 |
| Programme-Verknüpfung | `{autoprograms}\Wallura` → `{app}\Wallura.exe` | 47 |
| Desktop-Verknüpfung | `{autodesktop}\Wallura`, Task `desktopicon` | 48 |
| Autostart | `HKCU\...\CurrentVersion\Run`, Wertname **`Wallura`**, Daten `"{app}\Wallura.exe" --minimized`, `uninsdeletevalue`, Task `autostart` | 51 |
| `KillApp()` | `taskkill /F /IM Wallura.exe` und `/IM LiveWall.exe`, in `InitializeSetup` **und** `InitializeUninstall` | 60-78 |
| Start interaktiv | `{app}\Wallura.exe`, `postinstall skipifsilent` | 55 |
| Start still | `{app}\Wallura.exe --minimized`, `Check: WizardSilent` | 57 |
| Task-Namen | `desktopicon`, `autostart`, `ffmpeg` | 33-35 |
| Deinstallation | fragt nur interaktiv nach `{userappdata}\Wallura` | 80-86 |
| LiveWall-Ablösung | entfernt alte `LiveWall_is1`-Installation still | 89-97 |

Was ein Upgrade bricht:

- **`AppId` ändern/ergänzen** → zweite Installation, doppelte Verknüpfungen,
  doppelter Autostart.
- **`DefaultDirName` ändern** → neue Dateien neben der alten Installation; die alte
  `Wallura.exe` bleibt liegen und der Autostart zeigt weiter auf sie.
- **`PrivilegesRequired` erhöhen** → andere `{autopf}`-Auflösung, UAC-Prompt mitten
  im stillen Update (schlägt fehl oder bleibt hängen).
- **`OutputBaseFilename` ändern** → der alte Updater findet kein Asset mehr
  (Endung `setup.exe`).
- **Anderer Exe-Name** → `UninstallDisplayIcon`, `[Run]`, Autostart und `KillApp`
  greifen ins Leere; der Installer kann die alte App nicht beenden.
- **Autostart-Wertname ändern** → zweiter Eintrag, doppelter Start.
- **`[Run]`-Zeile 57 entfernen** → nach dem stillen Update startet nichts mehr;
  für den Nutzer sieht es aus, als wäre Wallura „einfach zu“.

**Bekannte Altlast (bewusst dokumentiert, nicht geändert):** Die Tasks
`desktopicon` und `autostart` haben kein `Flags: unchecked` (`Wallura.iss:33-34`)
und sind damit **vorausgewählt**. Ein stilles Update schreibt den
`Run`-Eintrag deshalb bei **jedem** Update neu – auch wenn der Nutzer den Autostart
in der App abgeschaltet hatte (`cfg["autostart"]=false`). Es entsteht kein doppelter
Eintrag (gleicher Wertname), aber die Nutzerentscheidung wird überschrieben. Für 3.0
gibt es zwei saubere Wege, die im Installer festgelegt werden müssen:

1. Task `autostart` auf `Flags: unchecked` setzen und den `Run`-Eintrag allein die
   App verwalten lassen (`set_autostart`, `wallura.py:2208-2226`), oder
2. Task beibehalten und die App entfernt den Eintrag beim Start, wenn
   `cfg["autostart"]` falsch ist.

Variante 1 ist die ehrlichere; sie ändert aber das Verhalten einer **Neuinstallation**
(kein Autostart mehr vorausgewählt). Diese Entscheidung ist bewusst zu treffen und in
`docs/FEATURES.md` zu vermerken.

---

## 5. Was die C#-Fassung liefern muss

Damit ein 2.3.0-Client sie annimmt:

1. **Tag** `v3.0.0` als **normales** Release (kein Draft, kein Pre-Release), sonst
   liefert `/releases/latest` es nicht.
2. **Asset** exakt `Wallura-Setup.exe`, über `https://github.com/...` herunterladbar.
   Derzeit erzeugt `Wallura.iss` genau diesen Namen (`Wallura.iss:19`), und
   `release.yml:48-50` hängt ihn an das Release. Diese beiden Stellen bleiben
   inhaltlich gleich, nur der Build davor wird `dotnet publish`.
3. **Größe** > 1 000 000 Byte (self-contained ist das automatisch).
4. **`digest`**: Wird das Asset normal über die GitHub-API/`action-gh-release`
   hochgeladen, liefert GitHub `sha256:…`; der 2.x-Client prüft dann. Weicht die
   Datei ab, wird der Download verworfen. Asset also nicht nachträglich ersetzen.
5. **Installer** mit `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART` lauffähig, ohne
   Rückfrage, ohne Neustart, ohne UAC (weil `PrivilegesRequired=lowest`).
6. **`Wallura.exe`** in `{app}`, 64-bit, self-contained, **ohne** separate
   Runtime-Installation. `FileVersion`/`ProductVersion` = `3.0.0` (nur Anzeige).
7. **`--minimized`**: startet ohne Hauptfenster in den Infobereich.
8. **Einzelinstanz** über den Mutex `Local\Wallura_SingleInstance`, mit Wartezeit
   beim Start (siehe §3).
9. **mpv** weiter aus `{app}\tools\mpv.exe` laden (der Installer kopiert `tools\*`
   dorthin, `Wallura.iss:44`), damit ein Upgrade die mitgelieferten Tools behält.
10. **Daten unverändert lesen**: `%APPDATA%\Wallura\config.json`, `accounts.json`,
    `session.json`, `downloads\`, `thumbs\`, `tools\`. Unbekannte Schlüssel beim
    Speichern erhalten (kein „Schema neu schreiben“).
11. **Autohide-Zustand der Windows-Taskleiste beim Start zurücksetzen** (harter Kill
    während des Updates, siehe §3).
12. **Kein eigenes Update-Fenster nötig**, aber derselbe Ablauf: 20 s nach Start,
    dann alle 6 h, Fortschritt, Hinweis „Update bereit“, Installation erst nach
    Bestätigung durch den Nutzer (`wallura.py:4936-4958`).

Der neue Client darf selbstverständlich einen robusteren Updater haben (Signatur,
Retry, Delta), solange er **denselben Vertrag nach außen** erfüllt: Assets, Namen,
Argumente, Pfade.

---

## 6. Prüfplan 2.x → 3.0 (echter Windows-Rechner)

**Vorbereitung**

1. Windows-10- und Windows-11-VM (eine davon 24H2), Testkonto ohne Adminrechte.
2. Wallura **2.3.0** aus dem öffentlichen Release installieren, starten, ein paar
   Wallpaper in die Bibliothek legen, einen zweiten Monitor einrichten (falls
   vorhanden), anmelden, `autostart` in der App **aus**schalten.
3. Zustand notieren:
   ```powershell
   Get-Content "$env:APPDATA\Wallura\config.json" | Measure-Object -Line
   (Get-ChildItem "$env:APPDATA\Wallura\downloads").Count
   Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run
   ```
   `config.json` vorher kopieren (`config.vorhern.json`), ebenso `accounts.json`.

**Test-Release veröffentlichen, ohne `main` anzufassen**

`/releases/latest` ignoriert **Drafts und Pre-Releases**. Zwei saubere Wege:

- **A (empfohlen): Test-Repo.** Fork/Test-Repo anlegen, dort `v3.0.0` als normales
  Release mit `Wallura-Setup.exe` veröffentlichen und in der Test-Config
  `"update_repo": "<user>/<testrepo>"` setzen (`wallura.py:278`, `4914`). Kein
  Eingriff in das echte Repo, kein öffentliches Vorab-Release.
- **B: Pre-Release sichtbar machen.** Pre-Release veröffentlichen und auf GitHub
  „Set as latest release“ wählen; dann liefert `/releases/latest` dieses Release.
  **Vorher prüfen:**
  ```bash
  curl -s https://api.github.com/repos/<owner>/<repo>/releases/latest \
    | python -c "import sys,json;d=json.load(sys.stdin);print(d['tag_name'],[a['name'] for a in d['assets']])"
  ```
  Erwartet: `v3.0.0` und `Wallura-Setup.exe`. Steht dort ein anderer Tag oder ein
  anderes Asset, ist der Test ungültig.

**Ablauf**

1. Wallura 2.x starten, 30 s warten (Erstprüfung nach 20 s) oder „Nach Updates
   suchen“ drücken.
2. Erwartet: Meldung „Lade Update v3.0.0 …“, Datei
   `%APPDATA%\Wallura\update\Wallura-Setup-3.0.0.exe`, Größe plausibel,
   `Get-FileHash` = `digest` aus der API.
3. „Jetzt installieren“ → Fenster schließt sich, Installer läuft still, danach
   startet Wallura **ohne** Fenster im Infobereich.

**Nach dem Update prüfen**

- `Wallura.exe` liegt weiter in `%LOCALAPPDATA%\Programs\Wallura`, **nur ein**
  Eintrag in „Apps & Features“, **eine** Desktop- und **eine** Startmenü-Verknüpfung.
- `HKCU\...\Run` enthält **genau einen** Wert `Wallura`, Ziel = neue Exe.
  (Erwartete Abweichung: Ist der Installer unverändert, ist der Autostart trotz
  Abschaltung in 2.x wieder an – siehe §4, Altlast.)
- `%APPDATA%\Wallura\config.json`: unbekannte Schlüssel noch vorhanden, Bibliothek
  vollständig, Monitoreinstellungen und `accounts.json`/`session.json` unverändert
  (Anmeldung bleibt).
- Version in der App = 3.0.0; Wallpaper läuft hinter den Desktop-Symbolen; Taskleiste
  ist sichtbar (Autohide zurückgesetzt); `error.log` leer.
- Zweiter Start: keine zweite Instanz, kein doppelter Tray (Mutex).
- Update-Ordner: alte Installer (`<= 2.3.0`) entfernt, keine `.part`-Reste.

**Negativtests**

| Fall | Erwartung |
| --- | --- |
| Asset heißt `Wallura-3.0.0.exe` | kein Update (keine `setup.exe`-Endung) |
| Release nur als Pre-Release ohne „latest“ | kein Update |
| `digest` fehlt | Download läuft, keine Prüfsummenprüfung |
| Datei < 1 MB | „Download beschädigt“, `.part` gelöscht, kein Installerstart |
| `auto_update=false` | nur manuelle Suche findet das Update |
| 2.3.0 → 2.3.0 | „Du hast die neueste Version“ |

**Rückweg:** Branch `legacy-python` / Tag `v2-python-final` auschecken, mit
`build_installer.bat` einen 2.x-Installer bauen und installieren. Weil `AppId` und
`DefaultDirName` gleich bleiben, ist auch das ein In-Place-Downgrade; die
`config.json` bleibt lesbar, sofern 3.0 keine Schlüssel gelöscht hat (deshalb:
Schlüssel nur ergänzen, nie entfernen).

---

## 7. Kurzreferenz für die C#-Implementierung

```
Release:   GET api.github.com/repos/{repo}/releases/latest, UA wie oben, 15 s
Version:   Ziffernfolgen (max 4), rechts mit 0 auffüllen, Update wenn größer
Asset:     name.ToLower().EndsWith("setup.exe") && url.StartsWith("https://github.com/")
Download:  %APPDATA%\Wallura\update\Wallura-Setup-{version}.exe, .part, >= 1_000_000 B,
           SHA-256 nur wenn digest mit "sha256:" beginnt
Aufräumen: *.part weg, Setup-{v}.exe mit v <= aktuell weg
Install:   "<pfad>" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART, detached, nicht warten
Danach:    eigener Prozess beendet sich (~800 ms), Installer startet
           Wallura.exe --minimized (WizardSilent)
Mutex:     Local\Wallura_SingleInstance (mit Wartezeit)
Installer: AppId NICHT setzen (Default = AppName "Wallura"), DefaultDirName
           {autopf}\Wallura, PrivilegesRequired=lowest, OutputBaseFilename
           Wallura-Setup, Autostart-Wertname "Wallura" = "...\Wallura.exe" --minimized
```
