# Admin-Funktionen in Wallura 2.3.0 – Ursache und Fix

Stand: 3. Dezember 2026. Grundlage: Quellcode des Tags `v2.3.0` und ein
Lesetest gegen den **veröffentlichten** Server. Es wurde nichts geändert, bevor
die Ursache belegt war.

## Kurzfassung

Die Admin-Funktionen scheitern **nicht am Server**. Der Server ist erreichbar,
das Admin-Passwort ist gesetzt, und `POST /api/admin/login` antwortet korrekt.
Der Fehler liegt im Client: `is_admin` verlangt zusätzlich, dass das **lokal**
angemeldete Konto `MorreTv` heißt – und genau dieses Konto lässt sich auf keinem
PC anlegen, weil `create_account` reservierte Namen (darunter `MorreTv`)
ablehnt. Die Bedingung kann auf einem neuen PC also nie wahr werden: Nach einer
erfolgreichen Server-Anmeldung erscheint „Als Administrator angemeldet.“, aber
die Konten-Übersicht wird nicht gebaut und jede Aktion wird abgewiesen.

## 1. Vorgehen

1. Serveradresse aus dem Code gelesen: `CLOUD_URL = "https://wallura-konten-1jomkz.freebuff.site"`
   (`wallura.py:68`).
2. Den veröffentlichten Server ohne Zugangsdaten geprüft (nur Lesezugriffe bzw.
   ein Fehlversuch, der die Anmeldebremse um 1 erhöht).
3. Den Client-Weg „Admin anmelden“ vom Dialog bis zur Konten-Übersicht
   Zeile für Zeile nachvollzogen (`wallura_admin.py`, `wallura.py`).

## 2. Befund am echten Server (3.12.2026)

```
GET  /api/health
     -> 200 {"ok":true,"service":"wallura-accounts","storage":"r2"}

POST /api/admin/login  {"name":"MorreTv","password":"<falsch>"}
     -> 401 {"error":"bad_credentials"}

POST /api/claim        {}
     -> 404 {"error":"not_found"}

GET  /api/status?name=Mauro
     -> 200 {"name":"Mauro","role":"user","premium":false,"locked":false,...}
```

Was das belegt:

| Beobachtung | Bedeutung |
| --- | --- |
| `/api/admin/login` existiert und antwortet `401 bad_credentials` | Der veröffentlichte Worker ist die neue Fassung, und `ADMIN_PASSWORD_HASH` **ist gesetzt**. Bei fehlendem Secret käme `503 admin_not_configured`. |
| `/api/claim` antwortet `404` | Der alte Mechanismus „der erste Aufruf übernimmt die Übersicht“ ist wirklich entfernt. |
| `/api/health` meldet `storage:"r2"` | Die Bindungen `DB` und `FILES` sind vorhanden. |
| `/api/status` liefert Rolle `user` | Rollen kommen aus dem Server und sind nicht admin. |

Damit sind alle serverseitigen Verdachtsmomente ausgeschlossen: Server
veröffentlicht, Secret gesetzt, Endpunkte vorhanden, keine 5xx-Fehler.

## 3. Befund im Client (Ursache)

### 3.1 Die Bedingung für Adminrechte

`wallura.py:3053-3057`:

```python
@property
def is_admin(self):
    """Administrator ist nur MorreTv – und nur mit gültiger Server-Anmeldung."""
    admin = getattr(self, "_admin", None)
    return (admin_mod.is_admin_name(self.user.get("name", ""))
            and bool(admin is not None and admin.has_token))
```

Zwei Bedingungen, beide müssen wahr sein:

1. `admin_mod.is_admin_name(self.user["name"])` – der Name des **lokal**
   angemeldeten Kontos muss `MorreTv` sein (normalisiert, also auch
   `morre_tv`/`MORRETV`).
2. `self._admin.has_token` – es muss ein Admin-Token vom Server vorliegen.

### 3.2 Warum Bedingung 1 nie eintreten kann

`wallura.py:575-598`, `create_account`:

```python
if admin_mod.is_reserved(name):
    return False, (f"„{name}“ ist dem Administrator vorbehalten. Administrator wird man "
                   f"über die Server-Anmeldung als „{ADMIN_NAME}“, nicht über ein "
                   "lokales Konto.")
...
role = "user"  # lokale Konten sind nie Administrator
```

`wallura_admin.py:37`:

```python
RESERVED_NAMES = ("MorreTv", "admin", "administrator", "root", "system", "wallura", "support")
```

`MorreTv` steht selbst in der Liste der reservierten Namen. Ein lokales Konto
mit diesem Namen lässt sich also nicht anlegen. Zusätzlich setzen
`load_accounts` (`wallura.py:547-549`) und `_migrate_admin`
(`wallura.py:2975-2989`) jede lokale Rolle auf `user`.

Der Zweig `role = "admin" if name.lower() == ADMIN_NAME.lower() else "user"`
im Einrichtungsdialog (`wallura.py:2340`) ist dadurch toter Code: Der Aufruf
darunter (`create_account`) lehnt den Namen vorher ab.

### 3.3 Folge für den Ablauf „Admin anmelden“

1. Der Dialog ruft `AdminClient.login()` auf (`wallura.py:5434-5466`).
2. Der Server stellt ein gültiges Token aus, `self.token` wird gesetzt und mit
   DPAPI verschlüsselt in die Config gelegt (`wallura_admin.py:243-260`).
3. `_admin_logged_in` setzt `self.user["role"] = "admin"` **im Speicher** und
   baut die Oberfläche neu (`wallura.py:5460-5466`).
4. `is_admin` liest `role` aber gar nicht, sondern den **Namen** → weiterhin
   `False`.
5. Damit gilt:
   - Der Abschnitt „Konten auf allen PCs“ wird gar nicht gebaut
     (`wallura.py:3585`).
   - `refresh_cloud` kehrt sofort zurück (`wallura.py:5386-5388`).
   - `_refresh_users` kehrt sofort zurück (`wallura.py:5344-5346`).
   - Jede Aktion scheitert an `_require_admin` (`wallura.py:3068-3073`).

Der Nutzer sieht „Als Administrator angemeldet.“ und einen Toast
„Administrator angemeldet“, aber keine Admin-Oberfläche und keine
Konten-Übersicht. Das ist genau das gemeldete Verhalten.

### 3.4 Warum es auf manchen PCs „früher ging“

Der einzige Weg, auf dem die Bedingung heute zufällig wahr wird, ist ein
**Altbestand**-Konto namens `MorreTv` in
`%APPDATA%\Wallura\accounts.json` – also genau die Abhängigkeit von einer
lokalen Datei, die der Entwurf ausschließen soll. Auf einem frisch
eingerichteten PC gibt es dieses Konto nicht.

## 4. Fix

**Grundsatz:** Der Server entscheidet. Ein Admin-Token entsteht ausschließlich
durch `POST /api/admin/login` mit dem Passwort von `MorreTv`; der Server prüft
es bei jeder Anfrage. Der Name des lokalen Kontos darf dafür keine Rolle
spielen.

Änderungen (klein und gezielt):

1. `wallura_admin.py`: neue Funktion `has_admin_access(admin)` – wahr, wenn ein
   Admin-Client mit Token vorliegt. Sie ist die einzige Stelle, die diese Regel
   formuliert, und damit testbar.
2. `wallura.py`: `is_admin` benutzt `admin_mod.has_admin_access(self._admin)`
   statt der Namensprüfung auf dem lokalen Konto. Der lokale Kontoname wird
   nicht mehr herangezogen.
3. `wallura.py:2340`: der tote `role = "admin"`-Zweig entfällt; lokale Konten
   sind immer `user`.
4. Die Anzeige `role` bleibt sonst unverändert (2.3.0-Verhalten), damit sich am
   Aussehen nichts ändert.

Was der Fix **nicht** ändert: Passwortprüfung, Token-Lebensdauer, DPAPI,
Rate-Limit, Endpunkte, Servertabellen, Rechte auf dem Server.

## 5. Prüfungen

Automatisch (ohne Windows, ohne Netz):

```
python3 -m unittest tests.test_admin -v
```

Deckt ab: Namensnormalisierung (`MorreTv` == `morre.tv` == `MORRE_TV`),
reservierte Namen, die Admin-Regel mit/ohne Token, Ablehnung fremder Namen in
`AdminClient.login` ohne Netzaufruf, Token-Verhalten ohne DPAPI.

Nicht automatisch prüfbar (braucht das echte Passwort und Windows):

- Anmeldung als `MorreTv` gegen den echten Server.
- Erscheinen der Konten-Übersicht nach der Anmeldung.
- Eine Änderung (Premium/Sperre) und ihre Wirkung auf einem zweiten PC.

Dafür liegt `tools/admin_selftest.ps1` bei (Aufruf siehe unten). Er braucht das
Admin-Passwort nur als Umgebungsvariable und gibt es nie aus.

## 6. Selbsttest ausführen

```powershell
$env:WALLURA_ADMIN_PASSWORD = "<Passwort von MorreTv>"
$env:WALLURA_ADMIN_BASE = "https://wallura-konten-1jomkz.freebuff.site"
powershell -ExecutionPolicy Bypass -File tools\admin_selftest.ps1
```

Erwartetes Ergebnis: alle Zeilen `OK`, am Ende `ALLES GRÜN`. Bei `401` prüfe
das Passwort, bei `503` fehlt `ADMIN_PASSWORD_HASH` auf dem Server, bei `429`
war die Bremse nach zu vielen Fehlversuchen aktiv (15 Minuten warten).

## 7. Restrisiko (ehrlich)

Wallura ist Open Source, der Client läuft auf fremden PCs. Wer den Client
manipuliert, kann sich eine Admin-Oberfläche selbst bauen – das lässt sich
nicht verhindern. Der Server verweigert aber jede Adminaktion ohne gültiges
Token, und ein Token gibt es nur mit dem Passwort von `MorreTv`. Der Schutz der
Oberfläche ist Bequemlichkeit, keine Sicherheitsgrenze.
