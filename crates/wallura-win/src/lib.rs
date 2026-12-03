//! Windows-Anbindung der Rust-Fassung.
//!
//! Auf anderen Systemen ist dieses Crate leer, damit der Workspace überall
//! gebaut werden kann. Die Funktionen entsprechen 1:1 den Aufrufen aus
//! `wallura.py` (Inventur 03).

#[cfg(windows)]
mod imp;
#[cfg(windows)]
pub use imp::*;

/// Rechteck eines Monitors in physischen Pixeln.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MonitorRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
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
}
