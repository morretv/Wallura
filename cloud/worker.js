// Wallura – Konten, Bibliothek, Datei-Ablage und Administration
//
// Jeder PC meldet seine Konten hier an. Zusätzlich gibt es echte Wallura-Konten:
// Registrierung/Anmeldung, damit Bibliothek und Wallpaper auf jedem PC verfügbar
// sind. Administrator ist ausschließlich das Konto „MorreTv“; die Entscheidung
// trifft allein dieser Server (Passwort-Hash aus ADMIN_PASSWORD_HASH).
//
// Bewusst NICHT vorhanden: ein Endpunkt, der einem Konto die Adminrolle gibt.
// Der frühere Mechanismus „der erste Aufruf übernimmt die Übersicht“ (/api/claim)
// ist ersatzlos entfernt.
const JSON_HEADERS = {
  "Content-Type": "application/json; charset=utf-8",
  "Cache-Control": "no-store",
  "X-Content-Type-Options": "nosniff",
};

const NAME_RE = /^[A-Za-z0-9._-]{2,32}$/;
const PASSWORD_MIN = 6;
const PASSWORD_MAX = 128;
// Cloudflare Workers begrenzt PBKDF2 auf 100 000 Runden; mehr lehnt WebCrypto
// ab und jede Passwortprüfung würde still scheitern.
const PBKDF2_ROUNDS = 100_000;
const SESSION_DAYS = 180;
const MAX_ITEMS = 2000;
const MAX_LIBRARY_BYTES = 512 * 1024;
const MAX_FILE = 90 * 1024 * 1024;
const MAX_USER_BYTES = 400 * 1024 * 1024;

// -- Administration ---------------------------------------------------------
// Einziger Administrator. Der Name wird normalisiert verglichen, damit
// „morretv“, „Morre.Tv“ oder „MORRE_TV“ denselben Zugang meinen.
const ADMIN_NAME = "MorreTv";
const ADMIN_TOKEN_DAYS = 30;
const ADMIN_PASSWORD_MIN = 8;
// Reserviert: dürfen von niemandem registriert werden (normalisiert geprüft).
const RESERVED_NAMES = ["morretv", "admin", "administrator", "root", "system", "wallura", "support"];
// Anmeldebremse: pro IP, pro Kontoname und global.
const LOGIN_MAX_FAILS = 5;
const LOGIN_WINDOW = 15 * 60;
const LOGIN_BLOCK = 15 * 60;
const LOGIN_GLOBAL_FAILS = 30;

function json(data, status = 200, extra = {}) {
  return new Response(JSON.stringify(data), { status, headers: { ...JSON_HEADERS, ...extra } });
}

function clean(value, max) {
  return typeof value === "string" ? value.trim().slice(0, max) : "";
}

async function readJson(request) {
  try {
    const data = await request.json();
    return data && typeof data === "object" ? data : {};
  } catch {
    return {};
  }
}

function toHex(bytes) {
  return [...new Uint8Array(bytes)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

function fromHex(hex) {
  const out = new Uint8Array(hex.length / 2);
  for (let i = 0; i < out.length; i++) out[i] = parseInt(hex.slice(i * 2, i * 2 + 2), 16);
  return out;
}

function randomToken() {
  return toHex(crypto.getRandomValues(new Uint8Array(32)));
}

function nowSeconds() {
  return Math.floor(Date.now() / 1000);
}

async function sha256(text) {
  const buf = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
  return toHex(buf);
}

// -- Namen -----------------------------------------------------------------
// Normalisierung: Unicode (NFKC), Kleinschreibung, Leerzeichen, Punkte,
// Unterstriche und Bindestriche entfernt. „Morre.Tv“ -> „morretv“.
function normalizeName(value) {
  return String(value == null ? "" : value)
    .normalize("NFKC")
    .toLowerCase()
    .replace(/[\s._-]+/g, "")
    .slice(0, 64);
}

function isReservedName(value) {
  return RESERVED_NAMES.includes(normalizeName(value));
}

function isAdminName(value) {
  return normalizeName(value) === normalizeName(ADMIN_NAME);
}

// Rolle eines Kontos: `MorreTv` ist immer Administrator, sonst entscheidet die
// Spalte `flags.role`. Unbekannte Werte gelten als normaler Nutzer.
function roleFor(name, stored) {
  return isAdminName(name) || stored === "admin" ? "admin" : "user";
}

// -- Passwörter (PBKDF2-HMAC-SHA256) ---------------------------------------
// Argon2id gibt es in Workers nicht ohne zusätzliche WASM-Abhängigkeit; deshalb
// PBKDF2 über die eingebaute WebCrypto-Implementierung. Die Rundenzahl steht im
// Hash, damit sie später erhöht werden kann, ohne alte Hashes zu zerstören.
async function hashPassword(password, rounds = PBKDF2_ROUNDS) {
  const salt = crypto.getRandomValues(new Uint8Array(16));
  const key = await crypto.subtle.importKey("raw", new TextEncoder().encode(password), "PBKDF2", false, [
    "deriveBits",
  ]);
  const bits = await crypto.subtle.deriveBits(
    { name: "PBKDF2", salt, iterations: rounds, hash: "SHA-256" },
    key,
    256
  );
  return `pbkdf2-sha256$${rounds}$${toHex(salt)}$${toHex(bits)}`;
}

// Konstante Zeit über die gesamte Länge (kein early return).
function safeEqualHex(a, b) {
  const left = String(a || "");
  const right = String(b || "");
  let diff = left.length ^ right.length;
  const len = Math.max(left.length, right.length);
  for (let i = 0; i < len; i++) {
    diff |= (left.charCodeAt(i) || 0) ^ (right.charCodeAt(i) || 0);
  }
  return diff === 0;
}

async function deriveHex(password, saltHex, rounds) {
  const key = await crypto.subtle.importKey("raw", new TextEncoder().encode(password), "PBKDF2", false, [
    "deriveBits",
  ]);
  const bits = await crypto.subtle.deriveBits(
    { name: "PBKDF2", salt: fromHex(saltHex), iterations: Number(rounds), hash: "SHA-256" },
    key,
    256
  );
  return toHex(bits);
}

// Unterstützt das neue Format `pbkdf2-sha256$…` und das alte `pbkdf2$…`,
// damit bestehende Konten sich weiter anmelden können.
async function verifyPassword(password, stored) {
  if (typeof password !== "string" || !password) return false;
  try {
    const parts = String(stored || "").split("$");
    if (parts.length !== 4) return false;
    if (parts[0] !== "pbkdf2-sha256" && parts[0] !== "pbkdf2") return false;
    const rounds = Number(parts[1]);
    if (!Number.isFinite(rounds) || rounds < 1000 || rounds > 5_000_000) return false;
    if (!/^[a-f0-9]{16,128}$/i.test(parts[2]) || !/^[a-f0-9]{64}$/i.test(parts[3])) return false;
    const got = await deriveHex(password, parts[2], rounds);
    return safeEqualHex(got, parts[3].toLowerCase());
  } catch {
    return false;
  }
}

// -- Datenbank -------------------------------------------------------------
async function ensureSchema(env) {
  await env.DB.batch([
    env.DB.prepare(`CREATE TABLE IF NOT EXISTS accounts (
      name TEXT NOT NULL COLLATE NOCASE,
      device TEXT NOT NULL,
      platform TEXT NOT NULL DEFAULT '',
      version TEXT NOT NULL DEFAULT '',
      created INTEGER NOT NULL,
      last_seen INTEGER NOT NULL,
      PRIMARY KEY (name, device)
    )`),
    env.DB.prepare("CREATE TABLE IF NOT EXISTS meta (k TEXT PRIMARY KEY, v TEXT NOT NULL)"),
    env.DB.prepare(`CREATE TABLE IF NOT EXISTS users (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      name TEXT NOT NULL COLLATE NOCASE UNIQUE,
      pw TEXT NOT NULL,
      role TEXT NOT NULL DEFAULT 'user',
      premium INTEGER NOT NULL DEFAULT 0,
      created INTEGER NOT NULL
    )`),
    env.DB.prepare(`CREATE TABLE IF NOT EXISTS sessions (
      token TEXT PRIMARY KEY,
      user_id INTEGER NOT NULL,
      created INTEGER NOT NULL,
      last_seen INTEGER NOT NULL
    )`),
    env.DB.prepare(`CREATE TABLE IF NOT EXISTS libraries (
      user_id INTEGER PRIMARY KEY,
      data TEXT NOT NULL,
      updated INTEGER NOT NULL
    )`),
    env.DB.prepare(`CREATE TABLE IF NOT EXISTS files (
      id TEXT PRIMARY KEY,
      user_id INTEGER NOT NULL,
      name TEXT NOT NULL,
      size INTEGER NOT NULL,
      created INTEGER NOT NULL
    )`),
    // Admin-Token: nur der SHA-256 des Tokens liegt in der Datenbank.
    env.DB.prepare(`CREATE TABLE IF NOT EXISTS admin_tokens (
      token TEXT PRIMARY KEY,
      created INTEGER NOT NULL,
      last_seen INTEGER NOT NULL,
      expires INTEGER NOT NULL,
      revoked INTEGER NOT NULL DEFAULT 0
    )`),
    // Anmeldebremse; Schlüssel sind gehashte IPs bzw. Kontonamen.
    env.DB.prepare(`CREATE TABLE IF NOT EXISTS throttle (
      k TEXT PRIMARY KEY,
      fails INTEGER NOT NULL DEFAULT 0,
      first INTEGER NOT NULL,
      blocked INTEGER NOT NULL DEFAULT 0
    )`),
    // Premium/Sperre für jeden Namen – auch für Konten, die es nur als
    // Gerätemeldung gibt (die PC-App legt nicht zwingend ein Server-Konto an).
    env.DB.prepare(`CREATE TABLE IF NOT EXISTS flags (
      name TEXT PRIMARY KEY COLLATE NOCASE,
      premium INTEGER NOT NULL DEFAULT 0,
      locked INTEGER NOT NULL DEFAULT 0,
      updated INTEGER NOT NULL
    )`),
  ]);
  // Spalten für die Verwaltung nachrüsten (idempotent, alte Daten bleiben).
  await addColumn(env, "users", "locked", "INTEGER NOT NULL DEFAULT 0");
  await addColumn(env, "users", "last_seen", "INTEGER NOT NULL DEFAULT 0");
  // Rolle je Name: „user“ oder „admin“. Bestehende Zeilen bleiben Nutzer.
  await addColumn(env, "flags", "role", "TEXT NOT NULL DEFAULT 'user'");
  // Bestehende Premium-/Sperrwerte aus der Kontotabelle übernehmen.
  await env.DB.prepare(
    `INSERT INTO flags (name, premium, locked, updated)
     SELECT name, premium, locked, ?1 FROM users WHERE premium <> 0 OR locked <> 0
     ON CONFLICT(name) DO NOTHING`
  )
    .bind(nowSeconds())
    .run();
  // Rollen liegen in `flags.role`. Sie werden nicht mehr bei jedem Aufruf
  // zurückgesetzt, damit „Premium oder Admin vergeben“ ein Deploy überlebt.
  // `MorreTv` bleibt unabhängig davon immer Administrator (siehe roleFor).
  // Der alte „Besitzer“-Token aus /api/claim wird nicht mehr benutzt.
  await env.DB.prepare("DELETE FROM meta WHERE k = 'owner'").run();
}

async function addColumn(env, table, column, ddl) {
  try {
    await env.DB.prepare(`ALTER TABLE ${table} ADD COLUMN ${column} ${ddl}`).run();
  } catch {
    // Spalte existiert schon – in Ordnung.
  }
}

function bearer(request) {
  const header = request.headers.get("Authorization") || "";
  return header.startsWith("Bearer ") ? header.slice(7).trim() : "";
}

async function adminStoredHash(env) {
  const row = await env.DB.prepare("SELECT v FROM meta WHERE k = 'admin_pw'").first();
  if (row && row.v) return row.v;
  return typeof env.ADMIN_PASSWORD_HASH === "string" ? env.ADMIN_PASSWORD_HASH.trim() : "";
}

async function adminAuth(env, request) {
  const token = bearer(request);
  if (!token || token.length < 32 || token.length > 256) return null;
  const hash = await sha256(token);
  const row = await env.DB.prepare(
    "SELECT token, last_seen, expires, revoked FROM admin_tokens WHERE token = ?1"
  )
    .bind(hash)
    .first();
  if (!row) return null;
  const now = nowSeconds();
  if (Number(row.revoked) !== 0 || Number(row.expires) <= now) {
    await env.DB.prepare("DELETE FROM admin_tokens WHERE token = ?1").bind(hash).run();
    return null;
  }
  if (now - Number(row.last_seen) > 3600) {
    await env.DB.prepare("UPDATE admin_tokens SET last_seen = ?1 WHERE token = ?2").bind(now, hash).run();
  }
  return { tokenHash: hash, name: ADMIN_NAME, role: "admin" };
}

// -- Anmeldebremse ---------------------------------------------------------
function clientIp(request) {
  const direct = request.headers.get("CF-Connecting-IP");
  if (direct) return direct.trim();
  const forwarded = request.headers.get("X-Forwarded-For");
  if (forwarded) return forwarded.split(",")[0].trim();
  return "unknown";
}

async function throttleBlocked(env, keys) {
  let wait = 0;
  const now = nowSeconds();
  for (const key of keys) {
    const row = await env.DB.prepare("SELECT blocked FROM throttle WHERE k = ?1").bind(key).first();
    if (row && Number(row.blocked) > now) wait = Math.max(wait, Number(row.blocked) - now);
  }
  return wait;
}

async function noteFailure(env, keys, maxFails = LOGIN_MAX_FAILS) {
  const now = nowSeconds();
  for (const key of keys) {
    const row = await env.DB.prepare("SELECT fails, first FROM throttle WHERE k = ?1").bind(key).first();
    if (!row || now - Number(row.first) > LOGIN_WINDOW) {
      await env.DB.prepare(
        `INSERT INTO throttle (k, fails, first, blocked) VALUES (?1, 1, ?2, 0)
         ON CONFLICT(k) DO UPDATE SET fails = 1, first = ?2, blocked = 0`
      )
        .bind(key, now)
        .run();
    } else {
      const fails = Number(row.fails) + 1;
      const blocked = fails > maxFails ? now + LOGIN_BLOCK : 0;
      await env.DB.prepare("UPDATE throttle SET fails = ?1, blocked = ?2 WHERE k = ?3")
        .bind(fails, blocked, key)
        .run();
    }
  }
}

async function clearThrottle(env, keys) {
  for (const key of keys) {
    try {
      await env.DB.prepare("DELETE FROM throttle WHERE k = ?1").bind(key).run();
    } catch {
      // Nicht kritisch.
    }
  }
}

// -- Sitzungen der Wallura-Konten ------------------------------------------
async function createSession(env, userId) {
  const token = randomToken();
  const now = nowSeconds();
  await env.DB.prepare("INSERT INTO sessions (token, user_id, created, last_seen) VALUES (?1, ?2, ?3, ?3)")
    .bind(await sha256(token), userId, now)
    .run();
  return token;
}

async function sessionUser(env, request) {
  const token = bearer(request);
  if (!token) return null;
  const hash = await sha256(token);
  const row = await env.DB.prepare(
    `SELECT s.created AS session_created, s.last_seen AS session_seen,
            u.id, u.name, u.role, u.premium, u.locked
     FROM sessions s JOIN users u ON u.id = s.user_id
     WHERE s.token = ?1`
  )
    .bind(hash)
    .first();
  if (!row) return null;
  const now = nowSeconds();
  if (now - Number(row.session_created) > SESSION_DAYS * 86400 || Number(row.locked) !== 0) {
    await env.DB.prepare("DELETE FROM sessions WHERE token = ?1").bind(hash).run();
    return null;
  }
  if (now - Number(row.session_seen) > 3600) {
    await env.DB.prepare("UPDATE sessions SET last_seen = ?1 WHERE token = ?2").bind(now, hash).run();
  }
  return {
    id: row.id,
    name: row.name,
    role: "user", // Adminrechte kommen nie aus der Kontotabelle.
    premium: !!row.premium,
    tokenHash: hash,
  };
}

function publicUser(user) {
  return { name: user.name, role: user.role, premium: !!user.premium };
}

// -- Wallura-Konten --------------------------------------------------------
async function register(env, request) {
  const body = await readJson(request);
  const name = clean(body.name, 32);
  const password = typeof body.password === "string" ? body.password : "";
  if (!NAME_RE.test(name)) return json({ error: "invalid_name" }, 400);
  if (isReservedName(name)) return json({ error: "reserved_name" }, 403);
  if (password.length < PASSWORD_MIN || password.length > PASSWORD_MAX) {
    return json({ error: "weak_password" }, 400);
  }
  const exists = await env.DB.prepare("SELECT id FROM users WHERE name = ?1").bind(name).first();
  if (exists) return json({ error: "name_taken" }, 409);
  const pw = await hashPassword(password);
  try {
    // Nie „admin“ o. Ä. – jedes registrierte Konto ist ein normales Konto.
    await env.DB.prepare("INSERT INTO users (name, pw, role, premium, created) VALUES (?1, ?2, 'user', 0, ?3)")
      .bind(name, pw, nowSeconds())
      .run();
  } catch {
    return json({ error: "name_taken" }, 409);
  }
  const user = await env.DB.prepare("SELECT id, name, role, premium FROM users WHERE name = ?1")
    .bind(name)
    .first();
  const token = await createSession(env, user.id);
  return json({ ok: true, token, user: publicUser(user) });
}

async function login(env, request) {
  const body = await readJson(request);
  const name = clean(body.name, 32);
  const password = typeof body.password === "string" ? body.password : "";
  const row = await env.DB.prepare("SELECT id, name, pw, role, premium, locked FROM users WHERE name = ?1")
    .bind(name)
    .first();
  // Getrennt melden: so kann die App „Konto gibt es noch nicht“ von „Passwort falsch“
  // unterscheiden und beim Registrieren helfen (Spalte ist COLLATE NOCASE).
  if (!row) return json({ error: "unknown_name" }, 404);
  if (!(await verifyPassword(password, row.pw))) return json({ error: "bad_credentials" }, 401);
  if (Number(row.locked) !== 0) return json({ error: "account_locked" }, 403);
  await env.DB.prepare("UPDATE users SET last_seen = ?1 WHERE id = ?2").bind(nowSeconds(), row.id).run();
  const token = await createSession(env, row.id);
  return json({ ok: true, token, user: publicUser({ ...row, role: "user" }) });
}

async function logout(env, request, user) {
  await env.DB.prepare("DELETE FROM sessions WHERE token = ?1").bind(user.tokenHash).run();
  return json({ ok: true });
}

async function changePassword(env, request, user) {
  const body = await readJson(request);
  const oldPw = typeof body.old === "string" ? body.old : "";
  const newPw = typeof body.new === "string" ? body.new : "";
  if (newPw.length < PASSWORD_MIN || newPw.length > PASSWORD_MAX) {
    return json({ error: "weak_password" }, 400);
  }
  const row = await env.DB.prepare("SELECT pw FROM users WHERE id = ?1").bind(user.id).first();
  if (!row || !(await verifyPassword(oldPw, row.pw))) return json({ error: "bad_credentials" }, 401);
  await env.DB.prepare("UPDATE users SET pw = ?1 WHERE id = ?2").bind(await hashPassword(newPw), user.id).run();
  // Alle anderen Sitzungen abmelden; die aktuelle bleibt gültig.
  await env.DB.prepare("DELETE FROM sessions WHERE user_id = ?1 AND token <> ?2")
    .bind(user.id, user.tokenHash)
    .run();
  return json({ ok: true });
}

// -- Bibliothek ------------------------------------------------------------
function sanitizeItem(raw) {
  if (!raw || typeof raw !== "object") return null;
  const id = clean(raw.id, 40);
  if (!id) return null;
  const kind = ["local", "web", "youtube"].includes(raw.kind) ? raw.kind : "local";
  const item = {
    id,
    title: clean(raw.title, 200) || "Wallpaper",
    src: clean(raw.src, 1024),
    kind,
    added: Number(raw.added) || 0,
    plays: Math.max(0, Math.min(1_000_000, Number(raw.plays) || 0)),
    fav: !!raw.fav,
    device: clean(raw.device, 64),
  };
  const file = raw.file && typeof raw.file === "object" ? raw.file : null;
  if (file && /^[a-f0-9]{8,64}$/.test(String(file.id))) {
    item.file = {
      id: String(file.id),
      name: clean(file.name, 120) || "video.mp4",
      size: Math.max(0, Number(file.size) || 0),
    };
  }
  if (raw.remote_only) item.remote_only = true;
  return item;
}

async function getLibrary(env, user) {
  const row = await env.DB.prepare("SELECT data, updated FROM libraries WHERE user_id = ?1").bind(user.id).first();
  if (!row) return json({ items: [], updated: 0 });
  let items = [];
  try {
    items = JSON.parse(row.data).items || [];
  } catch {
    items = [];
  }
  return json({ items, updated: row.updated });
}

async function putLibrary(env, request, user) {
  const body = await readJson(request);
  const raw = Array.isArray(body.items) ? body.items.slice(0, MAX_ITEMS) : [];
  const items = raw.map(sanitizeItem).filter(Boolean);
  const data = JSON.stringify({ items });
  if (data.length > MAX_LIBRARY_BYTES) return json({ error: "library_too_large" }, 413);
  const now = nowSeconds();
  await env.DB.prepare(
    `INSERT INTO libraries (user_id, data, updated) VALUES (?1, ?2, ?3)
     ON CONFLICT(user_id) DO UPDATE SET data = excluded.data, updated = excluded.updated`
  )
    .bind(user.id, data, now)
    .run();
  return json({ ok: true, updated: now, count: items.length });
}

// -- Datei-Ablage (R2) -----------------------------------------------------
async function uploadFile(env, request, user, fileId) {
  if (!env.FILES) return json({ error: "storage_unavailable" }, 503);
  if (!/^[a-f0-9]{8,64}$/.test(fileId)) return json({ error: "invalid_id" }, 400);
  const length = Number(request.headers.get("Content-Length") || 0);
  if (!length || length > MAX_FILE) return json({ error: "file_too_large" }, 413);
  const name = clean(decodeURIComponent(request.headers.get("X-File-Name") || ""), 120) || "video.mp4";
  const used = await env.DB.prepare("SELECT COALESCE(SUM(size), 0) AS total FROM files WHERE user_id = ?1")
    .bind(user.id)
    .first();
  if ((Number(used && used.total) || 0) + length > MAX_USER_BYTES) return json({ error: "quota" }, 413);
  const key = `${user.id}/${fileId}`;
  await env.FILES.put(key, request.body, { httpMetadata: { contentType: "video/mp4" } });
  const now = nowSeconds();
  await env.DB.prepare(
    `INSERT INTO files (id, user_id, name, size, created) VALUES (?1, ?2, ?3, ?4, ?5)
     ON CONFLICT(id) DO UPDATE SET name = excluded.name, size = excluded.size`
  )
    .bind(fileId, user.id, name, length, now)
    .run();
  return json({ ok: true, id: fileId, size: length });
}

async function downloadFile(env, request, user, fileId) {
  if (!env.FILES) return json({ error: "storage_unavailable" }, 503);
  const row = await env.DB.prepare("SELECT name, size FROM files WHERE id = ?1 AND user_id = ?2")
    .bind(fileId, user.id)
    .first();
  if (!row) return json({ error: "not_found" }, 404);
  const range = request.headers.get("Range");
  const object = await env.FILES.get(`${user.id}/${fileId}`, range ? { range: request.headers } : undefined);
  if (!object) return json({ error: "not_found" }, 404);
  const headers = new Headers();
  object.writeHttpMetadata(headers);
  headers.set("etag", object.httpEtag);
  headers.set("Content-Type", "video/mp4");
  headers.set("Accept-Ranges", "bytes");
  headers.set("Content-Disposition", `attachment; filename*=UTF-8''${encodeURIComponent(row.name)}`);
  const condition = request.headers.get("If-None-Match");
  if (condition && condition === object.httpEtag) return new Response(null, { status: 304, headers });
  return new Response(object.body, { headers });
}

async function deleteFile(env, request, user, fileId) {
  if (!env.FILES) return json({ error: "storage_unavailable" }, 503);
  const row = await env.DB.prepare("SELECT id FROM files WHERE id = ?1 AND user_id = ?2")
    .bind(fileId, user.id)
    .first();
  if (!row) return json({ error: "not_found" }, 404);
  await env.FILES.delete(`${user.id}/${fileId}`);
  await env.DB.prepare("DELETE FROM files WHERE id = ?1 AND user_id = ?2").bind(fileId, user.id).run();
  return json({ ok: true });
}

// -- Geräteliste -----------------------------------------------------------
async function reportAccount(env, request) {
  const body = await readJson(request);
  const name = clean(body.name, 32);
  if (!NAME_RE.test(name)) return json({ error: "invalid_name" }, 400);
  if (isReservedName(name) && !isAdminName(name)) return json({ error: "reserved_name" }, 403);
  const device = clean(body.device, 64) || "PC";
  const platform = clean(body.platform, 16) || "PC";
  const version = clean(body.version, 16);
  const now = nowSeconds();
  await env.DB.prepare(
    `INSERT INTO accounts (name, device, platform, version, created, last_seen)
     VALUES (?1, ?2, ?3, ?4, ?5, ?5)
     ON CONFLICT(name, device) DO UPDATE SET
       platform = excluded.platform,
       version = excluded.version,
       last_seen = excluded.last_seen`
  )
    .bind(name, device, platform, version, now)
    .run();
  return json({ ok: true });
}

async function listDevices(env) {
  const { results } = await env.DB.prepare(
    `SELECT a.name, a.device, a.platform, a.version, a.created, a.last_seen,
            COALESCE(f.premium, 0) AS premium, COALESCE(f.locked, 0) AS locked,
            COALESCE(f.role, 'user') AS role
     FROM accounts a LEFT JOIN flags f ON f.name = a.name
     ORDER BY a.last_seen DESC LIMIT 500`
  ).all();
  const seen = new Set();
  const accounts = (results || []).map((row) => {
    seen.add(normalizeName(row.name));
    const role = roleFor(row.name, row.role);
    return {
      name: row.name,
      device: row.device,
      platform: row.platform,
      version: row.version,
      created: Number(row.created) || 0,
      last_seen: Number(row.last_seen) || 0,
      premium: role === "admin" || Number(row.premium) !== 0,
      locked: Number(row.locked) !== 0,
      role,
    };
  });
  // Jedes Wallura-Konto zeigen – auch eines ohne gemeldetes Gerät.
  const { results: users } = await env.DB.prepare(
    `SELECT u.name, u.created,
            COALESCE(f.premium, u.premium) AS premium, COALESCE(f.locked, u.locked) AS locked,
            COALESCE(f.role, 'user') AS role,
            COALESCE((SELECT MAX(a.last_seen) FROM accounts a WHERE a.name = u.name), 0) AS last_seen
     FROM users u LEFT JOIN flags f ON f.name = u.name
     ORDER BY u.created ASC LIMIT 1000`
  ).all();
  for (const row of users || []) {
    if (seen.has(normalizeName(row.name))) continue;
    const role = roleFor(row.name, row.role);
    accounts.push({
      name: row.name,
      device: "",
      platform: "",
      version: "",
      created: Number(row.created) || 0,
      last_seen: Number(row.last_seen) || 0,
      premium: role === "admin" || Number(row.premium) !== 0,
      locked: Number(row.locked) !== 0,
      role,
    });
  }
  accounts.sort((a, b) => b.last_seen - a.last_seen);
  return json({ accounts });
}

async function listUsers(env) {
  const { results } = await env.DB.prepare(
    `SELECT u.id, u.name, u.created,
            COALESCE(f.premium, u.premium) AS premium,
            COALESCE(f.locked, u.locked) AS locked,
            COALESCE(f.role, 'user') AS role,
            (SELECT MAX(a.last_seen) FROM accounts a WHERE a.name = u.name) AS last_seen,
            (SELECT COUNT(*) FROM accounts a WHERE a.name = u.name) AS devices
     FROM users u LEFT JOIN flags f ON f.name = u.name
     ORDER BY u.created ASC LIMIT 1000`
  ).all();
  const users = (results || []).map((row) => ({
    id: row.id,
    name: row.name,
    role: roleFor(row.name, row.role),
    premium: roleFor(row.name, row.role) === "admin" || Number(row.premium) !== 0,
    locked: Number(row.locked) !== 0,
    created: Number(row.created) || 0,
    last_seen: Number(row.last_seen) || 0,
    devices: Number(row.devices) || 0,
  }));
  return json({ users });
}

// -- Administration --------------------------------------------------------
async function adminLogin(env, request) {
  const body = await readJson(request);
  const name = clean(body.name, 32);
  const password = typeof body.password === "string" ? body.password : "";
  const ipHash = (await sha256(clientIp(request))).slice(0, 32);
  const accountKey = "admin:" + (normalizeName(name) || "?");
  const keys = ["ip:" + ipHash, accountKey, "admin:global"];
  // Aufräumen alter Einträge (klein und billig).
  try {
    await env.DB.prepare("DELETE FROM throttle WHERE first < ?1").bind(nowSeconds() - 86400).run();
  } catch {
    // Nicht kritisch.
  }
  const wait = await throttleBlocked(env, keys);
  if (wait > 0) {
    return json({ error: "too_many_attempts", retry_after: wait }, 429, { "Retry-After": String(wait) });
  }
  const stored = await adminStoredHash(env);
  if (!stored) {
    // Ohne ADMIN_PASSWORD_HASH ist keine Admin-Anmeldung möglich.
    return json({ error: "admin_not_configured" }, 503);
  }
  // Auch bei falschem Namen wird gerechnet (keine Zeitunterschiede).
  let passwordOk = await verifyPassword(password, stored);
  // Notfall-Quelle: Wurde das Passwort früher in der App geändert (Zeile
  // `meta.admin_pw`), gilt das Secret trotzdem, sobald es passt. Die alte Zeile
  // wird dabei entfernt – so setzt der Besitzer das Passwort über das Secret neu.
  if (!passwordOk && typeof env.ADMIN_PASSWORD_HASH === "string") {
    const secret = env.ADMIN_PASSWORD_HASH.trim();
    if (secret && secret !== stored && (await verifyPassword(password, secret))) {
      passwordOk = true;
      await env.DB.prepare("DELETE FROM meta WHERE k = 'admin_pw'").run();
    }
  }
  const ok = isAdminName(name) && passwordOk;
  if (!ok) {
    // IP und Kontoname: je 5 Fehlversuche; die globale Bremse zählt getrennt
    // (30 Fehlversuche in 15 Minuten über alle Namen und IPs).
    await noteFailure(env, ["ip:" + ipHash, accountKey]);
    await noteGlobalFailure(env);
    const nowWait = await throttleBlocked(env, keys);
    if (nowWait > 0) {
      return json({ error: "too_many_attempts", retry_after: nowWait }, 429, {
        "Retry-After": String(nowWait),
      });
    }
    return json({ error: "bad_credentials" }, 401);
  }
  await clearThrottle(env, keys);
  const token = randomToken();
  const hash = await sha256(token);
  const now = nowSeconds();
  const expires = now + ADMIN_TOKEN_DAYS * 86400;
  await env.DB.prepare(
    "INSERT INTO admin_tokens (token, created, last_seen, expires, revoked) VALUES (?1, ?2, ?2, ?3, 0)"
  )
    .bind(hash, now, expires)
    .run();
  return json({
    ok: true,
    token,
    expires,
    admin: { name: ADMIN_NAME, role: "admin" },
  });
}

// Die globale Bremse zählt jede fehlgeschlagene Anmeldung mit eigener Schwelle.
async function noteGlobalFailure(env) {
  const now = nowSeconds();
  const key = "admin:global";
  const row = await env.DB.prepare("SELECT fails, first, blocked FROM throttle WHERE k = ?1").bind(key).first();
  if (!row) {
    await env.DB.prepare(
      `INSERT INTO throttle (k, fails, first, blocked) VALUES (?1, 1, ?2, 0)
       ON CONFLICT(k) DO UPDATE SET fails = 1, first = ?2, blocked = 0`
    )
      .bind(key, now)
      .run();
    return;
  }
  const expired = now - Number(row.first) > LOGIN_WINDOW;
  const fails = expired ? 1 : Number(row.fails) + 1;
  const previousBlock = Number(row.blocked) || 0;
  const blocked = !expired && fails > LOGIN_GLOBAL_FAILS ? now + LOGIN_BLOCK : expired ? 0 : previousBlock;
  await env.DB.prepare("UPDATE throttle SET fails = ?1, blocked = ?2, first = ?3 WHERE k = ?4")
    .bind(fails, blocked, expired ? now : Number(row.first), key)
    .run();
}

async function adminLogout(env, admin) {
  await env.DB.prepare("DELETE FROM admin_tokens WHERE token = ?1").bind(admin.tokenHash).run();
  return json({ ok: true });
}

function requireName(body) {
  const name = clean(body.name, 32);
  if (!NAME_RE.test(name)) return "";
  return name;
}

async function adminSetPremium(env, request) {
  const body = await readJson(request);
  const name = requireName(body);
  if (!name) return json({ error: "invalid_name" }, 400);
  const known = await knownName(env, name);
  if (!known) return json({ error: "not_found" }, 404);
  const premium = body.premium === true || body.premium === 1 ? 1 : 0;
  await setFlag(env, name, "premium", premium);
  // Kontotabelle mitführen, damit alte Abfragen denselben Stand sehen.
  await env.DB.prepare("UPDATE users SET premium = ?1 WHERE name = ?2").bind(premium, name).run();
  return json({ ok: true, name, premium: !!premium });
}

// „Premium oder Admin vergeben“: Nur ein gültiges Admin-Token kommt hier an.
// `MorreTv` selbst ist geschützt und bleibt immer Administrator.
async function adminSetRole(env, request) {
  const body = await readJson(request);
  const name = requireName(body);
  if (!name) return json({ error: "invalid_name" }, 400);
  if (isAdminName(name)) return json({ error: "admin_protected" }, 400);
  const known = await knownName(env, name);
  if (!known) return json({ error: "not_found" }, 404);
  const role = body.role === "admin" || body.admin === true ? "admin" : "user";
  const now = nowSeconds();
  await env.DB.prepare(
    `INSERT INTO flags (name, premium, locked, role, updated) VALUES (?1, 0, 0, ?2, ?3)
     ON CONFLICT(name) DO UPDATE SET role = excluded.role, updated = excluded.updated`
  )
    .bind(name, role, now)
    .run();
  // Kontotabelle mitführen, damit alte Abfragen denselben Stand sehen.
  await env.DB.prepare("UPDATE users SET role = ?1 WHERE name = ?2").bind(role, name).run();
  return json({ ok: true, name, role });
}

async function adminSetLocked(env, request) {
  const body = await readJson(request);
  const name = requireName(body);
  if (!name) return json({ error: "invalid_name" }, 400);
  if (isAdminName(name)) return json({ error: "admin_protected" }, 400);
  const known = await knownName(env, name);
  if (!known) return json({ error: "not_found" }, 404);
  const locked = body.locked === true || body.locked === 1 ? 1 : 0;
  await setFlag(env, name, "locked", locked);
  await env.DB.prepare("UPDATE users SET locked = ?1 WHERE name = ?2").bind(locked, name).run();
  if (locked) {
    // Gesperrte Konten werden sofort abgemeldet.
    await env.DB.prepare("DELETE FROM sessions WHERE user_id IN (SELECT id FROM users WHERE name = ?1)")
      .bind(name)
      .run();
  }
  return json({ ok: true, name, locked: !!locked });
}

async function adminDeleteUser(env, request) {
  const body = await readJson(request);
  const name = requireName(body);
  if (!name) return json({ error: "invalid_name" }, 400);
  if (isAdminName(name)) return json({ error: "admin_protected" }, 400);
  const user = await env.DB.prepare("SELECT id FROM users WHERE name = ?1").bind(name).first();
  if (!user) return json({ error: "not_found" }, 404);
  const { results } = await env.DB.prepare("SELECT id FROM files WHERE user_id = ?1").bind(user.id).all();
  for (const file of results || []) {
    if (!env.FILES) break;
    try {
      await env.FILES.delete(`${user.id}/${file.id}`);
    } catch {
      // Datei kann fehlen; die Zeilen werden trotzdem entfernt.
    }
  }
  await env.DB.batch([
    env.DB.prepare("DELETE FROM files WHERE user_id = ?1").bind(user.id),
    env.DB.prepare("DELETE FROM libraries WHERE user_id = ?1").bind(user.id),
    env.DB.prepare("DELETE FROM sessions WHERE user_id = ?1").bind(user.id),
    env.DB.prepare("DELETE FROM users WHERE id = ?1").bind(user.id),
    env.DB.prepare("DELETE FROM accounts WHERE name = ?1").bind(name),
    env.DB.prepare("DELETE FROM flags WHERE name = ?1").bind(name),
  ]);
  return json({ ok: true, name });
}

async function adminResetPassword(env, request) {
  const body = await readJson(request);
  const name = requireName(body);
  const password = typeof body.password === "string" ? body.password : "";
  if (!name) return json({ error: "invalid_name" }, 400);
  if (password.length < PASSWORD_MIN || password.length > PASSWORD_MAX) {
    return json({ error: "weak_password" }, 400);
  }
  const user = await env.DB.prepare("SELECT id FROM users WHERE name = ?1").bind(name).first();
  if (!user) return json({ error: "not_found" }, 404);
  await env.DB.prepare("UPDATE users SET pw = ?1 WHERE id = ?2")
    .bind(await hashPassword(password), user.id)
    .run();
  await env.DB.prepare("DELETE FROM sessions WHERE user_id = ?1").bind(user.id).run();
  return json({ ok: true, name });
}

async function adminRemoveDevice(env, request) {
  const body = await readJson(request);
  const name = requireName(body);
  const device = clean(body.device, 64);
  if (!name || !device) return json({ error: "invalid_entry" }, 400);
  await env.DB.prepare("DELETE FROM accounts WHERE name = ?1 AND device = ?2").bind(name, device).run();
  return json({ ok: true });
}

async function adminRevokeTokens(env, request, admin) {
  const body = await readJson(request);
  await env.DB.prepare("UPDATE admin_tokens SET revoked = 1").run();
  let sessions = 0;
  if (body.sessions === true) {
    const res = await env.DB.prepare("DELETE FROM sessions").run();
    sessions = Number(res.meta && res.meta.changes) || 0;
  }
  return json({ ok: true, sessions_revoked: sessions, current_revoked: true });
}

async function adminChangePassword(env, request, admin) {
  const body = await readJson(request);
  const oldPw = typeof body.old === "string" ? body.old : "";
  const newPw = typeof body.new === "string" ? body.new : "";
  if (newPw.length < ADMIN_PASSWORD_MIN || newPw.length > PASSWORD_MAX) {
    return json({ error: "weak_password" }, 400);
  }
  const stored = await adminStoredHash(env);
  if (!stored || !(await verifyPassword(oldPw, stored))) {
    return json({ error: "bad_credentials" }, 401);
  }
  const hash = await hashPassword(newPw);
  await env.DB.prepare(
    `INSERT INTO meta (k, v) VALUES ('admin_pw', ?1)
     ON CONFLICT(k) DO UPDATE SET v = excluded.v`
  )
    .bind(hash)
    .run();
  // Alle anderen Admin-Token abmelden; das aktuelle bleibt gültig.
  await env.DB.prepare("UPDATE admin_tokens SET revoked = 1 WHERE token <> ?1")
    .bind(admin.tokenHash)
    .run();
  return json({ ok: true });
}

// Status für die Clients (Premium/Sperre). Kein Passwort, keine Kontodaten.
async function accountStatus(env, request) {
  const url = new URL(request.url);
  const name = clean(url.searchParams.get("name") || "", 32);
  if (!name || !NAME_RE.test(name)) return json({ error: "invalid_name" }, 400);
  const flag = await env.DB.prepare("SELECT premium, locked, role FROM flags WHERE name = ?1").bind(name).first();
  const row = flag ? null : await env.DB.prepare("SELECT premium, locked FROM users WHERE name = ?1")
    .bind(name)
    .first();
  const state = flag || row;
  const role = roleFor(name, flag ? flag.role : "");
  return json({
    name,
    role,
    // Ein Administrator hat alle Premium-Funktionen.
    premium: role === "admin" || (state ? Number(state.premium) !== 0 : false),
    locked: state ? Number(state.locked) !== 0 : false,
    updated: nowSeconds(),
  });
}

// Existiert der Name als Wallura-Konto oder als gemeldetes Gerät?
async function knownName(env, name) {
  const user = await env.DB.prepare("SELECT id FROM users WHERE name = ?1").bind(name).first();
  if (user) return true;
  const device = await env.DB.prepare("SELECT 1 AS ok FROM accounts WHERE name = ?1 LIMIT 1")
    .bind(name)
    .first();
  return !!device;
}

async function setFlag(env, name, column, value) {
  const now = nowSeconds();
  await env.DB.prepare(
    `INSERT INTO flags (name, premium, locked, updated) VALUES (?1, ?2, ?3, ?4)
     ON CONFLICT(name) DO UPDATE SET ${column} = excluded.${column}, updated = excluded.updated`
  )
    .bind(name, column === "premium" ? value : 0, column === "locked" ? value : 0, now)
    .run();
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    try {
      if (url.pathname === "/api/health") {
        return json({
          ok: true,
          service: "wallura-accounts",
          storage: env.FILES ? "r2" : "none",
        });
      }
      await ensureSchema(env);

      // -- Geräteliste (bestehend, weiterhin für alle Clients)
      if (url.pathname === "/api/register" && request.method === "POST") {
        return await reportAccount(env, request);
      }
      if (url.pathname === "/api/status" && request.method === "GET") {
        return await accountStatus(env, request);
      }

      // -- Wallura-Konten (bestehend)
      if (url.pathname === "/api/auth/register" && request.method === "POST") {
        return await register(env, request);
      }
      if (url.pathname === "/api/auth/login" && request.method === "POST") {
        return await login(env, request);
      }

      // -- Administration
      if (url.pathname === "/api/admin/login" && request.method === "POST") {
        return await adminLogin(env, request);
      }
      if (url.pathname.startsWith("/api/admin/")) {
        const admin = await adminAuth(env, request);
        // Ohne gültiges Token gibt es keine Auskunft – auch nicht, ob der Pfad existiert.
        if (!admin) return json({ error: "unauthorized" }, 401);
        if (url.pathname === "/api/admin/me" && request.method === "GET") {
          return json({ ok: true, admin: { name: admin.name, role: "admin" } });
        }
        if (url.pathname === "/api/admin/logout" && request.method === "POST") {
          return await adminLogout(env, admin);
        }
        if (url.pathname === "/api/admin/accounts" && request.method === "GET") {
          return await listDevices(env);
        }
        if (url.pathname === "/api/admin/users" && request.method === "GET") {
          return await listUsers(env);
        }
        if (url.pathname === "/api/admin/premium" && request.method === "POST") {
          return await adminSetPremium(env, request);
        }
        if (url.pathname === "/api/admin/role" && request.method === "POST") {
          return await adminSetRole(env, request);
        }
        if (url.pathname === "/api/admin/lock" && request.method === "POST") {
          return await adminSetLocked(env, request);
        }
        if (url.pathname === "/api/admin/delete" && request.method === "POST") {
          return await adminDeleteUser(env, request);
        }
        if (url.pathname === "/api/admin/password" && request.method === "POST") {
          return await adminResetPassword(env, request);
        }
        if (url.pathname === "/api/admin/devices/remove" && request.method === "POST") {
          return await adminRemoveDevice(env, request);
        }
        if (url.pathname === "/api/admin/tokens/revoke" && request.method === "POST") {
          return await adminRevokeTokens(env, request, admin);
        }
        if (url.pathname === "/api/admin/password/self" && request.method === "POST") {
          return await adminChangePassword(env, request, admin);
        }
        return json({ error: "not_found" }, 404);
      }

      // -- Alte Adminliste: nur noch mit gültigem Admin-Token (cloud_token gilt nicht mehr)
      if (url.pathname === "/api/accounts" && request.method === "GET") {
        const admin = await adminAuth(env, request);
        if (!admin) return json({ error: "unauthorized" }, 401);
        return await listDevices(env);
      }
      if (url.pathname === "/api/accounts" && request.method === "DELETE") {
        const admin = await adminAuth(env, request);
        if (!admin) return json({ error: "unauthorized" }, 401);
        return await adminRemoveDevice(env, request);
      }

      // -- Angemeldete Wallura-Konten
      const user = await sessionUser(env, request);
      if (url.pathname.startsWith("/api/auth/") || url.pathname.startsWith("/api/library") ||
          url.pathname.startsWith("/api/files/")) {
        if (!user) return json({ error: "unauthorized" }, 401);
      }

      if (url.pathname === "/api/auth/me" && request.method === "GET") {
        return json({ ok: true, user: publicUser(user) });
      }
      if (url.pathname === "/api/auth/logout" && request.method === "POST") {
        return await logout(env, request, user);
      }
      if (url.pathname === "/api/auth/password" && request.method === "POST") {
        return await changePassword(env, request, user);
      }
      if (url.pathname === "/api/library" && request.method === "GET") {
        return await getLibrary(env, user);
      }
      if (url.pathname === "/api/library" && request.method === "PUT") {
        return await putLibrary(env, request, user);
      }
      if (url.pathname.startsWith("/api/files/")) {
        const fileId = url.pathname.slice("/api/files/".length);
        if (request.method === "PUT") return await uploadFile(env, request, user, fileId);
        if (request.method === "GET") return await downloadFile(env, request, user, fileId);
        if (request.method === "DELETE") return await deleteFile(env, request, user, fileId);
      }

      return json({ error: "not_found" }, 404);
    } catch (err) {
      // Nur die technische Ursache protokollieren – niemals Anfrageinhalte,
      // Passwörter oder Token.
      console.error("wallura-worker:", err && (err.stack || err.message || String(err)));
      return json({ error: "server_error" }, 500);
    }
  },
};

// Für lokale Prüfungen (Node) exportiert; Cloudflare ignoriert benannte Exporte.
export { normalizeName, isReservedName, isAdminName, hashPassword, verifyPassword, safeEqualHex, sha256 };
