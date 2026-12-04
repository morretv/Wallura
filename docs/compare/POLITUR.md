# Politur der Rust-Oberfläche (Punkt 3)

Stand: 4. Dezember 2026 · Branch `rust`

Ziel: Die Oberfläche soll sich hochwertiger anfühlen als 2.3.0, **ohne** Layout,
Farben, Texte, Abstände oder Funktionen zu ändern. Geändert wurde ausschließlich
`app/ui/app.css`. `app/ui/tokens.css`, `index.html` und `app.js` sind unberührt
(die Prüfsumme der Token-Datei bleibt gleich; `node --check app/ui/app.js` läuft
weiter durch).

## 1. Was geändert wurde – Regel für Regel

| # | Regel | Änderung | Begründung |
| --- | --- | --- | --- |
| 1 | `html` | `text-rendering: optimizeLegibility`, `-webkit-font-smoothing: antialiased`, `-webkit-text-size-adjust: 100%` | Kerning/Ligaturen an, Textskalierung nicht doppelt durch die Engine. Schriftgrößen bleiben aus `tokens.css`. |
| 2 | `html, body` | `font-synthesis: none` | Verhindert künstlich gefettete Ersatzschnitte; Segoe UI bringt 400/700 selbst mit. Kein Text ändert seine Größe. |
| 3 | `:focus-visible` (neu) | `outline: 2px solid var(--accent)`, `outline-offset: 2px` | Tastaturbedienung sichtbar. Nur bei Tastatur (`:focus-visible`), Mausklicks bleiben ringfrei. Farbe ist der vorhandene Akzent, kein neuer Wert. |
| 4 | `input:focus-visible`, `select:focus-visible`, `textarea:focus-visible` (neu) | derselbe Ring | Die Eingaberegel setzt `outline: none`; ohne diese Ergänzung hätte ein per Tab erreichtes Feld keinen sichtbaren Fokus. |
| 5 | `input[type="range"]:focus-visible` (neu) | derselbe Ring | Die Lautstärke-Leiste hatte ebenfalls `outline: none`. |
| 6 | `.switch input:focus-visible + .track` (neu) | Ring auf der sichtbaren Spur | Das Kästchen selbst ist `opacity: 0`; ein Ring darauf wäre unsichtbar. |
| 7 | `.version`, `.pill`, `.badge-premium`, `.badge-locked`, `.player .volume span`, `input[type="number"]` | `font-variant-numeric: tabular-nums` | Uhrzeiten, Prozente, Zähler und Versionsnummern springen nicht mehr, wenn sich eine Ziffer ändert. Gilt nur für Ziffern, nicht für Buchstaben. |
| 8 | `.btn` | `transition` 160 ms auf Hintergrund, Rahmen, Textfarbe, Deckkraft | Hover/Fokus/Deaktivieren blendet weich statt zu springen. Kein Verschieben, keine Größenänderung. |
| 9 | `.nav-btn`, `.nav-btn .rail` | `transition` 160/180 ms auf Hintergrund, Textfarbe, Leiste | Reiterwechsel in der Seitenleiste wirkt ruhiger; die 3-px-Leiste blendet ein statt zu erscheinen. |
| 10 | `.monitor-tile` | `transition` 160 ms auf Rahmen, Textfarbe, Hintergrund | Monitorwahl reagiert weich, wie die Knöpfe. |
| 11 | `.segment button` | `transition` 160 ms auf Hintergrund, Textfarbe | Filterreihe (Alle/★/Lokal/…) verhält sich wie die übrigen Knöpfe. |
| 12 | `.card` | `transition` 160 ms auf Rahmen und Hintergrund | Hover und „aktiv“ blenden weich. |
| 13 | `input[...]`, `select` (Sammelregel) | `transition` 160 ms auf Rahmenfarbe/Hintergrund | Fokuswechsel im Formular springt nicht mehr. |
| 14 | `.page` | `scrollbar-gutter: stable`, `overscroll-behavior: contain` | Beim Füllen der Bibliothek erscheint die Bildlaufleiste, ohne den Inhalt um 8 px zu verschieben. `overscroll-behavior` verhindert, dass ein Seitenende die ganze Ansicht „durchzieht“. |
| 15 | `.dialog` | `scrollbar-gutter: stable` | Ein längerer Dialog (z. B. Fehlertext) scrollt, ohne dass der Text beim Erscheinen der Leiste um 8 px umbricht. |
| 16 | `.overlay`, `.dialog`, `.toast` + drei `@keyframes` (neu) | Einblenden in 180 ms (Deckkraft, Dialog/Toast zusätzlich 4–6 px von unten) | Dialoge und Hinweise „ploppen“ nicht mehr. Positionen im Endzustand sind exakt wie vorher. |
| 17 | `.row .desc`, `.section-note`, `.monitor-text`, `.dialog .sub`, `.dialog .notice`, `.empty p`, `.cloud-status`, `.list-row .meta` | `overflow-wrap: break-word` | Sehr lange Wörter (Pfade, Links, Hostnamen) liefen aus dem Kasten und wurden abgeschnitten. Normale Texte brechen unverändert. |
| 18 | `@media (prefers-reduced-motion: reduce)` (neu) | Animationen/Übergänge auf ~0 ms | Wer Bewegung reduziert haben will, bekommt sie nicht. |

## 2. Was **nicht** geändert wurde (und warum)

- **Keine Farben, keine Schriftgrößen, keine Abstände, keine Radien, keine
  Höhen.** Alle Werte kommen weiter aus `tokens.css`; dort wurde nichts
  ergänzt oder geändert.
- **Keine neuen Elemente, keine neuen Texte.** `index.html` und `app.js` sind
  unverändert.
- **Keine globale `line-height`.** 2.3.0 setzt keine Zeilenhöhe auf
  Fensterebene; ein globaler Wert würde Zeilenhöhen und damit Kartenhöhen
  verschieben. Zeilenhöhen wurden nur dort angefasst, wo schon eine stand
  (1.35–1.5).
- **Reiterwechsel der Seiten bleibt ein harter Wechsel.** `.page` schaltet
  über `display: none/block`; ein Überblenden ginge nur, wenn `app.js` eine
  Klasse mit Verzögerung setzt (siehe Abschnitt 4).
- **`scrollbar-gutter` kostet 8 px Inhaltsbreite.** Das ist der Preis dafür,
  dass nichts springt. Geprüft: die Spaltenzahl der Bibliothek bleibt bei
  1120, 1280, 1366, 1440, 1600, 1920, 2560 und 3440 px Fensterbreite gleich
  (2 / 3 / 3 / 4 / 4 / 5 / 8 / 11 Spalten, mit und ohne Reservierung).

## 3. Was geprüft wurde – und was nicht

Geprüft (in dieser Linux-Umgebung möglich):

- `app/ui/app.css`: Klammernbilanz 184 / 184, Kommentare 20 / 20, keine
  doppelten Regelköpfe, keine neue Farb- oder Maßangabe (alle `var(--…)`).
- `node --check app/ui/app.js`: Syntax in Ordnung (Datei unverändert).
- Spaltenzahl-Rechnung für `scrollbar-gutter` (Abschnitt 2), mit einem
  kleinen Skript gegen die echten Grid-Werte (268 px Mindestbreite, 9 px
  Abstand, 252 px Seitenleiste, 20/20 px Rand, 10 px Seitenrand).

**Nicht geprüft:** Es gibt hier keinen Browser und kein WebView2. Die Optik
wurde **nicht angesehen** – weder bei 100 % noch bei 125/150/175 %, weder hell
noch dunkel. Belegt ist nur, dass die Datei gültig ist und die Werte aus
`tokens.css` stammen. Der optische Abgleich mit 2.3.0 (Referenzbilder fehlen
weiterhin, siehe `docs/reference/README.md`) und die Prüfung auf Ruckler beim
Scrollen/Größeändern brauchen einen Windows-PC.

Ebenfalls nicht gemessen: Startzeit und Leerlaufverbrauch. Beides hängt an
mpv/WebView2 und lässt sich ohne Windows nicht seriös beziffern; Zahlen im
README wären geraten und stehen deshalb dort nicht.

## 4. Politur, die nur mit HTML/JS ginge (nicht gemacht)

1. **Seitenwechsel überblenden** (100–150 ms): `app.js` müsste beim Wechsel
   eine Klasse `leaving` setzen, nach 120 ms `display` umschalten und
   `entering` entfernen. Reine CSS-Lösung gibt es bei `display: none` nicht.
2. **Dialoge ausblenden** statt sofort entfernen: `close()` in `app.js` ruft
   `root.replaceChildren()`; ein Ausblenden bräuchte ein `setTimeout` von
   ~150 ms vor dem Entfernen.
3. **Toast-Ausblenden** kurz vor Ablauf: `toast()` entfernt nach 3600 ms; eine
   CSS-Animation müsste genau diese Dauer nachbauen und wäre bei jeder
   Änderung der JS-Zeit falsch. Deshalb nur Einblenden.
4. **Kartenliste ohne Sprung beim Nachladen der Vorschaubilder**: Die Karten
   haben bereits ein festes Seitenverhältnis (`aspect-ratio: 16 / 9`), deshalb
   springt dort nichts. Ein Platzhalter mit fester Höhe wäre nur nötig, wenn
   `app.js` Karten erst nach dem Laden einfügt.
5. **Symbole schärfer**: Die Oberfläche benutzt Textzeichen (★, ⏭, ✕ …) aus
   Segoe UI/Segoe UI Symbol. Bei 125/150/175 % skaliert WebView2 sie als
   Vektorglyphen – scharf. Ein Icon-Font oder SVG würde das Aussehen ändern und
   war nicht Teil des Auftrags.
