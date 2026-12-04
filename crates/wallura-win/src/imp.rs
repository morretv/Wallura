//! Windows-Umsetzung. Alle Funktionen bilden `wallura.py` ab; die Zeilen
//! beziehen sich auf den Tag `v2.3.0`.
//!
//! windows-rs 0.58: Fenster-Handles sind rohe Zeiger, viele Funktionen geben
//! `Result` zurück. Fehler werden wie in 2.3.0 still behandelt, außer dort, wo
//! die Oberfläche eine Meldung braucht.

use std::ffi::c_void;
use std::os::windows::io::AsRawHandle;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, LocalFree, BOOL, ERROR_ALREADY_EXISTS, HANDLE, HLOCAL, HWND, LPARAM,
    LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, MonitorFromWindow, ScreenToClient, HDC, HMONITOR,
    MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB,
};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, OpenInputDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS,
};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, GetClassNameW, GetForegroundWindow, GetParent,
    GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    IsZoomed, SendMessageTimeoutW, SetParent, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    SystemParametersInfoW, GWL_EXSTYLE, GWL_STYLE, HWND_TOP, MONITORINFOF_PRIMARY, SMTO_NORMAL,
    SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_SETDESKWALLPAPER, SWP_FRAMECHANGED, SWP_NOACTIVATE,
    SWP_SHOWWINDOW, SW_HIDE, WS_BORDER, WS_CAPTION, WS_CHILD, WS_DLGFRAME, WS_EX_APPWINDOW,
    WS_EX_CLIENTEDGE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_WINDOWEDGE, WS_MAXIMIZEBOX,
    WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_THICKFRAME, WS_VISIBLE,
};

use crate::{MonitorInfo, MonitorRect};

fn null_hwnd() -> HWND {
    HWND(std::ptr::null_mut())
}

// ------------------------------------------------------------------ Monitore

pub fn enable_dpi_awareness() {
    // wallura.py:6775-6778 – Fehler bleiben still.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

unsafe extern "system" fn monitor_proc(
    hmon: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    data: LPARAM,
) -> BOOL {
    let list = &mut *(data.0 as *mut Vec<MonitorInfo>);
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if GetMonitorInfoW(hmon, &mut info).as_bool() {
        let r = info.rcMonitor;
        list.push(MonitorInfo {
            index: 0,
            rect: MonitorRect {
                x: r.left,
                y: r.top,
                width: r.right - r.left,
                height: r.bottom - r.top,
            },
            primary: info.dwFlags & MONITORINFOF_PRIMARY != 0,
        });
    }
    BOOL(1)
}

/// `get_monitors` (wallura.py:1271-1279): Hauptmonitor zuerst, dann links→rechts,
/// oben→unten; der Index in dieser Liste ist die Monitor-Nummer.
pub fn monitors() -> Vec<MonitorInfo> {
    let mut list: Vec<MonitorInfo> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            HDC(std::ptr::null_mut()),
            None,
            Some(monitor_proc),
            LPARAM(&mut list as *mut Vec<MonitorInfo> as isize),
        );
    }
    list.sort_by_key(|m| (!m.primary, m.rect.x, m.rect.y));
    for (index, monitor) in list.iter_mut().enumerate() {
        monitor.index = index;
    }
    list
}

fn monitor_rect(hmon: HMONITOR) -> Option<MonitorRect> {
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetMonitorInfoW(hmon, &mut info).as_bool() } {
        let r = info.rcMonitor;
        Some(MonitorRect {
            x: r.left,
            y: r.top,
            width: r.right - r.left,
            height: r.bottom - r.top,
        })
    } else {
        None
    }
}

// ------------------------------------------------------------------ Desktop

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) };
    if len <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..len as usize])
}

fn progman() -> HWND {
    unsafe { FindWindowW(w!("Progman"), PCWSTR::null()) }.unwrap_or_else(|_| null_hwnd())
}

/// `get_wallpaper_parent` (wallura.py:1283-1307).
pub fn desktop_parent() -> Result<(isize, bool), String> {
    let progman = progman();
    if !progman.0.is_null() {
        for (wparam, lparam) in [(0isize, 0isize), (0xD, 0), (0xD, 1)] {
            unsafe {
                let _ = SendMessageTimeoutW(
                    progman,
                    0x052C,
                    WPARAM(wparam as usize),
                    LPARAM(lparam),
                    SMTO_NORMAL,
                    1000,
                    None,
                );
            }
        }
    }

    let mut found: isize = 0;
    unsafe extern "system" fn enum_proc(hwnd: HWND, data: LPARAM) -> BOOL {
        let found = &mut *(data.0 as *mut isize);
        let view = FindWindowExW(hwnd, null_hwnd(), w!("SHELLDLL_DefView"), PCWSTR::null());
        if view.map(|handle| !handle.0.is_null()).unwrap_or(false) {
            if let Ok(worker) = FindWindowExW(null_hwnd(), hwnd, w!("WorkerW"), PCWSTR::null()) {
                if !worker.0.is_null() {
                    *found = worker.0 as isize;
                }
            }
        }
        BOOL(1)
    }
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut found as *mut isize as isize));
    }
    if found != 0 {
        Ok((found, false))
    } else if !progman.0.is_null() {
        // Windows 11 24H2: direkt in Progman einbetten.
        Ok((progman.0 as isize, true))
    } else {
        Err("Desktop (Progman) nicht gefunden".into())
    }
}

fn as_hwnd(raw: isize) -> HWND {
    HWND(raw as *mut c_void)
}

/// `embed` (wallura.py:1308-1327).
pub fn embed(
    hwnd: isize,
    parent: isize,
    rect: MonitorRect,
    progman_mode: bool,
) -> Result<(), String> {
    if parent == 0 {
        return Err("Desktop (Progman) nicht gefunden".into());
    }
    let child = as_hwnd(hwnd);
    let parent = as_hwnd(parent);
    unsafe {
        let mut style = GetWindowLongPtrW(child, GWL_STYLE);
        style &= !((WS_POPUP.0
            | WS_CAPTION.0
            | WS_THICKFRAME.0
            | WS_SYSMENU.0
            | WS_MINIMIZEBOX.0
            | WS_MAXIMIZEBOX.0
            | WS_BORDER.0
            | WS_DLGFRAME.0) as isize);
        style |= (WS_CHILD.0 | WS_VISIBLE.0) as isize;
        SetWindowLongPtrW(child, GWL_STYLE, style);

        let mut ex = GetWindowLongPtrW(child, GWL_EXSTYLE);
        ex = (ex | (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) as isize)
            & !((WS_EX_APPWINDOW.0 | WS_EX_WINDOWEDGE.0 | WS_EX_CLIENTEDGE.0) as isize);
        SetWindowLongPtrW(child, GWL_EXSTYLE, ex);

        let _ = SetParent(child, parent);
        place_inner(child, parent, rect, progman_mode);
        let current = GetParent(child).unwrap_or_else(|_| null_hwnd());
        if current != parent {
            return Err("SetParent hat nicht gegriffen".into());
        }
    }
    Ok(())
}

/// `place` (wallura.py:1354-1371) ohne bekannten Elternrahmen.
pub fn place(hwnd_raw: isize, parent: isize, rect: MonitorRect) -> Result<(), String> {
    if parent == 0 {
        return Err("Desktop (Progman) nicht gefunden".into());
    }
    let child = as_hwnd(hwnd_raw);
    let parent = as_hwnd(parent);
    let progman_mode = class_name(parent) == "Progman";
    unsafe {
        place_inner(child, parent, rect, progman_mode);
    }
    Ok(())
}

unsafe fn place_inner(child: HWND, parent: HWND, rect: MonitorRect, progman_mode: bool) {
    let mut point = POINT {
        x: rect.x,
        y: rect.y,
    };
    let _ = ScreenToClient(parent, &mut point);
    let mut insert_after = HWND_TOP;
    if progman_mode {
        // Direkt unter die Icon-Ebene (SHELLDLL_DefView), über das Standardbild.
        if let Ok(view) = FindWindowExW(parent, null_hwnd(), w!("SHELLDLL_DefView"), PCWSTR::null())
        {
            if !view.0.is_null() {
                insert_after = view;
            }
        }
    }
    let _ = SetWindowPos(
        child,
        insert_after,
        point.x,
        point.y,
        rect.width,
        rect.height,
        SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
    );
}

/// `wait_for_shell` (wallura.py:1329-1352).
pub fn wait_for_shell(timeout: Duration) -> bool {
    let end = Instant::now() + timeout;
    while Instant::now() < end {
        let progman = progman();
        if !progman.0.is_null() {
            let tray = unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) };
            if tray.map(|handle| !handle.0.is_null()).unwrap_or(false) {
                let view = unsafe {
                    FindWindowExW(progman, null_hwnd(), w!("SHELLDLL_DefView"), PCWSTR::null())
                };
                if view.map(|handle| !handle.0.is_null()).unwrap_or(false) {
                    return true;
                }
                let mut found: isize = 0;
                unsafe extern "system" fn enum_proc(window: HWND, data: LPARAM) -> BOOL {
                    let found = &mut *(data.0 as *mut isize);
                    let view =
                        FindWindowExW(window, null_hwnd(), w!("SHELLDLL_DefView"), PCWSTR::null());
                    if view.map(|handle| !handle.0.is_null()).unwrap_or(false) {
                        *found = window.0 as isize;
                    }
                    BOOL(1)
                }
                unsafe {
                    let _ = EnumWindows(Some(enum_proc), LPARAM(&mut found as *mut isize as isize));
                }
                if found != 0 {
                    return true;
                }
            }
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    false
}

/// `refresh_wallpaper` (wallura.py:902-907).
pub fn refresh_wallpaper() {
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            None,
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        );
    }
}

// ------------------------------------------------------------------ mpv-Fenster

struct WindowSearch {
    pid: u32,
    found: isize,
}

unsafe extern "system" fn find_mpv_proc(window: HWND, data: LPARAM) -> BOOL {
    let search = &mut *(data.0 as *mut WindowSearch);
    let mut pid = 0u32;
    GetWindowThreadProcessId(window, Some(&mut pid));
    if pid == search.pid
        && class_name(window) == "mpv"
        && IsWindowVisible(window).as_bool()
        && search.found == 0
    {
        search.found = window.0 as isize;
    }
    BOOL(1)
}

/// `_find_window` (wallura.py:1972-1992): Poll alle 150 ms, Frist 30 s.
pub fn find_mpv_window(pid: u32, timeout: Duration) -> Option<isize> {
    let end = Instant::now() + timeout;
    loop {
        let mut search = WindowSearch { pid, found: 0 };
        unsafe {
            let _ = EnumWindows(
                Some(find_mpv_proc),
                LPARAM(&mut search as *mut WindowSearch as isize),
            );
        }
        if search.found != 0 {
            return Some(search.found);
        }
        if Instant::now() >= end {
            return None;
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

// ------------------------------------------------------------------ Pause

const SKIP_CLASSES: [&str; 7] = [
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "mpv",
    "XamlExplorerHostIslandWindow",
    "Windows.UI.Core.CoreWindow",
];

fn skip_class(window: HWND) -> bool {
    let class = class_name(window);
    SKIP_CLASSES.iter().any(|skip| *skip == class)
}

fn window_rect(window: HWND) -> Option<RECT> {
    let mut rect = RECT::default();
    if unsafe { GetWindowRect(window, &mut rect).is_ok() } {
        Some(rect)
    } else {
        None
    }
}

/// `fullscreen_app_active` (wallura.py:1373-1387).
pub fn fullscreen_app_active() -> bool {
    unsafe {
        let window = GetForegroundWindow();
        if window.0.is_null()
            || !IsWindowVisible(window).as_bool()
            || IsIconic(window).as_bool()
            || skip_class(window)
        {
            return false;
        }
        let Some(rect) = window_rect(window) else {
            return false;
        };
        let Some(monitor) = monitor_rect(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST))
        else {
            return false;
        };
        rect.left <= monitor.x
            && rect.top <= monitor.y
            && rect.right >= monitor.x + monitor.width
            && rect.bottom >= monitor.y + monitor.height
    }
}

/// `covered_monitor_rects` (wallura.py:1418-1433): Indizes der Monitore, die
/// ein maximiertes Fenster im Vordergrund verdeckt.
pub fn covered_monitors(monitors: &[MonitorInfo]) -> Vec<usize> {
    unsafe {
        let window = GetForegroundWindow();
        if window.0.is_null()
            || !IsWindowVisible(window).as_bool()
            || IsIconic(window).as_bool()
            || skip_class(window)
            || !IsZoomed(window).as_bool()
        {
            return Vec::new();
        }
        let Some(rect) = monitor_rect(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST)) else {
            return Vec::new();
        };
        monitors
            .iter()
            .enumerate()
            .filter(|(_, m)| m.rect == rect)
            .map(|(index, _)| index)
            .collect()
    }
}

/// `on_battery` (wallura.py:1389-1404).
pub fn on_battery() -> bool {
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe {
        if GetSystemPowerStatus(&mut status).is_err() {
            return false;
        }
    }
    status.ACLineStatus == 0
}

/// `session_locked` (wallura.py:1406-1416).
pub fn session_locked() -> bool {
    unsafe {
        match OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), BOOL(0), DESKTOP_READOBJECTS) {
            Ok(desktop) => {
                let _ = CloseDesktop(desktop);
                false
            }
            // Kein Handle: gesperrt oder sicherer Desktop (UAC).
            Err(_) => true,
        }
    }
}

// ------------------------------------------------------------------ Autostart

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APP_NAME: &str = "Wallura";
const OLD_APP_NAME: &str = "LiveWall";

fn autostart_command() -> String {
    let exe = std::env::current_exe()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| "Wallura.exe".into());
    format!("\"{exe}\" --minimized")
}

/// `set_autostart` (wallura.py:2208-2227).
pub fn set_autostart(enabled: bool) -> Result<(), String> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let result = (|| -> std::io::Result<()> {
        let key = hkcu.open_subkey_with_flags(RUN_KEY, KEY_SET_VALUE)?;
        if enabled {
            key.set_value(APP_NAME, &autostart_command())?;
        } else {
            match key.delete_value(APP_NAME) {
                Ok(()) => {}
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                Err(err) => return Err(err),
            }
        }
        Ok(())
    })();
    result.map_err(|err| format!("Autostart ging nicht: {err}"))
}

/// `migrate_autostart` (wallura.py:2228-2240).
pub fn migrate_autostart() {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let had_old = hkcu
        .open_subkey_with_flags(RUN_KEY, KEY_READ)
        .and_then(|key| key.get_value::<String, _>(OLD_APP_NAME))
        .is_ok();
    if !had_old {
        return;
    }
    if let Ok(key) = hkcu.open_subkey_with_flags(RUN_KEY, KEY_SET_VALUE) {
        let _ = key.delete_value(OLD_APP_NAME);
    }
    let _ = set_autostart(true);
}

/// `is_autostart` (wallura.py:2242-2247): nur die Existenz des Werts zählt.
pub fn is_autostart() -> bool {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};
    use winreg::RegKey;
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN_KEY, KEY_READ)
        .and_then(|key| key.get_value::<String, _>(APP_NAME))
        .is_ok()
}

// ------------------------------------------------------------------ DPAPI

const TOKEN_PREFIX: &str = "dpapi:";

fn blob(data: &mut [u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_mut_ptr(),
    }
}

fn free_blob(data: &CRYPT_INTEGER_BLOB) {
    if !data.pbData.is_null() {
        unsafe {
            let _ = LocalFree(HLOCAL(data.pbData as *mut c_void));
        }
    }
}

/// `protect` (wallura_admin.py:65-77): `dpapi:<base64>` oder leer.
pub fn protect(text: &str) -> String {
    use base64::Engine;
    if text.is_empty() {
        return String::new();
    }
    let description = wide("Wallura Admin-Token");
    let mut input = text.as_bytes().to_vec();
    let mut output = CRYPT_INTEGER_BLOB::default();
    let ok = unsafe {
        CryptProtectData(
            &blob(&mut input),
            PCWSTR(description.as_ptr()),
            None,
            None,
            None,
            0,
            &mut output,
        )
        .is_ok()
    };
    if !ok {
        return String::new();
    }
    let bytes = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) };
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    free_blob(&output);
    format!("{TOKEN_PREFIX}{encoded}")
}

/// `unprotect` (wallura_admin.py:80-89).
pub fn unprotect(value: &str) -> String {
    use base64::Engine;
    let Some(encoded) = value.strip_prefix(TOKEN_PREFIX) else {
        return String::new();
    };
    let Ok(mut raw) = base64::engine::general_purpose::STANDARD.decode(encoded) else {
        return String::new();
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    let ok = unsafe {
        CryptUnprotectData(&blob(&mut raw), None, None, None, None, 0, &mut output).is_ok()
    };
    if !ok {
        return String::new();
    }
    let bytes = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) };
    let text = String::from_utf8_lossy(bytes).to_string();
    free_blob(&output);
    text
}

// ------------------------------------------------------------------ Prozess

static MUTEX: OnceLock<isize> = OnceLock::new();
static JOB: OnceLock<isize> = OnceLock::new();

/// `main` (wallura.py:6771-6774): `false`, wenn Wallura schon läuft.
pub fn single_instance() -> bool {
    unsafe {
        match CreateMutexW(None, BOOL(0), w!("Local\\Wallura_SingleInstance")) {
            Ok(handle) => {
                if GetLastError() == ERROR_ALREADY_EXISTS {
                    let _ = CloseHandle(handle);
                    return false;
                }
                // Handle bleibt für die Lebensdauer des Prozesses offen.
                let _ = MUTEX.set(handle.0 as isize);
                true
            }
            Err(_) => true,
        }
    }
}

fn job_handle() -> Option<HANDLE> {
    if let Some(raw) = JOB.get() {
        return Some(HANDLE(*raw as *mut c_void));
    }
    unsafe {
        let job = CreateJobObjectW(None, PCWSTR::null()).ok()?;
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            &info as *const _ as *const c_void,
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        )
        .is_err()
        {
            let _ = CloseHandle(job);
            return None;
        }
        let _ = JOB.set(job.0 as isize);
        Some(job)
    }
}

/// `_add_to_job` (wallura.py:2183-2193): mpv stirbt mit Wallura.
pub fn assign_to_kill_job(child: &std::process::Child) {
    let Some(job) = job_handle() else { return };
    let process = HANDLE(child.as_raw_handle());
    unsafe {
        let _ = AssignProcessToJobObject(job, process);
    }
}

/// Blendet ein Fenster aus (für nicht mehr gebrauchte mpv-Fenster).
pub fn hide_window(window: isize) {
    unsafe {
        let _ = ShowWindow(as_hwnd(window), SW_HIDE);
    }
}

/// `_tail` der mpv-Logs (wallura.py:2064-2068): letzte drei Zeilen.
pub fn log_tail(path: &std::path::Path) -> String {
    let Ok(text) = std::fs::read_to_string(path) else {
        return String::new();
    };
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    lines[lines.len().saturating_sub(3)..].join(" ")
}

// ------------------------------------------------------------ Taskleiste (Punkt 4)
//
// Vorlage: wallura.py:939-1061 (`_APPBARDATA`, `taskbar_state`, `taskbar_set`,
// `hicon_to_image`, `dock_windows`) und wallura_glass.py:127 (`no_activate`).

const ABM_GETSTATE: u32 = 0x0000_0004;
const ABM_SETSTATE: u32 = 0x0000_000A;
/// `ABS_AUTOHIDE` – Windows-Leiste blendet sich aus.
pub const ABS_AUTOHIDE: i32 = 0x1;
/// `ABS_ALWAYSONTOP` – Windows-Leiste bleibt immer vorne.
pub const ABS_ALWAYSONTOP: i32 = 0x2;

fn appbar() -> windows::Win32::UI::Shell::APPBARDATA {
    windows::Win32::UI::Shell::APPBARDATA {
        cbSize: std::mem::size_of::<windows::Win32::UI::Shell::APPBARDATA>() as u32,
        ..Default::default()
    }
}

/// `taskbar_state` (wallura.py:950-958).
pub fn taskbar_state() -> Option<i32> {
    let mut data = appbar();
    let value = unsafe { windows::Win32::UI::Shell::SHAppBarMessage(ABM_GETSTATE, &mut data) };
    // 0 bedeutet „kein Zustand gelesen“; dann setzt der Aufrufer den Rückfall.
    if value == 0 {
        None
    } else {
        Some(value as i32)
    }
}

/// `taskbar_set` (wallura.py:960-970): `ABS_AUTOHIDE|ABS_ALWAYSONTOP` blendet aus.
pub fn taskbar_set(bits: i32) -> bool {
    let mut data = appbar();
    data.lParam = LPARAM(bits as isize);
    unsafe {
        windows::Win32::UI::Shell::SHAppBarMessage(ABM_SETSTATE, &mut data);
    }
    true
}

/// `glass.no_activate` (wallura_glass.py:127-150): kein Fokusklau, kein Eintrag
/// in Alt-Tab oder in der Windows-Taskleiste.
pub fn no_activate(hwnd_raw: isize) {
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, GWL_EXSTYLE, HWND_TOP, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOSIZE,
    };
    let window = as_hwnd(hwnd_raw);
    unsafe {
        let mut ex = GetWindowLongPtrW(window, GWL_EXSTYLE);
        ex = (ex | (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize)
            & !(WS_EX_APPWINDOW.0 as isize);
        SetWindowLongPtrW(window, GWL_EXSTYLE, ex);
        let _ = SetWindowPos(
            window,
            HWND_TOP,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

/// Wie `no_activate`, aber über den Fenstertitel – die Tauri-Fenster werden
/// damit ohne Zugriff auf ihr Handle eingerichtet.
pub fn no_activate_title(title: &str) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
    let wanted = wide(title);
    match unsafe { FindWindowW(PCWSTR::null(), PCWSTR(wanted.as_ptr())) } {
        Ok(window) if !window.0.is_null() => {
            no_activate(window.0 as isize);
            true
        }
        _ => false,
    }
}

fn window_text(window: HWND) -> String {
    use windows::Win32::UI::WindowsAndMessaging::GetWindowTextW;
    let mut buf = [0u16; 512];
    let len = unsafe { GetWindowTextW(window, &mut buf) };
    if len <= 0 {
        String::new()
    } else {
        String::from_utf16_lossy(&buf[..len as usize])
    }
}

struct DockSearch {
    limit: usize,
    own: u32,
    seen: Vec<u32>,
    found: Vec<crate::DockApp>,
}

unsafe extern "system" fn dock_proc(window: HWND, data: LPARAM) -> BOOL {
    use windows::Win32::UI::WindowsAndMessaging::{GetWindow, GWL_EXSTYLE, GW_OWNER};
    let search = &mut *(data.0 as *mut DockSearch);
    if search.found.len() >= search.limit {
        return BOOL(0);
    }
    if !IsWindowVisible(window).as_bool() {
        return BOOL(1);
    }
    let title = window_text(window);
    if title.is_empty() || skip_class(window) {
        return BOOL(1);
    }
    // Fenster mit Besitzer (Dialoge) gehören zum Hauptfenster.
    if !GetWindow(window, GW_OWNER).unwrap_or_else(|_| null_hwnd()).0.is_null() {
        return BOOL(1);
    }
    let ex = GetWindowLongPtrW(window, GWL_EXSTYLE);
    if ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) as isize != 0 {
        return BOOL(1);
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(window, Some(&mut pid));
    if pid == 0 || pid == search.own || search.seen.contains(&pid) {
        return BOOL(1);
    }
    search.seen.push(pid);
    search.found.push(crate::DockApp {
        hwnd: window.0 as isize,
        pid,
        title,
    });
    BOOL(1)
}

/// `dock_windows` (wallura.py:1029-1061): ein Eintrag pro Programm, höchstens
/// `limit` (2.3.0: 8).
pub fn dock_apps(limit: usize) -> Vec<crate::DockApp> {
    let mut search = DockSearch {
        limit,
        own: std::process::id(),
        seen: Vec::new(),
        found: Vec::new(),
    };
    unsafe {
        let _ = EnumWindows(
            Some(dock_proc),
            LPARAM(&mut search as *mut DockSearch as isize),
        );
    }
    search.found
}

/// Symbol eines Fensters als RGBA (BGRA aus Windows gedreht).
///
/// Vorlage `hicon_to_image` (wallura.py:972-1010): 2.3.0 zeichnet das Symbol mit
/// `DrawIconEx` in ein 32-Bit-Bild; hier liest `GetDIBits` dieselben Pixel aus
/// der Bitmap des Symbols. Die Größe kommt von Windows (meist 32×32); die App
/// skaliert sie auf die Leiste.
pub fn app_icon_rgba(hwnd_raw: isize) -> Option<(Vec<u8>, u32, u32)> {
    use windows::Win32::Graphics::Gdi::{
        DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO, BITMAPINFOHEADER,
        DIB_RGB_COLORS,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetIconInfo, SendMessageTimeoutW, ICONINFO, SMTO_ABORTIFHUNG, WM_GETICON,
    };
    const ICON_BIG: usize = 1;
    const ICON_SMALL2: usize = 2;
    let window = as_hwnd(hwnd_raw);
    let mut raw = 0isize;
    for which in [ICON_BIG, ICON_SMALL2] {
        let result = unsafe {
            SendMessageTimeoutW(
                window,
                WM_GETICON,
                WPARAM(which),
                LPARAM(0),
                SMTO_ABORTIFHUNG,
                120,
                None,
            )
        };
        raw = result.0 as isize;
        if raw != 0 {
            break;
        }
    }
    if raw == 0 {
        return None;
    }
    let icon = windows::Win32::UI::WindowsAndMessaging::HICON(raw as *mut c_void);
    let mut info = ICONINFO::default();
    if unsafe { GetIconInfo(icon, &mut info) }.is_err() || info.hbmColor.is_invalid() {
        return None;
    }
    let mut bitmap = BITMAP::default();
    let copied = unsafe {
        GetObjectW(
            windows::Win32::Graphics::Gdi::HGDIOBJ(info.hbmColor.0),
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bitmap as *mut BITMAP as *mut c_void),
        )
    };
    if copied == 0 || bitmap.bmWidth <= 0 || bitmap.bmHeight <= 0 {
        unsafe {
            let _ = DeleteObject(windows::Win32::Graphics::Gdi::HGDIOBJ(info.hbmColor.0));
            let _ = DeleteObject(windows::Win32::Graphics::Gdi::HGDIOBJ(info.hbmMask.0));
        }
        return None;
    }
    let width = bitmap.bmWidth as u32;
    let height = bitmap.bmHeight as u32;
    let mut header = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: bitmap.bmWidth,
            // negatives Vorzeichen: Zeilen von oben nach unten
            biHeight: -bitmap.bmHeight,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: 0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    let dc = unsafe { windows::Win32::Graphics::Gdi::GetDC(null_hwnd()) };
    let lines = unsafe {
        GetDIBits(
            dc,
            info.hbmColor,
            0,
            height,
            Some(pixels.as_mut_ptr() as *mut c_void),
            &mut header,
            DIB_RGB_COLORS,
        )
    };
    unsafe {
        windows::Win32::Graphics::Gdi::ReleaseDC(null_hwnd(), dc);
        let _ = DeleteObject(windows::Win32::Graphics::Gdi::HGDIOBJ(info.hbmColor.0));
        let _ = DeleteObject(windows::Win32::Graphics::Gdi::HGDIOBJ(info.hbmMask.0));
    }
    if lines == 0 {
        return None;
    }
    // BGRA -> RGBA; ohne Alpha-Kanal aus der Maske ableiten.
    let has_alpha = pixels.chunks_exact(4).any(|pixel| pixel[3] != 0);
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.swap(0, 2);
        if !has_alpha {
            let empty = pixel[0] == 0 && pixel[1] == 0 && pixel[2] == 0;
            pixel[3] = if empty { 0 } else { 255 };
        }
    }
    Some((pixels, width, height))
}

/// `_bar_switch` (wallura.py:6174-6190): nach vorn holen oder aktives
/// Fenster minimieren.
pub fn switch_window(hwnd_raw: isize) {
    use windows::Win32::UI::WindowsAndMessaging::{IsWindow, SetForegroundWindow, SW_MINIMIZE, SW_RESTORE};
    let window = as_hwnd(hwnd_raw);
    unsafe {
        if !IsWindow(window).as_bool() {
            return;
        }
        if GetForegroundWindow() == window {
            let _ = ShowWindow(window, SW_MINIMIZE);
            return;
        }
        if IsIconic(window).as_bool() {
            let _ = ShowWindow(window, SW_RESTORE);
        }
        let _ = SetForegroundWindow(window);
    }
}

pub fn foreground_window() -> isize {
    unsafe { GetForegroundWindow().0 as isize }
}

struct WorkAreaSearch {
    areas: Vec<(bool, MonitorRect)>,
}

unsafe extern "system" fn work_area_proc(
    hmon: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    data: LPARAM,
) -> BOOL {
    let search = &mut *(data.0 as *mut WorkAreaSearch);
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if GetMonitorInfoW(hmon, &mut info).as_bool() {
        let r = info.rcWork;
        search.areas.push((
            info.dwFlags & MONITORINFOF_PRIMARY != 0,
            MonitorRect {
                x: r.left,
                y: r.top,
                width: r.right - r.left,
                height: r.bottom - r.top,
            },
        ));
    }
    BOOL(1)
}

/// Arbeitsbereich eines Monitors (ohne Windows-Leiste) – `rcWork`.
pub fn work_area(index: usize) -> Option<MonitorRect> {
    let mut search = WorkAreaSearch { areas: Vec::new() };
    unsafe {
        let _ = EnumDisplayMonitors(
            HDC(std::ptr::null_mut()),
            None,
            Some(work_area_proc),
            LPARAM(&mut search as *mut WorkAreaSearch as isize),
        );
    }
    search
        .areas
        .sort_by_key(|(primary, rect)| (!*primary, rect.x, rect.y));
    search.areas.get(index).map(|(_, rect)| *rect)
}

/// `os.startfile` (wallura.py:6450): Standardprogramm für eine Adresse öffnen.
pub fn open_uri(uri: &str) -> bool {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let operation = wide("open");
    let target = wide(uri);
    let result = unsafe {
        ShellExecuteW(
            null_hwnd(),
            PCWSTR(operation.as_ptr()),
            PCWSTR(target.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    result.0 as usize > 32
}

/// Medientaste drücken – Rückfall ohne SMTC (wallura_media.py:40, 88).
pub fn media_key(key: u8) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYEVENTF_KEYUP};
    unsafe {
        keybd_event(key, 0, Default::default(), 0);
        keybd_event(key, 0, KEYEVENTF_KEYUP, 0);
    }
    true
}

#[allow(dead_code)]
fn _keep_types(_: LRESULT) {}
