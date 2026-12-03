# Inventur 2.3.0 – Taskleiste, Notch, Widgets, Medien, Tastenkürzel, Fehlerprotokoll

Stand: Tag `v2.3.0`, Branch `rust`. Quellen: `wallura.py`, `wallura_notch.py`,
`wallura_widgets.py`, `wallura_media.py`, `wallura_glass.py`, `wallura_layout.py`.
Alle Pfade relativ zum Repo-Wurzelverzeichnis.

Grundsätzlich gilt für alle Elemente in diesem Dokument: Sie sind **standardmäßig
Premium** (`NEW_FEATURES_PREMIUM`, derzeit `False` = für alle frei) – dieselbe
Sperre wie „Eigener Desktop“. Details je Abschnitt.

---

## 1. Eigene Taskleiste („schwebende Taskleiste“)

| Name | Auslöser | Verhalten | Sichtbare Texte (wörtlich) | Config-Schlüssel | Datei:Zeile |
| --- | --- | --- | --- | --- | --- |
| Leiste einschalten | Einstellungen → Darstellung → Schalter | Baut das Leistenfenster und blendet optional die Windows-Taskleiste aus | „Schwebende Taskleiste“ | `bar.on` | `wallura.py:3438`, `5683` |
| Form | Auswahlfeld | Drei Formen: Blase, Leiste, Kreis; Neubau bei Wechsel | „Form der Taskleiste“, „Blase“, „Leiste“, „Kreis“ | `bar.style` | `wallura.py:198`, `3442`, `5692` |
| Seitliche Leiste | Auswahlfeld | „Links“/„Rechts“ macht die Leiste senkrecht (72 px breit) | „Side-Taskbar“, „Senkrechte Leiste am linken oder rechten Rand statt unten.“ | `bar.side` | `wallura.py:199`, `3474`, `6497` |
| Programm-Symbole | Schalter | Bis zu 8 offene Programme (`dock_windows(8)`), Klick wechselt, Klick aufs aktive Programm minimiert | „Programm-Symbole anzeigen“ | `bar.apps` | `wallura.py:3448`, `1029`, `6186` |
| Mini-Player | Schalter | Cover (gerundet), Play/Pause-Knopf, Tooltip mit Titel | „Mini-Player in der Taskleiste“, „Cover, Titel (Tooltip) und Play/Pause direkt in der Leiste.“, „Keine Wiedergabe“ | `bar.media` | `wallura.py:3481`, `5934`, `6245` |
| Infobereich | Schalter | Vier Knöpfe öffnen Windows-Seiten | „Netzwerk, Lautstärke, Mitteilungen“ → `ms-settings:network`, `ms-settings:sound`, `ms-settings:notifications`, `ms-settings:taskbar` | `bar.status` | `wallura.py:3485`, `5969` |
| Windows-Taskleiste ersetzen | Schalter | `ABM_SETSTATE` mit `ABS_AUTOHIDE\|ABS_ALWAYSONTOP`, alter Zustand wird beim Ausschalten/Beenden zurückgesetzt | „Windows-Taskleiste ersetzen“, Status: „Taskleiste an – ersetzt die Windows-Taskleiste, solange sie läuft.“ / „Taskleiste aus – Windows-Taskleiste ist wieder da.“ | `bar.taskbar` | `wallura.py:5716`, `5689`, `6770` |
| Monitor | Auswahlfeld | Auf welchem Monitor die Leiste sitzt | „Monitor für die Leiste“ | `bar.monitor` | `wallura.py:3488`, `6508` |
| Position | Ziehen mit der Maus | Freies Verschieben; Position wird dauerhaft gemerkt | – | `bar.x`, `bar.y` (px) | `wallura.py:5867`, `5934` |
| Standardposition | Start | Unten mittig, 12 px über der Arbeitsfläche; sonst aus `wallura_layout` | – | – | `wallura.py:6216`, `wallura_layout.py:24` |
| Aufgaben/Reihenfolge | – | Pause/Weiter, Nächstes, Stopp, [Symboltrenner], Programme, Mini-Player, Status, Home, Schließen | Tooltips „Pause“, „Weiter“, „Nächstes Wallpaper“, „Wallpaper stoppen“ | – | `wallura.py:5765`, `6003` |
| Kreisform | Form = Kreis | Nur der Pause/Weiter-Knopf, 72×72, Radius 36, keine Programme/Status/Player | – | – | `wallura.py:6007`, `6017` |
| Hover | Maus über einem Knopf | Chip-Farbe wechselt (`CHIP` → `CHIP_HOVER`), Symbol wird akzentfarben | – | – | `wallura.py:5854` |
| Symbole | – | `Segoe MDL2 Assets`-Glyphen: ▶ E768, ⏸ E769, ⏭ E893, ⏹ E71A, ⌂ E80F, ✕ E711 | – | – | `wallura.py:5773` |
| App-Symbol-Fallback | Programm ohne Icon | Buchstaben-Kachel mit Anfangsbuchstabe | – | – | `wallura.py:1012`, `6166` |
| Aktualisierung | alle 2 s | Leiste nach vorn, Titel/Cover, Programmliste, Akzentpunkt am aktiven Programm | – | – | `wallura.py:6312` |
| Schließen | ✕ in der Leiste | Leiste aus, Windows-Taskleiste zurück, Schalter abgewählt | „Taskleiste aus – Windows-Taskleiste ist wieder da.“ | `bar.on=false` | `wallura.py:6374` |
| Bei modalen Dialogen | Dialog öffnet | Leiste wird per `withdraw()` versteckt und danach wieder gezeigt | – | – | `wallura.py:5132`, `5160` |
| Bei Vollbild | – | **Kein** Ausblenden: `_bar_poll` prüft `fullscreen_app_active()` nicht (nur der Notch tut das) | – | – | `wallura.py:6312`, vgl. `wallura_notch.py:658` |
| Geometrie | – | Blase: Höhe 62, Knopf 38; Leiste: Höhe 52, Knopf 36; Kreis: 72×72; seitlich: 72 × berechnete Höhe; Radius Blase `h/2`, Leiste 14, Kreis 36, seitlich 24 | – | – | `wallura.py:5734`, `5750`, `6022` |
| Glasfläche | – | Gerenderter Glas-Verlauf `th.material(w,h,radius,"bar")`, Fenster mit `-transparentcolor #010203` | – | – | `wallura.py:5923`, `200` |

Statuszeilen beim Umschalten (wörtlich): „Taskleiste: {Form}.“, „App-Symbole in der
Taskleiste an.“ / „… aus.“, „Windows-Taskleiste wird ersetzt.“ / „Windows-Taskleiste
bleibt sichtbar.“, „Taskleiste am Rand: {Links|Rechts}“ / „Taskleiste wieder unten.“,
„Taskleiste auf Monitor N.“, „Mini-Player in der Taskleiste an.“ / „… aus.“,
„Netzwerk, Lautstärke und Mitteilungen in der Leiste an.“ / „Infobereich in der Leiste aus.“
(`wallura.py:5689-5720`, `6497-6533`).

---

## 2. Notch („Island-Taskbar“)

| Name | Auslöser | Verhalten | Sichtbare Texte (wörtlich) | Config-Schlüssel | Datei:Zeile |
| --- | --- | --- | --- | --- | --- |
| Notch einschalten | Einstellungen → Desktop-Extras | Erzeugt das Fenster (oben mittig, 8 px unter dem Monitorrand) | „Island-Taskbar (Notch)“ | `notch.on` | `wallura.py:3465`, `6470` |
| Monitor | Auswahlfeld | Monitor, auf dem die Insel erscheint | „Notch-Monitor“, „Monitor 1“… | `notch.monitor` | `wallura.py:3468`, `6483` |
| Glas | – | Halbtransparente Fläche mit Rand (gerendertes Material, kein Acrylic) | – | `notch.glass` | `DEFAULT` `wallura.py:296` |
| Zugeklappt (Pille) | Standardzustand | 252×40, Radius 20: Uhrzeit, Akzentpunkt, Medientitel oder „Wallura“, Chevron | „Wallura“, Zeit `HH:MM` | – | `wallura_notch.py:89`, `258` |
| Aufklappen | Linksklick auf die Pille | Panel 600×452 am selben Anker | – | – | `wallura_notch.py:651`, `190` |
| Kopf | – | Große Uhr 34 pt, Wochentag/Datum, Schließen-Kreuz, Trennlinie | `HH:MM`, „Montag, 3. Dezember“, ✕ | – | `wallura_notch.py:290` |
| Reiter | Klick | Vier Reiter: Musik, Widgets, Schnellzugriff, Info; aktiver Reiter mit Punkt und Akzentfarbe | „Musik“, „Widgets“, „Schnellzugriff“, „Info“ | – | `wallura_notch.py:53`, `318` |
| Reiter Musik | – | Cover 166 px (Radius 22) oder Schallplatten-Platzhalter, Titel, Künstler, Wellen-Fortschritt, Zeiten, drei Steuerkreise | „JETZT LÄUFT“ / „MUSIK“, „Unbekannter Titel“, „Unbekannter Künstler“, „Keine Wiedergabe“, „Starte Musik in einer App – Titel, Künstler und Cover erscheinen hier.“, „Die Tasten steuern den aktiven Player – Leertaste pausiert ebenfalls.“ | – | `wallura_notch.py:346` |
| Steuerung im Notch | Klick auf Kreis | Vorher E892, Play/Pause E769/E768, Weiter E893; großer Knopf in Akzentfarbe | – | – | `wallura_notch.py:428` |
| Reiter Widgets | – | Vier Karten 2×2 (122 px hoch): Akku, Ping, Uhrzeit, Widget-Status; 16 Segmente für den Akku | „AKKU“, „PING“, „UHRZEIT“, „WIDGETS“, „{n} von 3“, „alle aus“, „Kein Akku erkannt“, „wird geladen“, „im Akkubetrieb“, „keine Verbindung“, „Day-Clock: {Stil}“ | `widgets.*` | `wallura_notch.py:464` |
| Reiter Schnellzugriff | Klick auf ganze Zeile | 11 Einträge in zwei Spalten | „YouTube“, „Ordner“, „Einstellungen“, „Sound“, „Netzwerk“, „Mitteilungen“, „Zwischenablage“, „Telefon“, „Bluetooth“, „Wallura öffnen“, „Desktop-Extras“ | – | `wallura_notch.py:62`, `525` |
| Ziele des Schnellzugriffs | – | `https://www.youtube.com`, `shell:Downloads`, `ms-settings:`, `ms-settings:sound`, `ms-settings:network`, `ms-settings:notifications`, `ms-settings:clipboard`, `ms-settings:mobile-devices`, `ms-settings:bluetooth`; die letzten zwei öffnen das Wallura-Fenster | – | – | `wallura_notch.py:62-73`, `607` |
| Reiter Info | – | Versionskarte und vier Hinweiszeilen | „Wallura“, „Version {version}“, „Notch, Taskleiste und Widgets sind eigene Designs von Wallura.“, „Klicks erreichen den Notch, ohne der laufenden App den Fokus zu nehmen.“, „Bei Vollbild-Apps blenden sich Leiste und Notch automatisch aus.“, „Der Infobereich öffnet Netzwerk, Sound und Mitteilungen in Windows.“, „Alles lässt sich unter Einstellungen → Desktop-Extras abschalten.“ | – | `wallura_notch.py:555` |
| Takt | 1×/s | Zugeklappt nur neu zeichnen, wenn sich Zeit/Titel/Playstatus ändert; aufgeklappt jedes Mal | – | – | `wallura_notch.py:658` |
| Vollbild | 1×/s geprüft | Bei Vollbild-App `withdraw()`, danach wieder `deiconify()` + topmost | – | – | `wallura_notch.py:665` |
| Modale Dialoge | Dialog öffnet | Notch klappt zu und wird versteckt | – | – | `wallura_notch.py:579`, `wallura.py:5132` |
| Premium-Sperre | Schalter bei gesperrtem Konto | Schalter springt zurück, Statusmeldung | „Notch und Widgets sind Premium-Features – ein Administrator kann dein Konto unter Einstellungen → Benutzer freischalten.“ | `NEW_FEATURES_PREMIUM` | `wallura.py:6386`, `6393` |
| Fokusverhalten | – | `WS_EX_NOACTIVATE\|WS_EX_TOOLWINDOW`, `-topmost`, Farbkey `#010203` | – | – | `wallura_notch.py:30`, `wallura_glass.py:127` |

---

## 3. Widgets (Anzeige auf dem Wallpaper, mpv-ASS-Overlay)

Gezeichnet wird **nicht** in einem Fenster, sondern als mpv-Overlay im Videobild
(`osd-overlay`, Format `ass-events`, ID **28**; ID 27 gehört der Desk-Uhr).

| Name | Auslöser | Verhalten | Sichtbare Texte (wörtlich) | Config-Schlüssel | Datei:Zeile |
| --- | --- | --- | --- | --- | --- |
| Widgets allgemein | Schalter in Desktop-Extras | Overlay nur, wenn mpv läuft, nicht pausiert und Premium erlaubt; sonst ausgeblendet | „Music-Widget“, „Battery-Widget“, „Ping-Widget“ | `widgets.music`, `widgets.battery`, `widgets.ping` | `wallura_widgets.py:291`, `wallura.py:6536` |
| Musik-Karte | Musik-Widget an | 430×134 (bei 1080p skaliert), Radius 22, Panel `#111319` mit Alpha 0x54, weiße Kontur; links Akzentbalken und Vinyl-Scheibe (46 px, vier Rillen), Textspalte | „JETZT LÄUFT“ / leer: „Keine Wiedergabe“, „Musik starten – das Widget zeigt Titel und Künstler.“, „Unbekannter Titel“, „Unbekannter Künstler“, Zeit „m:ss / m:ss“ | `widgets.music` | `wallura_widgets.py:152` |
| Titel-/Künstlerkürzung | – | Titel ab 32 Zeichen → 31 + „…“; Künstler ab 38 → 37 + „…“ | – | – | `wallura_widgets.py:183` |
| Fortschritt | – | Leiste mit Akzentfüllung und Punkt, Anteil `position/duration` | – | – | `wallura_widgets.py:200` |
| Ping-Karte | Ping-Widget an | 216×58 unten rechts, Farbpunkt, Wert, Host | „PING“, „–“, „keine Verbindung“ | `widgets.ping` | `wallura_widgets.py:243` |
| Akku-Karte | Akku-Widget an | 216×70 über der Ping-Karte, Segmentbalken, Farben >30 % grün, >12 % gelb, sonst rot | „AKKU“, „{n} %“, „lädt“, „Kein Akku erkannt“ | `widgets.battery` | `wallura_widgets.py:262` |
| Farbwerte | – | Akzent `(92,200,255)`, Text `(243,245,249)`, gedämpft `(141,150,168)`, OK `(126,240,192)`, Warn `(245,191,63)`, Fehler `(255,111,126)`, Panel `(17,19,25)` | – | – | `wallura_widgets.py:36-43` |
| Monitorauswahl | Auswahlfeld | „Alle Monitore“ oder ein Monitor | „Widgets auf“ | `widgets.monitors` (Liste) | `wallura.py:3512`, `6551` |
| Takt | 1×/s (ein Takt für alles) | Nur bei Änderung neue ASS-Zeilen; Akku alle 5 s gelesen | – | – | `wallura_widgets.py:345`, `wallura.py:6457` |
| Sichtbarkeit | – | Wird bei Pause/Vollbild/Akkuschonung und ohne mpv gelöscht | – | – | `wallura_widgets.py:345` |
| osd-level | – | `osd-level 1`, solange Widgets oder eigener Desktop laufen, sonst 0 | – | – | `wallura.py:1947`, `6451` |
| Day-Clock-Stil | Auswahlfeld | „Gestapelt“, „Uhr groß“, „Kompakt“, „Nur Uhrzeit“ – dieselben Stile zeichnet das Desk-Overlay | „Day-Clock-Stil“, Hinweise: „Wochentag, Datum und Uhrzeit untereinander – drei große Zeilen.“, „Uhrzeit sehr groß, Datum klein darunter.“, „Uhrzeit und Datum in einer Zeile.“, „Nur die Uhr, ohne Datum – ruhig und minimalistisch.“ | `widgets.clock_style` | `wallura_media.py:396`, `wallura.py:3519`, `6560` |
| 24-Stunden-Format | Schalter | Aus = 12 Stunden mit AM/PM | „24-Stunden-Format“, „Aus = 12-Stunden-Format mit AM/PM.“ | `widgets.clock_24h` | `wallura.py:3524` |
| Ping-Ziel | Eingabefeld (Return oder Fokusverlust) | Neues Ziel wird sofort übernommen, Standard bei leerer Eingabe | „Ping-Ziel“, „Host oder Host:Port – Standard 1.1.1.1:443.“, Platzhalter „1.1.1.1:443“, Status „Ping-Ziel: {host}.“ | `widgets.ping_host` | `wallura.py:3503`, `6576` |
| Fertige Looks | Auswahlfeld | Setzt Icon, Leiste, Notch, Widgets und Desk gemeinsam | „Pick a look“; Looks: „Standard“, „Mitternacht“, „Neon“, „Ruhig“ | `look` | `wallura.py:3526`, `196` |

---

## 4. Medienanzeige (SMTC)

| Name | Auslöser | Verhalten | Sichtbare Texte (wörtlich) | Config-Schlüssel | Datei:Zeile |
| --- | --- | --- | --- | --- | --- |
| Quelle | Dauerthread | `Windows.Media.Control` über `winsdk.windows`, danach `winrt.windows` | – | – | `wallura_media.py:59` |
| Abfrageintervall | – | 1,5 s (Minimum 0,8 s) | – | – | `wallura_media.py:133` |
| Werte | – | `active`, `title`, `artist`, `album`, `app` (AUMID vor „!“), `playing` (Status 4), `position`, `duration`, `cover`, `stamp` | – | – | `wallura_media.py:48`, `219` |
| Position | – | Bei laufender Wiedergabe wird die Zeit seit `last_updated_time` addiert und auf `duration` begrenzt | – | – | `wallura_media.py:226` |
| Cover | – | Thumbnail-Stream ≤ 8 MB, auf 320×320 verkleinert, als PIL-Bild im Speicher | – | – | `wallura_media.py:245` |
| Steuerung | Klick auf Play/Pause, Leiste, Notch | `try_toggle_play_pause_async`, `try_skip_next_async`, `try_skip_previous_async` (2 s Timeout) | – | – | `wallura_media.py:268` |
| Rückfall ohne SMTC | – | Medientaste per `keybd_event`: Play/Pause 0xB3, Next 0xB0, Previous 0xB1 | – | – | `wallura_media.py:40`, `88` |
| Änderungsmeldung | – | Callback nur bei Änderung von Titel, Künstler, Playstatus, Aktivität, Dauer | – | – | `wallura_media.py:190` |
| Anzeigeorte | – | Mini-Player der Leiste, Pille/Notch, Musik-Widget | – | – | `wallura.py:6245`, `wallura_notch.py:346` |
| Akku | – | `GetSystemPowerStatus`; `None` ohne Akku; alle 5 s gelesen | – | – | `wallura_media.py:298` |

---

## 5. Ping-/Netzanzeige

| Name | Auslöser | Verhalten | Sichtbare Texte (wörtlich) | Config-Schlüssel | Datei:Zeile |
| --- | --- | --- | --- | --- | --- |
| Messung | Dauerthread | TCP-Verbindungsaufbau zum Ziel, Zeit in ms | – | `widgets.ping_host` | `wallura_media.py:334` |
| Standard | – | `1.1.1.1:443`, Intervall 3 s (Minimum 2 s), Timeout 2 s | – | – | `wallura_media.py:337` |
| Zielformat | – | `host:port` oder nur `host` (dann Port 443) | – | – | `wallura_media.py:321` |
| Zustand | – | `{ms, ok, host, error}` | – | – | `wallura_media.py:355` |
| Farben | – | < 60 ms grün, < 150 ms gelb, sonst rot; ohne Wert gedämpft | – | – | `wallura_widgets.py:139` |
| Anzeigeorte | – | Ping-Karte im Widget-Overlay, Widgets-Reiter im Notch | – | – | `wallura_widgets.py:243`, `wallura_notch.py:464` |

---

## 6. Glas / Blur

| Name | Auslöser | Verhalten | Sichtbare Texte (wörtlich) | Config-Schlüssel | Datei:Zeile |
| --- | --- | --- | --- | --- | --- |
| Acrylic | `glass.prepare()` | `SetWindowCompositionAttribute`, Attribut 19, `ACCENT_ENABLE_ACRYLICBLURBEHIND` (4) | – | `appearance = "Glas"` | `wallura_glass.py:87` |
| Rückfall 1 | Acrylic abgelehnt | `ACCENT_ENABLE_BLURBEHIND` (3) | – | – | `wallura_glass.py:92` |
| Rückfall 2 | beides abgelehnt | Halbtransparente Fläche mit Rand über Farbkey `#010203` | – | – | `wallura_glass.py:158` |
| Tönungen | – | `GLASS_TINT_DARK 0xC0141119`, `GLASS_TINT_LIGHT 0xB0F2F5F9`, `GLASS_TINT_ACCENT 0xB02A1C0E` (0xAABBGGRR) | – | – | `wallura_glass.py:66` |
| Ecken | – | `DwmSetWindowAttribute` 33 = `DWMWCP_ROUND` (Windows 11) | – | – | `wallura_glass.py:99` |
| Region | – | `CreateRoundRectRgn` + `SetWindowRgn`, weil Acrylic keine Farbkey-Transparenz erlaubt | – | – | `wallura_glass.py:112` |
| Fokus | – | `WS_EX_NOACTIVATE \| WS_EX_TOOLWINDOW`, `WS_EX_APPWINDOW` entfernt; bei bedekorierten Fenstern äußere `WS_POPUP`-HWND | – | – | `wallura_glass.py:127` |
| Ausschluss | – | Acrylic und `-transparentcolor` schließen sich gegenseitig aus – der Aufrufer entscheidet | – | – | `wallura_glass.py:17` |
| Notch und Leiste | – | Kein echtes Acrylic: gerenderter Glas-Verlauf (`th.material`) auf Farbkey-Fenster | – | – | `wallura_notch.py:16` |
| Gerendertes Material | – | Verlauf, zwei Lichtblobs, Körnung, Höhenlicht, gebrochene Kante; Varianten `pill`, `panel`, `bar` | – | – | `wallura_theme.py` (`material`) |

---

## 7. Tastenkürzel

| Taste | Wirkung | Gültigkeitsbereich | Datei:Zeile |
| --- | --- | --- | --- |
| Leertaste | Pause / Fortsetzen | ganzes Hauptfenster, außer Fokus in Eingabefeld (`Entry`, `TEntry`, `Text`) | `wallura.py:4306`, `4296` |
| `N` | Nächstes Wallpaper | dito | `wallura.py:4307` |
| `R` | Zufälliges Wallpaper | dito | `wallura.py:4308` |
| `F` | Aktuelles Wallpaper als Favorit an/aus | dito; ohne aktives Wallpaper Statusmeldung „Kein Wallpaper aktiv.“ | `wallura.py:4309`, `4312` |
| `Return` | Bestätigen | Dialoge (Anmeldung, Link, Formular) | `wallura.py:2315`, `2466`, `2590`, `2606` |
| `Escape` | Abbrechen / schließen | Dialoge | `wallura.py:2316`, `2467`, `2607`, `2811` |
| `Strg+V` / `Strg+V` (groß) | Einfügen | Link-Dialog | `wallura.py:2609` |
| `Strg+A` | Alles auswählen | Link-Dialog | `wallura.py:2611` |

Hinweis in der Oberfläche (Notch, Reiter Musik): „Die Tasten steuern den aktiven
Player – Leertaste pausiert ebenfalls.“ (`wallura_notch.py:459`). Die Leistenknöpfe
selbst haben keine Tastenkürzel.

---

## 8. Fehlerprotokoll (`error.log`)

| Name | Auslöser | Verhalten | Sichtbare Texte (wörtlich) | Datei:Zeile |
| --- | --- | --- | --- | --- |
| Datei | – | `%APPDATA%\Wallura\error.log`, wird angehängt | – | `wallura.py:90` |
| Unbehandelte Fehler | `sys.excepthook` | Zeitstempel `%Y-%m-%d %H:%M:%S`, dann vollständiger Traceback, dann Leerzeile | – | `wallura.py:85`, `102` |
| Kontenliste | Server-Aufrufe der Konten-Übersicht | Zeile `JJJJ-MM-TT HH:MM:SS  Kontenliste: {Text}`; u. a. „Systemspeicher nicht nutzbar: …“, Zertifikatsfehler, „Zertifikatsprüfung fehlgeschlagen – Abruf ohne Prüfung: …“ | „Kontenliste: “ | `wallura.py:723` |
| Zertifikatsfehler im Klartext | – | Statusmeldung: „{was}: Die Zertifikatsprüfung ist auf diesem PC fehlgeschlagen – meist ein abgelaufenes Zertifikat im Windows-Speicher oder ein Virenscanner/Proxy dazwischen. Details stehen in der Datei error.log.“ | – | `wallura.py:741` |
| Rotation | – | Keine: die Datei wächst unbegrenzt | – | `wallura.py:90` |
| Zusätzlich sichtbar | – | Fehler erscheinen als Statuszeile und/oder Toast im Fenster | z. B. „Taskleiste ließ sich nicht öffnen: {Fehler}“ | `wallura.py:5077`, `6036` |

---

## Das ist in 2.3.0 vorhanden

- Eigene schwebende Taskleiste mit drei Formen (Blase, Leiste, Kreis) und seitlicher Ausführung (links/rechts).
- Verschiebbare Leiste mit gemerkter Position, Hover-Zuständen und Tooltips.
- Mini-Player in der Leiste mit Cover, Play/Pause und Titel-Tooltip.
- Programm-Symbole (max. 8) mit Wechsel/Minimieren und Markierung des aktiven Programms.
- Vier Infobereich-Knöpfe, die Windows-Seiten öffnen.
- Ausblenden der Windows-Taskleiste über `SHAppBarMessage`, inklusive Wiederherstellung.
- Taskleiste pro Monitor wählbar.
- Notch als Pille (252×40) und aufgeklapptes Panel (600×452) mit vier Reitern.
- Notch-Reiter Musik mit Cover, Titel, Künstler, Fortschritt und drei Steuerknöpfen.
- Notch-Reiter Widgets mit vier Glaskarten (Akku, Ping, Uhrzeit, Widget-Status).
- Notch-Reiter Schnellzugriff mit 11 Zielen in zwei Spalten.
- Notch-Reiter Info mit Version und vier Hinweiszeilen.
- Ausblenden des Notch bei Vollbild-Apps.
- Ausblenden von Notch und Leiste bei modalen Dialogen.
- Drei Wallpaper-Widgets als mpv-ASS-Overlay (Musik, Akku, Ping) mit Monitorauswahl.
- Musik-Widget mit Vinyl-Grafik, Titel/Künstler-Kürzung, Fortschrittsbalken und Play-Symbol.
- Akku-Widget mit Segmentbalken, Ladezustand und Farbstufen.
- Ping-Widget mit Ziel, Latenz und Farbstufen.
- Day-Clock mit vier Stilen und 12-/24-Stunden-Format.
- Ping-Ziel frei einstellbar.
- Vier fertige Looks (Standard, Mitternacht, Neon, Ruhig).
- Medienanzeige über SMTC mit Cover, Position, Dauer und Steuerung; Tasten-Rückfall ohne SMTC.
- Akkuanzeige über `GetSystemPowerStatus`.
- Ping über TCP-Verbindungszeit in eigenem Thread.
- Acrylic/Blur über `SetWindowCompositionAttribute` mit zwei Rückfallstufen.
- Windows-11-Rundung über DWM und runde Fensterregion.
- Fenster ohne Fokusklau (`WS_EX_NOACTIVATE`, `WS_EX_TOOLWINDOW`).
- Gerendertes Glas-Material für Notch und Leiste.
- Tastenkürzel Leertaste, N, R, F (außerhalb von Eingabefeldern) sowie Return/Escape/Strg+V/Strg+A in Dialogen.
- Fehlerprotokoll `%APPDATA%\Wallura\error.log` mit Zeitstempel und Traceback, ohne Rotation.
- Zusätzliche Protokollzeilen „Kontenliste: …“ für Server- und Zertifikatsprobleme.
- Premium-Sperre für Notch und Widgets, derzeit inaktiv (`NEW_FEATURES_PREMIUM = False`).
