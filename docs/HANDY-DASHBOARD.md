# Handy-Dashboard in Wallura (Punkt 5)

Stand: 4.1.0, Branch `rust`.

## 1. Was 2.3.0 hatte – und was nicht

Im Repo liegt unter `android/` eine **eigenständige Android-App**
(`de.wallura.app`: `VideoWallpaperService`, `Notch`, `Glass`, `Library`,
`Thumbs`, `Updater`). Sie bringt Wallpaper und Notch aufs Handy und spricht mit
GitHub (Update) – **nicht** mit dem PC. Es gibt darin kein Kopplungsprotokoll,
keine Adresse eines PCs, keinen Dashboard-Endpunkt (geprüft: kein `8765`,
kein `/api/…`, keine Socket-Verbindung zum Rechner; der einzige Socket in
`Notch.java` ist ein Ping auf einen vom Nutzer eingetragenen Host).

Damit gilt der Fall „keine APK, die als Dashboard-Client dient“: Das Dashboard
ist als **mobile Web-App** gebaut – im Handy-Browser, Vollbild über „Zum
Startbildschirm hinzufügen“. Es wird **keine neue APK** ausgeliefert, und die
vorhandene APK bleibt unverändert.

## 2. Aufbau

| Teil | Ort | Aufgabe |
| --- | --- | --- |
| Server | `crates/wallura-dash` (axum + tokio + WebSocket) | Seiten, Kopplung, Tokens, Aktionen, Grenzen, Protokoll |
| Oberfläche | `app/dash/` (`index.html`, `dash.css`, `dash.js`, `manifest.webmanifest`) | „Dein Schreibtisch“ mit Profilumschalter, Uhr, Wiedergabe, Verknüpfungen, CPU/RAM |
| Anbindung | `app/src-tauri/src/dashboard.rs` | Start/Stop, Wiedergabestand, Cover, Ausführen der Aktionen |
| Einstellungen | `app/ui/app.js`, Abschnitt „Handy-Dashboard“ | Ein/Aus, Kopplungscode + QR, Geräte, Freigaben, Programme, Firewall |

Der Server ist **standardmäßig aus** (`dashboard.json` → `"enabled": false`)
und wird nur über den Schalter in den Einstellungen gestartet.

## 3. Kopplung

1. Schalter „Handy-Dashboard“ einschalten → Server lauscht auf Port 8765
   (`DEFAULT_PORT`) im lokalen Netz.
2. „Code anzeigen“ → sechsstelliger Einmal-Code, **5 Minuten** gültig, dazu ein
   QR-Code (`/#/?koppeln=1&code=…`) mit der LAN-Adresse des Rechners.
3. Das Handy öffnet die Adresse, gibt Code und Gerätenamen ein
   (`POST /api/pair`). Der Server prüft Code, Herkunft und Fehlversuche
   (`PAIR_LIMIT`/`PAIR_WINDOW_SECS`).
4. Jedes Gerät bekommt ein **eigenes Token** (nur als SHA-256-Hash gespeichert)
   und ein Cookie. Geräte lassen sich in den Einstellungen einzeln
   **widerrufen**; das Token ist danach sofort ungültig.

## 4. Endpunkte

| Methode | Pfad | Zweck |
| --- | --- | --- |
| GET | `/` | Dashboard-Seite (deutsch) |
| GET | `/dash.css`, `/dash.js`, `/manifest.webmanifest`, `/dash-icon.png` | Oberfläche |
| POST | `/api/pair` | Kopplung mit Einmal-Code |
| GET | `/api/state` | Uhr, Wiedergabe, CPU/RAM, Profil, Verknüpfungen |
| GET | `/api/cover` | Cover der laufenden Wiedergabe (JPEG) |
| POST | `/api/action` | freigegebene Aktion, mit `confirm` |
| POST | `/api/profile` | Profil wechseln (Gaming, Arbeit, Klassisch) |
| GET | `/api/ws` | Live-Daten per WebSocket |

## 5. Sicherheit

- **Kein Internet:** Jede Anfrage von einer öffentlichen Adresse wird mit 403
  abgewiesen (`is_private`); der Server ist nur im lokalen Netz erreichbar.
- **Token je Gerät**, widerrufbar, Hash statt Klartext.
- **Freigabeliste:** Acht Aktionen (`ACTIONS`), jede einzeln in den
  Einstellungen freizugeben. Nicht freigegebene Aktionen → 403.
- **Bestätigung:** gefährliche Aktionen (Herunterfahren, Neustart, Sperren,
  Programme starten) verlangen `confirm: true`; ohne → 400.
- **Rate-Limit** je Gerät (`ACTION_LIMIT` in `ACTION_WINDOW_SECS`).
- **Protokoll:** jede Kopplung, jeder Widerruf und jede Aktion landet in
  `dashboard.log` im Datenordner.
- **Programme:** nur `.exe` mit vollständigem Pfad aus der Liste
  `store.apps` – das Handy schickt nur die Kennung, nie einen Pfad.
- **Firewall:** „Port freigeben“ schreibt ein PowerShell-Skript und startet es
  über `Start-Process -Verb RunAs`; die Regel gilt nur fürs **private** Profil.

## 6. Geprüft

- `cargo test --workspace`: 125 Tests grün, davon 21 in `wallura-dash` –
  darunter Kopplung mit Code, Ablehnung falscher Codes, Token-Pflicht (401),
  Freigabeliste + Bestätigung + Rate-Limit, Profilwechsel, Seiten/CSS/JS/
  Manifest, private vs. öffentliche Peer-Adressen.
- `cargo check --target x86_64-pc-windows-gnu --manifest-path
  app/src-tauri/Cargo.toml`: grün (Server, Anbindung, Befehle typprüfen).
- `node --check app/ui/app.js` und `app/dash/dash.js`: Syntax in Ordnung.

## 7. Nicht geprüft (braucht Handy und Windows-PC)

- Kopplung mit einem echten Handy im gleichen WLAN, QR-Scan, Verbindungsabbruch
  und Wiederverbinden (der WebSocket-Client verbindet sich mit neuer
  Berechtigung neu, das ist nur im Code geprüft).
- Anzeige auf dem Handy (Hoch-/Querformat, Vollbild über „Zum Startbildschirm
  hinzufügen“).
- Windows-Firewall-Dialog und die Regel selbst.
- Sperren/Herunterfahren/Neustart/Programmstart auf einem echten System.
