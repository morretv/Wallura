// Wallura – Konten, Bibliothek und Datei-Ablage
//
// Jeder PC meldet seine Konten hier an. Zusätzlich gibt es echte Wallura-Konten:
// Registrierung/Anmeldung, damit Bibliothek und Wallpaper auf jedem PC verfügbar
// sind. Nur der Administrator (nach einmaliger Freischaltung) darf die Geräteliste
// abrufen.
const JSON_HEADERS = {
  "Content-Type": "application/json; charset=utf-8",
  "Cache-Control": "no-store",
};

const NAME_RE = /^[A-Za-z0-9._-]{2,32}$/;
const PASSWORD_MIN = 6;
// Cloudflare WebCrypto erlaubt höchstens 100000 PBKDF2-Runden.
const PBKDF2_ROUNDS = 100_000;
const SESSION_DAYS = 180;
const MAX_ITEMS = 2000;
const MAX_LIBRARY_BYTES = 512 * 1024;
const MAX_FILE = 90 * 1024 * 1024;
const MAX_USER_BYTES = 400 * 1024 * 1024;

function json(data, status = 200) {
  return new Response(JSON.stringify(data), { status, headers: JSON_HEADERS });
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

async function sha256(text) {
  const buf = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
  return toHex(buf);
}

async function hashPassword(password) {
  const salt = crypto.getRandomValues(new Uint8Array(16));
  const key = await crypto.subtle.importKey("raw", new TextEncoder().encode(password), "PBKDF2", false, [
    "deriveBits",
  ]);
  const bits = await crypto.subtle.deriveBits(
    { name: "PBKDF2", salt, iterations: PBKDF2_ROUNDS, hash: "SHA-256" },
    key,
    256
  );
  return `pbkdf2$${PBKDF2_ROUNDS}$${toHex(salt)}$${toHex(bits)}`;
}

async function verifyPassword(password, stored) {
  try {
    const [algo, rounds, saltHex, digestHex] = String(stored).split("$");
    if (algo !== "pbkdf2") return false;
    const key = await crypto.subtle.importKey("raw", new TextEncoder().encode(password), "PBKDF2", false, [
      "deriveBits",
    ]);
    const bits = await crypto.subtle.deriveBits(
      { name: "PBKDF2", salt: fromHex(saltHex), iterations: Number(rounds), hash: "SHA-256" },
      key,
      256
    );
    const got = toHex(bits);
    if (got.length !== digestHex.length) return false;
    let diff = 0;
    for (let i = 0; i < got.length; i++) diff |= got.charCodeAt(i) ^ digestHex.charCodeAt(i);
    return diff === 0;
  } catch {
    return false;
  }
}

function nowSeconds() {
  return Math.floor(Date.now() / 1000);
}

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
  ]);
}

async function ownerHash(env) {
  const row = await env.DB.prepare("SELECT v FROM meta WHERE k = 'owner'").first();
  return row ? row.v : null;
}

function bearer(request) {
  const header = request.headers.get("Authorization") || "";
  return header.startsWith("Bearer ") ? header.slice(7).trim() : "";
}

async function isOwner(env, request) {
  const token = bearer(request);
  if (!token) return false;
  const owner = await ownerHash(env);
  if (!owner) return false;
  return (await sha256(token)) === owner;
}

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
            u.id, u.name, u.role, u.premium
     FROM sessions s JOIN users u ON u.id = s.user_id
     WHERE s.token = ?1`
  )
    .bind(hash)
    .first();
  if (!row) return null;
  const now = nowSeconds();
  if (now - Number(row.session_created) > SESSION_DAYS * 86400) {
    await env.DB.prepare("DELETE FROM sessions WHERE token = ?1").bind(hash).run();
    return null;
  }
  if (now - Number(row.session_seen) > 3600) {
    await env.DB.prepare("UPDATE sessions SET last_seen = ?1 WHERE token = ?2").bind(now, hash).run();
  }
  return {
    id: row.id,
    name: row.name,
    role: row.role,
    premium: !!row.premium,
    tokenHash: hash,
  };
}

function publicUser(user) {
  return { name: user.name, role: user.role, premium: !!user.premium };
}

async function register(env, request) {
  const body = await readJson(request);
  const name = clean(body.name, 32);
  const password = typeof body.password === "string" ? body.password : "";
  if (!NAME_RE.test(name)) return json({ error: "invalid_name" }, 400);
  if (password.length < PASSWORD_MIN || password.length > 128) return json({ error: "weak_password" }, 400);
  const exists = await env.DB.prepare("SELECT id FROM users WHERE name = ?1").bind(name).first();
  if (exists) return json({ error: "name_taken" }, 409);
  const pw = await hashPassword(password);
  const role = name.toLowerCase() === "admin" ? "admin" : "user";
  try {
    await env.DB.prepare("INSERT INTO users (name, pw, role, premium, created) VALUES (?1, ?2, ?3, 0, ?4)")
      .bind(name, pw, role, nowSeconds())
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
  const row = await env.DB.prepare("SELECT id, name, pw, role, premium FROM users WHERE name = ?1")
    .bind(name)
    .first();
  // Getrennt melden: so kann die App „Konto gibt es noch nicht“ von „Passwort falsch“
  // unterscheiden und beim Registrieren helfen (Spalte ist COLLATE NOCASE).
  if (!row) return json({ error: "unknown_name" }, 404);
  if (!(await verifyPassword(password, row.pw))) {
    return json({ error: "bad_credentials" }, 401);
  }
  const token = await createSession(env, row.id);
  return json({ ok: true, token, user: publicUser(row) });
}

async function logout(env, request, user) {
  await env.DB.prepare("DELETE FROM sessions WHERE token = ?1").bind(user.tokenHash).run();
  return json({ ok: true });
}

async function changePassword(env, request, user) {
  const body = await readJson(request);
  const oldPw = typeof body.old === "string" ? body.old : "";
  const newPw = typeof body.new === "string" ? body.new : "";
  if (newPw.length < PASSWORD_MIN || newPw.length > 128) return json({ error: "weak_password" }, 400);
  const row = await env.DB.prepare("SELECT pw FROM users WHERE id = ?1").bind(user.id).first();
  if (!row || !(await verifyPassword(oldPw, row.pw))) return json({ error: "bad_credentials" }, 401);
  await env.DB.prepare("UPDATE users SET pw = ?1 WHERE id = ?2").bind(await hashPassword(newPw), user.id).run();
  // Alle anderen Sitzungen abmelden; die aktuelle bleibt gültig.
  await env.DB.prepare("DELETE FROM sessions WHERE user_id = ?1 AND token <> ?2")
    .bind(user.id, user.tokenHash)
    .run();
  return json({ ok: true });
}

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

async function reportAccount(env, request) {
  const body = await readJson(request);
  const name = clean(body.name, 32);
  if (!NAME_RE.test(name)) return json({ error: "invalid_name" }, 400);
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

async function claim(env, request) {
  const body = await readJson(request);
  const token = clean(body.token, 128);
  if (token.length < 32) return json({ error: "weak_token" }, 400);
  const hash = await sha256(token);
  const existing = await ownerHash(env);
  if (existing) {
    return existing === hash ? json({ ok: true }) : json({ error: "already_claimed" }, 409);
  }
  await env.DB.prepare("INSERT INTO meta (k, v) VALUES ('owner', ?1) ON CONFLICT(k) DO NOTHING")
    .bind(hash)
    .run();
  return json({ ok: true });
}

async function listAccounts(env, request) {
  if (!(await isOwner(env, request))) return json({ error: "unauthorized" }, 401);
  const { results } = await env.DB.prepare(
    `SELECT name, device, platform, version, created, last_seen
     FROM accounts ORDER BY last_seen DESC LIMIT 500`
  ).all();
  return json({ accounts: results || [] });
}

async function removeAccount(env, request) {
  if (!(await isOwner(env, request))) return json({ error: "unauthorized" }, 401);
  const body = await readJson(request);
  const name = clean(body.name, 32);
  const device = clean(body.device, 64);
  if (!name || !device) return json({ error: "invalid_entry" }, 400);
  await env.DB.prepare("DELETE FROM accounts WHERE name = ?1 AND device = ?2").bind(name, device).run();
  return json({ ok: true });
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    try {
      if (url.pathname === "/api/health") {
        return json({ ok: true, service: "wallura-accounts", storage: env.FILES ? "r2" : "none" });
      }
      await ensureSchema(env);

      // -- Geräteliste (bestehend)
      if (url.pathname === "/api/register" && request.method === "POST") {
        return await reportAccount(env, request);
      }
      if (url.pathname === "/api/claim" && request.method === "POST") {
        return await claim(env, request);
      }
      if (url.pathname === "/api/accounts" && request.method === "GET") {
        return await listAccounts(env, request);
      }
      if (url.pathname === "/api/accounts" && request.method === "DELETE") {
        return await removeAccount(env, request);
      }

      // -- Wallura-Konten
      if (url.pathname === "/api/auth/register" && request.method === "POST") {
        return await register(env, request);
      }
      if (url.pathname === "/api/auth/login" && request.method === "POST") {
        return await login(env, request);
      }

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
      return json({ error: "server_error" }, 500);
    }
  },
};
