# Logo: 2.3.0 an jeder Stelle, in jeder Größe

Stand: 4. Dezember 2026 · Fassung 4.1.0

## Was in 4.0.0 falsch war

| Stelle | 4.0.0 | 2.3.0 | jetzt |
| --- | --- | --- | --- |
| `icon.ico` (EXE, Explorer, Taskleiste, Alt-Tab) | **ein einziges** 256-px-Bild; Windows musste auf 16/24/32/48/64 herunterskalieren → unscharf, Rand verwaschen | PyInstaller bekam `wallura.ico` mit 16/32/48/64/128/256 (aus `make_icon.py`) | 7 echte Bilder: 16, 24, 32, 48, 64, 128, 256 (`assets/icons/wallura.ico`) |
| Fenstersymbol / Titelleiste | 256er-PNG, vom System verkleinert | `make_icon(64)` zur Laufzeit | 16–64 px je nach Skalierung, Farbe wie `cfg["icon"]` |
| Infobereich (Tray) | dasselbe 256er-PNG → unscharf, besonders bei 150/200 % | `make_icon(64, style)` | 16/20/24/32/40/48/64 px, gewählt aus der DPI des Hauptbildschirms |
| Logo in der App (Kopfbereich) | **ein „W“ aus CSS** – nicht das Logo | `make_icon(128)` auf 40×40 | `app/ui/icons/wallura-80.png` in 40×40 (2× für HiDPI) |
| Anmelde-/Passwortdialoge | kein Logo | `make_icon(128)` auf 38×38 | `app/ui/icons/wallura-76.png` in 38×38 |
| Installer / Deinstallation | `icons/icon.ico` (nur 256) | `wallura.ico` | `assets/icons/wallura.ico` (7 Größen), Deinstallation nimmt das EXE-Symbol |
| Desktop-/Startmenü-Verknüpfung | EXE-Symbol (unscharf) | EXE-Symbol | EXE-Symbol (jetzt mehrgrößig), `IconFilename` ausdrücklich gesetzt |
| Autostart-Eintrag | kein Symbol (Registry-Wert) | kein Symbol | kein Symbol (Windows zeigt das EXE-Symbol) |
| Favicon der Oberfläche | keins | – | `app/ui/favicon.png` (32 px) |

## Woher die Bilder kommen

`tools/make_icons.py` baut beide Zeichenroutinen von 2.3.0 exakt nach (ohne
PIL, mit 4×4-Kantenglättung):

- **Programmsymbol** – `make_icon.py`: abgerundetes Quadrat, Rand 8 px bei
  256 px, Radius 256/4, weißes Play-Dreieck.
- **Logo in App, Fenster und Tray** – `wallura.py:917` `make_icon()`: Rand
  2 px, Radius `size/4`, Kontur in der Markierungsfarbe (Alpha 70), Dreieck in
  der Markierungsfarbe. Farben aus `wallura.py:189` `ICON_STYLES` (Blau, Neon,
  Violett, Gold, Mint, Anthrazit).

Der Rand wird mitskaliert (8/256 bzw. 2/256). Fest bei 16 px wäre er größer als
das halbe Bild – `make_icon.py` selbst hätte bei 16 px eine leere Kachel
erzeugt, weil `(8, 8, 8, 8)` kein Rechteck mehr ist.

Neu erzeugen:

```bash
python3 tools/make_icons.py          # schreibt alle Dateien
python3 tools/make_icons.py --check  # prüft, ob alles vorhanden ist
```

## Vorher / Nachher

`vorher-N.png` ist das 256er-Bild aus 4.0.0, so wie Windows es auf N Pixel
verkleinert; `nachher-N.png` ist das echte Bild für N Pixel.

| Größe | vorher | nachher |
| --- | --- | --- |
| 16 px | [vorher-16.png](vorher-16.png) | [nachher-16.png](nachher-16.png) |
| 24 px | [vorher-24.png](vorher-24.png) | [nachher-24.png](nachher-24.png) |
| 32 px | [vorher-32.png](vorher-32.png) | [nachher-32.png](nachher-32.png) |
| 48 px | [vorher-48.png](vorher-48.png) | [nachher-48.png](nachher-48.png) |
| 64 px | [vorher-64.png](vorher-64.png) | [nachher-64.png](nachher-64.png) |
| 128 px | [vorher-128.png](vorher-128.png) | [nachher-128.png](nachher-128.png) |
| 256 px | [vorher-256.png](vorher-256.png) | [nachher-256.png](nachher-256.png) |

Die alte ICO-Datei liegt zum Vergleich als `vorher-icon-4.0.0.ico` daneben.

## Symbol-Cache von Windows leeren

Windows merkt sich Symbole. Wenn nach der Installation noch das alte zu sehen
ist:

1. **Am schnellsten** (Explorer neu zeichnen lassen), PowerShell:
   ```powershell
   ie4uinit.exe -show
   ```
2. **Wenn das nicht reicht** – Symbol-Cache löschen (PowerShell):
   ```powershell
   Stop-Process -Name explorer -Force
   Remove-Item "$env:LOCALAPPDATA\Microsoft\Windows\Explorer\iconcache*" -Force
   Start-Process explorer
   ```
3. **Taskleiste/Startmenü** zeigen zwischengespeicherte Verknüpfungen:
   `Wallura` aus Taskleiste lösen und neu anheften.
4. **Infobereich**: Wallura beenden (Tray → Beenden) und neu starten; das
   Symbol wird bei jedem Start in der Größe der aktuellen Skalierung gesetzt.

## Was hier nicht geprüft werden konnte

Diese Umgebung ist Linux ohne Windows-Oberfläche. Gerendert und geprüft sind
die Bilddateien selbst (Größen, Transparenz, Kanten – siehe Tabelle oben);
**nicht** geprüft ist, wie Explorer, Taskleiste, Alt-Tab, Infobereich und der
Installer sie unter Windows anzeigen. Das steht in `ABWEICHUNGEN.md` unter
„Noch nicht geprüft“.
