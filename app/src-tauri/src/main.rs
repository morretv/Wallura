#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Wallura – Rust/Tauri-Fassung von 2.3.0.

mod bar;
mod commands;
mod dashboard;
mod desk_assets;
mod icons;
mod media;
mod state;
mod wallpaper;

use std::time::Duration;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{Emitter, Manager, WindowEvent};
use wallura_core::paths::Paths;
use wallura_win as win;

use state::{AppState, WallpaperCmd};

fn main() {
    win::enable_dpi_awareness();
    if !win::single_instance() {
        // 2.3.0 kehrt beim zweiten Start sofort zurück (wallura.py:6771-6774).
        return;
    }

    let fallback = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let data = Paths::data_dir(&fallback);
    let legacy = Paths::legacy_dir(&fallback);
    wallura_core::paths::migrate_legacy_dir(&legacy, &data);
    let paths = Paths::new(data);
    let minimized = std::env::args().any(|arg| arg == "--minimized");
    let state = AppState::new(paths);

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .setup(move |app| {
            wallpaper::start(app.handle().clone());
            build_tray(app.handle())?;
            // Schwebende Taskleiste (Punkt 4) und Handy-Dashboard (Punkt 5);
            // beide sind standardmäßig aus und richten sich nach den
            // Einstellungen aus 2.3.0.
            bar::init(app.handle());
            dashboard::init(app.handle());
            // Symbol in der Größe, die die aktuelle Skalierung braucht.
            icons::refresh(app.handle());
            if !minimized {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            start_background(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::state,
            commands::set_setting,
            commands::thumb,
            commands::add_files,
            commands::add_link,
            commands::remove_item,
            commands::rename_item,
            commands::toggle_fav,
            commands::apply_item,
            commands::apply_all,
            commands::stop_all,
            commands::toggle_pause,
            commands::next_wallpaper,
            commands::random_wallpaper,
            commands::random_favorite,
            commands::screenshot,
            commands::download_item,
            commands::remake_thumbs,
            commands::desk_background,
            commands::desk_set_background,
            commands::desk_pick_background,
            commands::desk_apply,
            commands::desk_export,
            commands::desk_stop,
            commands::export_library,
            commands::import_library,
            commands::remove_duplicates,
            commands::remove_favorites,
            commands::open_data_dir,
            commands::quit_app,
            commands::login,
            commands::logout,
            commands::create_account,
            commands::change_password,
            commands::admin_login,
            commands::admin_logout,
            commands::admin_accounts,
            commands::admin_action,
            commands::install_tools,
            commands::check_updates,
            commands::install_update,
            bar::bar_state,
            bar::bar_icon,
            bar::bar_action,
            bar::bar_drag,
            dashboard::dash_state,
            dashboard::dash_start,
            dashboard::dash_stop,
            dashboard::dash_pair_code,
            dashboard::dash_revoke,
            dashboard::dash_allow,
            dashboard::dash_set_apps,
            dashboard::dash_firewall,
        ])
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("Wallura konnte nicht starten");
}

fn build_tray(app: &tauri::AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Wallura öffnen", true, None::<&str>)?;
    let login = MenuItem::with_id(app, "login", "Anmelden / Abmelden", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause", "Pause / Fortsetzen", true, None::<&str>)?;
    let next = MenuItem::with_id(app, "next", "Nächstes Wallpaper", true, None::<&str>)?;
    let favorite = MenuItem::with_id(app, "favorite", "★ Nächstes Favorit", true, None::<&str>)?;
    let random = MenuItem::with_id(app, "random", "🎲 Zufälliges Wallpaper", true, None::<&str>)?;
    let stop = MenuItem::with_id(app, "stop", "Wallpaper stoppen", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Beenden", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[&open, &login, &pause, &next, &favorite, &random, &stop, &separator, &quit],
    )?;
    // 2.3.0 färbt das Symbol nach `cfg["icon"]` und zeichnet es in jeder
    // Größe neu (make_icon); hier kommen die fertigen Größen aus
    // tools/make_icons.py – passend zur Skalierung des Hauptbildschirms.
    let style = app
        .try_state::<AppState>()
        .map(|state| state.inner.lock().unwrap().cfg.icon.clone())
        .unwrap_or_else(|| "Blau".to_string());
    let scale = app
        .primary_monitor()
        .ok()
        .flatten()
        .map(|monitor| monitor.scale_factor())
        .unwrap_or(1.0);
    let icon = icons::image(&style, scale);
    TrayIconBuilder::with_id("main")
        .icon(icon)
        .tooltip("Wallura")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_window(app),
            "login" => {
                show_window(app);
                let _ = app.emit("open-login", ());
            }
            "pause" => {
                if let Some(state) = app.try_state::<AppState>() {
                    state.inner.lock().unwrap().send(WallpaperCmd::TogglePause);
                }
            }
            "next" => {
                if let Some(state) = app.try_state::<AppState>() {
                    state.inner.lock().unwrap().send(WallpaperCmd::Next);
                }
            }
            "favorite" => {
                if let Some(state) = app.try_state::<AppState>() {
                    state
                        .inner
                        .lock()
                        .unwrap()
                        .send(WallpaperCmd::Random { only_fav: true });
                }
            }
            "random" => {
                if let Some(state) = app.try_state::<AppState>() {
                    state
                        .inner
                        .lock()
                        .unwrap()
                        .send(WallpaperCmd::Random { only_fav: false });
                }
            }
            "stop" => {
                if let Some(state) = app.try_state::<AppState>() {
                    state.inner.lock().unwrap().send(WallpaperCmd::StopAll);
                }
            }
            "quit" => {
                commands::quit_app(app.clone()).ok();
            }
            _ => {}
        })
        .build(app)?;
    Ok(())
}

fn show_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Adminprüfung beim Start, Updateprüfung nach 20 s und alle 6 Stunden.
fn start_background(app: tauri::AppHandle) {
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(20));
        loop {
            let auto = {
                let state = handle.state::<AppState>();
                let inner = state.inner.lock().unwrap();
                inner.cfg.auto_update
            };
            if auto {
                let _ = tauri::async_runtime::block_on(commands::check_updates(handle.clone()));
            }
            std::thread::sleep(Duration::from_secs(6 * 3600));
        }
    });

    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(2));
        let has_token = {
            let state = app.state::<AppState>();
            let inner = state.inner.lock().unwrap();
            inner.admin.has_token()
        };
        if !has_token {
            return;
        }
        let ok = {
            let state = app.state::<AppState>();
            let mut inner = state.inner.lock().unwrap();
            inner.admin.check()
        };
        if ok {
            let _ = tauri::async_runtime::block_on(commands::admin_accounts(app.clone()));
        } else {
            let state = app.state::<AppState>();
            let mut inner = state.inner.lock().unwrap();
            inner.forget_admin_token();
            inner.set_status("Die Administrator-Anmeldung ist abgelaufen – bitte neu anmelden.");
            drop(inner);
            wallpaper::emit(&app);
        }
    });
}
