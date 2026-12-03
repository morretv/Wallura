#requires -Version 5.1
<#
Wallura – Selbsttest der Administration gegen den echten Server.

Prüft, was der Auftrag verlangt:
  * Anmeldung als MorreTv klappt (nur mit dem richtigen Passwort),
  * falsches Passwort und fremder Name ergeben 401,
  * ein fremdes Konto kommt an keinen Admin-Endpunkt (401/403),
  * reservierte Namen (Morre.Tv, morre_tv, MORRETV, admin …) werden abgelehnt,
  * optional (-Full): Premium setzen, Konto sperren/entsperren, Passwort
    zurücksetzen, Konto löschen, alle Tokens widerrufen.

Aufruf:
  $env:WALLURA_ADMIN_PASSWORD = "<Passwort von MorreTv>"
  $env:WALLURA_ADMIN_BASE     = "https://wallura-konten-1jomkz.freebuff.site"
  powershell -ExecutionPolicy Bypass -File tools\admin_selftest.ps1

  … -Full   führt zusätzlich die schreibenden Prüfungen mit einem
            Wegwerf-Konto aus (Name per -TestAccount änderbar).

Das Passwort wird nie ausgegeben, nie geloggt und nicht in eine Datei
geschrieben. Es steht nur in der Umgebungsvariable dieses Prozesses.
#>
param(
    [string]$Base = $env:WALLURA_ADMIN_BASE,
    [string]$TestAccount = "Wallura-Selftest",
    [switch]$Full
)

$ErrorActionPreference = "Stop"
if (-not $Base) { $Base = "https://wallura-konten-1jomkz.freebuff.site" }
$Base = $Base.TrimEnd("/")
$Password = $env:WALLURA_ADMIN_PASSWORD

$script:Failures = 0
$script:Checks = 0

function Check {
    param([string]$Name, [bool]$Ok, [string]$Detail = "")
    $script:Checks++
    if ($Ok) {
        Write-Host ("  OK    " + $Name) -ForegroundColor Green
    } else {
        $script:Failures++
        Write-Host ("  FAIL  " + $Name + $(if ($Detail) { "  ->  $Detail" } else { "" })) -ForegroundColor Red
    }
}

function Invoke-Api {
    param([string]$Method, [string]$Path, $Body, [string]$Token)
    $headers = @{ "User-Agent" = "Wallura-Selftest" }
    if ($Token) { $headers["Authorization"] = "Bearer $Token" }
    $call = @{
        Uri             = "$Base$Path"
        Method          = $Method
        Headers         = $headers
        TimeoutSec      = 20
        UseBasicParsing = $true
    }
    if ($null -ne $Body) {
        $call["Body"] = ($Body | ConvertTo-Json -Compress)
        $call["ContentType"] = "application/json"
    }
    try {
        $r = Invoke-WebRequest @call
        $data = $null
        try { $data = $r.Content | ConvertFrom-Json } catch { }
        return [pscustomobject]@{ Status = [int]$r.StatusCode; Data = $data; Raw = $r.Content }
    } catch {
        $response = $_.Exception.Response
        $code = 0
        $raw = ""
        if ($response) {
            $code = [int]$response.StatusCode
            try {
                $stream = $response.GetResponseStream()
                $reader = New-Object System.IO.StreamReader($stream)
                $raw = $reader.ReadToEnd()
            } catch { }
        }
        $data = $null
        if ($raw) { try { $data = $raw | ConvertFrom-Json } catch { } }
        return [pscustomobject]@{ Status = $code; Data = $data; Raw = $raw }
    }
}

function ErrorCode($result) {
    if ($result.Data -and $result.Data.error) { return [string]$result.Data.error }
    return ""
}

function New-TestPassword {
    $bytes = New-Object byte[] 12
    $rng = [System.Security.Cryptography.RandomNumberGenerator]::Create()
    $rng.GetBytes($bytes)
    return "Selbst-" + [Convert]::ToBase64String($bytes).Replace("/", "x").Replace("+", "y").Replace("=", "")
}

Write-Host ""
Write-Host "Wallura – Admin-Selbsttest" -ForegroundColor Cyan
Write-Host "Server: $Base"
Write-Host ""

# -- 0. Lebenszeichen -------------------------------------------------------
Write-Host "0. Server"
$health = Invoke-Api GET "/api/health" $null ""
Check "Server erreichbar (/api/health = 200)" ($health.Status -eq 200) ("HTTP " + $health.Status)
if ($health.Status -ne 200) {
    Write-Host "Ohne Server sind die weiteren Prüfungen sinnlos." -ForegroundColor Red
    exit 2
}

# -- 1. Anmeldung nur mit dem richtigen Passwort -----------------------------
Write-Host "1. Anmeldung"
if (-not $Password) {
    Write-Host "  SKIP  WALLURA_ADMIN_PASSWORD ist nicht gesetzt – Anmeldung kann nicht geprüft werden." -ForegroundColor Yellow
    $script:Failures++
} else {
    $wrong = Invoke-Api POST "/api/admin/login" @{ name = "MorreTv"; password = ($Password + "x") } ""
    Check "Falsches Passwort ergibt 401" ($wrong.Status -eq 401) ("HTTP " + $wrong.Status)

    $foreign = Invoke-Api POST "/api/admin/login" @{ name = "Mauro"; password = $Password } ""
    Check "Fremder Name ergibt 401 (Passwort allein genügt nicht)" ($foreign.Status -eq 401) ("HTTP " + $foreign.Status)

    $login = Invoke-Api POST "/api/admin/login" @{ name = "MorreTv"; password = $Password } ""
    Check "MorreTv mit richtigem Passwort ergibt 200" ($login.Status -eq 200) ("HTTP " + $login.Status + " " + (ErrorCode $login))
    $token = $null
    if ($login.Data) { $token = [string]$login.Data.token }
    Check "Server liefert ein Token" ([bool]$token)

    if ($token) {
        $me = Invoke-Api GET "/api/admin/me" $null $token
        $name = ""
        if ($me.Data -and $me.Data.admin) { $name = [string]$me.Data.admin.name }
        Check "Token gilt (/api/admin/me = 200)" ($me.Status -eq 200) ("HTTP " + $me.Status)
        Check "Server bestätigt den Namen MorreTv" ($name -ieq "MorreTv") $name
    }
}

# -- 2. Ohne gültiges Token gibt es nichts -----------------------------------
Write-Host "2. Zugriffsschutz"
$bogus = ("f" * 64)
$adminPaths = @(
    @("/api/admin/accounts", "GET"),
    @("/api/admin/users", "GET"),
    @("/api/admin/premium", "POST"),
    @("/api/admin/lock", "POST"),
    @("/api/admin/delete", "POST"),
    @("/api/admin/password", "POST"),
    @("/api/admin/devices/remove", "POST"),
    @("/api/admin/tokens/revoke", "POST"),
    @("/api/admin/password/self", "POST")
)
foreach ($entry in $adminPaths) {
    $path = $entry[0]
    $method = $entry[1]
    $body = $null
    if ($method -eq "POST") { $body = @{ name = "Mauro" } }
    $res = Invoke-Api $method $path $body $bogus
    Check ("Ohne Token: " + $path + " = 401") ($res.Status -eq 401) ("HTTP " + $res.Status)
}
$old = Invoke-Api GET "/api/accounts" $null ""
Check "Alter Pfad /api/accounts ohne Token = 401" ($old.Status -eq 401) ("HTTP " + $old.Status)

# -- 3. Reservierte Namen ----------------------------------------------------
Write-Host "3. Reservierte Namen"
foreach ($reserved in @("Morre.Tv", "morre_tv", "MORRETV", "MorreTv", "admin", "root", "system", "wallura", "support")) {
    $res = Invoke-Api POST "/api/auth/register" @{ name = $reserved; password = (New-TestPassword) } ""
    $code = ErrorCode $res
    $ok = ($res.Status -eq 403 -and $code -eq "reserved_name") -or ($res.Status -eq 409) -or ($res.Status -eq 400)
    # 409/400 wären ebenfalls eine Ablehnung (Name vergeben bzw. Zeichen nicht erlaubt).
    Check ("Registrierung von '" + $reserved + "' wird abgelehnt") $ok ("HTTP " + $res.Status + " " + $code)
}

# -- 4. Schreibende Prüfungen (-Full) ---------------------------------------
if ($Full) {
    Write-Host "4. Verwaltung (Wegwerf-Konto '$TestAccount')"
    $testPw = New-TestPassword
    $reg = Invoke-Api POST "/api/auth/register" @{ name = $TestAccount; password = $testPw } ""
    if ($reg.Status -eq 409) {
        Write-Host "  HINWEIS  '$TestAccount' existiert bereits – Passwort wird zurückgesetzt." -ForegroundColor Yellow
        $reset0 = Invoke-Api POST "/api/admin/password" @{ name = $TestAccount; password = $testPw } $token
        Check "Passwort des vorhandenen Testkontos zurücksetzen" ($reset0.Status -eq 200) ("HTTP " + $reset0.Status)
        $reg = Invoke-Api POST "/api/auth/login" @{ name = $TestAccount; password = $testPw } ""
    }
    Check "Testkonto angelegt bzw. angemeldet" ($reg.Status -eq 200) ("HTTP " + $reg.Status + " " + (ErrorCode $reg))
    $userToken = $null
    if ($reg.Data) { $userToken = [string]$reg.Data.token }

    if ($userToken) {
        $probe = Invoke-Api GET "/api/admin/users" $null $userToken
        Check "Normales Konto bekommt auf /api/admin/users 401" ($probe.Status -eq 401) ("HTTP " + $probe.Status)
        $probe2 = Invoke-Api POST "/api/admin/premium" @{ name = $TestAccount; premium = $true } $userToken
        Check "Normales Konto kann kein Premium setzen (401)" ($probe2.Status -eq 401) ("HTTP " + $probe2.Status)
    }

    if ($token) {
        $setP = Invoke-Api POST "/api/admin/premium" @{ name = $TestAccount; premium = $true } $token
        Check "Premium setzen" ($setP.Status -eq 200) ("HTTP " + $setP.Status)
        $st = Invoke-Api GET ("/api/status?name=" + [uri]::EscapeDataString($TestAccount)) $null ""
        $premium = $false
        if ($st.Data) { $premium = [bool]$st.Data.premium }
        Check "Premium ist für den Client sichtbar" $premium

        $setL = Invoke-Api POST "/api/admin/lock" @{ name = $TestAccount; locked = $true } $token
        Check "Konto sperren" ($setL.Status -eq 200) ("HTTP " + $setL.Status)
        $st2 = Invoke-Api GET ("/api/status?name=" + [uri]::EscapeDataString($TestAccount)) $null ""
        $locked = $false
        if ($st2.Data) { $locked = [bool]$st2.Data.locked }
        Check "Sperre ist für den Client sichtbar" $locked

        $lockedLogin = Invoke-Api POST "/api/auth/login" @{ name = $TestAccount; password = $testPw } ""
        Check "Gesperrtes Konto kann sich nicht anmelden (403)" ($lockedLogin.Status -eq 403) ("HTTP " + $lockedLogin.Status)

        $unlock = Invoke-Api POST "/api/admin/lock" @{ name = $TestAccount; locked = $false } $token
        Check "Konto entsperren" ($unlock.Status -eq 200) ("HTTP " + $unlock.Status)

        $newPw = New-TestPassword
        $reset = Invoke-Api POST "/api/admin/password" @{ name = $TestAccount; password = $newPw } $token
        Check "Passwort zurücksetzen" ($reset.Status -eq 200) ("HTTP " + $reset.Status)
        $relogin = Invoke-Api POST "/api/auth/login" @{ name = $TestAccount; password = $newPw } ""
        Check "Anmeldung mit dem neuen Passwort" ($relogin.Status -eq 200) ("HTTP " + $relogin.Status)

        $selfPw = Invoke-Api POST "/api/admin/password/self" @{ old = "falsch-falsch"; new = "Egal123456" } $token
        Check "Eigenes Passwort mit falschem alten Passwort = 401" ($selfPw.Status -eq 401) ("HTTP " + $selfPw.Status)

        $del = Invoke-Api POST "/api/admin/delete" @{ name = $TestAccount } $token
        Check "Testkonto löschen" ($del.Status -eq 200) ("HTTP " + $del.Status)
        $gone = Invoke-Api POST "/api/auth/login" @{ name = $TestAccount; password = $newPw } ""
        Check "Gelöschtes Konto kann sich nicht anmelden (404)" ($gone.Status -eq 404) ("HTTP " + $gone.Status)

        $adminProtected = Invoke-Api POST "/api/admin/lock" @{ name = "MorreTv"; locked = $true } $token
        Check "MorreTv kann nicht gesperrt werden" ($adminProtected.Status -eq 400) ("HTTP " + $adminProtected.Status)
        $delAdmin = Invoke-Api POST "/api/admin/delete" @{ name = "MorreTv" } $token
        Check "MorreTv kann nicht gelöscht werden" ($delAdmin.Status -eq 400) ("HTTP " + $delAdmin.Status)

        # Ganz zuletzt: alle Tokens widerrufen – danach ist das eigene Token ungültig.
        $revoke = Invoke-Api POST "/api/admin/tokens/revoke" @{} $token
        Check "Alle Admin-Token widerrufen" ($revoke.Status -eq 200) ("HTTP " + $revoke.Status)
        $after = Invoke-Api GET "/api/admin/me" $null $token
        Check "Widerrufenes Token ergibt 401" ($after.Status -eq 401) ("HTTP " + $after.Status)
    }
    Write-Host ""
    Write-Host "Hinweis: Nach dem Widerruf ist eine neue Anmeldung als MorreTv nötig." -ForegroundColor Yellow
}

# -- Ergebnis ---------------------------------------------------------------
Write-Host ""
if ($script:Failures -eq 0) {
    Write-Host ("ALLES GRÜN (" + $script:Checks + " Prüfungen)") -ForegroundColor Green
    exit 0
}
Write-Host ($script:Failures.ToString() + " von " + $script:Checks + " Prüfungen fehlgeschlagen.") -ForegroundColor Red
exit 1
