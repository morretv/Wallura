//! Anbindung des Handy-Dashboards an die App.
//!
//! Der Server selbst steckt in `wallura-dash`; hier wird er gestartet, mit
//! Wiedergabedaten versorgt und über Tauri-Befehle gesteuert.
//!
//! Verdrahtung in `main.rs` (macht der Hauptagent):
//! ```text
//! mod dashboard;
//! ... im setup:  dashboard::init(app.handle());
//! ... Handler:   dashboard::dash_state, dash_start, dash_stop, dash_pair_code,
//!                dash_revoke, dash_allow, dash_set_apps, dash_firewall
//! ```
//! `wallpaper.rs`/`commands.rs` sollten nach jeder Änderung der Wiedergabe
//! `dashboard::refresh(app)` aufrufen (billig: nur wenn der Server läuft).

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use serde_json::{json, Value};
use tauri::{AppHandle, Manager};
use wallura_dash::{Dashboard, Live, Store};

use crate::state::{AppState, WallpaperCmd};

/// Der laufende Server (oder `None`, wenn das Dashboard aus ist).
static DASH: OnceLock<Mutex<Option<Dashboard>>> = OnceLock::new();

fn slot() -> &'static Mutex<Option<Dashboard>> {
    DASH.get_or_init(|| Mutex::new(None))
}

fn data_dir(app: &AppHandle) -> PathBuf {
    app.state::<AppState>().inner.lock().unwrap().paths.clone().root
}

// ------------------------------------------------------------------ Start/Stop

/// Beim Programmstart: nur wenn der Nutzer das Dashboard eingeschaltet hat.
pub fn init(app: &AppHandle) {
    start_live_poll(app.clone());
    let dir = data_dir(app);
    let store = Store::load(&dir);
    if !store.enabled {
        return;
    }
    if let Err(err) = start(app, &dir, store.port) {
        wallura_dash::state::log(&dir, &format!("Start fehlgeschlagen: {err}"));
        app.state::<AppState>()
            .inner
            .lock()
            .unwrap()
            .set_status(format!("Handy-Dashboard: {err}"));
    }
}

/// Wiedergabestand regelmäßig weitergeben, solange der Server läuft.
///
/// Bewusst ein eigener Takt statt eines Aufrufs in `wallpaper::emit`: `emit`
/// läuft zum Teil mit gehaltenem Zustands-Schloss, und `live_of` braucht es.
fn start_live_poll(app: AppHandle) {
    static LAST_COVER: Mutex<Option<String>> = Mutex::new(None);
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(2));
        let running = slot().lock().unwrap().is_some();
        if !running {
            continue;
        }
        let live = live_of(&app);
        let current = {
            let state = app.state::<AppState>();
            let inner = state.inner.lock().unwrap();
            inner.playing.first().map(|item| item.id.clone()).unwrap_or_default()
        };
        let cover = {
            let mut last = LAST_COVER.lock().unwrap();
            if last.as_deref() == Some(current.as_str()) {
                None
            } else {
                *last = Some(current.clone());
                cover_of(&app)
            }
        };
        let guard = slot().lock().unwrap();
        if let Some(server) = guard.as_ref() {
            server.set_live(live);
            if cover.is_some() {
                server.set_cover(cover);
            }
        }
    });
}

fn start(app: &AppHandle, dir: &PathBuf, port: u16) -> Result<(), String> {    stop();
    let server = Dashboard::start(dir, port)?;
    let handle = app.clone();
    server.set_executor(std::sync::Arc::new(move |command: &str| execute(&handle, command)));
    server.set_live(live_of(app));
    server.set_cover(cover_of(app));
    *slot().lock().unwrap() = Some(server);
    Ok(())
}

fn stop() {
    if let Some(server) = slot().lock().unwrap().take() {
        server.stop();
    }
}

/// Beim Beenden der App aufrufen.
pub fn shutdown() {
    stop();
}

fn live_of(app: &AppHandle) -> Live {
    let state = app.state::<AppState>();
    let inner = state.inner.lock().unwrap();
    let first = inner.playing.first();
    Live {
        wallpaper: first.map(|item| item.title.clone()).unwrap_or_default(),
        title: first.map(|item| item.title.clone()).unwrap_or_default(),
        artist: if inner.paused {
            "Pausiert".to_string()
        } else if first.is_some() {
            "Wallpaper".to_string()
        } else {
            String::new()
        },
        playing: !inner.paused && !inner.playing.is_empty(),
        progress: 0.0,
        monitors: inner.playing.len(),
        cover: cover_of_locked(&inner).is_some(),
    }
}

fn cover_of(app: &AppHandle) -> Option<Vec<u8>> {
    let state = app.state::<AppState>();
    let inner = state.inner.lock().unwrap();
    cover_of_locked(&inner)
}

fn cover_of_locked(inner: &crate::state::Inner) -> Option<Vec<u8>> {
    let item = inner.playing.first()?;
    let path = inner.paths.thumb(&item.id);
    let bytes = std::fs::read(path).ok()?;
    if bytes.is_empty() {
        None
    } else {
        Some(bytes)
    }
}

/// Führt eine freigegebene Aktion aus. Das Handy schickt nur Kennungen.
fn execute(app: &AppHandle, command: &str) -> Result<String, String> {
    if let Some(program) = command.strip_prefix("open_app:") {
        let path = std::path::Path::new(program);
        if !path.is_absolute() || !program.to_lowercase().ends_with(".exe") {
            return Err("Nur freigegebene .exe-Programme mit vollständigem Pfad.".to_string());
        }
        return std::process::Command::new(path)
            .spawn()
            .map(|_| format!("Programm gestartet: {program}"))
            .map_err(|err| format!("Programm ließ sich nicht starten: {err}"));
    }
    let state = app.state::<AppState>();
    let inner = state.inner.lock().map_err(|_| "Wallura ist beschäftigt.".to_string())?;
    match command {
        "media_play_pause" => {
            inner.send(WallpaperCmd::TogglePause);
            Ok("Wiedergabe umgeschaltet.".to_string())
        }
        "media_next" | "wallpaper_next" => {
            inner.send(WallpaperCmd::Next);
            Ok("Nächstes Wallpaper.".to_string())
        }
        "wallpaper_stop" => {
            inner.send(WallpaperCmd::StopAll);
            Ok("Wallpaper gestoppt.".to_string())
        }
        other => Err(format!("Unbekannte Aktion: {other}")),
    }
}

// ------------------------------------------------------------------ Ablage

fn current_store(app: &AppHandle) -> Store {
    let guard = slot().lock().unwrap();
    match guard.as_ref() {
        Some(server) => server.inner.store().clone(),
        None => Store::load(&data_dir(app)),
    }
}

fn mutate_store(app: &AppHandle, change: impl FnOnce(&mut Store)) -> Store {
    let dir = data_dir(app);
    let mut store = current_store(app);
    change(&mut store);
    store.save(&dir);
    let guard = slot().lock().unwrap();
    if let Some(server) = guard.as_ref() {
        *server.inner.store_mut() = store.clone();
    }
    store
}

// ------------------------------------------------------------------ Befehle

fn device_json(store: &Store) -> Vec<Value> {
    store
        .devices
        .iter()
        .map(|device| {
            json!({
                "id": device.id,
                "name": device.name,
                "created": device.created,
                "last_seen": device.last_seen,
                "online": chrono::Utc::now().timestamp() - device.last_seen < 20,
            })
        })
        .collect()
}

fn action_json(store: &Store) -> Vec<Value> {
    wallura_dash::ACTIONS
        .iter()
        .map(|(id, label)| {
            json!({
                "id": id,
                "label": label,
                "allowed": store.allowed(id),
                "dangerous": wallura_dash::state::dangerous(id),
            })
        })
        .collect()
}

#[tauri::command]
pub fn dash_state(app: AppHandle) -> Result<Value, String> {
    let store = current_store(&app);
    let (running, port, urls) = {
        let guard = slot().lock().unwrap();
        match guard.as_ref() {
            Some(server) => (true, server.port(), server.urls()),
            None => (false, store.port, Vec::new()),
        }
    };
    Ok(json!({
        "enabled": store.enabled,
        "running": running,
        "port": port,
        "urls": urls,
        "profile": store.profile,
        "profiles": wallura_dash::PROFILES,
        "devices": device_json(&store),
        "actions": action_json(&store),
        "apps": store.apps.iter().map(|app| json!({
            "id": app.id, "label": app.label, "program": app.program,
        })).collect::<Vec<_>>(),
        "apps_text": store.apps.iter().filter(|app| !app.program.is_empty())
            .map(|app| format!("{}|{}", app.label, app.program))
            .collect::<Vec<_>>()
            .join("; "),
    }))
}

#[tauri::command]
pub fn dash_start(app: AppHandle) -> Result<(), String> {
    let dir = data_dir(&app);
    let store = current_store(&app);
    let mut saved = store.clone();
    saved.enabled = true;
    saved.save(&dir);
    if let Err(err) = start(&app, &dir, saved.port) {
        saved.enabled = false;
        saved.save(&dir);
        return Err(err);
    }
    app.state::<AppState>()
        .inner
        .lock()
        .unwrap()
        .set_status("Handy-Dashboard läuft – Code zum Koppeln in den Einstellungen.");
    crate::wallpaper::emit(&app);
    Ok(())
}

#[tauri::command]
pub fn dash_stop(app: AppHandle) -> Result<(), String> {
    stop();
    let mut store = current_store(&app);
    store.enabled = false;
    store.save(&data_dir(&app));
    app.state::<AppState>()
        .inner
        .lock()
        .unwrap()
        .set_status("Handy-Dashboard aus.");
    crate::wallpaper::emit(&app);
    Ok(())
}

#[tauri::command]
pub fn dash_pair_code(_app: AppHandle) -> Result<Value, String> {
    let guard = slot().lock().unwrap();
    let Some(server) = guard.as_ref() else {
        return Err("Das Handy-Dashboard ist aus. Bitte zuerst einschalten.".to_string());
    };
    let pair = server.new_pair_code();
    let base = server
        .urls()
        .into_iter()
        .find(|url| !url.contains("127.0.0.1"))
        .unwrap_or_else(|| format!("http://127.0.0.1:{}", server.port()));
    let url = format!("{base}/?koppeln=1&code={}", pair.code);
    Ok(json!({
        "code": pair.code,
        "expires": pair.expires,
        "url": base,
        "pair_url": url,
        "qr": server.pair_svg(&url),
    }))
}

#[tauri::command]
pub fn dash_revoke(app: AppHandle, id: String) -> Result<(), String> {
    let store = mutate_store(&app, |store| {
        store.devices.retain(|device| device.id != id);
    });
    wallura_dash::state::log(
        &data_dir(&app),
        &format!("Gerät widerrufen ({} Geräte übrig)", store.devices.len()),
    );
    Ok(())
}

#[tauri::command]
pub fn dash_allow(app: AppHandle, action: String, on: bool) -> Result<(), String> {
    if !wallura_dash::ACTIONS.iter().any(|(id, _)| *id == action) {
        return Err("Unbekannte Aktion.".to_string());
    }
    mutate_store(&app, |store| {
        store.allow.retain(|entry| entry != &action);
        if on {
            store.allow.push(action.clone());
        }
    });
    Ok(())
}

/// Programme aus Text: `Label|C:\Pfad\app.exe; C:\Pfad\anderes.exe`
#[tauri::command]
pub fn dash_set_apps(app: AppHandle, text: String) -> Result<(), String> {
    let mut apps = Vec::new();
    for (index, entry) in text
        .split([';', '\n'])
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
        .enumerate()
    {
        if index >= 8 {
            break;
        }
        let (label, program) = match entry.split_once('|') {
            Some((label, program)) => (label.trim().to_string(), program.trim().to_string()),
            None => (
                std::path::Path::new(entry)
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .unwrap_or("Programm")
                    .to_string(),
                entry.to_string(),
            ),
        };
        if !program.to_lowercase().ends_with(".exe") {
            return Err(format!("Nur .exe-Programme: {program}"));
        }
        apps.push(wallura_dash::AllowedApp {
            id: format!("app{}", apps.len() + 1),
            label: if label.is_empty() {
                "Programm".to_string()
            } else {
                label
            },
            program,
        });
    }
    mutate_store(&app, |store| store.apps = apps);
    Ok(())
}

/// Windows-Firewall: fragt nach Administratorrechten und gibt Port frei.
#[tauri::command]
pub fn dash_firewall(app: AppHandle) -> Result<String, String> {
    let port = current_store(&app).port;
    let script = data_dir(&app).join("firewall.ps1");
    let body = format!(
        "$ErrorActionPreference = 'Stop'\r\n\
         $name = 'Wallura Handy-Dashboard'\r\n\
         Get-NetFirewallRule -DisplayName $name -ErrorAction SilentlyContinue | Remove-NetFirewallRule\r\n\
         New-NetFirewallRule -DisplayName $name -Direction Inbound -Protocol TCP -LocalPort {port} -Action Allow -Profile Private | Out-Null\r\n\
         Write-Output 'OK'\r\n"
    );
    std::fs::write(&script, body).map_err(|err| format!("Skript nicht schreibbar: {err}"))?;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let args = format!(
            "Start-Process powershell -Verb RunAs -Wait -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File','{}'",
            script.display()
        );
        std::process::Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &args])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|err| format!("PowerShell ließ sich nicht starten: {err}"))?;
        Ok(format!(
            "Windows-Firewall: Port {port} für das private Netz freigegeben (Bestätigung im Windows-Dialog)."
        ))
    }
    #[cfg(not(windows))]
    {
        let _ = port;
        Err("Die Firewall-Freigabe gibt es nur unter Windows.".to_string())
    }
}
