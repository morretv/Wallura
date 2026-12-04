# Wallura-Konten – Cloudflare Worker

Dieser Worker ist der einzige Server von Wallura. Er nimmt die Geräteliste aller
PCs entgegen, verwaltet Wallura-Konten samt Bibliothek, lagert mitgenommene
Wallpaper-Videos in R2 ein und stellt die Administration bereit.

**Administrator-Anmeldung gibt es nur für das Konto `MorreTv`.** Die Entscheidung
trifft allein der Server: Ohne gültiges Admin-Token antwortet jeder Admin-Endpunkt
mit `401`, und ein Token entsteht nur mit dem Passwort von `MorreTv`. Der frühere
Mechanismus „der erste Aufruf übernimmt die Übersicht“ (`/api/claim`) ist ersatzlos
entfernt.

`MorreTv` kann jedem anderen Konto die Rolle `admin` oder `user` geben
(`/api/admin/role`) und Premium setzen oder entziehen. `MorreTv` selbst ist dabei
geschützt: Die Rolle lässt sich nicht entziehen, das Konto nicht sperren und nicht
löschen. Ein `admin` hat alle Premium-Funktionen; die Admin-Anmeldung bleibt beim
Besitzerkonto.

## Bindungen und Secrets

| Bindung | Typ | Zweck | Pflicht |
| --- | --- | --- | --- |
| `DB` | D1 | Konten, Sitzungen, Bibliotheken, Admin-Token, Anmeldebremse | ja |
| `FILES` | R2 | mitgenommene Wallpaper-Videos | nur für Upload/Download; ohne Bindung antworten diese mit `503` |
| `ADMIN_PASSWORD_HASH` | Secret | Passwort-Hash des Kontos `MorreTv` | ja, sonst `503 admin_not_configured` |

Die Tabellen (`accounts`, `users`, `sessions`, `libraries`, `files`, `meta`,
`admin_tokens`, `throttle`, `flags`) legt der Worker beim ersten Aufruf selbst an
(`CREATE TABLE IF NOT EXISTS`). Fehlende Spalten (`users.locked`, `users.last_seen`)
werden nachgerüstet; bestehende Zeilen bleiben unverändert.

## Passwort-Hash erzeugen

Der Hash wird **nie** ins Repo geschrieben und **nie** im Chat gepostet. Lokal auf
deinem PC erzeugen (Python 3, keine Zusatzpakete):

```bash
python - <<'EOF'
import getpass, hashlib, os
pw = getpass.getpass("Admin-Passwort für MorreTv: ").encode("utf-8")
rounds = 100_000
salt = os.urandom(16)
digest = hashlib.pbkdf2_hmac("sha256", pw, salt, rounds)
print(f"pbkdf2-sha256${rounds}${salt.hex()}${digest.hex()}")
EOF
```

Das Ergebnis sieht so aus (Beispiel, **ungültig**):

```
pbkdf2-sha256$100000$00112233445566778899aabbccddeeff$<64 Hex-Zeichen>
```

Aufbau: `pbkdf2-sha256$<Runden>$<Salt-Hex>$<Hash-Hex>`.

- **Höchstens 100 000 Runden.** Cloudflare lehnt PBKDF2 in Workers oberhalb von
  100 000 Runden ab (`Pbkdf2 failed: iteration counts above 100000 are not
  supported`) – auch bei der Passwortprüfung. `wrangler dev` und Tests zeigen den
  Fehler nicht, nur die echte Produktion. Ein Hash mit mehr Runden lässt sich dort
  nie prüfen.
- Die Rundenzahl steht im Hash, ältere Hashes bleiben gültig, solange sie ≤ 100 000
  Runden haben.
- Argon2id wird bewusst nicht verwendet: In Cloudflare Workers gibt es dafür keine
  eingebaute Implementierung; eine WASM-Abhängigkeit wäre zusätzlicher Ballast und
  eine weitere Fehlerquelle. PBKDF2-HMAC-SHA256 über WebCrypto ist Standard und
  ausreichend, solange das Passwort lang genug ist.

## Secret setzen

**In Freebuff Sites** (so läuft die aktuelle Instanz): Projekt öffnen →
**Sites → Secrets** → Name `ADMIN_PASSWORD_HASH`, Wert aus dem Befehl oben.
Danach neu deployen, damit der Worker das Secret sieht.

**Mit Wrangler** (eigener Cloudflare-Account):

```bash
cd cloud
npx wrangler secret put ADMIN_PASSWORD_HASH --name wallura-accounts
```

**Lokal** für `wrangler dev`: Datei `cloud/.dev.vars` (ist in `.gitignore`, niemals
committen):

```
ADMIN_PASSWORD_HASH=pbkdf2-sha256$100000$...$...
```

## Deployen

Der Worker wird **getrennt von der Wallura-App** veröffentlicht. Die App aus diesem
Repo erkennt den neuen Server automatisch; ein App-Release ist dafür nicht nötig.

- **Sites:** Deploy über das Sites-Werkzeug mit `cloud/manifest.json`
  (`entrypoint: worker.js`, `compatibilityDate: 2026-01-01`). Die Bindungen `DB`
  (D1) und `FILES` (R2) müssen im Projekt vorhanden sein; das Secret
  `ADMIN_PASSWORD_HASH` nach dem ersten Deploy setzen und erneut deployen.
- **Wrangler:** `cd cloud && npx wrangler deploy --name wallura-accounts`
  (D1-Datenbank und R2-Bucket vorher anlegen und IDs in `wrangler.jsonc` eintragen).

Nach dem Deploy prüfen:

```bash
curl -s https://<deine-domain>/api/health
# {"ok":true,"service":"wallura-accounts","storage":"r2"}
```

`storage: "none"` heißt: die R2-Bindung `FILES` fehlt (Konten funktionieren weiter,
Uploads nicht). Antwortet `/api/admin/login` mit `503 admin_not_configured`, fehlt
das Secret.

## Endpunkte

Alle Antworten sind JSON. Admin-Endpunkte erwarten
`Authorization: Bearer <Admin-Token>`; ohne gültiges Token immer `401 unauthorized`,
unabhängig davon, ob der Pfad existiert.

### Öffentlich

| Methode | Pfad | Zweck |
| --- | --- | --- |
| GET | `/api/health` | Lebenszeichen, Speicher-Status |
| POST | `/api/register` | Gerät/Konto eines PCs melden (alte und neue Clients) |
| GET | `/api/status?name=…&device=…` | Premium-, Sperr- und Rollenstand eines Kontos |
| POST | `/api/auth/register` | Wallura-Konto anlegen (Name, Passwort) |
| POST | `/api/auth/login` | Wallura-Konto anmelden |

Reservierte Namen werden bei `/api/register` und `/api/auth/register` mit
`403 reserved_name` abgelehnt: `MorreTv`, `admin`, `administrator`, `root`, `system`,
`wallura`, `support` – normalisiert (NFKC, Kleinschreibung, ohne Leerzeichen, Punkte,
Unterstriche, Bindestriche), also auch `Morre.Tv`, `morre_tv`, `MORRETV`.

### Administration

| Methode | Pfad | Body | Zweck |
| --- | --- | --- | --- |
| POST | `/api/admin/login` | `{"name":"MorreTv","password":"…"}` | Admin-Token (30 Tage) |
| GET | `/api/admin/me` | – | Token prüfen |
| POST | `/api/admin/logout` | – | aktuelles Token widerrufen |
| GET | `/api/admin/accounts` | – | Geräteliste (PC, Plattform, Version, zuletzt gesehen, `premium`/`locked`) |
| GET | `/api/admin/users` | – | Konten mit Premium, Sperre, Geräten |
| POST | `/api/admin/premium` | `{"name":"…","premium":true}` | Premium setzen/entziehen |
| POST | `/api/admin/role` | `{"name":"…","role":"admin"}` | Admin vergeben/entziehen (`user`) |
| POST | `/api/admin/lock` | `{"name":"…","locked":true}` | Konto sperren/entsperren |
| POST | `/api/admin/delete` | `{"name":"…"}` | Konto samt Sitzungen, Bibliothek und Dateien löschen |
| POST | `/api/admin/password` | `{"name":"…","password":"…"}` | Passwort eines Kontos zurücksetzen |
| POST | `/api/admin/devices/remove` | `{"name":"…","device":"…"}` | einzelnen Geräteeintrag entfernen |
| POST | `/api/admin/tokens/revoke` | `{}` oder `{"sessions":true}` | alle Admin-Token (und optional alle Konto-Sitzungen) widerrufen |
| POST | `/api/admin/password/self` | `{"old":"…","new":"…"}` | eigenes Admin-Passwort ändern |

Premium, Sperre und Rolle liegen in `flags` und gelten für jeden Namen – auch für
Konten, die nur als Gerät gemeldet sind (die PC-App legt nicht zwingend ein
Server-Konto an). `GET /api/admin/accounts` listet jedes Konto, auch eines ohne
gemeldetes Gerät. `GET /api/status` liefert diesen Stand an die Clients; ein
`admin` gilt dort als Premium.

`POST /api/admin/login` antwortet bei falschem Namen **und** falschem Passwort gleich
(`401 {"error":"bad_credentials"}`), damit niemand Namen ausprobieren kann. Nur wenn
das Secret fehlt, kommt `503 admin_not_configured`. Nach 5 Fehlversuchen pro IP bzw.
pro Kontoname (15 Minuten) und 30 Fehlversuchen global gilt `429 too_many_attempts`
mit `retry_after` in Sekunden.

Beispiel:

```bash
BASE=https://<deine-domain>
TOKEN=$(curl -s -X POST "$BASE/api/admin/login" \
  -H 'Content-Type: application/json' \
  -d '{"name":"MorreTv","password":"…"}' | python -c 'import sys,json;print(json.load(sys.stdin)["token"])')

curl -s "$BASE/api/admin/accounts" -H "Authorization: Bearer $TOKEN"
curl -s -X POST "$BASE/api/admin/premium" -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' -d '{"name":"Mauro","premium":true}'
curl -s "$BASE/api/status?name=Mauro"
```

## Eigenes Admin-Passwort ändern

`POST /api/admin/password/self` speichert den neuen PBKDF2-Hash in der Tabelle `meta`
(`k = 'admin_pw'`). Dieser Wert hat **Vorrang** vor dem Secret
`ADMIN_PASSWORD_HASH`; alle anderen Admin-Token werden dabei widerrufen, das
benutzte bleibt gültig.

**Passwort über das Secret zurücksetzen:** Wird `ADMIN_PASSWORD_HASH` neu gesetzt
und meldet sich `MorreTv` mit diesem Passwort an, entfernt der Worker die alte
Zeile `meta.admin_pw`. So gilt wieder das Secret, ohne dass jemand SQL ausführen
muss.

Wenn du wieder das Secret allein verwenden willst, die Zeile löschen und das Secret
neu setzen:

```bash
cd cloud
npx wrangler d1 execute wallura-accounts --remote \
  --command "DELETE FROM meta WHERE k = 'admin_pw';"
```

## Bremse und Token

- Admin-Token: 32 Zufallsbytes (64 Hex-Zeichen), in der Datenbank liegt nur der
  SHA-256. Gültigkeit 30 Tage, `last_seen` wird stündlich aktualisiert.
- Widerruf: `/api/admin/logout` (einzeln) oder `/api/admin/tokens/revoke` (alle).
- Anmeldebremse: Tabelle `throttle`, Schlüssel sind gehashte IPs (keine Klartext-IP)
  bzw. normalisierte Kontonamen; alte Einträge werden nach einem Tag entfernt.
- Passwörter und Token werden nicht protokolliert. Im Fehlerfall landet nur die
  technische Ursache (`console.error("wallura-worker:", …)`) im Log, nie der
  Anfrageinhalt.

## Bestehende Daten und Migration

- Geräteliste (`accounts`), Wallura-Konten (`users`), Sitzungen (`sessions`),
  Bibliotheken (`libraries`) und Dateien (`files`) bleiben erhalten.
- Rollen liegen in `flags.role` und werden nicht mehr bei jedem Aufruf
  zurückgesetzt. `MorreTv` ist unabhängig davon immer Administrator; ein Konto
  namens `admin` aus alten Daten ist ein normales Konto, bis `MorreTv` ihm die
  Rolle gibt.
- `/api/claim` und der alte „Besitzer“-Token (`meta.owner`) sind entfernt. Clients,
  die noch mit dem alten `cloud_token` kommen, erhalten `401` und müssen sich einmal
  neu als `MorreTv` anmelden.
- Die alten `/api/accounts`-Endpunkte bleiben bestehen, verlangen jetzt aber ein
  gültiges Admin-Token.

## Sicherheitsgrenzen (ehrlich)

Wallura ist Open Source, und der Python-Client läuft auf fremden PCs. Wer den Client
manipuliert, kann sich Admin-Oberflächen selbst bauen – **verhindern lässt sich das
nicht**. Der Server verweigert aber jede Adminaktion ohne gültiges Token, und ein
Token gibt es nur mit dem Passwort von `MorreTv`. Der Schutz der Oberfläche ist
Bequemlichkeit, keine Sicherheitsgrenze.

Weitere Grenzen:

- Nur HTTPS; der Client darf authentifizierte Anfragen nie ohne Zertifikatsprüfung
  senden (das bestehende `allow_unverified`-Verbot bleibt).
- `/api/status` ist absichtlich ohne Anmeldung erreichbar (die Clients fragen ihn
  beim Start ab) und liefert nur `premium`, `locked`, `role` – keine Kontodaten.
- Ein gestohlenes Admin-Token ist 30 Tage gültig, bis es widerrufen wird. Deshalb:
  Passwort lang wählen, Token nicht weitergeben, bei Verdacht
  `/api/admin/tokens/revoke` aufrufen.
- Die Bremse zählt pro IP; hinter einem gemeinsamen NAT teilen sich mehrere Personen
  dieselbe IP. Die globale Bremse verhindert massenhaftes Durchprobieren.
