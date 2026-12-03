# Referenzbilder von Wallura 2.3.0

Das Aussehen ist das wichtigste Abnahmekriterium. Deshalb wird die Oberfläche
der Rust-Fassung **nicht** nachgebaut, bevor echte Bilder von 2.3.0 vorliegen.
Raten ist ausdrücklich verboten (Auftrag, „Vorgehen gegen schlechtes Aussehen“).

Ich kann die App hier nicht starten: dieser Rechner ist Linux ohne Desktop,
ohne Windows-Oberfläche und ohne installiertes 2.3.0. **Bitte nimm die Bilder
selbst auf und lege sie hier ab.** Sobald sie da sind, baue ich Bildschirm für
Bildschirm nach und lege pro Bildschirm ein Vergleichsbild in `docs/compare/` ab.

## Aufnahme

1. Wallura **2.3.0** starten – entweder das Release `v2.3.0` installieren oder
   im Repo `git checkout v2.3.0`, dann `pip install -r requirements.txt` und
   `python wallura.py`.
2. Windows-Anzeige auf **100 %** stellen, Fenster auf 1280×860 (Standardgröße).
3. Screenshot vom ganzen Fenster (nicht vom Bildschirm), PNG, ohne Mauszeiger.
4. Danach dasselbe bei **150 %** Skalierung (Windows-Einstellungen → Anzeige).
   Wenn es schnell geht, zusätzlich 125 % und 175 %.
5. Dateien genau so benennen: `NN-name-100.png` bzw. `NN-name-150.png`.

## Was gebraucht wird

| Nr. | Bild | Zustand |
| --- | --- | --- |
| 01 | Bibliothek, leer | keine Einträge, Leerzustand sichtbar |
| 02 | Bibliothek, gefüllt | mindestens 6 Karten, Favorit und YouTube-Eintrag dabei |
| 03 | Bibliothek, Suche | Suchfeld mit Text, Treffer |
| 04 | Bibliothek, keine Treffer | „Keine Treffer“-Zustand |
| 05 | Bibliothek, Filter aktiv | z. B. „★ Favoriten“ |
| 06 | Bibliothek, Kontextmenü | Rechtsklick auf eine Karte |
| 07 | Bibliothek, Hover | Mauszeiger über einer Karte (Knöpfe sichtbar) |
| 08 | Bibliothek, Download läuft | Fortschrittsanzeige |
| 09 | Einstellungen, Konto | oberer Bereich mit Kontozeile und Administratorzeile |
| 10 | Einstellungen, Wiedergabe | alle Zeilen dieses Abschnitts |
| 11 | Einstellungen, System | alle Zeilen |
| 12 | Einstellungen, Tools | inkl. Versionszeile und Update-Schalter |
| 13 | Einstellungen, Info | Version, Lizenz, Tastenkürzel |
| 14 | Einstellungen, Auswahlmenü offen | ein Dropdown aufgeklappt (Kontrast prüfen) |
| 15 | Anmeldedialog | „Anmelden“ |
| 16 | Dialog „Konto erstellen“ | Erststart |
| 17 | Dialog „Passwort ändern“ | |
| 18 | Dialog „Link hinzufügen“ | mit Beispiel-URL |
| 19 | Dialog „Datei hinzufügen“ | Windows-Dateidialog, falls eigen gestaltet |
| 20 | Dialog „Als Administrator anmelden“ | |
| 21 | Bestätigungsdialog | z. B. Konto löschen oder Wallpaper entfernen |
| 22 | Update-Hinweis | „Update verfügbar“-Dialog |
| 23 | Tray-Menü | aufgeklappt, alle Einträge lesbar |
| 24 | Wallpaper aktiv | Desktop mit laufendem Video hinter den Symbolen (nur zur Kontrolle) |

**Nicht nötig:** Notch, Taskleiste und Widgets – die sind laut Auftrag nicht
Teil dieser Lieferung.

## Wohin damit

- Am einfachsten: die PNG-Dateien in diesen Ordner legen und committen
  (`docs/reference/`), oder
- im Chat anhängen; ich lege sie dann hier ab.

Zusätzlich hilfreich, aber optional: ein Screenshot der Konten-Übersicht
(„Konten auf allen PCs“), sobald der Admin-Fix aus `docs/ADMIN-FEHLER.md`
installiert ist – daran prüfe ich die Admin-Oberfläche.

## Was ich daraus mache

1. Farben, Radien, Abstände und Schriftgrößen aus `src/tokens.css` gegen die
   Bilder prüfen (die Werte sind exakt aus dem Code, nicht geschätzt).
2. Pro Bildschirm ein Vergleichsbild `docs/compare/NN-name.png` erzeugen:
   alt links, neu rechts, gleiche Größe.
3. Abweichungen mit Begründung in `docs/compare/ABWEICHUNGEN.md` festhalten.
4. Abnahme: Positionen auf 4 px genau, Farben exakt, Schrift, Symbole und Texte
   gleich.
