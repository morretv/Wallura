# Wallura – Live-Wallpaper für Windows 10/11

Wallura legt eigene Videos und Links hinter die Desktop-Symbole, ergänzt eine eigene
Taskleiste, eine Notch und Widgets und bringt ein Kontroll-Panel mit sieben Reitern mit.
Ab 3.0 ist die App in **C#/.NET 10 mit WPF** umgesetzt; das Wallpaper selbst rendert
weiterhin **mpv**.

> **Stand:** 3.0 entsteht auf dem Branch `dotnet`. Es ist noch **kein** Release getaggt
> und nichts nach `main` gemergt, weil der Update-Test „2.x installiert → 3.0 läuft“ einen
> echten Windows-Rechner braucht. Der Python-Stand 2.3.0 bleibt auf dem Branch
> `legacy-python` und als Tag `v2-python-final` erhalten. Was geprüft ist und was nicht,
> steht in [`docs/PORT-STATUS.md`](docs/PORT-STATUS.md).

## Installieren

Ein fertiges 3.0-Setup gibt es noch nicht, nur den Testbau **`v3.0.0-test2`** (Pre-Release,
kein „Latest“): Er behebt das seit `v3.0.0-test1` fehlende Wallpaper (Monitor-Erkennung,
mpv-Start) und bringt das blaue Design zurück. Er dient dem Update-Test auf Windows und
ersetzt eine 2.3.0-Installation
**in-place**, `%APPDATA%\Wallura` (Bibliothek, Einstellungen, Konten) bleibt erhalten.
Wer die Python-Fassung 2.3.0 nutzt, bekommt ihn nicht automatisch angeboten – `/releases/latest`
bleibt bei 2.3.0.

Selbst bauen (Windows, .NET 10 SDK und Inno Setup):

```bat
build_installer.bat
```

Das Skript lädt `mpv` und `yt-dlp`, baut `Wallura.exe` self-contained als Einzeldatei und
packt daraus `installer\Wallura-Setup.exe`. Eine .NET-Installation ist auf dem Ziel-PC
nicht nötig.

## Funktionen

**Wallpaper**

- Lokale Videos (mp4, webm, mkv, mov, avi, m4v) und Links; Downloads über `yt-dlp`, danach offline nutzbar
- `mpv` läuft eingebettet hinter den Desktop-Symbolen (kein Extra-Fenster, keine Klicks)
- Pro Monitor ein eigenes Wallpaper, „Alle Monitore“ als Ziel
- Lautstärke, Bildanpassung (Füllen / Einpassen / Strecken), Download-Qualität bis 2160p
- Pause bei Vollbild-Apps, Pause im Akkubetrieb, automatischer Neustart nach einem mpv-Absturz
- Automatischer Wechsel alle 5 / 15 / 30 / 60 / 180 Minuten, optional nur aus den Favoriten,
  mit Ruhezeit (22–7 Uhr) und Hinweis im Infobereich
- Vorschaubilder, Favoriten, Entfernen aus der Bibliothek; die Datei bleibt dabei liegen

**Oberfläche**

- Glas-Optik mit Mica/Acrylic auf Windows 11 und halbtransparentem Rückfall
- Vier Looks (Standard, Mitternacht, Neon, Ruhig) und sechs Symbolfarben
- Notch oben mittig als Auslöser für das Kontroll-Panel
- Eigene Taskleiste unten, links oder rechts, als Blase, Leiste oder Kreis; optional wird die
  Windows-Taskleiste ausgeblendet und beim Beenden oder nach einem Absturz wiederhergestellt
- Widgets für Musik, Akku und Ping, dazu eine Day-Clock auf dem Desktop
- Infobereichs-Symbol (Öffnen, Wallpaper neu starten, Update suchen, Taskleiste
  wiederherstellen, Beenden), Autostart und Start mit `--minimized`

**Kontroll-Panel (sieben Reiter)**

| Reiter | Inhalt |
| --- | --- |
| Steuerung | WLAN, Bluetooth, Audio, Nachtlicht, Dunkelmodus, Medienkarte mit Titel und Tasten |
| Heute | Datum, Wochenleiste, Timer, Aufgabenliste; Wetter und Kalender sind noch nicht angeschlossen |
| Statistik | RAM, CPU, Top-Apps nach Speicher; der Geschwindigkeitstest ist ein Platzhalter |
| Zwischenablage | Verlauf der letzten Kopien, nur lokal und nur nach ausdrücklichem Einschalten |
| Apps | Schnellstart für Explorer, Einstellungen, Task-Manager, Editor, Rechner, Terminal |
| Wallpaper | Bibliothek durchsehen und direkt anwenden |
| Energie | Sperren, Ruhezustand, Neustart, Herunterfahren (mit Rückfrage) |

**Konten und Administrator**

Genau ein Konto ist Administrator: **MorreTv**. Die Rolle vergibt nicht die App, sondern
allein der Konten-Server. Beim Anmelden prüft er Name und Passwort gegen den serverseitigen
Hash `ADMIN_PASSWORD_HASH` und gibt bei Erfolg ein Token mit 30 Tagen Laufzeit aus. Ohne
dieses Token bleibt die Übersicht verborgen, und jeder Admin-Endpunkt antwortet mit `401` –
auch wenn lokal etwas anderes gespeichert wäre. Das Token liegt per DPAPI
(`CryptProtectData`, `CurrentUser`) verschlüsselt in der Config, nicht im Klartext.

Mit gültigem Token: Konten aller PCs mit PC-Name, Plattform, Version und „zuletzt gesehen“,
Premium setzen und entziehen, Konten sperren, entsperren und löschen, Passwörter
zurücksetzen, alle Tokens widerrufen, das eigene Admin-Passwort ändern.

Reservierte Namen kann niemand registrieren – weder lokal noch auf dem Server: `MorreTv`,
`admin`, `administrator`, `root`, `system`, `wallura`, `support`. Die Prüfung ignoriert
Groß- und Kleinschreibung, Unicode-Schreibweisen (NFKC) sowie Leerzeichen, Punkte,
Unterstriche und Bindestriche.

**Updates**

Der Vertrag ist gegenüber 2.x unverändert: `Wallura-Setup.exe` am GitHub-Release, Tag
`vMAJOR.MINOR.PATCH`, stiller Lauf mit `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART`, danach
Neustart über `Wallura.exe --minimized`. Geprüft wird beim Start und danach alle sechs
Stunden; die Quelle ist in den Einstellungen änderbar. `Wallura.iss` behält bewusst keine
explizite `AppId` (Vorgabe = `AppName`), damit die Installation in-place ersetzt wird.
Einzelheiten: [`docs/UPDATE-CONTRACT.md`](docs/UPDATE-CONTRACT.md).

**Handy-Dashboard**

Standardmäßig aus. Nach dem Einschalten zeigt der PC einen Kopplungscode und einen QR-Code;
das Handy öffnet die mobile Web-App im lokalen Netz. Erlaubt sind nur die Aktionen, die auf
dem PC in einer festen Liste stehen (Medientasten, Musik, Bibliothek, Sperren, Ruhezustand,
Neustart, Herunterfahren); gefährliche Aktionen brauchen eine Bestätigung, alles ist
rate-limitiert, und gekoppelte Geräte lassen sich einzeln widerrufen. Die vorhandene
Android-App (`android/`, 2.2.5) hat kein PC-Protokoll und wird **nicht** angebunden.

**Zwischenablage-Verlauf**

Opt-in, rein lokal, standardmäßig aus. Einträge von Passwort-Managern werden ignoriert,
nichts wird an einen Server geschickt. Löschen geht jederzeit in den Einstellungen.

Wallura sendet keine Telemetrie. Kontakt mit dem Netz gibt es nur für Downloads, Updates,
den Konten-Server und – wenn eingeschaltet – das Handy im eigenen WLAN.

## Bauen und testen

```bash
dotnet build Wallura.sln
dotnet test Wallura.sln        # 75 Tests: 54 Kern, 21 Handy-Server
```

Der Kern (`Wallura.Core`) und der Handy-Server (`Wallura.Phone`) sind plattformneutral und
laufen auch auf Linux. Die WPF-App lässt sich dort mit `EnableWindowsTargeting` bauen,
aber nicht starten.

## Projektaufbau

| Ordner | Inhalt |
| --- | --- |
| `src/Wallura.Core` | portabler Kern: Config inkl. Migration, Layout-Dienst, Updater-Vertrag, Konten/Admin, Namensregeln |
| `src/Wallura.App` | WPF-Oberfläche, mpv-Einbettung, Glas, Notch, Taskleiste, Widgets, Panel, Handy-Kopplung |
| `src/Wallura.Phone` | lokaler Handy-Server (Kestrel) und mobile Web-App |
| `tests/` | xUnit: Layout, Updater, Config, Namen, Handy-Server |
| `cloud/` | Konten-Server (unverändert, nur `MorreTv` ist Administrator) |
| `android/` | bestehende Android-App 2.2.5 (eigenständig, ohne PC-Protokoll) |
| `docs/` | `FEATURES.md` (Inventur), `UPDATE-CONTRACT.md`, `PORT-STATUS.md`, `screens/` |

## Daten

`%APPDATA%\Wallura` – `config.json`, `downloads`, `thumbs`, `tools`, `mpv_<monitor>.log`,
`error.log`, `taskbar_state.txt`.

Unbekannte Schlüssel in der `config.json` bleiben beim Speichern erhalten; Altwerte aus 2.x
werden beim ersten Start migriert.

## Fehlersuche

- **Schwarzes Bild / startet nicht:** `%APPDATA%\Wallura\mpv_0.log` und `error.log` ansehen.
- **YouTube geht nicht mehr:** `yt-dlp` in `%APPDATA%\Wallura\tools` bzw. im
  Programmordner unter `tools\` aktualisieren.
- **Windows-Taskleiste fehlt:** Infobereichs-Symbol → „Taskleiste wiederherstellen“.
- **Wallpaper liegt über den Icons oder fehlt:** Das Einbetten des mpv-Fensters hinter die
  Desktop-Symbole ist die empfindlichste Stelle; `error.log` nennt den Schritt.

## Stand und Grenzen

`docs/PORT-STATUS.md` nennt jede geprüfte und jede **nicht** geprüfte Stelle. Ungeprüft sind
vor allem die Optik der WPF-Oberfläche, die mpv-Einbettung, das Ausblenden der Taskleiste,
Medienanzeige und Lautstärke über Windows-APIs, der Update-Weg 2.x → 3.0 sowie Startzeit und
Speicherverbrauch. Screenshots fehlen aus demselben Grund (siehe
[`docs/screens/README.md`](docs/screens/README.md)). Wetter und Geschwindigkeitstest sind
sichtbare Platzhalter und täuschen keine Werte vor.

## Version 2.3.0 (Python)

Der vollständige Python-Stand liegt auf dem Branch `legacy-python` und als Tag
`v2-python-final`:

```bash
git fetch --tags
git switch legacy-python
```

Seine Funktionsliste steht in [`docs/FEATURES.md`](docs/FEATURES.md). Ein Installer aus
diesem Branch lässt sich über die alte `Wallura.iss` bauen; `%APPDATA%\Wallura` bleibt
unverändert.

## Lizenz

Wallura ist kostenlos und Open Source (MIT-Lizenz), © 2026 MorreTv. Siehe [LICENSE](LICENSE).
Drittanbieter-Komponenten – .NET/WPF, mpv, yt-dlp, NAudio, QRCoder – haben ihre eigenen
Lizenzen.
