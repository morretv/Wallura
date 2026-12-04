//! Schwebende Taskleiste („bar“) aus 2.3.0 als Tauri-Fenster.
//!
//! Vorlage: `wallura.py` 5681-6520 (`_bar_cfg`, `on_bar*`, `_apply_taskbar`,
//! `_bar_size`, `_bar_actions`, `_build_bar`, `_build_side_bar`, `_place_bar`,
//! `_refresh_bar`, `_bar_poll`, `_show_bar`, `_destroy_bar`, `_bar_off`) und
//! `wallura_layout.py` (Position, siehe `wallura_core::layout`).
//!
//! Die Leiste ist ein eigenes, rahmenloses Fenster:
//! * immer vorne (`always_on_top`), kein Eintrag in Taskleiste/Alt-Tab und
//!   kein Fokusklau (`WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW`, gesetzt in
//!   `wallura_win::no_activate`),
//! * versteckt sich bei Vollbild-Apps (2.3.0 blendet die Leiste dort aus),
//! * sitzt im Arbeitsbereich des gewählten Monitors und merkt sich eine
//!   gezogene Position in `bar.x`/`bar.y`,
//! * blendet die Windows-Taskleiste per `SHAppBarMessage` aus und stellt sie
//!   beim Beenden **und nach einem Absturz beim nächsten Start** wieder her
//!   (Merker in `%APPDATA%\Wallura\bar_taskbar.json`).
//!
//! Schnittstelle für `main.rs` (Verdrahtung macht der Hauptagent):
//! ```ignore
//! mod bar;
//! // nach dem Aufbau der Oberfläche:
//! bar::init(app.handle());
//! // beim Beenden (Tray „Beenden“, commands::quit_app):
//! bar::shutdown(app);
//! // nach jeder Änderung an cfg.bar (set_setting, Tray, Dialoge):
//! bar::refresh(app);
//! // in generate_handler!:
//! bar::bar_state, bar::bar_icon, bar::bar_action, bar::bar_drag
//! ```

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use wallura_core::config::Config;
use wallura_core::layout;
use wallura_win as win;

use crate::state::{AppState, WallpaperCmd};

/// Fensterbezeichnung der Leiste (auch für `emit_to`).
pub const LABEL: &str = "bar";
/// Eindeutiger Fenstertitel – darüber setzt `wallura_win` die Fensterstile.
const TITLE: &str = "Wallura-Leiste";
const POLL: Duration = Duration::from_secs(2);
const TASKBAR_FILE: &str = "bar_taskbar.json";
const MAX_APPS: usize = 8;

/// Was der Mini-Player anzeigt. Ohne SMTC-Anbindung bleibt es leer und die
/// Leiste zeigt „Keine Wiedergabe“ wie 2.3.0 ohne Player.
#[derive(Debug, Clone, Default)]
pub struct MediaSnapshot {
    pub active: bool,
    pub title: String,
    pub artist: String,
    pub playing: bool,
}

static MEDIA: Mutex<Option<MediaSnapshot>> = Mutex::new(None);
/// Zuletzt gesetzte Fensterposition – daran erkennt der Takt ein Ziehen.
static APPLIED: Mutex<Option<(i32, i32)>> = Mutex::new(None);
/// Symbol-Zwischenspeicher je Prozess (RGBA, Breite, Höhe).
static ICONS: Mutex<Option<HashMap<u32, (Vec<u8>, u32, u32)>>> = Mutex::new(None);
/// Zuletzt an die Oberfläche geschickte Programmliste.
static LAST_APPS: Mutex<Option<Vec<(isize, String)>>> = Mutex::new(None);

// ------------------------------------------------------------------ Start/Stop

/// Beim Start: Absturz-Reste beseitigen, Leiste aufbauen, Takt starten.
pub fn init(app: &AppHandle) {
    restore_taskbar_after_crash(app);
    refresh(app);
    start_poll(app.clone());
}

/// Baut die Leiste neu auf bzw. versteckt sie (nach jeder Änderung an `cfg.bar`).
pub fn refresh(app: &AppHandle) {
    let (cfg, monitors) = snapshot(app);
    if !cfg.bar.on {
        if let Some(window) = app.get_webview_window(LABEL) {
            let _ = window.hide();
        }
        LAST_APPS.lock().unwrap().take();
        apply_taskbar(app);
        return;
    }
    let apps = dock_apps(&cfg);
    let (width, height) = size_for(&cfg, apps.len());
    let Some(window) = ensure_window(app, width, height) else {
        set_status(app, "Taskleiste ließ sich nicht öffnen.");
        return;
    };
    let (x, y) = place(app, &cfg, &monitors, width, height);
    let _ = window.set_size(tauri::PhysicalSize::new(width as u32, height as u32));
    let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
    *APPLIED.lock().unwrap() = Some((x, y));
    let _ = window.set_always_on_top(true);
    if !win::fullscreen_app_active() {
        let _ = window.show();
    }
    push_state(app, &cfg, &apps);
    apply_taskbar(app);
}

/// Beim Beenden: Windows-Taskleiste zurückholen (Absturz deckt `init` ab).
pub fn shutdown(app: &AppHandle) {
    let saved = read_taskbar_state(app);
    if let Some(bits) = saved {
        win::taskbar_set(bits);
        clear_taskbar_state(app);
    }
}

/// Mini-Player füttern (später aus der SMTC-Anbindung).
pub fn set_media(snapshot: Option<MediaSnapshot>) {
    *MEDIA.lock().unwrap() = snapshot;
}

// ------------------------------------------------------------------ Fenster

fn ensure_window(app: &AppHandle, width: i32, height: i32) -> Option<WebviewWindow> {
    if let Some(window) = app.get_webview_window(LABEL) {
        return Some(window);
    }
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("bar.html".into()))
        .title(TITLE)
        .inner_size(width as f64, height as f64)
        .decorations(false)
        .transparent(true)
        .resizable(false)
        .shadow(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .focused(false)
        .visible(false)
        .build()
        .ok()?;
    // Kein Fokusklau, kein Alt-Tab-Eintrag (wallura_glass.no_activate).
    win::no_activate_title(TITLE);
    Some(window)
}

fn size_for(cfg: &Config, apps: usize) -> (i32, i32) {
    let side = cfg.bar.side.as_str();
    if side == "Links" || side == "Rechts" {
        return layout::bar_size("Leiste", side, apps, cfg.bar.media, cfg.bar.status);
    }
    if cfg.bar.style == "Kreis" {
        return layout::bar_size("Kreis", "Aus", 0, false, false);
    }
    layout::bar_size(&cfg.bar.style, "Aus", apps, cfg.bar.media, cfg.bar.status)
}

fn dock_apps(cfg: &Config) -> Vec<win::DockApp> {
    if !cfg.bar.apps || cfg.bar.style == "Kreis" {
        return Vec::new();
    }
    win::dock_apps(MAX_APPS)
}

fn work_rect(cfg: &Config, monitors: &[win::MonitorInfo]) -> wallura_win::MonitorRect {
    let index = (cfg.bar.monitor.max(0) as usize).min(monitors.len().saturating_sub(1));
    win::work_area(index)
        .or_else(|| monitors.get(index).map(|monitor| monitor.rect))
        .unwrap_or(wallura_win::MonitorRect {
            x: 0,
            y: 0,
            width: 1280,
            height: 720,
        })
}

fn scale_of(app: &AppHandle) -> f64 {
    app.get_webview_window("main")
        .and_then(|window| window.scale_factor().ok())
        .unwrap_or(1.0)
}

/// Position wie `_place_bar` (wallura.py:6192-6225).
fn place(
    app: &AppHandle,
    cfg: &Config,
    monitors: &[win::MonitorInfo],
    width: i32,
    height: i32,
) -> (i32, i32) {
    let work = work_rect(cfg, monitors);
    let area = layout::Rect::new(work.x, work.y, work.width, work.height);
    let (mut x, mut y) = (cfg.bar.x.map(|value| value as i32), cfg.bar.y.map(|value| value as i32));
    let side = cfg.bar.side == "Links" || cfg.bar.side == "Rechts";
    if x.is_none() || y.is_none() {
        if side {
            x = Some(work.x + if cfg.bar.side == "Links" { 6 } else { work.width - width - 6 });
            y = Some(work.y + (work.height - height).max(0) / 2);
        } else {
            let value = serde_json::to_value(cfg).unwrap_or(Value::Null);
            let placed = layout::layout_for(&value, area, scale_of(app), false, 0);
            if let Some(rect) = placed.get("bar") {
                x = Some(rect.x);
                y = Some(rect.y);
            } else {
                x = Some(work.x + (work.width - width).max(0) / 2);
                y = Some(work.y + work.height - height - 12);
            }
        }
    }
    let x = x.unwrap_or(work.x).max(work.x).min(work.x + (work.width - width).max(0));
    let y = y.unwrap_or(work.y).max(work.y).min(work.y + (work.height - height).max(0));
    (x, y)
}

// ------------------------------------------------------------------ Zustand für die Oberfläche

fn snapshot(app: &AppHandle) -> (Config, Vec<win::MonitorInfo>) {
    let state = app.state::<AppState>();
    let inner = state.inner.lock().unwrap();
    (inner.cfg.clone(), inner.monitors.clone())
}

fn media_json() -> Value {
    let media = MEDIA.lock().unwrap().clone().unwrap_or_default();
    let active = media.active && !media.title.is_empty();
    json!({
        "active": active,
        "title": if active { media.title.clone() } else { "Keine Wiedergabe".to_string() },
        "artist": media.artist,
        "playing": media.playing && active,
    })
}

fn state_value(cfg: &Config, apps: &[win::DockApp], paused: bool) -> Value {
    let active = win::foreground_window();
    let (width, height) = size_for(cfg, apps.len());
    json!({
        "on": cfg.bar.on,
        "style": cfg.bar.style,
        "side": cfg.bar.side,
        "apps_on": cfg.bar.apps,
        "media_on": cfg.bar.media,
        "status_on": cfg.bar.status,
        "paused": paused,
        "width": width,
        "height": height,
        "apps": apps.iter().map(|app| json!({
            "hwnd": app.hwnd,
            "pid": app.pid,
            "title": app.title,
            "active": app.hwnd == active,
            "has_icon": true,
        })).collect::<Vec<Value>>(),
        "media": media_json(),
    })
}

/// `self.player.paused_manual` aus 2.3.0.
fn paused(app: &AppHandle) -> bool {
    let state = app.state::<AppState>();
    let inner = state.inner.lock().unwrap();
    inner.paused
}

fn push_state(app: &AppHandle, cfg: &Config, apps: &[win::DockApp]) {
    let value = state_value(cfg, apps, paused(app));
    let _ = app.emit_to(LABEL, "bar-state", value);
    *LAST_APPS.lock().unwrap() = Some(
        apps.iter()
            .map(|app| (app.hwnd, app.title.clone()))
            .collect(),
    );
}

// ------------------------------------------------------------------ Takt (alle 2 s)

fn start_poll(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(POLL);
        poll_once(&app);
    });
}

/// `_bar_poll` (wallura.py:6312-6340): Leiste vorn halten, Position merken,
/// Programmliste und Medienstand auffrischen, bei Vollbild ausblenden.
fn poll_once(app: &AppHandle) {
    let (cfg, monitors) = snapshot(app);
    // Wiedergabe für den Mini-Player auffrischen (SMTC aus `wallura_win`).
    set_media(win::media_snapshot().map(|media| MediaSnapshot {
        active: media.active,
        title: media.title,
        artist: media.artist,
        playing: media.playing,
    }));
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    if !cfg.bar.on {
        let _ = window.hide();
        return;
    }
    // Vom Nutzer gezogene Position übernehmen.
    if let (Ok(position), Some((applied_x, applied_y))) =
        (window.outer_position(), *APPLIED.lock().unwrap())
    {
        if (position.x - applied_x).abs() > 2 || (position.y - applied_y).abs() > 2 {
            let state = app.state::<AppState>();
            let mut inner = state.inner.lock().unwrap();
            inner.cfg.bar.x = Some(position.x as i64);
            inner.cfg.bar.y = Some(position.y as i64);
            inner.save();
            *APPLIED.lock().unwrap() = Some((position.x, position.y));
        }
    }
    if win::fullscreen_app_active() {
        let _ = window.hide();
        return;
    }
    let _ = window.set_always_on_top(true);
    let _ = window.show();
    let apps = dock_apps(&cfg);
    let current: Vec<(isize, String)> = apps
        .iter()
        .map(|app| (app.hwnd, app.title.clone()))
        .collect();
    let changed = LAST_APPS
        .lock()
        .unwrap()
        .as_ref()
        .map(|last| *last != current)
        .unwrap_or(true);
    let (width, height) = size_for(&cfg, apps.len());
    let _ = window.set_size(tauri::PhysicalSize::new(width as u32, height as u32));
    if changed {
        // Neue Programmliste: Symbole verwerfen, die nicht mehr gebraucht werden.
        if let Some(cache) = ICONS.lock().unwrap().as_mut() {
            let alive: Vec<u32> = apps.iter().map(|app| app.pid).collect();
            cache.retain(|pid, _| alive.contains(pid));
        }
    }
    let (x, y) = place(app, &cfg, &monitors, width, height);
    if *APPLIED.lock().unwrap() != Some((x, y)) {
        let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
        *APPLIED.lock().unwrap() = Some((x, y));
    }
    push_state(app, &cfg, &apps);
}

// ------------------------------------------------------------------ Windows-Taskleiste

fn taskbar_file(app: &AppHandle) -> PathBuf {
    let state = app.state::<AppState>();
    let root = state.inner.lock().unwrap().paths.root.clone();
    root.join(TASKBAR_FILE)
}

fn read_taskbar_state(app: &AppHandle) -> Option<i32> {
    let path = taskbar_file(app);
    let text = std::fs::read_to_string(path).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    value.get("state")?.as_i64().map(|bits| bits as i32)
}

fn write_taskbar_state(app: &AppHandle, bits: i32) {
    let path = taskbar_file(app);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, json!({ "state": bits }).to_string());
}

fn clear_taskbar_state(app: &AppHandle) {
    let _ = std::fs::remove_file(taskbar_file(app));
}

/// Nach einem Absturz liegt der Merker noch da: Windows-Leiste zurückholen,
/// bevor die neue Sitzung sie eventuell wieder ausblendet.
fn restore_taskbar_after_crash(app: &AppHandle) {
    if let Some(bits) = read_taskbar_state(app) {
        win::taskbar_set(bits);
        clear_taskbar_state(app);
    }
}

/// `_apply_taskbar` (wallura.py:5721-5734).
fn apply_taskbar(app: &AppHandle) {
    let (on, taskbar) = {
        let state = app.state::<AppState>();
        let inner = state.inner.lock().unwrap();
        (inner.cfg.bar.on, inner.cfg.bar.taskbar)
    };
    let want = on && taskbar;
    let saved = read_taskbar_state(app);
    if want && saved.is_none() {
        let state = win::taskbar_state().unwrap_or(win::ABS_ALWAYSONTOP);
        write_taskbar_state(app, state);
        win::taskbar_set(win::ABS_AUTOHIDE | win::ABS_ALWAYSONTOP);
    } else if !want {
        if let Some(bits) = saved {
            win::taskbar_set(bits);
            clear_taskbar_state(app);
        }
    }
}

// ------------------------------------------------------------------ Befehle für bar.js

/// Vollständiger Leistenstand (AJAX-Ersatz: `invoke("bar_state")`).
#[tauri::command]
pub fn bar_state(app: AppHandle) -> Value {
    let (cfg, _) = snapshot(&app);
    let apps = dock_apps(&cfg);
    state_value(&cfg, &apps, paused(&app))
}

/// Symbol eines Programms als rohe RGBA-Pixel (die Oberfläche malt sie in ein
/// Canvas und merkt sie sich). `None` = Windows liefert kein Symbol, dann
/// zeichnet die Leiste die Buchstaben-Kachel wie 2.3.0.
#[tauri::command]
pub fn bar_icon(app: AppHandle, pid: u32) -> Option<Value> {
    let (cfg, _) = snapshot(&app);
    let apps = dock_apps(&cfg);
    let app = apps.iter().find(|app| app.pid == pid)?;
    let (pixels, width, height) = {
        let mut cache = ICONS.lock().unwrap();
        let cache = cache.get_or_insert_with(HashMap::new);
        match cache.get(&pid) {
            Some(entry) => entry.clone(),
            None => {
                let entry = win::app_icon_rgba(app.hwnd)?;
                cache.insert(pid, entry.clone());
                entry
            }
        }
    };
    Some(json!({ "w": width, "h": height, "pixels": pixels }))
}

/// Klick in der Leiste: `pause`, `next`, `stop`, `media`, `home`, `close`,
/// `switch` (Wert: Fenster-Handle) und `uri` (Wert: Adresse).
#[tauri::command]
pub fn bar_action(app: AppHandle, action: String, value: Option<String>) -> Result<(), String> {
    match action.as_str() {
        "pause" => {
            let state = app.state::<AppState>();
            let inner = state.inner.lock().unwrap();
            inner.send(WallpaperCmd::TogglePause);
            Ok(())
        }
        "next" => {
            let state = app.state::<AppState>();
            let inner = state.inner.lock().unwrap();
            inner.send(WallpaperCmd::Next);
            Ok(())
        }
        "stop" => {
            let state = app.state::<AppState>();
            let inner = state.inner.lock().unwrap();
            inner.send(WallpaperCmd::StopAll);
            Ok(())
        }
        "media" => {
            // Ohne SMTC der Tasten-Rückfall aus 2.3.0 (wallura_media.py:88).
            win::media_key(0xB3);
            Ok(())
        }
        "home" => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
            Ok(())
        }
        "close" => {
            {
                let state = app.state::<AppState>();
                let mut inner = state.inner.lock().unwrap();
                inner.cfg.bar.on = false;
                inner.set_status("Taskleiste aus – Windows-Taskleiste ist wieder da.");
                inner.save();
            }
            if let Some(window) = app.get_webview_window(LABEL) {
                let _ = window.hide();
            }
            apply_taskbar(&app);
            crate::wallpaper::emit(&app);
            Ok(())
        }
        "switch" => {
            if let Ok(hwnd) = value.unwrap_or_default().parse::<isize>() {
                win::switch_window(hwnd);
            }
            Ok(())
        }
        "uri" => {
            let uri = value.unwrap_or_default();
            if !uri.is_empty() && !win::open_uri(&uri) {
                return Err(format!("Ließ sich nicht öffnen: {uri}"));
            }
            Ok(())
        }
        other => Err(format!("Unbekannte Aktion: {other}")),
    }
}

/// Ziehen am Hintergrund der Leiste (Position merkt sich der Takt).
#[tauri::command]
pub fn bar_drag(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(LABEL) {
        window.start_dragging().map_err(|err| err.to_string())?;
    }
    Ok(())
}

fn set_status(app: &AppHandle, text: &str) {
    {
        let state = app.state::<AppState>();
        let mut inner = state.inner.lock().unwrap();
        inner.set_status(text);
    }
    crate::wallpaper::emit(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> Config {
        Config::default()
    }

    #[test]
    fn sizes_follow_the_style() {
        let mut cfg = config();
        cfg.bar.style = "Blase".into();
        cfg.bar.side = "Aus".into();
        assert_eq!(size_for(&cfg, 0), (468, 62));
        cfg.bar.style = "Leiste".into();
        assert_eq!(size_for(&cfg, 0), (446, 52));
        cfg.bar.style = "Kreis".into();
        assert_eq!(size_for(&cfg, 3), (72, 72));
        cfg.bar.style = "Blase".into();
        cfg.bar.side = "Links".into();
        assert_eq!(size_for(&cfg, 2).0, 72);
    }

    #[test]
    fn no_apps_for_circle_or_switched_off() {
        let mut cfg = config();
        cfg.bar.apps = true;
        cfg.bar.style = "Kreis".into();
        assert!(dock_apps(&cfg).is_empty());
        cfg.bar.style = "Blase".into();
        cfg.bar.apps = false;
        assert!(dock_apps(&cfg).is_empty());
    }
}
