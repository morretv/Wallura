# Inventur 2.3.0 – Bibliothek

Quelle: `wallura.py` auf Tag `v2.3.0`. Alle Zeilenangaben beziehen sich auf diese Datei.
Nur Code-Fakten; nichts ergänzt, was nicht im Code steht.

## 1. Aufbau der Seite

| Element | Aussehen / Text | Zeile |
| --- | --- | --- |
| Überschrift | `Bibliothek`, Schrift 28 px **bold**, Farbe `TEXT`, linksbündig | 3281 |
| Zähler unter der Überschrift | Schrift 12, `MUTED`; Text siehe Abschnitt 4 | 3282–3283 |
| Knopf rechts oben 1 | `＋  Link` (zwei Leerzeichen nach dem Plus), `secondary`, 90×34 | 3285 |
| Knopf rechts oben 2 | `＋  Datei`, `primary`, 100×34, 8 px Abstand zum Link-Knopf | 3286 |
| Suchfeld | Platzhalter `Suchen …`, Breite 200, Höhe 34, Radius `BTN_RADIUS` = 11, Fläche `SURFACE`, ohne Rahmen | 3289–3293 |
| Filter (Segment-Knopf) | Reihenfolge: `Alle`, `★ Favoriten`, `Lokal`, `YouTube`, `Web`; Höhe 30, Radius 8, ausgewählt `ACCENT_DIM`, unausgewählt `SURFACE`, Hover `SURFACE2`; Schrift 12 | 3296–3302, Liste 250 |
| Sortierung (OptionMenu) | `Zuletzt hinzugefügt`, `Titel A–Z`, `Meistgesehen`, `Favoriten zuerst`; Breite 160 | 3303–3307, Liste 244 |
| Knopf rechts in der Filterzeile | `🎲  Zufällig`, `secondary`, 130×30 | 3314–3315 |
| Knopf davor | `★  Zufall`, `secondary`, 104×30 | 3313–3314 |
| Raster | scrollbar, Scrollbalken `BORDER`, Hover `MUTED`, ohne Rahmen | 3317–3318 |

## 2. Karten im Raster

| Punkt | Fakt | Zeile |
| --- | --- | --- |
| Spaltenberechnung | `avail = Fensterbreite/Skalierung − SIDEBAR_W − 40 − 28`; `cols = max(1, avail // 296)` | 3766–3776 |
| Kartenbreite | `tw = int(avail/cols) − 42`, begrenzt auf 200…420, auf 8 px abgerundet | 3775 |
| Rasterabstand | 9 px in beide Richtungen, oben ausgerichtet | 3862 |
| Karte | Radius `CARD_RADIUS` = 18, 1 px Rahmen | 3857–3860 |
| Karte inaktiv | Fläche `SURFACE`, Rahmen `BORDER` | 3859–3860 |
| Karte aktiv | Fläche `#0c1f28`, Rahmen `ACCENT_DIM` | 3858–3859 |
| Hover (nur inaktive Karte) | Rahmen wechselt auf `ACCENT_DIM`, beim Verlassen zurück auf `BORDER` | 3868–3870 |
| Vorschaubild | 16:9, Innenabstand 12 px, Eckenradius 14 px (im doppelt gezeichneten Bild Radius 28 auf 2×-Größe) | 3752–3754, 3799 |
| Klick aufs Bild | `apply(item)` – auf die aktuell gewählten Monitore | 3865 |
| Doppelklick aufs Bild | `apply_all(item)`: setzt `monitor = "all"` und wendet an | 3866, 4024–4029 |
| Titelzeile | `shorten(title, max(16, tw // 8))`, Schrift 14 **bold** | 3871–3872 |
| Metazeile | `KIND_LABEL` + bei `plays > 0`: `  ·  {n}× genutzt`; Schrift 11, `MUTED` | 3873–3877 |
| Knopf 1 | `▶  Anwenden` (`primary`) bzw. `Aktiv` (`secondary`), Höhe 34 | 3881–3884 |
| Knopf 2 | `✎` (Titel ändern), 32×34, `ghost` | 3885–3886 |
| Knopf 3 | `★` wenn Favorit (Farbe `ACCENT`), sonst `☆` (`MUTED`) | 3887–3890 |
| Knopf 4 | `⬇` (Download) – **nur** wenn `kind != "local"` | 3891–3894 |
| Knopf 5 | `✕` (entfernen), Hover `#3a1c1f` | 3895–3896 |
| Kein Bestätigungsdialog beim Entfernen | `remove(item)` wird direkt gebunden | 3895–3896, 4382–4396 |

### Abzeichen („Pillen“) auf dem Vorschaubild

| Abzeichen | Position | Fläche / Schrift | Zeile |
| --- | --- | --- | --- |
| Art (`Lokal`, `YouTube`, `Web`, sonst `?`) | oben links, 16/16 | `(13,15,19,205)` / `(233,237,242,255)` | 3759 |
| Aktiv-Status | oben rechts, 16/16 | `(76,194,255,255)` / `(6,32,46,255)` | 3761–3762 |
| Nutzungen `{n}×` (nur > 0) | unten links, 16 px vom Rand, 60 px von unten | `(13,15,19,205)` / `(233,237,242,255)` | 3764–3765 |
| Pillenform | Innenabstand 14×8, Radius = halbe Höhe, Schrift `segoeuib.ttf`/`arialbd.ttf` in 24 px auf 2×-Bild | 3735–3749 |
| Aktiv-Text | 1 Monitor: `Aktiv`; alle Monitore: `Alle Monitore`; sonst `Monitor 1`, `Monitor 1, 2` … | 3861–3866 |

## 3. Suche, Filter, Sortierung

| Punkt | Fakt | Zeile |
| --- | --- | --- |
| Suchfelder | `title` **und** `src`, jeweils `lower()`, Teilstring-Suche (`in`), keine Worttrennung | 3926–3930 |
| Groß-/Kleinschreibung | egal (beide Seiten `lower()`) | 3819, 3928 |
| Leerzeichen | `strip().lower()` – reine Leerzeichen suchen nichts | 3819 |
| Verzögerung | 250 ms nach dem letzten Tastendruck | 3738–3742 |
| Leere Suche | keine Einschränkung | 3927–3928 |
| Filter `★ Favoriten` | `fav == True` | 3931–3933 |
| Filter `Lokal` / `YouTube` / `Web` | `kind` exakt gleich | 3934–3935 |
| Filter `Alle` | kein Filter (`None`) | 250 |
| Filter wird gemerkt | `cfg["last_kind"]`, Standard `Alle`, beim Start gesetzt | 3301, 3952–3955 |
| Sortierung `new` | `-added` (neueste zuerst); **Standard** | 3943–3944, 244 |
| Sortierung `az` | `title.lower()` aufsteigend | 3937–3938 |
| Sortierung `plays` | `-plays`, dann `title.lower()` | 3939–3940 |
| Sortierung `fav` | Favoriten zuerst, dann `-plays`, dann `title.lower()` | 3941–3943 |
| Sortierung wird gemerkt | `cfg["sort"]`, Standard `new`; beide Menüs (Bibliothek + Einstellungen) werden mitgezogen | 3955–3962 |
| Filter zurücksetzen | Suchfeld leer, Filter `Alle`, `last_kind` gespeichert, Neuaufbau | 3917–3923 |

## 4. Zähler und Leerzustände

| Zustand | Text wörtlich | Zeile |
| --- | --- | --- |
| Bibliothek leer | Zähler bleibt leer (`""`) | 3823–3824 |
| Kein Filter aktiv | `{n} Wallpaper` | 3826 |
| Suche/Filter aktiv | `{sichtbar} von {gesamt}` | 3826 |
| Keine Treffer (Bibliothek nicht leer) | Überschrift `Keine Treffer`; darunter `Andere Suche oder einen anderen Filter probieren.`; Knopf `Filter zurücksetzen` (170 breit) | 3827–3837 |
| Leere Bibliothek | Überschrift `Deine Leinwand ist noch leer`; Text: `Füge ein Video, ein Bild oder einen Link (YouTube, Web) hinzu – danach` + Zeilenumbruch + `läuft es hinter deinen Desktop-Icons, auf einem oder allen Monitoren.`; Knöpfe `＋  Datei hinzufügen` (180×38, primary) und `＋  Link` (130×38, secondary) | 3838–3855 |
| Platzhalterbild (kein Vorschaubild) | 480×270, Fläche `(32,34,40)`, Dreieck `(90,95,110)` bei 43 %/35 %–43 %/65 %–60 %/50 % | 911–915 |

## 5. Vorschau

| Punkt | Fakt | Zeile |
| --- | --- | --- |
| Es gibt **keine** Video-/Hover-Vorschau | Karten zeigen nur ein Standbild; kein `<Enter>`-Start eines Players | 3752–3799 (nur `Image.open`/`placeholder`) |
| Vorschaubild lokal (Video) | `mpv --no-config --no-audio --hwdec=no --vo=image --vo-image-format=jpg --vo-image-outdir=<tmp> --start=10% --frames=1 --no-terminal <datei>`, Zeitlimit 45 s, danach erstes JPG | 1068–1087 |
| Vorschaubild lokal (Bild) | Datei direkt übernehmen | 1071–1073 |
| Vorschaubild gespeichert als | `<Datenordner>/thumbs/<id>.jpg`, `ImageOps.fit` auf 480×270, JPEG-Qualität 85 | 81–82, 1063–1066 |
| Vorschaubild aus Link | Miniatur von YouTube (`mqdefault.jpg`) bzw. vom Metadaten-Abruf | 1093–1097, 4373–4378 |
| Neu erzeugen | Einstellungen → Bibliothek → `Vorschauen`; Status `Erzeuge {n} Vorschaubilder neu …`, danach `Vorschaubilder neu erzeugt.`; ohne lokale Einträge `Keine lokalen Wallpaper für Vorschaubilder.` | 4267–4281 |
| Zwischenspeicher | pro `(id, tw, aktiv-text, plays, mtime)`, höchstens 160 Bilder, dann geleert | 3756–3768, 3795–3797 |

## 6. Datei hinzufügen

| Punkt | Fakt | Zeile |
| --- | --- | --- |
| Dialog | `Wallpaper auswählen`, Mehrfachauswahl | 4320–4322 |
| Filter | `Videos & Bilder` mit `*.mp4 *.webm *.mkv *.mov *.avi *.m4v *.gif *.jpg *.jpeg *.png *.webp *.bmp`; außerdem `Alle Dateien` (`*.*`) | 4321–4322, 139–141 |
| Neuer Eintrag | `id` = 10 Hex-Zeichen, `title` = Dateiname ohne Endung, `kind` = `local`, `src` = voller Pfad, `added` = jetzt, `plays` = 0 | 4324–4326 |
| Danach | Vorschaubild im Hintergrund, Config speichern, Neuaufbau | 4327–4332 |
| Drag & Drop | **nicht vorhanden** (kein `tkinterdnd2`, keine Drop-Bindung im Code) | – |

## 7. Link hinzufügen

| Punkt | Fakt | Zeile |
| --- | --- | --- |
| Dialogtitel | `Link hinzufügen` | 4334 |
| Feld | Beschriftung `YouTube-, Video- oder Web-Link`, Platzhalter `https://…`, Knopf `Einfügen` (96×34, sichtbar bei `paste`) | 4335–4337, 2578–2583 |
| Untertitel | `Wallura erkennt YouTube-Links, direkte Videodateien und alles, was yt-dlp kann. Einfügen geht mit dem Knopf, Strg+V oder Rechtsklick.` | 4337–4339 |
| Bestätigen | `Hinzufügen` | 4339 |
| Leerraum | alle Leerzeichen/Zeilenumbrüche werden zu einzelnen Leerzeichen zusammengefasst | 4341–4343 |
| Leere Eingabe | `Bitte einen Link eingeben oder einfügen.` (Fehlerfarbe) | 4343–4345 |
| Ohne `http(s)://` | sieht es wie `name.tld…` aus und existiert nicht als Datei → `https://` davor; sonst `Das sieht nicht nach einem Link aus (https://…).` | 4346–4352 |
| Doppelt | Vergleich `src` ohne Groß-/Kleinschreibung → `Dieser Link ist schon in der Bibliothek.` | 4353–4356 |
| Art-Erkennung | `youtube` bei `youtube.com`/`youtu.be`, sonst `web` bei `http(s)://`, sonst `local` | 851–855, 142 |
| Eintrag | `title` = URL (wird gleich ersetzt), `kind`, `src`, `added`, `plays` = 0 | 4357–4359 |
| Metadaten im Hintergrund | `_meta_worker` → `fetch_meta`, Titel ersetzen, Miniatur laden und speichern | 4364–4378 |
| YouTube-Titel | `https://www.youtube.com/oembed?format=json&url=…`, Feld `title`; Miniatur `https://img.youtube.com/vi/<id>/mqdefault.jpg` | 1091–1102 |
| Direkte Mediendatei | Titel = Dateiname aus dem Pfad, keine Miniatur | 1103–1105 |
| Sonstiges (yt-dlp) | `yt-dlp --no-playlist --skip-download --no-warnings --print %(title)s --print %(thumbnail)s <url>`, Zeitlimit 45 s | 1106–1115 |
| Rückfall | Hostname der URL | 1116 |

## 8. Download

| Punkt | Fakt | Zeile |
| --- | --- | --- |
| Auslöser | `⬇`-Knopf auf der Karte, nur bei `kind != "local"` | 3891–3894 |
| Läuft schon | `Für dieses Wallpaper läuft schon ein Download.` | 4770–4773 |
| Start | `Lade „{titel}“ herunter …`, Fortschrittsbalken einblenden und auf 0 | 4774–4779 |
| Direkte Datei | `urllib` mit `UA`, Blöcke zu 64 KiB, Fortschritt aus `Content-Length`, Zwischendatei `<id>.part`, danach umbenennen; bei Abbruch `.part` löschen | 1120–1141 |
| Zielordner | `%APPDATA%\Wallura\downloads\` (`LIB_DIR`) | 81 |
| Dateiname | `<id>.<endung>` (bei yt-dlp `<id>.%(ext)s`) | 1126, 1151 |
| Qualität | `cfg["quality"]`, Werte `720`, `1080`, `1440`, `2160`, Standard `1080` | 146, 259, 1146–1149 |
| yt-dlp fehlt | `yt-dlp fehlt – bitte unter Einstellungen auf „Tools installieren“ klicken.` | 1146–1147 |
| Format mit ffmpeg | `bv*[height<=?{q}]+ba/b[height<=?{q}]/b`, `--merge-output-format mp4`, `--ffmpeg-location <ordner>` | 1147–1157 |
| Format ohne ffmpeg | `b[height<=?{q}][ext=mp4]/b[height<=?{q}]/b` | 1147–1148 |
| Weitere Argumente | `--no-playlist --newline --no-warnings --progress-template download:%(progress._percent_str)s` | 1150–1152 |
| Fortschritt | Prozentzahl per Regex aus jeder Zeile | 1157–1161 |
| Fehler | letzte yt-dlp-Zeile als Text, `.part`/`.ytdl` werden gelöscht; in der App `Download fehlgeschlagen: {text}` | 1162–1169, 4784–4789 |
| Erfolg | `kind` → `local`, `src` → Dateipfad, alter Link bleibt in `origin`, Vorschaubild falls nötig, Status `Heruntergeladen: {datei} (offline nutzbar)`, Hinweis `⬇  Download fertig – jetzt offline nutzbar` | 4791–4799 |
| Abbruch | Es gibt keinen Abbrechen-Knopf; nur der Prozess endet bei Fehler | 1144–1169 |

## 9. Titel ändern, Favorit, Entfernen

| Aktion | Fakt | Zeile |
| --- | --- | --- |
| Titel ändern | Dialog `Titel ändern`, Feld `Neuer Titel`, Untertitel `Bisher: {titel}`, Knopf `Speichern` | 3972–3976 |
| Leerer Titel | `Der Titel darf nicht leer sein.` | 3981–3983 |
| Länge | auf 120 Zeichen begrenzt | 3984 |
| Erfolg | `Titel geändert: {titel}` | 3987 |
| Favorit umschalten | `fav` invertieren, speichern, neu aufbauen | 3964–3969 |
| Status Favorit | `Zu Favoriten hinzugefügt: {titel}` / `Aus Favoriten entfernt: {titel}` | 3969–3971 |
| Hinweis Favorit | `★  Zu Favoriten hinzugefügt` / `☆  Aus Favoriten entfernt` | 3972 |
| Entfernen | Zuordnung löschen, Eintrag entfernen, `<id>.jpg` löschen, lokale Datei **nur** wenn sie im Download-Ordner liegt, speichern, Player neu anwenden wenn nötig | 4382–4396 |
| Kein Dialog | kein „Wirklich löschen?“ | 3895–3896 |

## 10. Zufall, Statistik, Aufräumen, Export

| Aktion | Fakt | Zeile |
| --- | --- | --- |
| `🎲  Zufällig` | zufällig aus der **aktuellen** Auswahl (Suche + Filter + Sortierung), wendet sofort an | 3996–4011 |
| `★  Zufall` | zufällig aus den Favoriten der aktuellen Auswahl | 4013–4014, 3998–4002 |
| Keine Wiederholung | die letzten 3 gezogenen IDs werden gemieden, solange es Alternativen gibt | 3989–3996 |
| Keine Favoriten | `Keine Favoriten in der aktuellen Auswahl.` | 4001–4003 |
| Nichts vorhanden | `Keine Wallpaper in der aktuellen Auswahl.` | 4007–4009 |
| Tastenkürzel `F` | Favorit des laufenden Wallpapers umschalten; ohne laufendes: `Kein Wallpaper aktiv.` | 4306–4318 |
| Statistikzeile (Einstellungen) | `{n} Wallpaper · {f} Favoriten · {l} lokal · {mb} MB`, bei Nutzung zusätzlich ` · meistgesehen: {titel} ({n}×)` | 4175–4194 |
| Export | Dialog `Bibliothek exportieren`, Datei `wallura-bibliothek.json`, Inhalt `{"app","version","items"}`; Status `Bibliothek exportiert: {datei}`, Hinweis `Bibliothek exportiert` | 4196–4209 |
| Import | Dialog `Bibliothek importieren`; doppelte `src` werden übersprungen; neue IDs, `plays` = 0, `added` = jetzt; Status `{n} Wallpaper importiert.` bzw. `Keine neuen Einträge in der Datei.`; unlesbare Datei `Datei nicht lesbar: {fehler}` | 4210–4238 |
| Duplikate | gleiche Kombination `(kind, src.lower())`; Status `{n} doppelte Einträge entfernt.` bzw. `Keine doppelten Einträge gefunden.` | 4239–4257 |
| Favoriten löschen | `{n} Favoriten entfernt.` bzw. `Es gibt noch keine Favoriten.` | 4259–4266 |

## 11. Anwenden und Statuszeile

| Punkt | Fakt | Zeile |
| --- | --- | --- |
| Zielmonitore | `cfg["monitor"]`: `"all"` oder Index als Text; ein Klick wendet auf alle Ziele an | 4393–4413, 3040–3047 |
| Startmeldung | `Starte „{titel}“ …` | 4392 |
| Erfolg | `Aktiv: {titel}` und bei genau einem Ziel mit mehreren Monitoren `Aktiv: {titel} (Monitor {n})`; Hinweis `▶  Läuft jetzt: {titel}` | 4413–4417 |
| Zähler `plays` | wird bei Erfolg um 1 erhöht, zusätzlich `last_used` gesetzt | 4410–4412 |
| Doppelklick | `monitor = "all"` speichern, dann anwenden | 4024–4029 |
| Statuszeile unten | Überschrift `JETZT LÄUFT` (9 px bold, `MUTED`), darunter `Nichts aktiv` (13 bold) bzw. `{titel}` + `  +{n}` bei mehreren, darunter `Bereit.` (11, `MUTED`) | 3665–3676 |
| Fortschrittsbalken | Höhe 3, `ACCENT` auf `BORDER`, nur während eines Downloads sichtbar | 3678–3680 |
| Steuerknöpfe | `Pause` (80×32) / `Weiter`, `Nächstes` (88×32), `■  Alle stoppen` (140×32, `danger`) | 3683–3692 |
| Lautstärke | Regler 0…100, Breite 100, Anzeige `{n} %`, Standard aus `cfg["volume"]` | 3694–3703 |
| Hinweis (Toast) | eigenes rahmenloses Fenster unten rechts im Hauptfenster, Fläche `SURFACE2`, Radius 14, 1 px Rand (`BORDER`, bei Fehler `#5a2a2e`), Text 12 px, Umbruch bei 320 px, 28 px Abstand, verschwindet nach 3,6 s | 5077–5103 |

## 12. Tastenkürzel mit Bibliotheksbezug

| Taste | Wirkung | Zeile |
| --- | --- | --- |
| `Leertaste` | Pause/Weiter | 4300 |
| `N` | nächstes Wallpaper | 4301 |
| `R` | zufälliges Wallpaper | 4302 |
| `F` | Favorit des laufenden Wallpapers umschalten | 4303 |
| Einschränkung | in Eingabefeldern (`Entry`, `TEntry`, `Text`) wirkungslos | 4291–4297 |

## Offene Punkte für den Rust-Nachbau

- Der `✕`-Knopf löscht ohne Rückfrage – Verhalten muss genauso übernommen werden (kein zusätzlicher Dialog).
- Es gibt keine Hover-Vorschau und kein Drag & Drop; beides darf nicht „erfunden“ werden.
- Die Kartenbreite hängt an `SIDEBAR_W` und der Fensterskalierung; exakte Pixel ergeben sich erst aus dem Vergleich mit den Referenzbildern.
