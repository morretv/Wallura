//! Windows-Anbindung der Rust-Fassung.
//!
//! Auf anderen Systemen ist dieses Crate leer, damit der Workspace überall
//! gebaut werden kann. Die Funktionen entsprechen 1:1 den Aufrufen aus
//! `wallura.py` (Inventur 03).

#[cfg(windows)]
mod imp;
#[cfg(windows)]
pub use imp::*;

mod extras;
pub use extras::{
    battery_state, glass_acrylic, glass_off, glass_round_corners, glass_round_region,
    media_control, media_snapshot, GLASS_TINT_ACCENT, GLASS_TINT_DARK, GLASS_TINT_LIGHT,
};

/// Rechteck eines Monitors in physischen Pixeln.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MonitorRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Ein offenes Programmfenster für die schwebende Taskleiste
/// (`dock_windows`, wallura.py:1029-1061).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DockApp {
    pub hwnd: isize,
    pub pid: u32,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MonitorInfo {
    pub index: usize,
    pub rect: MonitorRect,
    pub primary: bool,
}

#[cfg(not(windows))]
#[allow(dead_code)] // Die Fassade wird nur von der App gebraucht.
mod imp {
    use super::{MonitorInfo, MonitorRect};
    use std::time::Duration;

    pub fn enable_dpi_awareness() {}
    pub fn monitors() -> Vec<MonitorInfo> {
        Vec::new()
    }
    pub fn desktop_parent() -> Result<(isize, bool), String> {
        Err("nur unter Windows verfügbar".into())
    }
    pub fn embed(
        _hwnd: isize,
        _parent: isize,
        _rect: MonitorRect,
        _progman: bool,
    ) -> Result<(), String> {
        Err("nur unter Windows verfügbar".into())
    }
    pub fn place(_hwnd: isize, _parent: isize, _rect: MonitorRect) -> Result<(), String> {
        Err("nur unter Windows verfügbar".into())
    }
    pub fn find_mpv_window(_pid: u32, _timeout: Duration) -> Option<isize> {
        None
    }
    pub fn covered_monitors(_monitors: &[MonitorInfo]) -> Vec<usize> {
        Vec::new()
    }
    pub fn fullscreen_app_active() -> bool {
        false
    }
    pub fn session_locked() -> bool {
        false
    }
    pub fn on_battery() -> bool {
        false
    }
    pub fn set_autostart(_enabled: bool) -> Result<(), String> {
        Err("nur unter Windows verfügbar".into())
    }
    pub fn migrate_autostart() {}
    pub fn is_autostart() -> bool {
        false
    }
    pub fn protect(_text: &str) -> String {
        String::new()
    }
    pub fn unprotect(_value: &str) -> String {
        String::new()
    }
    pub fn single_instance() -> bool {
        true
    }
    pub fn refresh_wallpaper() {}
    pub fn wait_for_shell(_timeout: Duration) -> bool {
        false
    }
    pub fn assign_to_kill_job(_child: &std::process::Child) {}

    // --- Taskleiste (Punkt 4 des Korrekturauftrags) -------------------------
    pub fn taskbar_state() -> Option<i32> {
        None
    }
    pub fn taskbar_set(_bits: i32) -> bool {
        false
    }
    pub fn no_activate(_hwnd: isize) {}
    pub fn no_activate_title(_title: &str) -> bool {
        false
    }
    pub fn dock_apps(_limit: usize) -> Vec<crate::DockApp> {
        Vec::new()
    }
    pub fn app_icon_rgba(_hwnd: isize) -> Option<(Vec<u8>, u32, u32)> {
        None
    }
    pub fn switch_window(_hwnd: isize) {}
    pub fn foreground_window() -> isize {
        0
    }
    pub fn work_area(_index: usize) -> Option<super::MonitorRect> {
        None
    }
    pub fn open_uri(_uri: &str) -> bool {
        false
    }
    pub fn media_key(_key: u8) -> bool {
        false
    }
}
