# Wallura 3.0 – Etappenstand und Prüfungen

Stand: 2. Dezember 2026, Branch `dotnet` (Basis `6d24e95`, Python 2.3.0).
Die Inventur steht in [`FEATURES.md`](FEATURES.md), der Update-Vertrag in
[`UPDATE-CONTRACT.md`](UPDATE-CONTRACT.md).

> **Kein Release.** Es wurde **kein** Tag `v3.0.0` angelegt und nichts nach `main`
> gepusht. Grund: Der Update-Test „2.x installiert → 3.0 läuft" braucht Windows und
> einen echten Rechner; beides steht hier nicht zur Verfügung. Ein Tag würde sofort
> den Release-Workflow starten und `/releases/latest` zur Update-Quelle für alle
> 2.x-Installationen machen.

## Was in dieser Umgebung geprüft wurde

| Prüfung | Ergebnis |
| --- | --- |
| `dotnet build Wallura.sln` (Core, Phone, WPF-App) | **grün**, 0 Fehler, 3 Warnungen |
| `dotnet test` – `Wallura.Core.Tests` | **54 / 54 grün** |
| `dotnet test` – `Wallura.Phone.Tests` | **21 / 21 grün** |
| `OverlayLayoutTests` für 1280×720, 1920×1080, 2560×1440, 3840×2160, 1080×1920 | **grün**, keine Überschneidung, alles im Arbeitsbereich |
| Layout bei 125 / 150 / 175 / 200 % und mit verschobenem zweitem Monitor | **grün** |
| Versionsvergleich, Asset-Auswahl, Prüfsumme, Aufräumen (Updater) | **grün** |
| Reservierte Namen (`Morre.Tv`, `MORRETV`, `R.o.o.t` …) und Admin-Name | **grün** |
| Config: unbekannte Schlüssel bleiben, Altwerte werden migriert | **grün** |
| Handy-Server: Kopplung, Token, 401, 409, 400, 429, private Adressen | **grün** (echtes Kestrel auf Port 0) |

## Was hier **nicht** geprüft werden konnte

Diese Umgebung ist Linux ohne Bildschirm und ohne Windows. Deshalb ungeprüft:

- Darstellung und Bedienung der WPF-Oberfläche (Hauptfenster, Bibliothek, Einstellungen,
  Konto, Übersicht, Panel), inklusive Skalierung 100–175 % und Hochformat.
- `mpv`-Einbettung hinter die Desktop-Symbole (Windows 10, 11, 11 24H2), Pause bei
  Vollbild, Neustart nach mpv-Absturz.
- Glas/Mica/Acrylic, Taskleisten-Ausblendung und ihre Wiederherstellung nach Absturz.
- SMTC-Medienanzeige, Core-Audio-Lautstärke, Funk-Schalter, Akku, Ping.
- Der Update-Weg 2.x → 3.0 mit dem echten Installer und der echten GitHub-API.
- Startzeit und Speicherverbrauch im Vergleich zu Python.

**Es wurde also nichts über die Optik oder das Laufzeitverhalten behauptet, was nicht
gesehen wurde.** Die Zahlen für Startzeit und Speicher fehlen bewusst, statt sie zu
schätzen.

## Etappen

| Etappe | Inhalt | Stand |
| --- | --- | --- |
| 0 | Inventur, Updater-Vertrag, Server- und APK-Prüfung | **fertig** (`docs/FEATURES.md`, `docs/UPDATE-CONTRACT.md`) |
| 1 | Kern: Config, Layout, Bibliothek, mpv, Tray, Autostart, Fehlerprotokoll | **weitgehend**; Laufzeit unter Windows ungeprüft |
| 2 | Updater in C#, Installer-Vertrag, Release-Workflow, Update-Test | **Code fertig**, Update-Test **offen** |
| 3 | Konten und Admin (nur MorreTv, DPAPI) | **fertig im Code**, Live-Anmeldung ungeprüft |
| 4 | Link-Dialog, `OverlayLayoutService`, Glas | **fertig**, Layout getestet |
| 5 | Notch, Taskleisten, Widgets | **Code fertig**, Optik ungeprüft |
| 6 | Kontroll-Panel mit sieben Reitern | **Code fertig**, Optik ungeprüft |
| 7 | Handy-Dashboard | **fertig**, Server getestet |
| 8 | Aufräumen, Doku, Release | **Doku fertig**, Release **gesperrt** |

## Bewusste Abweichungen und Grenzen

1. **Keine APK-Anbindung.** Die vorhandene Android-App (`android/`, Java, 2.2.5) ist
   eine eigenständige Wallpaper-App und hat **kein** Protokoll zum PC (keine Adresse,
   keine Kopplung, keine Endpunkte). „Mit der vorhandenen APK ohne neue APK" ist damit
   nicht möglich. Statt einer neuen nativen App gibt es das Dashboard als
   **mobile Web-App** (`src/Wallura.Phone/wwwroot`), nutzbar im Handy-Browser und über
   „Zum Startbildschirm hinzufügen". Das ist der im Auftrag genannte Rückfallweg.
2. **Server unverändert.** `cloud/` liegt im Repo und enthält bereits die
   Admin-Umstellung aus 2.3.0 (nur `MorreTv`, PBKDF2 mit 100 000 Runden, kein
   `/api/claim`). Für den C#-Client war keine Serveränderung nötig.
3. **Wetter und Geschwindigkeitstest** sind im Panel als ruhiger Platzhalter sichtbar
   („in dieser Etappe noch nicht angeschlossen"). Sie täuschen keine Werte vor.
4. **Zwischenablage-Verlauf** ist implementiert (Opt-in, `AddClipboardFormatListener`,
   ignoriert `ExcludeClipboardContentFromMonitorProcessing`), aber nicht im Betrieb
   getestet.
5. **Screenshots** fehlen: `docs/screens/` ist leer, weil ohne Windows keine echte
   Aufnahme möglich ist. Siehe `docs/screens/README.md`.
6. **Autostart-Task im Installer:** Die Aufgaben `desktopicon` und `autostart` haben
   kein `Flags: unchecked`. Ein stilles Update setzt Autostart daher wieder, auch wenn
   du ihn abgeschaltet hattest. Das ist der bestehende 2.x-Vertrag; eine Änderung wäre
   ein bewusster Bruch und wurde deshalb **nicht** vorgenommen (siehe
   `UPDATE-CONTRACT.md`).
7. **MVVM:** Der Kern ist klar getrennt (`Wallura.Core`), die Oberfläche arbeitet
   überwiegend mit Code-Behind statt vollständiger ViewModels. Das ist für die erste
   lauffähige Etappe bewusst so und kein Sicherheits- oder Architekturproblem.

## Nächste Schritte auf einem Windows-Rechner

1. `dotnet build Wallura.sln` und `dotnet test Wallura.sln` (muss 75/75 sein).
2. `build_installer.bat` → `installer\Wallura-Setup.exe`.
3. **Update-Test:** Wallura 2.3.0 installieren, Daten anlegen (Bibliothek, Einstellungen,
   Anmeldung), dann ein **Test-Release** als Pre-Release mit Tag `v3.0.0-test2`
   veröffentlichen. `/releases/latest` ignoriert Pre-Releases; für den Test deshalb
   `update_repo` in der Config auf ein Test-Repo zeigen oder das Pre-Release
   ausdrücklich als „Latest" markieren. Danach prüfen:
   - Installation erfolgt in-place, keine zweite Verknüpfung, kein doppelter Autostart,
   - `%APPDATA%\Wallura\config.json` behält unbekannte Schlüssel,
   - Bibliothek, Downloads, Vorschaubilder, Monitore und Anmeldung sind da,
   - das alte Fenster wird beendet, danach startet `Wallura.exe --minimized`.
4. Erst wenn das bestanden ist: `v3.0.0` taggen.
5. Server: `ADMIN_PASSWORD_HASH` muss im Deployment gesetzt sein (siehe
   `cloud/README.md`); der Server wird getrennt veröffentlicht.

## Rückweg auf Python

```bash
git fetch --tags
git switch legacy-python     # Stand 2.3.0
# oder: git switch -c zurueck v2-python-final
```

Der Tag `v2-python-final` markiert denselben Stand. Ein Installer aus diesem Branch
lässt sich über die alte `Wallura.iss` bauen; `%APPDATA%\Wallura` bleibt unverändert.
