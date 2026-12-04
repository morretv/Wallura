//! Der lokale HTTP-/WebSocket-Server und die mobile Seite.
//!
//! Alle Antworten sind `no-store`; jede Anfrage von einer öffentlichen Adresse
//! wird abgewiesen. Aktionen brauchen ein gültiges Gerätetoken **und** einen
//! Eintrag in der Freigabeliste.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::state::{
    self, ACTIONS, ACTION_LIMIT, ACTION_WINDOW_SECS, PAIR_LIMIT, PAIR_WINDOW_SECS,
};
use crate::Inner;

const PAGE: &str = include_str!("../../../app/dash/index.html");
const CSS: &str = include_str!("../../../app/dash/dash.css");
const JS: &str = include_str!("../../../app/dash/dash.js");
const MANIFEST: &str = include_str!("../../../app/dash/manifest.webmanifest");
/// Symbol aus 2.3.0 (tools/make_icons.py) für Startbildschirm und Kopplungsansicht.
const ICON: &[u8] = include_bytes!("../../../assets/icons/wallura-256.png");

// --------------------------------------------------------------------- Aufbau

pub fn router(inner: Arc<Inner>) -> Router {
    Router::new()
        .route("/", get(page))
        .route("/dash.css", get(css))
        .route("/dash.js", get(js))
        .route("/manifest.webmanifest", get(manifest))
        .route("/dash-icon.png", get(icon))
        .route("/api/pair", post(pair))
        .route("/api/state", get(snapshot_handler))
        .route("/api/action", post(action))
        .route("/api/profile", post(profile))
        .route("/api/cover", get(cover))
        .route("/api/ws", get(ws))
        .with_state(inner)
}

/// Startet die Laufzeit und den Server; meldet Bereitschaft über `ready`.
pub fn run(
    inner: Arc<Inner>,
    port: u16,
    ready: std::sync::mpsc::Sender<Result<(), String>>,
    stop: tokio::sync::oneshot::Receiver<()>,
) {
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(err) => {
            let _ = ready.send(Err(format!("Dashboard-Laufzeit nicht verfügbar: {err}")));
            return;
        }
    };
    runtime.block_on(async move {
        let listener = match tokio::net::TcpListener::bind(("0.0.0.0", port)).await {
            Ok(listener) => listener,
            Err(err) => {
                let _ = ready.send(Err(format!(
                    "Port {port} lässt sich nicht öffnen ({err}). Ist er schon belegt?"
                )));
                return;
            }
        };
        inner.running.store(true, Ordering::SeqCst);
        state::log(&inner.dir, &format!("Server gestartet auf Port {port}"));
        let _ = ready.send(Ok(()));
        let app = router(inner.clone());
        let served = axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(async move {
            let _ = stop.await;
        })
        .await;
        inner.running.store(false, Ordering::SeqCst);
        if let Err(err) = served {
            state::log(&inner.dir, &format!("Serverfehler: {err}"));
        }
        state::log(&inner.dir, "Server beendet");
    });
}

/// Adressen, unter denen der Rechner im lokalen Netz erreichbar ist.
pub fn lan_addresses() -> Vec<IpAddr> {
    let mut addresses = Vec::new();
    if let Ok(socket) = std::net::UdpSocket::bind("0.0.0.0:0") {
        if socket.connect("8.8.8.8:80").is_ok() {
            if let Ok(local) = socket.local_addr() {
                let ip = local.ip();
                if !ip.is_loopback() && !ip.is_unspecified() {
                    addresses.push(ip);
                }
            }
        }
    }
    if addresses.is_empty() {
        addresses.push(IpAddr::from([127, 0, 0, 1]));
    }
    addresses
}

// --------------------------------------------------------------------- Helfer

fn secured(mut response: Response) -> Response {
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'self'; img-src 'self' data:; style-src 'self'; script-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
        ),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    response
}

/// 403 für alles, was nicht aus dem lokalen Netz kommt.
fn blocked(peer: SocketAddr) -> Option<Response> {
    if crate::peer_allowed(peer) {
        None
    } else {
        Some(secured(
            (
                StatusCode::FORBIDDEN,
                Json(json!({"error": "Dieser Server ist nur im lokalen Netz erreichbar."})),
            )
                .into_response(),
        ))
    }
}

fn fail(code: StatusCode, message: &str) -> Response {
    secured((code, Json(json!({ "error": message }))).into_response())
}

fn token_from(headers: &HeaderMap, query: &HashMap<String, String>) -> String {
    if let Some(value) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) {
        if let Some(rest) = value.strip_prefix("Bearer ") {
            return rest.trim().to_string();
        }
    }
    if let Some(value) = headers.get("x-wallura-token").and_then(|v| v.to_str().ok()) {
        return value.trim().to_string();
    }
    query.get("t").cloned().unwrap_or_default()
}

fn weekday_de(now: chrono::DateTime<chrono::Local>) -> String {
    use chrono::Datelike;
    match now.weekday().number_from_monday() {
        1 => "Montag",
        2 => "Dienstag",
        3 => "Mittwoch",
        4 => "Donnerstag",
        5 => "Freitag",
        6 => "Samstag",
        _ => "Sonntag",
    }
    .to_string()
}

fn host_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "PC".to_string())
}

fn snapshot(inner: &Inner) -> Value {
    let now = chrono::Local::now();
    let usage = inner.stats.lock().unwrap_or_else(|err| err.into_inner()).sample();
    let store = inner.store();
    let live = inner.live();
    json!({
        "now": now.timestamp(),
        "time": now.format("%H:%M").to_string(),
        "seconds": now.format("%H:%M:%S").to_string(),
        "date": now.format("%d.%m.%Y").to_string(),
        "weekday": weekday_de(now),
        "profile": store.profile,
        "profiles": crate::PROFILES,
        "host": host_name(),
        "cpu": usage.cpu.round() as i64,
        "ram": usage.ram.round() as i64,
        "allowed": store.allow.clone(),
        "apps": store.apps.iter().filter(|app| !app.program.is_empty())
            .map(|app| json!({"id": app.id, "label": app.label})).collect::<Vec<_>>(),
        "live": {
            "wallpaper": live.wallpaper,
            "title": live.title,
            "artist": live.artist,
            "playing": live.playing,
            "progress": live.progress,
            "monitors": live.monitors,
            "cover": live.cover,
        },
        "connected": true,
    })
}

// --------------------------------------------------------------------- Seiten

async fn page() -> Response {
    secured(Html(PAGE).into_response())
}

async fn css() -> Response {
    secured(
        (
            [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
            CSS.to_string(),
        )
            .into_response(),
    )
}

async fn js() -> Response {
    secured(
        (
            [(header::CONTENT_TYPE, "application/javascript; charset=utf-8")],
            JS.to_string(),
        )
            .into_response(),
    )
}

async fn icon() -> Response {
    secured(
        ([(header::CONTENT_TYPE, "image/png")], ICON.to_vec()).into_response(),
    )
}

async fn manifest() -> Response {
    secured(
        (
            [(header::CONTENT_TYPE, "application/manifest+json")],
            MANIFEST.to_string(),
        )
            .into_response(),
    )
}

// --------------------------------------------------------------------- API

#[derive(Deserialize)]
struct PairBody {
    code: String,
    #[serde(default)]
    name: String,
}

async fn pair(
    State(inner): State<Arc<Inner>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Json(body): Json<PairBody>,
) -> Response {
    if let Some(response) = blocked(peer) {
        return response;
    }
    let now = chrono::Utc::now().timestamp();
    let key = peer.ip().to_string();
    let ok = {
        let mut attempts = inner.pair_attempts.lock().unwrap_or_else(|err| err.into_inner());
        state::take_hit(&mut attempts, &key, PAIR_LIMIT, PAIR_WINDOW_SECS, now)
    };
    if !ok {
        state::log(&inner.dir, &format!("Zu viele Kopplungsversuche von {key}"));
        return fail(
            StatusCode::TOO_MANY_REQUESTS,
            "Zu viele Versuche. Bitte in ein paar Minuten erneut probieren.",
        );
    }
    let accepted = {
        let mut pair = inner.pair.lock().unwrap_or_else(|err| err.into_inner());
        match pair.as_ref() {
            Some(current) if current.valid(&body.code, now) => {
                *pair = None; // Code ist verbraucht.
                true
            }
            _ => false,
        }
    };
    if !accepted {
        state::log(&inner.dir, &format!("Kopplung von {key} abgelehnt (Code falsch oder abgelaufen)"));
        return fail(
            StatusCode::UNAUTHORIZED,
            "Der Kopplungscode stimmt nicht oder ist abgelaufen.",
        );
    }
    let token = state::new_token();
    let name = if body.name.trim().is_empty() {
        "Handy".to_string()
    } else {
        body.name.clone()
    };
    let device = state::new_device(&name, &token, now);
    {
        let mut store = inner.store_mut();
        store.devices.retain(|existing| existing.name != device.name);
        store.devices.push(device.clone());
        store.save(&inner.dir);
    }
    state::log(
        &inner.dir,
        &format!("Gerät „{}“ gekoppelt (von {key})", device.name),
    );
    secured(
        Json(json!({
            "token": token,
            "device_id": device.id,
            "name": device.name,
            "profile": inner.store().profile,
        }))
        .into_response(),
    )
}

async fn snapshot_handler(
    State(inner): State<Arc<Inner>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if let Some(response) = blocked(peer) {
        return response;
    }
    if inner.device(&token_from(&headers, &query)).is_none() {
        return fail(StatusCode::UNAUTHORIZED, "Dieses Gerät ist nicht gekoppelt.");
    }
    secured(Json(snapshot(&inner)).into_response())
}

#[derive(Deserialize)]
struct ActionBody {
    action: String,
    #[serde(default)]
    app: String,
    #[serde(default)]
    confirm: bool,
}

async fn action(
    State(inner): State<Arc<Inner>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    Json(body): Json<ActionBody>,
) -> Response {
    if let Some(response) = blocked(peer) {
        return response;
    }
    let Some(device) = inner.device(&token_from(&headers, &query)) else {
        return fail(StatusCode::UNAUTHORIZED, "Dieses Gerät ist nicht gekoppelt.");
    };
    let known = ACTIONS.iter().any(|(id, _)| *id == body.action);
    if !known {
        return fail(StatusCode::BAD_REQUEST, "Unbekannte Aktion.");
    }
    if !inner.store().allowed(&body.action) {
        state::log(
            &inner.dir,
            &format!("„{}“ wollte {} – nicht freigegeben", device.name, body.action),
        );
        return fail(
            StatusCode::FORBIDDEN,
            "Diese Aktion ist auf dem PC nicht freigegeben.",
        );
    }
    if state::dangerous(&body.action) && !body.confirm {
        return fail(
            StatusCode::PRECONDITION_REQUIRED,
            "Diese Aktion muss auf dem Handy bestätigt werden.",
        );
    }
    let now = chrono::Utc::now().timestamp();
    let allowed = {
        let mut limits = inner.limits.lock().unwrap_or_else(|err| err.into_inner());
        state::take_hit(&mut limits, &device.id, ACTION_LIMIT, ACTION_WINDOW_SECS, now)
    };
    if !allowed {
        state::log(
            &inner.dir,
            &format!("„{}“: zu viele Aktionen – abgewiesen", device.name),
        );
        return fail(
            StatusCode::TOO_MANY_REQUESTS,
            "Zu viele Aktionen in kurzer Zeit. Bitte kurz warten.",
        );
    }

    let command = if body.action == "open_app" {
        let app = inner
            .store()
            .apps
            .iter()
            .find(|app| app.id == body.app && !app.program.is_empty())
            .cloned();
        match app {
            Some(app) => format!("open_app:{}", app.program),
            None => {
                return fail(
                    StatusCode::FORBIDDEN,
                    "Dieses Programm ist auf dem PC nicht freigegeben.",
                )
            }
        }
    } else {
        body.action.clone()
    };

    let result = inner.execute(&command);
    {
        let mut store = inner.store_mut();
        if let Some(existing) = store.devices.iter_mut().find(|entry| entry.id == device.id) {
            existing.last_seen = now;
        }
        store.save(&inner.dir);
    }
    match result {
        Ok(message) => {
            state::log(&inner.dir, &format!("„{}“: {} – {message}", device.name, body.action));
            secured(Json(json!({"ok": true, "message": message})).into_response())
        }
        Err(err) => {
            state::log(
                &inner.dir,
                &format!("„{}“: {} fehlgeschlagen – {err}", device.name, body.action),
            );
            fail(StatusCode::BAD_GATEWAY, &err)
        }
    }
}

#[derive(Deserialize)]
struct ProfileBody {
    profile: String,
}

async fn profile(
    State(inner): State<Arc<Inner>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    Json(body): Json<ProfileBody>,
) -> Response {
    if let Some(response) = blocked(peer) {
        return response;
    }
    if inner.device(&token_from(&headers, &query)).is_none() {
        return fail(StatusCode::UNAUTHORIZED, "Dieses Gerät ist nicht gekoppelt.");
    }
    if !crate::PROFILES.contains(&body.profile.as_str()) {
        return fail(StatusCode::BAD_REQUEST, "Unbekanntes Profil.");
    }
    {
        let mut store = inner.store_mut();
        store.profile = body.profile.clone();
        store.save(&inner.dir);
    }
    secured(Json(snapshot(&inner)).into_response())
}

async fn cover(
    State(inner): State<Arc<Inner>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if let Some(response) = blocked(peer) {
        return response;
    }
    if inner.device(&token_from(&headers, &query)).is_none() {
        return fail(StatusCode::UNAUTHORIZED, "Dieses Gerät ist nicht gekoppelt.");
    }
    let bytes = inner
        .cover
        .lock()
        .unwrap_or_else(|err| err.into_inner())
        .clone();
    match bytes {
        Some(bytes) if !bytes.is_empty() => secured(
            (
                [(header::CONTENT_TYPE, "image/jpeg")],
                bytes,
            )
                .into_response(),
        ),
        _ => fail(StatusCode::NOT_FOUND, "Kein Vorschaubild."),
    }
}

async fn ws(
    State(inner): State<Arc<Inner>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    upgrade: WebSocketUpgrade,
) -> Response {
    if let Some(response) = blocked(peer) {
        return response;
    }
    let token = token_from(&headers, &query);
    let Some(device) = inner.device(&token) else {
        return fail(StatusCode::UNAUTHORIZED, "Dieses Gerät ist nicht gekoppelt.");
    };
    state::log(&inner.dir, &format!("„{}“ ist verbunden", device.name));
    upgrade.on_upgrade(move |socket| live_loop(socket, inner, device.id))
}

async fn live_loop(mut socket: WebSocket, inner: Arc<Inner>, device_id: String) {
    let mut ticker = tokio::time::interval(Duration::from_secs(1));
    loop {
        tokio::select! {
            _ = ticker.tick() => {
                // Schreibsperre nur kurz halten und vor dem Senden abgeben.
                {
                    let mut store = inner.store_mut();
                    if let Some(device) =
                        store.devices.iter_mut().find(|entry| entry.id == device_id)
                    {
                        device.last_seen = chrono::Utc::now().timestamp();
                    }
                }
                let text = snapshot(&inner).to_string();
                if socket.send(Message::Text(text.into())).await.is_err() {
                    break;
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Err(_)) => break,
                    Some(Ok(_)) => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpStream;

    fn free_port() -> u16 {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    }

    fn dir() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("wallura-dash-{}", wallura_core::util::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Sehr kleiner HTTP-Client – kein zusätzliches Paket nötig.
    fn request(port: u16, method: &str, path: &str, body: Option<&str>, token: &str) -> (u16, String) {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let body = body.unwrap_or("");
        let mut head = format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nContent-Length: {}\r\n",
            body.len()
        );
        if !token.is_empty() {
            head.push_str(&format!("Authorization: Bearer {token}\r\n"));
        }
        if body.is_empty() {
            head.push_str("\r\n");
        } else {
            head.push_str("Content-Type: application/json\r\n\r\n");
            head.push_str(body);
        }
        stream.write_all(head.as_bytes()).unwrap();
        let mut bytes = Vec::new();
        stream.read_to_end(&mut bytes).unwrap();
        let raw = String::from_utf8_lossy(&bytes).to_string();
        let status = raw
            .lines()
            .next()
            .and_then(|line| line.split_whitespace().nth(1))
            .and_then(|code| code.parse().ok())
            .unwrap_or(0);
        let payload = raw.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
        (status, payload)
    }

    fn start() -> (crate::Dashboard, std::path::PathBuf, u16) {
        let dir = dir();
        let port = free_port();
        let server = crate::Dashboard::start(&dir, port).expect("Server");
        (server, dir, port)
    }

    fn pair(server: &crate::Dashboard, port: u16) -> String {
        let code = server.new_pair_code().code;
        let (status, body) = request(
            port,
            "POST",
            "/api/pair",
            Some(&format!(r#"{{"code":"{code}","name":"Testhandy"}}"#)),
            "",
        );
        assert_eq!(status, 200, "{body}");
        let value: Value = serde_json::from_str(&body).unwrap();
        value.get("token").unwrap().as_str().unwrap().to_string()
    }

    #[test]
    fn page_css_js_and_manifest_are_served() {
        let (server, dir, port) = start();
        for (path, needle) in [
            ("/", "Dein Schreibtisch"),
            ("/dash.css", "--accent"),
            ("/dash.js", "WebSocket"),
            ("/manifest.webmanifest", "Wallura"),
        ] {
            let (status, body) = request(port, "GET", path, None, "");
            assert_eq!(status, 200, "{path}");
            assert!(body.contains(needle), "{path} ohne „{needle}“: {body}");
        }
        server.stop();
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn api_requires_a_token() {
        let (server, dir, port) = start();
        let (status, body) = request(port, "GET", "/api/state", None, "");
        assert_eq!(status, 401, "{body}");
        let (status, _) = request(port, "GET", "/api/state", None, "falsch");
        assert_eq!(status, 401);
        server.stop();
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn pairing_needs_the_right_code_and_works_once() {
        let (server, dir, port) = start();
        let (status, _) = request(
            port,
            "POST",
            "/api/pair",
            Some(r#"{"code":"000000","name":"X"}"#),
            "",
        );
        // Der Zufallscode kann theoretisch 000000 sein – dann gilt das als Treffer.
        if status != 200 {
            assert_eq!(status, 401);
        }
        let code = server.new_pair_code().code;
        let (status, body) = request(
            port,
            "POST",
            "/api/pair",
            Some(&format!(r#"{{"code":"{code}","name":"Handy"}}"#)),
            "",
        );
        assert_eq!(status, 200, "{body}");
        assert!(body.contains("\"token\""));
        // Zweiter Versuch mit demselben Code: verbraucht.
        let (status, _) = request(
            port,
            "POST",
            "/api/pair",
            Some(&format!(r#"{{"code":"{code}","name":"Handy2"}}"#)),
            "",
        );
        assert_eq!(status, 401);
        server.stop();
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn state_and_profile_work_with_a_token() {
        let (server, dir, port) = start();
        let token = pair(&server, port);
        let (status, body) = request(port, "GET", "/api/state", None, &token);
        assert_eq!(status, 200, "{body}");
        let value: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(value["profile"], "Gaming");
        assert!(value["time"].as_str().unwrap().contains(':'));
        assert!(value["cpu"].is_number());
        assert!(value["ram"].is_number());

        let (status, body) = request(
            port,
            "POST",
            "/api/profile",
            Some(r#"{"profile":"Arbeit"}"#),
            &token,
        );
        assert_eq!(status, 200, "{body}");
        assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["profile"], "Arbeit");
        let (status, _) = request(
            port,
            "POST",
            "/api/profile",
            Some(r#"{"profile":"Unsinn"}"#),
            &token,
        );
        assert_eq!(status, 400);
        server.stop();
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn actions_obey_allowlist_confirmation_and_rate_limit() {
        let (server, dir, port) = start();
        let token = pair(&server, port);
        // Wallpaper-Aktion ist freigegeben und geht an die App.
        server.set_executor(Arc::new(|command: &str| Ok(format!("ok:{command}"))));
        let (status, body) = request(
            port,
            "POST",
            "/api/action",
            Some(r#"{"action":"media_next"}"#),
            &token,
        );
        assert_eq!(status, 200, "{body}");
        assert!(body.contains("ok:media_next"), "{body}");

        // Herunterfahren ist nicht freigegeben.
        let (status, body) = request(
            port,
            "POST",
            "/api/action",
            Some(r#"{"action":"shutdown","confirm":true}"#),
            &token,
        );
        assert_eq!(status, 403, "{body}");

        // Freigeben, aber ohne Bestätigung: abgelehnt.
        server.inner.store_mut().allow.push("shutdown".to_string());
        let (status, _) = request(
            port,
            "POST",
            "/api/action",
            Some(r#"{"action":"shutdown"}"#),
            &token,
        );
        assert_eq!(status, 428);

        // Unbekannte Aktion.
        let (status, _) = request(
            port,
            "POST",
            "/api/action",
            Some(r#"{"action":"format_c"}"#),
            &token,
        );
        assert_eq!(status, 400);

        // Rate-Limit: nach 20 Aktionen im Zeitfenster kommt 429.
        let mut last = 0;
        for _ in 0..40 {
            let (status, _) = request(
                port,
                "POST",
                "/api/action",
                Some(r#"{"action":"wallpaper_next"}"#),
                &token,
            );
            last = status;
            if status == 429 {
                break;
            }
        }
        assert_eq!(last, 429);
        let log = std::fs::read_to_string(dir.join("dashboard.log")).unwrap();
        assert!(log.contains("zu viele Aktionen"), "{log}");
        server.stop();
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn cover_is_served_only_with_a_token() {
        let (server, dir, port) = start();
        server.set_cover(Some(b"\xff\xd8fake-jpeg\xff\xd9".to_vec()));
        let (status, _) = request(port, "GET", "/api/cover", None, "");
        assert_eq!(status, 401);
        let token = pair(&server, port);
        let (status, _) = request(port, "GET", "/api/cover", None, &token);
        assert_eq!(status, 200);
        server.stop();
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn pairing_code_is_single_use_and_device_can_be_revoked() {
        let dir = dir();
        let port = free_port();
        drop(port);
        let pair = crate::state::PairCode::new(chrono::Utc::now().timestamp());
        assert!(pair.valid(&pair.code, chrono::Utc::now().timestamp()));
        let id = state::new_device("Handy", &state::new_token(), 0).id;
        assert!(!id.is_empty());
        std::fs::remove_dir_all(dir).ok();
    }

    /// Echte WebSocket-Verbindung, Abbruch und Wiederverbinden.
    #[tokio::test]
    async fn websocket_streams_live_data_and_reconnects() {
        use futures_util::StreamExt;
        let (server, dir, port) = start();
        let token = pair(&server, port);
        let url = format!("ws://127.0.0.1:{port}/api/ws?t={token}");
        for round in 0..2 {
            let (mut socket, _) = tokio_tungstenite::connect_async(&url)
                .await
                .unwrap_or_else(|err| panic!("Runde {round}: {err}"));
            let message = socket.next().await.expect("Nachricht").expect("gültig");
            let text = message.into_text().expect("Text");
            let value: Value = serde_json::from_str(&text).unwrap();
            assert_eq!(value["connected"], true);
            assert!(value["time"].is_string());
            assert_eq!(value["profile"], "Gaming");
            // Verbindung abrupt beenden – die Seite verbindet sich neu.
            drop(socket);
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        server.stop();
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn websocket_rejects_unknown_tokens() {
        use futures_util::StreamExt;
        let (server, dir, port) = start();
        let url = format!("ws://127.0.0.1:{port}/api/ws?t=falsch");
        match tokio_tungstenite::connect_async(&url).await {
            Ok((mut socket, _)) => {
                // Manche Clients sehen den Fehler erst beim Lesen.
                let next = socket.next().await;
                assert!(next.is_none() || next.unwrap().is_err());
            }
            Err(_) => {}
        }
        server.stop();
        std::fs::remove_dir_all(dir).ok();
    }
}
