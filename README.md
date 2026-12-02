# Wallura – Live-Wallpaper-Engine für Windows 10/11

## Starten

1. Python 3.10+ installieren (https://www.python.org, Haken bei „Add to PATH“).
2. `install_and_run.bat` doppelklicken.
3. In Wallura links auf **„Tools installieren / aktualisieren“** klicken.
   Das lädt `yt-dlp` (für YouTube) und installiert `mpv` (Player) per winget.
   Klappt winget nicht: `mpv.exe` manuell nach `%APPDATA%\Wallura\tools` kopieren.
4. Datei oder Link hinzufügen, Karte anklicken – fertig.

Optional: `ffmpeg` (`winget install Gyan.FFmpeg`) für Downloads in voller Qualität.

## Installer bauen

`build_installer.bat` ausführen → `installer\Wallura-Setup.exe`. Dabei lädt `fetch_tools.py` automatisch
`mpv.exe` und `yt-dlp.exe` nach `tools\`, und der Installer legt sie mit ins Programmverzeichnis
(`{app}\tools`). Wer Wallura per Setup installiert, muss also keine Tools mehr nachinstallieren.
„Tools installieren / aktualisieren“ in der App bleibt für yt-dlp-Updates nützlich.

## Als .exe bauen

`build_exe.bat` ausführen → `dist\Wallura.exe`.

## Funktionen

- Lokale Dateien (mp4, webm, mkv, mov, gif, Bilder), Web-Links (direkte Videos oder alles, was yt-dlp kann), YouTube
- ⬇ lädt Links in die Bibliothek, danach offline nutzbar
- Lautstärke, Anpassung (Füllen / Einpassen / Strecken), Monitor-Auswahl, Max-Qualität
- ★ Favoriten (Stern auf der Karte), Filter „★ Favoriten“ und ★🎲 Zufall nur aus Favoriten
- 🎲 Zufall ohne direkte Wiederholung; Doppelklick auf eine Karte legt sie auf alle Monitore
- Automatischer Wechsel alle 5 / 15 / 30 Minuten, jede Stunde oder alle 3 Stunden – optional nur mit Favoriten
- Ruhezeiten: zwischen 22 und 7 Uhr wird nicht automatisch gewechselt
- Tag/Nacht-Wallpaper: zwischen 20 und 7 Uhr läuft automatisch ein eigenes Video
- Wiedergabe: Geschwindigkeit (0,5× bis 2×), Helligkeit, Spiegeln, 180°-Drehung, Schwarzweiß
- Sortierung (Zuletzt / Titel A–Z / Meistgesehen / Favoriten zuerst) und Suche auch in der Quelle
- Eigene Titel vergeben, Wiedergabe-Zähler auf der Karte und Statistik in den Einstellungen
- Duplikate entfernen, Vorschaubilder neu erzeugen, alle Favoriten löschen
- Bibliotheksliste als JSON exportieren und wieder importieren
- Screenshot des laufenden Wallpapers als PNG
- Zufällig beim Start, Pause im Akkubetrieb, Pause bei Vollbild-Apps (Spiele usw.)
- Tray-Hinweis beim Wechsel, Tastaturkürzel: Leertaste = Pause, N = nächstes, R = zufällig, F = Favorit
- Tray-Icon (Pause, Nächstes, Nächstes Favorit, Zufällig, Stoppen, Beenden), Autostart mit Windows
- Nach einem mpv-Absturz startet das Wallpaper automatisch neu

## Notch, Taskleiste und Widgets

Oben in der Mitte liegt optional die **Island-Taskleiste (Notch)**: ein schmaler
Pille-Knopf, der zu einem Panel mit vier Tabs aufklappt – **Musik** (Cover, Titel,
Künstler, Fortschritt, Zurück/Play/Pause/Weiter), **Widgets** (Akku, Ping, Uhr),
**Schnellzugriff** (Ordner, Windows-Einstellungen, Sound, Netzwerk, Mitteilungen)
und **Info**. Der Notch stiehlt keiner Anwendung den Fokus, taucht nicht in Alt+Tab
auf und versteckt sich bei Vollbild-Apps.

Die **eigene Taskleiste** kann unten schweben oder als **Side-Taskbar** senkrecht am
linken/rechten Rand sitzen. Neu sind der **Mini-Player** (Cover, Play/Pause, Songtitel
als Tooltip) und der **Infobereich** mit Netzwerk-, Lautstärke-, Mitteilungs-Symbol und
dem Pfeil für ausgeblendete Symbole. Diese vier Symbole sind Anzeige; ein Klick öffnet
die passende Windows-Seite (das Aufklappen des echten Infobereichs ginge nur über
UI Automation).

Auf dem Wallpaper selbst zeigt das **mpv-ASS-Overlay** (kein zusätzliches Fenster,
keine Klicks) drei Widgets: **Musik** (Vinyl-Scheibe, Titel, Künstler, Fortschritt),
**Akku** (Prozent, Ladezustand, Balken) und **Ping** (Latenz, grün/gelb/rot). Dazu
kommen vier **Day-Clock-Stile** (Gestapelt, Uhr groß, Kompakt, Nur Uhrzeit) mit
24- oder 12-Stunden-Format. Das Desk-Overlay nutzt weiterhin id 27, die Widgets
id 28 – beide werden im selben Sekundentakt gezeichnet, Musik nur bei Änderung.

Alles ist unter **Einstellungen → Desktop-Extras** einzeln schaltbar, inklusive
Monitor-Auswahl für Leiste, Notch und Widgets. **Pick a look** setzt fertige Looks
(Standard, Mitternacht, Neon, Ruhig). **Share my setup** exportiert und importiert nur
diese Darstellung als JSON – keine Konten, Tokens oder Dateipfade.

Medien kommen über die Windows-Session-API (SMTC). Dafür steht `winsdk` in
`requirements.txt` (Python 3.8–3.12); ab Python 3.13 wird stattdessen
`winrt-Windows.Media.Control` installiert. Fehlt beides oder läuft kein Player,
bleiben die Anzeigen leer, und die Medientasten (Play/Pause, Weiter, Zurück) wirken
trotzdem. Der Installer-Build nimmt die Pakete über `--hidden-import` mit.

## Glas-Optik

Notch, Taskleiste, Seitenleiste und Widgets benutzen ein gemeinsames, gerendertes
Glas-Material (`wallura_theme.py`): tiefer Farbverlauf, Frost von oben, zwei weiche
Lichtblobs (Akzent und Violett), feine Körnung, Höhenlicht und eine gebrochene Kante.
Innen liegen abgerundete Flächen in passenden Tönen – Chips, Karten, Kreise und
Konturen statt aufgeklebter Rechtecke.

Warum kein echtes Acrylic? Ein tkinter-Canvas malt deckend, ein Acrylic-Aufruf
dahinter wäre unsichtbar. Ein Desktop-Screenshot als „eingefrorener Blur“ würde
fremde Fenster und private Inhalte dauerhaft in der Leiste abbilden – das macht
Wallura bewusst nicht. `wallura_glass.py` enthält weiterhin die Windows-Aufrufe für
Acrylic und Fensterrundung, falls ein Fenster ohne Canvas-Inhalt dazukommt.

Die Optik ist überall gleich aufgebaut: 30 px Rundung am Panel, 13 px an Knöpfen,
Akzent `#5cc8ff`, Text `#f3f5f9`, gedämpft `#98a3b5`. Hover hellt die Fläche auf und
färbt das Symbol im Akzent; aktive Elemente tragen einen Akzentpunkt bzw. eine
Akzentkante.

## Pro Monitor ein eigenes Wallpaper

- Links unter **Monitor** siehst du eine kleine Karte deiner Monitore mit dem jeweils laufenden Wallpaper.
- Monitor anklicken (blauer Rahmen = Ziel), dann in der Bibliothek ein Wallpaper wählen – nur dieser Monitor wechselt.
- **Alle Monitore gleich** setzt das nächste Wallpaper auf alle Monitore.
- „Stoppen“ und „Nächstes Wallpaper“ (Tray) wirken ebenfalls auf das gewählte Ziel.
- Die Lautstärke gilt für alle Monitore gleich – bei unterschiedlichen Videos am besten auf 0 lassen.

## Automatische Updates (GitHub)

1. In `wallura.py` oben `GITHUB_REPO = "name/repo"` auf dein öffentliches Repo setzen.
2. Neue Version: `APP_VERSION` erhöhen, `build_installer.bat` ausführen und `installer\Wallura-Setup.exe`
   als Datei an ein **GitHub-Release** hängen (Tag z. B. `v1.2.0`).
   Oder automatisch: Tag pushen (`git tag v1.2.0 && git push origin v1.2.0`) – `.github/workflows/release.yml`
   lädt die Tools, baut den Installer und legt das Release an (braucht `requirements.txt` und `fetch_tools.py` im Repo).
3. Wallura prüft beim Start und danach alle 6 Stunden, lädt das Update (bei aktivem Schalter
   „Updates automatisch laden“) herunter und zeigt oben **„Jetzt installieren“**. Der Installer läuft still
   und startet Wallura danach neu. „Nach Updates suchen“ prüft sofort.

Updates gibt es nur in der installierten Version (.exe), nicht beim Start aus dem Quellcode.

## Konten und Administrator

Wallura kann mehrere lokale Konten verwalten (**Einstellungen → Benutzer**). Genau ein Konto ist
Administrator: **MorreTv**. Die Rolle wird nicht lokal vergeben, sondern ausschließlich vom
Konten-Server bestätigt. Beim Anmelden als MorreTv prüft der Server Name und Passwort gegen den
serverseitigen Hash `ADMIN_PASSWORD_HASH` und gibt bei Erfolg ein Token mit 30 Tagen Laufzeit aus.
Ohne dieses Token zeigt die App keine Admin-Funktionen, und die Konten-Übersicht bleibt verborgen –
auch wenn in `accounts.json` etwas anderes steht. Alle anderen lokalen Konten sind normale Nutzer;
ein früher vergebenes lokales Admin-Konto wird beim ersten Start auf „Nutzer“ herabgestuft, die
Daten bleiben erhalten.

Nur mit gültigem Admin-Token:

- **Konten auf allen PCs** – Liste aller gemeldeten Konten mit PC-Name, Plattform, Version und
  „zuletzt gesehen“
- **Premium** setzen und entziehen, Konto **sperren**, **entsperren** oder **löschen**
- **Passwort** eines Kontos zurücksetzen
- **alle Tokens widerrufen** und das **eigene Admin-Passwort ändern**

Einen Endpunkt, der einem anderen Konto die Admin-Rolle gibt, gibt es nicht. Premium und Sperre
liegen auf dem Server: Die App holt den Stand beim Start und danach regelmäßig und merkt ihn sich
nur zwischen, damit Änderungen auf allen PCs zeitnah ankommen.

Das Admin-Token liegt unter Windows per DPAPI (`CryptProtectData`) verschlüsselt in der Config,
nicht im Klartext. **Abmelden** in der Konten-Übersicht löscht es lokal und widerruft es auf dem
Server.

### Admin-Zugang einrichten

1. Passwort-Hash erzeugen – Anleitung und Beispiel in [`cloud/README.md`](cloud/README.md).
2. Den Hash auf dem Server als Secret `ADMIN_PASSWORD_HASH` setzen (niemals im Repo).
3. Den Server in `cloud/` neu deployen.
4. In der App mit **MorreTv** und dem zugehörigen Passwort anmelden. Danach ist die
   Konten-Übersicht auf jedem PC verfügbar, auf dem du dich als MorreTv anmeldest.

Reservierte Namen kann niemand registrieren – weder lokal noch auf dem Server: `MorreTv`, `admin`,
`administrator`, `root`, `system`, `wallura` und `support`. Die Prüfung ignoriert Groß- und
Kleinschreibung, Unicode-Schreibweisen (NFKC) sowie Leerzeichen, Punkte, Unterstriche und
Bindestriche; `Morre.Tv`, `morre_tv` und `MORRETV` zählen also alle als belegt.

## Sicherheit

**Wer Administrator ist, entscheidet der Server.** Der Python-Client fragt die Rolle beim Server ab
und zeigt Admin-Funktionen nur nach einer gültigen Anmeldung als MorreTv. Ein Eintrag in
`accounts.json` reicht dafür nicht. Serverseitig durchgesetzt werden:

- Admin-Anmeldung ausschließlich für MorreTv, mit konstanten Zeitvergleichen und ohne Hinweis
  darauf, ob ein Name existiert (ohne gültiges Token: `401`)
- reservierte Namen in normalisierter Form (siehe oben)
- Premium und Sperre – der Client kann sie nur anzeigen, nicht selbst setzen
- Token-Widerruf, Ablauf nach 30 Tagen und Rate-Limit pro IP und pro Konto mit Sperre nach
  mehreren Fehlversuchen
- HTTPS-Pflicht; Passwörter und Tokens erscheinen nicht in Logs
- authentifizierte Anfragen laufen nie ohne Zertifikatsprüfung

**Die ehrliche Grenze:** Wallura ist Open Source, und der Python-Client läuft auf fremden PCs. Wer
seinen eigenen Rechner kontrolliert, kann den Client verändern und sich dort Admin-Oberflächen
anzeigen lassen – das lässt sich technisch nicht verhindern. Geschützt sind die Serverdaten und die
Konten-Übersicht: Ohne gültiges Token gibt es keine Kontodaten, keine Änderungen an Premium oder
Sperre und keinen Zugriff auf die Übersicht. Ein manipulierter Client kann also Abläufe vortäuschen,
aber nichts am Server bewirken.

Klartext-Passwörter und der Admin-Hash stehen weder im Repo noch in der App; der Hash existiert nur
als Server-Secret, das Admin-Token nur DPAPI-verschlüsselt auf dem jeweiligen PC.

## Handy (Android)

Im Ordner `android/` liegt die Android-App – aufgebaut wie die Desktop-Version. Oben schwebt die
**Notch** als Glas-Pille mit Uhrzeit und laufendem Wallpaper; ein Tippen klappt das Panel mit vier
Tabs auf: **Musik** (Cover, Titel, Wellen-Fortschritt, Pause/Weiter/Stopp), **Widgets** (Akku, Ping,
Uhr, Bibliothek), **Schnellzugriff** (WLAN, Töne, Bluetooth, Display, Akku, Speicher, Apps, Wallpaper
setzen, Datei hinzufügen, App-Info) und **Info** (Version, Statistik, Updates, GitHub).
Unten liegt das schwebende **Dock** mit Mini-Player, Pause/Weiter/Stopp, Bibliothek, Einstellungen
und Lautstärke.

Das Glas wird auch hier **gerendert** (`Glass.java`): derselbe Farbverlauf, Frost, die zwei Lichtblobs,
Körnung, Höhenlicht und gebrochene Kante wie in `wallura_theme.py` – keine Acrylic-Aufrufe, keine
Screenshots fremder Fenster. Farben und Radien sind identisch (Akzent `#5cc8ff`, Text `#f3f5f9`,
gedämpft `#98a3b5`).

Dazu wie gehabt: Videos importieren, per Favoriten-Stern sortieren, zufällig wählen, Lautstärke und
Anpassung einstellen und das Ganze als Live-Wallpaper setzen.
Der automatische Wechsel (Aus / 5 / 15 / 30 / 60 Minuten) läuft auch auf dem Homescreen, wenn die App
nicht geöffnet ist. Bei jedem Tag `v*` baut die CI die APK und hängt sie an das Release.

Auch auf dem Handy gibt es Sortierung (Neu / A–Z / Meistgesehen / ★ zuerst), eigene Titel über langes
Drücken, Wiedergabe-Zähler, Statistik, Duplikate entfernen, Favoriten-Playlist, Ruhezeiten, zufällige
Reihenfolge, Wechsel-Hinweis, Geschwindigkeit, Zufällig beim Start, Pause im Energiesparmodus,
ein separates Nacht-Video (20–7 Uhr), ein Sperrbildschirm-Standbild aus dem aktiven Video und den
Export der Bibliotheksliste als JSON.

## Daten

`%APPDATA%\Wallura` – config.json, downloads, thumbs, tools, mpv-Logs (`mpv_0.log`)

## Fehlersuche

- Schwarzes Bild / startet nicht: `%APPDATA%\Wallura\mpv_0.log` ansehen.
- YouTube geht nicht mehr: „Tools installieren / aktualisieren“ (yt-dlp-Update).
- Wallpaper liegt über den Icons oder fehlt (Windows 11 24H2): Das Einbetten in `get_wallpaper_parent()` / `place()` in `wallura.py` ist die empfindlichste Stelle.

## Lizenz

Wallura ist kostenlos und Open Source (MIT-Lizenz), © 2026 MorreTv. Siehe [LICENSE](LICENSE).
Drittanbieter-Komponenten (customtkinter, pystray, Pillow, pywin32, mpv, yt-dlp) haben ihre eigenen Lizenzen.

---

## Wallura 3.0 (C#/.NET 10)

Ab 3.0 ist die App in C# mit WPF umgesetzt. Der Python-Stand 2.3.0 bleibt als
`legacy-python` und als Tag `v2-python-final` erhalten.

| Ordner | Inhalt |
| --- | --- |
| `src/Wallura.Core` | portabler Kern: Config (inkl. Migration), Layout-Dienst, Updater-Vertrag, Konten/Admin, Namensregeln |
| `src/Wallura.App` | WPF-Oberfläche, mpv-Einbettung, Glas, Notch, Taskleiste, Widgets, Panel, Handy-Kopplung |
| `src/Wallura.Phone` | lokaler Handy-Server (Kestrel) + mobile Web-App, standardmäßig aus |
| `tests/` | xUnit: `OverlayLayoutTests`, Updater, Config, Namen, Handy-Server |
| `cloud/` | Kontenserver (unverändert, nur `MorreTv` ist Administrator) |
| `android/` | bestehende Android-App 2.2.5 (eigenständig, **kein** PC-Protokoll) |
| `docs/` | `FEATURES.md` (Inventur), `UPDATE-CONTRACT.md`, `PORT-STATUS.md` |

### Bauen und testen

```bash
dotnet build Wallura.sln
dotnet test Wallura.sln        # 75 Tests
```

Windows-Installer: `build_installer.bat` → `installer\Wallura-Setup.exe`
(`dotnet publish` self-contained, Einzeldatei, danach Inno Setup).

### Update von 2.x

Der Vertrag ist unverändert: `Wallura-Setup.exe` am GitHub-Release, Tag
`vMAJOR.MINOR.PATCH`, stiller Lauf mit `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART`,
Neustart über `Wallura.exe --minimized`. `Wallura.iss` behält bewusst **keine**
explizite `AppId` (Vorgabe = `AppName`), damit die Installation in-place ersetzt wird.
Einzelheiten: `docs/UPDATE-CONTRACT.md`.

### Sicherheit

Administrator ist ausschließlich `MorreTv`, und **die Entscheidung trifft allein der
Server**. Ohne gültiges Admin-Token antwortet jeder Admin-Endpunkt mit `401`; es gibt
keinen Endpunkt, der einem anderen Konto Adminrechte gibt. Lokale Rollen werden beim
Laden auf `user` gesetzt, das Admin-Token liegt DPAPI-verschlüsselt (`CurrentUser`).
Grenze, ehrlich: Wallura ist Open Source – ein manipulierter Client lässt sich nicht
verhindern, der Server verweigert aber jede Adminaktion ohne Token.

### Handy-Dashboard

Standardmäßig aus. Einschalten in den Einstellungen, dann Kopplungscode und QR-Code
scannen; das Handy öffnet die mobile Web-App im lokalen Netz. Es gibt **keine**
Anbindung an die vorhandene APK, weil diese kein PC-Protokoll besitzt.
Gefährliche Aktionen sind serverseitig auf eine Liste begrenzt, brauchen eine
Bestätigung und sind rate-limitiert.

### Stand und Grenzen

`docs/PORT-STATUS.md` nennt jede geprüfte und jede **nicht** geprüfte Stelle
(Optik, mpv-Einbettung, Update-Test, Startzeit). Es wurde noch **kein** Release
getaggt: Der Update-Test 2.x → 3.0 muss zuerst auf Windows bestanden sein.
