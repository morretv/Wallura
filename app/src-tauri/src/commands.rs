//! Befehle der Oberfläche (`invoke(...)` in app/ui/app.js).

use std::path::PathBuf;
use std::time::Duration;

use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::DialogExt;
use wallura_core::accounts::{self, AccountError};
use wallura_core::config::Config;
use wallura_core::library::{
    clean_title, export_file, import_items, link_item, normalize_link,
    remove_duplicates as dedupe_library, remove_favorites as drop_all_favorites, Item,
};
use wallura_core::update;
use wallura_core::{APP_VERSION, GITHUB_REPO};
use wallura_win as win;

use crate::media;
use crate::state::{AppState, WallpaperCmd};
use crate::wallpaper::{emit, open_dir};

fn lock(app: &AppHandle) -> std::sync::MutexGuard<'_, crate::state::Inner> {
    let state: tauri::State<'_, AppState> = app.state::<AppState>();
    state.inner().inner.lock().unwrap()
}

fn error_text(err: String) -> String {
    err
}

#[tauri::command]
pub fn state(app: AppHandle) -> Value {
    lock(&app).state_json()
}

/// Einen Schlüssel (auch `bar.on`) setzen und die passende Aktion auslösen.
#[tauri::command]
pub fn set_setting(app: AppHandle, key: String, value: Value) -> Result<(), String> {
    let mut restart = false;
    let mut volume = None;
    let mut autostart = None;
    {
        let mut inner = lock(&app);
        let mut raw = serde_json::to_value(&inner.cfg).map_err(|e| e.to_string())?;
        set_path(&mut raw, &key, value)?;
        inner.cfg = Config::from_value(&raw);
        inner.save();
        match key.as_str() {
            // Symbol (Fenster, Taskleiste, Infobereich) folgt der Farbwahl
            // wie in 2.3.0 (`on_icon`).
            "icon" => crate::icons::refresh(&app),
            // Leiste sofort neu aufbauen (Position, Größe, Taskleiste).
            key if key.starts_with("bar.") => crate::bar::refresh(&app),
            "volume" => volume = Some(inner.cfg.volume),
            "autostart" => autostart = Some(inner.cfg.autostart),
            "fit" | "fps_limit" | "speed" | "flip" | "rotate180" | "grayscale" | "brightness"
            | "quality" => restart = !inner.playing.is_empty(),
            _ => {}
        }
        if key == "autostart" {
            if let Err(err) = win::set_autostart(inner.cfg.autostart) {
                inner.set_status(format!("Autostart ging nicht: {err}"));
                inner.cfg.autostart = win::is_autostart();
                inner.save();
            }
        }
    }
    if let Some(volume) = volume {
        lock(&app).send(WallpaperCmd::Volume(volume));
    }
    if restart {
        lock(&app).send(WallpaperCmd::RestartPlaying);
    }
    let _ = autostart;
    emit(&app);
    Ok(())
}

fn set_path(root: &mut Value, key: &str, value: Value) -> Result<(), String> {
    let parts: Vec<&str> = key.split('.').collect();
    if parts.is_empty() || parts.iter().any(|p| p.is_empty()) {
        return Err("Ungültiger Schlüssel.".into());
    }
    let mut node = root;
    for part in &parts[..parts.len() - 1] {
        let object = node
            .as_object_mut()
            .ok_or_else(|| "Ungültiger Schlüssel.".to_string())?;
        node = object
            .entry((*part).to_string())
            .or_insert_with(|| json!({}));
    }
    let object = node
        .as_object_mut()
        .ok_or_else(|| "Ungültiger Schlüssel.".to_string())?;
    object.insert(parts[parts.len() - 1].to_string(), value);
    Ok(())
}

/// Vorschaubild einer Karte als data-URI. Die WebView2 lädt keine Dateipfade,
/// deshalb holt die Oberfläche das Bild über diesen Befehl.
#[tauri::command]
pub fn thumb(app: AppHandle, id: String) -> Option<String> {
    let path = lock(&app).paths.thumb(&id);
    let bytes = std::fs::read(path).ok()?;
    Some(wallura_core::util::jpeg_data_uri(&bytes))
}

#[tauri::command]
pub async fn add_files(app: AppHandle) -> Result<(), String> {
    let picked = app
        .dialog()
        .file()
        .set_title("Wallpaper auswählen")
        .add_filter(
            "Videos & Bilder",
            &[
                "mp4", "webm", "mkv", "mov", "avi", "m4v", "gif", "jpg", "jpeg", "png", "webp",
                "bmp",
            ],
        )
        .add_filter("Alle Dateien", &["*"])
        .blocking_pick_files();
    let Some(paths) = picked else {
        return Ok(());
    };
    let mut added = Vec::new();
    {
        let mut inner = lock(&app);
        for file in paths {
            let path = file.to_string();
            let item = Item::new_local(&path);
            added.push(item.id.clone());
            inner.cfg.items.push(item);
        }
        inner.save();
        inner.set_status(format!("{} Wallpaper hinzugefügt.", added.len()));
    }
    emit(&app);
    let handle = app.clone();
    std::thread::spawn(move || {
        for id in added {
            remake_one(&handle, &id);
        }
    });
    Ok(())
}

fn remake_one(app: &AppHandle, id: &str) {
    let (item, mpv, thumbs) = {
        let inner = lock(app);
        (
            inner.cfg.items.iter().find(|i| i.id == id).cloned(),
            inner.mpv.clone(),
            inner.paths.thumbs(),
        )
    };
    if let Some(item) = item {
        media::make_thumb(mpv.as_deref(), &item, &thumbs);
        emit(app);
    }
}

#[tauri::command]
pub fn add_link(app: AppHandle, url: String) -> Result<(), String> {
    let mut inner = lock(&app);
    let (link, kind) = normalize_link(&url, &inner.cfg.items).map_err(|e| e.text().to_string())?;
    let item = link_item(&link, kind);
    let id = item.id.clone();
    inner.cfg.items.push(item);
    inner.save();
    inner.set_status(format!("Link hinzugefügt: {link}"));
    drop(inner);
    emit(&app);

    let handle = app.clone();
    std::thread::spawn(move || {
        if let Some((title, thumb)) = media::fetch_meta(&link) {
            let thumbs = lock(&handle).paths.thumbs();
            {
                let mut inner = lock(&handle);
                if let Some(item) = inner.cfg.items.iter_mut().find(|i| i.id == id) {
                    item.title = title;
                }
                inner.save();
            }
            if let Some(thumb) = thumb {
                media::download_thumb(&thumb, &thumbs.join(format!("{id}.jpg")));
            }
            emit(&handle);
        }
    });
    Ok(())
}

#[tauri::command]
pub fn remove_item(app: AppHandle, id: String) -> Result<(), String> {
    let mut inner = lock(&app);
    let Some(item) = inner.cfg.items.iter().find(|i| i.id == id).cloned() else {
        return Ok(());
    };
    inner.cfg.items.retain(|i| i.id != id);
    inner.cfg.assign.retain(|_, value| value != &id);
    let _ = std::fs::remove_file(inner.paths.thumb(&id));
    if item.kind == "local" && media::is_in_downloads(&item.src, &inner.paths.downloads()) {
        let _ = std::fs::remove_file(&item.src);
    }
    let playing = inner.playing.iter().any(|p| p.id == id);
    inner.save();
    inner.set_status(format!("Entfernt: {}", item.title));
    if playing {
        inner.send(WallpaperCmd::StopAll);
    }
    drop(inner);
    emit(&app);
    Ok(())
}

#[tauri::command]
pub fn rename_item(app: AppHandle, id: String, title: String) -> Result<(), String> {
    let title = clean_title(&title).map_err(|e| e.text().to_string())?;
    let mut inner = lock(&app);
    if let Some(item) = inner.cfg.items.iter_mut().find(|i| i.id == id) {
        item.title = title.clone();
    }
    inner.save();
    inner.set_status(format!("Titel geändert: {title}"));
    drop(inner);
    emit(&app);
    Ok(())
}

#[tauri::command]
pub fn toggle_fav(app: AppHandle, id: String) -> Result<(), String> {
    let mut inner = lock(&app);
    let mut text = String::new();
    if let Some(item) = inner.cfg.items.iter_mut().find(|i| i.id == id) {
        item.fav = !item.fav;
        text = if item.fav {
            format!("Zu Favoriten hinzugefügt: {}", item.title)
        } else {
            format!("Aus Favoriten entfernt: {}", item.title)
        };
    }
    inner.save();
    inner.set_status(text);
    drop(inner);
    emit(&app);
    Ok(())
}

#[tauri::command]
pub fn apply_item(app: AppHandle, id: String) -> Result<(), String> {
    let inner = lock(&app);
    inner.send(WallpaperCmd::Apply { id, all: false });
    Ok(())
}

#[tauri::command]
pub fn apply_all(app: AppHandle, id: String) -> Result<(), String> {
    {
        let mut inner = lock(&app);
        inner.cfg.monitor = "all".into();
        inner.save();
        inner.send(WallpaperCmd::Apply { id, all: true });
    }
    Ok(())
}

#[tauri::command]
pub fn stop_all(app: AppHandle) -> Result<(), String> {
    lock(&app).send(WallpaperCmd::StopAll);
    Ok(())
}

#[tauri::command]
pub fn toggle_pause(app: AppHandle) -> Result<(), String> {
    lock(&app).send(WallpaperCmd::TogglePause);
    Ok(())
}

#[tauri::command]
pub fn next_wallpaper(app: AppHandle) -> Result<(), String> {
    lock(&app).send(WallpaperCmd::Next);
    Ok(())
}

#[tauri::command]
pub fn random_wallpaper(app: AppHandle) -> Result<(), String> {
    lock(&app).send(WallpaperCmd::Random { only_fav: false });
    Ok(())
}

#[tauri::command]
pub fn random_favorite(app: AppHandle) -> Result<(), String> {
    lock(&app).send(WallpaperCmd::Random { only_fav: true });
    Ok(())
}

#[tauri::command]
pub fn screenshot(app: AppHandle) -> Result<(), String> {
    lock(&app).send(WallpaperCmd::Screenshot);
    Ok(())
}

#[tauri::command]
pub fn download_item(app: AppHandle, id: String) -> Result<(), String> {
    let (item, ytdlp, ffmpeg, downloads, quality) = {
        let inner = lock(&app);
        let item = inner
            .cfg
            .items
            .iter()
            .find(|i| i.id == id)
            .cloned()
            .ok_or_else(|| "Das Wallpaper gibt es nicht mehr.".to_string())?;
        (
            item,
            inner.ytdlp.clone(),
            media::tool("ffmpeg", &inner.paths.tools()),
            inner.paths.downloads(),
            inner.cfg.quality.clone(),
        )
    };
    if item.kind == "local" {
        return Ok(());
    }
    {
        let mut inner = lock(&app);
        if inner
            .download
            .as_ref()
            .map(|(running, _)| running == &id)
            .unwrap_or(false)
        {
            return Err("Für dieses Wallpaper läuft schon ein Download.".into());
        }
        inner.download = Some((id.clone(), 0));
        inner.set_status(format!("Lade „{}“ herunter …", item.title));
    }
    emit(&app);

    let handle = app.clone();
    std::thread::spawn(move || {
        let result = if is_direct_media(&item.src) {
            direct_download(&handle, &item, &downloads)
        } else {
            ytdlp_download(&handle, &item, ytdlp.as_deref(), ffmpeg.as_deref(), &downloads, &quality)
        };
        match result {
            Ok(path) => {
                let mut inner = lock(&handle);
                if let Some(entry) = inner.cfg.items.iter_mut().find(|i| i.id == item.id) {
                    entry.extra.insert("origin".into(), Value::String(entry.src.clone()));
                    entry.src = path.to_string_lossy().to_string();
                    entry.kind = "local".into();
                    if entry.title.is_empty() {
                        entry.title = item.title.clone();
                    }
                }
                inner.download = None;
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                inner.set_status(format!("Heruntergeladen: {name} (offline nutzbar)"));
                inner.save();
                drop(inner);
                remake_one(&handle, &item.id);
                emit(&handle);
            }
            Err(err) => {
                let mut inner = lock(&handle);
                inner.download = None;
                inner.set_status(format!("Download fehlgeschlagen: {err}"));
                drop(inner);
                emit(&handle);
            }
        }
    });
    Ok(())
}

fn is_direct_media(url: &str) -> bool {
    let path = url.split(['?', '#']).next().unwrap_or(url).to_lowercase();
    [".mp4", ".webm", ".mkv", ".mov", ".avi", ".m4v", ".gif", ".jpg", ".jpeg", ".png", ".webp", ".bmp"]
        .iter()
        .any(|ext| path.ends_with(ext))
}

fn direct_download(
    app: &AppHandle,
    item: &Item,
    downloads: &std::path::Path,
) -> Result<PathBuf, String> {
    let extension = std::path::Path::new(&item.src)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("mp4")
        .to_string();
    let target = downloads.join(format!("{}.{}", item.id, extension));
    let part = downloads.join(format!("{}.part", item.id));
    let agent = wallura_core::http::agent_secs(30);
    let response = agent.get(&item.src).call().map_err(|e| e.to_string())?;
    let total: Option<u64> = response
        .header("Content-Length")
        .and_then(|v| v.parse().ok());
    let mut reader = response.into_reader();
    let mut file = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut done = 0u64;
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        use std::io::{Read, Write};
        let read = reader.read(&mut buffer).map_err(|e| e.to_string())?;
        if read == 0 {
            break;
        }
        file.write_all(&buffer[..read]).map_err(|e| e.to_string())?;
        done += read as u64;
        if let Some(total) = total.filter(|t| *t > 0) {
            let percent = (done * 100 / total).min(100) as u8;
            {
                let mut inner = lock(app);
                if let Some((_, current)) = inner.download.as_mut() {
                    *current = percent;
                }
            }
            let _ = app.emit("progress", json!(percent));
        }
    }
    drop(file);
    std::fs::rename(&part, &target).map_err(|e| {
        let _ = std::fs::remove_file(&part);
        e.to_string()
    })?;
    Ok(target)
}

fn ytdlp_download(
    app: &AppHandle,
    item: &Item,
    ytdlp: Option<&std::path::Path>,
    ffmpeg: Option<&std::path::Path>,
    downloads: &std::path::Path,
    quality: &str,
) -> Result<PathBuf, String> {
    let ytdlp = ytdlp.ok_or_else(|| {
        "yt-dlp fehlt – bitte unter Einstellungen auf „Tools installieren“ klicken.".to_string()
    })?;
    let template = downloads.join(format!("{}.%(ext)s", item.id));
    let args = media::ytdlp_args(&item.src, quality, &template, ffmpeg);
    let mut child = std::process::Command::new(ytdlp)
        .args(&args)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    media::kill_job(&child);
    if let Some(stdout) = child.stdout.take() {
        use std::io::{BufRead, BufReader};
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(percent) = media::percent_from_line(&line) {
                {
                    let mut inner = lock(app);
                    if let Some((_, current)) = inner.download.as_mut() {
                        *current = percent;
                    }
                }
                let _ = app.emit("progress", json!(percent));
            }
        }
    }
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    if !output.status.success() {
        let text = String::from_utf8_lossy(&output.stderr)
            .lines()
            .next_back()
            .unwrap_or("yt-dlp ist fehlgeschlagen")
            .to_string();
        for entry in std::fs::read_dir(downloads).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with(&format!("{}.", item.id)) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
        return Err(text);
    }
    let mut found = None;
    for entry in std::fs::read_dir(downloads).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with(&format!("{}.", item.id)) && !name.ends_with(".part") {
            found = Some(entry.path());
        }
    }
    found.ok_or_else(|| "Datei wurde nicht geschrieben.".to_string())
}

#[tauri::command]
pub fn remake_thumbs(app: AppHandle) -> Result<(), String> {
    let handle = app.clone();
    std::thread::spawn(move || {
        let items: Vec<Item> = lock(&handle).cfg.items.clone();
        let count = items.iter().filter(|i| i.kind == "local").count();
        if count == 0 {
            let mut inner = lock(&handle);
            inner.set_status("Keine lokalen Wallpaper für Vorschaubilder.");
            return;
        }
        {
            let mut inner = lock(&handle);
            inner.set_status(format!("Erzeuge {count} Vorschaubilder neu …"));
        }
        for item in items {
            let (mpv, thumbs) = {
                let inner = lock(&handle);
                (inner.mpv.clone(), inner.paths.thumbs())
            };
            if item.kind == "local" {
                let _ = std::fs::remove_file(thumbs.join(format!("{}.jpg", item.id)));
                media::make_thumb(mpv.as_deref(), &item, &thumbs);
            }
        }
        lock(&handle).set_status("Vorschaubilder neu erzeugt.");
        emit(&handle);
    });
    emit(&app);
    Ok(())
}

#[tauri::command]
pub async fn export_library(app: AppHandle) -> Result<(), String> {
    let Some(target) = app
        .dialog()
        .file()
        .set_title("Bibliothek exportieren")
        .set_file_name("wallura-bibliothek.json")
        .add_filter("JSON", &["json"])
        .blocking_save_file()
    else {
        return Ok(());
    };
    let value = {
        let inner = lock(&app);
        export_file(&inner.cfg.items, APP_VERSION)
    };
    let text = serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?;
    let path = target.to_string();
    wallura_core::util::write_atomic(std::path::Path::new(&path), text.as_bytes())
        .map_err(|e| e.to_string())?;
    let mut inner = lock(&app);
    inner.set_status(format!("Bibliothek exportiert: {path}"));
    drop(inner);
    emit(&app);
    Ok(())
}

#[tauri::command]
pub async fn import_library(app: AppHandle) -> Result<(), String> {
    let Some(source) = app
        .dialog()
        .file()
        .set_title("Bibliothek importieren")
        .add_filter("JSON", &["json"])
        .blocking_pick_file()
    else {
        return Ok(());
    };
    let text = std::fs::read_to_string(source.to_string()).map_err(|e| {
        format!("Datei nicht lesbar: {e}")
    })?;
    let value: Value = serde_json::from_str(&text)
        .map_err(|e| format!("Datei nicht lesbar: {e}"))?;
    let mut inner = lock(&app);
    let (added, count) = import_items(&value, &inner.cfg.items);
    if count == 0 {
        inner.set_status("Keine neuen Einträge in der Datei.");
    } else {
        inner.cfg.items.extend(added);
        inner.set_status(format!("{count} Wallpaper importiert."));
        inner.save();
    }
    drop(inner);
    emit(&app);
    Ok(())
}

#[tauri::command]
pub fn remove_duplicates(app: AppHandle) -> Result<(), String> {
    let mut inner = lock(&app);
    let count = dedupe_library(&mut inner.cfg.items);
    inner.set_status(if count == 0 {
        "Keine doppelten Einträge gefunden.".to_string()
    } else {
        format!("{count} doppelte Einträge entfernt.")
    });
    inner.save();
    drop(inner);
    emit(&app);
    Ok(())
}

#[tauri::command]
pub fn remove_favorites(app: AppHandle) -> Result<(), String> {
    let mut inner = lock(&app);
    let count = drop_all_favorites(&mut inner.cfg.items);
    inner.set_status(if count == 0 {
        "Es gibt noch keine Favoriten.".to_string()
    } else {
        format!("{count} Favoriten entfernt.")
    });
    inner.save();
    drop(inner);
    emit(&app);
    Ok(())
}

#[tauri::command]
pub fn open_data_dir(app: AppHandle) -> Result<(), String> {
    let path = lock(&app).paths.root.clone();
    open_dir(&path);
    Ok(())
}

#[tauri::command]
pub fn quit_app(app: AppHandle) -> Result<(), String> {
    // Windows-Taskleiste zurückholen und den Dashboard-Server sauber beenden,
    // bevor der Prozess geht (2.3.0: `_bar_off` + `_taskbar_restore`).
    crate::bar::shutdown(&app);
    crate::dashboard::shutdown();
    lock(&app).send(WallpaperCmd::Quit);
    std::thread::sleep(Duration::from_millis(200));
    app.exit(0);
    Ok(())
}

// ------------------------------------------------------------------ Konten

#[tauri::command]
pub fn login(
    app: AppHandle,
    name: String,
    password: String,
    remember: bool,
) -> Result<(), String> {
    let mut inner = lock(&app);
    let user = inner
        .accounts
        .authenticate(&name, &password)
        .ok_or_else(|| "Name oder Passwort ist falsch.".to_string())?;
    inner.accounts.reset_roles();
    if remember {
        accounts::save_session(&inner.paths.session(), &user);
        inner.remember = true;
    } else {
        accounts::clear_session(&inner.paths.session());
        inner.remember = false;
    }
    inner.user = Some(user);
    inner.set_status("Angemeldet.");
    drop(inner);
    emit(&app);
    Ok(())
}

#[tauri::command]
pub fn logout(app: AppHandle) -> Result<(), String> {
    let mut inner = lock(&app);
    accounts::clear_session(&inner.paths.session());
    inner.user = None;
    inner.remember = false;
    inner.admin_accounts.clear();
    inner.set_status("Abgemeldet.");
    drop(inner);
    emit(&app);
    Ok(())
}

#[tauri::command]
pub fn create_account(
    app: AppHandle,
    name: String,
    password: String,
    repeat: String,
) -> Result<(), String> {
    if password != repeat {
        return Err("Die Passwörter sind nicht gleich.".into());
    }
    let mut inner = lock(&app);
    if password.chars().count() < accounts::MIN_PW_LEN {
        return Err("Das Passwort braucht mindestens 4 Zeichen.".into());
    }
    inner
        .accounts
        .create(&name, &password, "user")
        .map_err(|e| account_error(&name, e))?;
    if !inner.accounts.save(&inner.paths.accounts()) {
        return Err("Die Konten-Datei ließ sich nicht speichern.".into());
    }
    inner.set_status(format!("Konto „{}“ angelegt.", name.trim()));
    drop(inner);
    emit(&app);
    Ok(())
}

fn account_error(name: &str, err: AccountError) -> String {
    match err {
        AccountError::Reserved => AccountError::reserved_text(name),
        other => other.text(),
    }
}

#[tauri::command]
pub fn change_password(
    app: AppHandle,
    current: String,
    new: String,
    repeat: String,
) -> Result<(), String> {
    let mut inner = lock(&app);
    let Some(user) = inner.user.clone() else {
        return Err("Kein Konto angemeldet.".into());
    };
    inner
        .accounts
        .change_password(&user.name, &current, &new, &repeat)
        .map_err(|e| account_error(&user.name, e))?;
    if !inner.accounts.save(&inner.paths.accounts()) {
        return Err("Die Konten-Datei ließ sich nicht speichern.".into());
    }
    if let Some(updated) = inner.accounts.users.get(&user.name.to_lowercase()).cloned() {
        if inner.remember {
            accounts::save_session(&inner.paths.session(), &updated);
        }
        inner.user = Some(updated);
    }
    inner.set_status("Passwort geändert.");
    drop(inner);
    emit(&app);
    Ok(())
}

// ------------------------------------------------------------------ Admin

#[tauri::command]
pub async fn admin_login(app: AppHandle, name: String, password: String) -> Result<(), String> {
    let (result, accounts) = {
        let mut inner = lock(&app);
        let result = inner.admin.login(&name, &password);
        let accounts = if result.is_ok() {
            inner.admin.accounts().ok()
        } else {
            None
        };
        (result, accounts)
    };
    match result {
        Ok(_) => {
            let token = lock(&app).admin.token().to_string();
            {
                let mut inner = lock(&app);
                inner.store_admin_token(&token);
                inner.admin_accounts = accounts.unwrap_or_default();
                inner.set_status("Als Administrator angemeldet.");
            }
            emit(&app);
            Ok(())
        }
        Err(err) => {
            // Technische Einzelheiten nur in `error.log`, im Dialog der
            // verständliche Satz.
            let paths = lock(&app).paths.clone();
            wallura_core::http::log_error(&paths.root, "Admin-Anmeldung", &err.log_line());
            lock(&app).set_status(err.text.clone());
            emit(&app);
            Err(err.text)
        }
    }
}

#[tauri::command]
pub async fn admin_logout(app: AppHandle) -> Result<(), String> {
    {
        let mut inner = lock(&app);
        let _ = inner.admin.logout();
        inner.forget_admin_token();
        inner.admin_accounts.clear();
        inner.set_status("Als Administrator abgemeldet – das Token wurde widerrufen.");
    }
    emit(&app);
    Ok(())
}

#[tauri::command]
pub async fn admin_accounts(app: AppHandle) -> Result<(), String> {
    {
        let mut inner = lock(&app);
        inner.cloud_status = "Lade Konten …".into();
    }
    emit(&app);
    let result = {
        let mut inner = lock(&app);
        inner.admin.accounts()
    };
    let mut inner = lock(&app);
    match result {
        Ok(list) => {
            inner.cloud_status = if list.is_empty() {
                "Noch keine Konten gemeldet.".to_string()
            } else if list.len() == 1 {
                "1 Konto gemeldet (zuletzt aktive zuerst).".to_string()
            } else {
                format!("{} Konten gemeldet (zuletzt aktive zuerst).", list.len())
            };
            inner.admin_accounts = list;
            drop(inner);
            emit(&app);
            Ok(())
        }
        Err(err) => {
            wallura_core::http::log_error(
                &inner.paths.root,
                "Konten-Übersicht",
                &err.log_line(),
            );
            inner.cloud_status = err.text.clone();
            drop(inner);
            emit(&app);
            Err(err.text)
        }
    }
}

#[tauri::command]
pub async fn admin_action(
    app: AppHandle,
    action: String,
    name: String,
    value: Option<bool>,
    password: Option<String>,
) -> Result<(), String> {
    match action.as_str() {
        "local_create" => {
            let password = password.unwrap_or_default();
            let mut inner = lock(&app);
            inner
                .accounts
                .create(&name, &password, "user")
                .map_err(|e| account_error(&name, e))?;
            inner.accounts.save(&inner.paths.accounts());
            inner.set_status(format!("Konto „{name}“ angelegt."));
            drop(inner);
            emit(&app);
            Ok(())
        }
        "local_premium" => {
            let mut inner = lock(&app);
            inner.accounts.set_premium(&name, value.unwrap_or(false));
            inner.accounts.save(&inner.paths.accounts());
            inner.set_status(if value.unwrap_or(false) {
                format!("„{name}“ ist jetzt Premium.")
            } else {
                format!("„{name}“ ist jetzt kein Premium.")
            });
            if inner
                .user
                .as_ref()
                .map(|u| u.name.eq_ignore_ascii_case(&name))
                .unwrap_or(false)
            {
                if let Some(updated) = inner.accounts.users.get(&name.to_lowercase()).cloned() {
                    inner.user = Some(updated);
                }
            }
            drop(inner);
            emit(&app);
            Ok(())
        }
        "local_password" => {
            let password = password.unwrap_or_default();
            let mut inner = lock(&app);
            inner
                .accounts
                .reset_password(&name, &password, &password)
                .map_err(|e| account_error(&name, e))?;
            inner.accounts.save(&inner.paths.accounts());
            inner.set_status(format!("Passwort von „{name}“ geändert."));
            drop(inner);
            emit(&app);
            Ok(())
        }
        "local_delete" => {
            let mut inner = lock(&app);
            if inner
                .user
                .as_ref()
                .map(|u| u.name.eq_ignore_ascii_case(&name))
                .unwrap_or(false)
            {
                return Err("Das eigene Konto lässt sich nicht löschen.".into());
            }
            inner.accounts.delete(&name);
            inner.accounts.save(&inner.paths.accounts());
            inner.set_status(format!("Konto „{name}“ gelöscht."));
            drop(inner);
            emit(&app);
            Ok(())
        }
        "premium" | "role" | "lock" | "delete" => {
            let result = {
                let mut inner = lock(&app);
                match action.as_str() {
                    "premium" => inner.admin.set_premium(&name, value.unwrap_or(false)),
                    "role" => inner.admin.set_role(&name, value.unwrap_or(false)),
                    "lock" => inner.admin.set_locked(&name, value.unwrap_or(false)),
                    _ => inner.admin.delete_account(&name),
                }
            };
            finish_admin(app, result, &action, &name, value)
        }
        "password" => {
            let password = password.unwrap_or_default();
            let result = lock(&app).admin.reset_password(&name, &password);
            finish_admin(app, result, "password", &name, None)
        }
        "revoke" => {
            let result = lock(&app).admin.revoke_tokens(false);
            finish_admin(app, result, "revoke", "", None)
        }
        "self_password" => {
            let password = password.unwrap_or_default();
            let result = lock(&app).admin.change_password(&password, &password);
            finish_admin(app, result, "self_password", "", None)
        }
        other => Err(format!("Unbekannte Aktion: {other}")),
    }
}

fn finish_admin(
    app: AppHandle,
    result: Result<Value, wallura_core::admin::AdminError>,
    action: &str,
    name: &str,
    value: Option<bool>,
) -> Result<(), String> {
    let mut inner = lock(&app);
    match result {
        Ok(_) => {
            inner.set_status(match action {
                "premium" => {
                    if value.unwrap_or(false) {
                        format!("„{name}“ ist jetzt Premium.")
                    } else {
                        format!("„{name}“ ist jetzt kein Premium.")
                    }
                }
                "role" => {
                    if value.unwrap_or(false) {
                        format!("„{name}“ ist jetzt Administrator.")
                    } else {
                        format!("„{name}“ ist jetzt kein Administrator mehr.")
                    }
                }
                "lock" => {
                    if value.unwrap_or(false) {
                        format!("„{name}“ ist jetzt gesperrt.")
                    } else {
                        format!("„{name}“ ist jetzt entsperrt.")
                    }
                }
                "delete" => format!("Konto „{name}“ gelöscht."),
                "password" => format!("Passwort von „{name}“ geändert."),
                "revoke" => "Alle Administrator-Tokens wurden widerrufen.".to_string(),
                _ => "Admin-Passwort geändert.".to_string(),
            });
            drop(inner);
            emit(&app);
            Ok(())
        }
        Err(err) => {
            wallura_core::http::log_error(
                &inner.paths.root,
                &format!("Admin-Aktion {action}"),
                &err.log_line(),
            );
            inner.set_status(err.text.clone());
            drop(inner);
            emit(&app);
            Err(error_text(err.text))
        }
    }
}

// ------------------------------------------------------------------ Werkzeuge, Updates

#[tauri::command]
pub async fn install_tools(app: AppHandle) -> Result<(), String> {
    let tools = lock(&app).paths.tools();
    {
        let mut inner = lock(&app);
        inner.set_status("Installiere Tools …");
    }
    emit(&app);
    let handle = app.clone();
    std::thread::spawn(move || {
        let mut parts = Vec::new();
        match wallura_core::tools::install_ytdlp(&tools) {
            Ok(_) => parts.push("yt-dlp aktualisiert".to_string()),
            Err(err) => parts.push(err),
        }
        match wallura_core::tools::install_mpv() {
            Ok(text) => parts.push(text),
            Err(err) => parts.push(err),
        }
        let mut inner = lock(&handle);
        inner.mpv = media::tool("mpv", &inner.paths.tools());
        inner.ytdlp = media::tool("yt-dlp", &inner.paths.tools());
        inner.set_status(parts.join(" · "));
        drop(inner);
        emit(&handle);
    });
    Ok(())
}

#[tauri::command]
pub async fn check_updates(app: AppHandle) -> Result<(), String> {
    let repo = {
        let inner = lock(&app);
        let repo = inner.cfg.update_repo.trim().to_string();
        if repo.is_empty() {
            GITHUB_REPO.to_string()
        } else {
            repo
        }
    };
    {
        let mut inner = lock(&app);
        inner.set_status("Suche nach Updates …");
    }
    emit(&app);
    let handle = app.clone();
    std::thread::spawn(move || {
        match update::check(&repo, APP_VERSION) {
            Ok(Some(asset)) => {
                let dir = lock(&handle).paths.update();
                let result = update::download(&asset, &dir, APP_VERSION, &mut |percent| {
                    let _ = handle.emit("progress", json!(percent));
                });
                let mut inner = lock(&handle);
                match result {
                    Ok(path) => {
                        inner.set_status(format!("Update v{} heruntergeladen.", asset.version));
                        inner.update = Some(asset.clone());
                        inner.update_path = Some(path);
                        drop(inner);
                        let _ = handle.emit("update-ready", json!({"version": asset.version}));
                        emit(&handle);
                    }
                    Err(err) => {
                        inner.set_status(format!("Update-Download fehlgeschlagen: {err}"));
                        drop(inner);
                        emit(&handle);
                    }
                }
                let _ = handle.emit("progress", Value::Null);
            }
            Ok(None) => {
                let mut inner = lock(&handle);
                inner.set_status(format!("Du hast die neueste Version (v{APP_VERSION})."));
                drop(inner);
                emit(&handle);
            }
            Err(err) => {
                let mut inner = lock(&handle);
                inner.set_status(err);
                drop(inner);
                emit(&handle);
            }
        }
    });
    Ok(())
}

#[tauri::command]
pub fn install_update(app: AppHandle) -> Result<(), String> {
    let path = lock(&app).update_path.clone();
    let Some(path) = path else {
        return Ok(());
    };
    {
        let mut inner = lock(&app);
        inner.set_status("Installiere Update – Wallura startet danach neu …");
    }
    let mut command = std::process::Command::new(&path);
    command.args(update::INSTALLER_ARGS);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0000_0008 | 0x0000_0200);
    }
    command
        .spawn()
        .map_err(|e| format!("Update-Installer ließ sich nicht starten: {e}"))?;
    lock(&app).send(WallpaperCmd::Quit);
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(800));
        handle.exit(0);
    });
    Ok(())
}


// ------------------------------------------------------------------ Eigener Desktop

/// Premium-Schranke wie `_require_premium` in 2.3.0 (Administratoren zählen mit).
fn desk_allowed(inner: &crate::state::Inner) -> Result<(), String> {
    if inner.is_premium() || inner.is_admin() {
        Ok(())
    } else {
        Err("Der eigene Desktop ist nur mit Premium oder als Administrator verfügbar.".into())
    }
}

/// Hintergrund des eigenen Desktops: eigene Datei/Link, sonst das eingebettete
/// Motiv aus `desk_assets` (wallura.py:1538-1546).
fn desk_source(inner: &crate::state::Inner) -> Option<String> {
    let desk = &inner.cfg.desk;
    let bg = desk.bg.trim();
    if !bg.is_empty() && (wallura_core::desk::is_url(bg) || std::path::Path::new(bg).exists()) {
        return Some(bg.to_string());
    }
    let file = wallura_core::desk::theme_file(&desk.theme);
    let bytes = crate::desk_assets::theme(file)?;
    let dir = inner.paths.root.join("desk");
    std::fs::create_dir_all(&dir).ok()?;
    let path = dir.join(file);
    let up_to_date = std::fs::read(&path)
        .map(|existing| existing == bytes)
        .unwrap_or(false);
    if !up_to_date {
        wallura_core::util::write_atomic(&path, bytes).ok()?;
    }
    Some(path.to_string_lossy().to_string())
}

/// Anzeigename des aktuellen Hintergrunds für die Zeile „Eigene Datei“.
fn desk_label(inner: &crate::state::Inner) -> String {
    let bg = inner.cfg.desk.bg.trim();
    if bg.is_empty() {
        let file = wallura_core::desk::theme_file(&inner.cfg.desk.theme);
        return wallura_core::desk::theme_name(file)
            .unwrap_or("Mitgeliefertes Motiv")
            .to_string();
    }
    if let Some(item) = inner
        .cfg
        .items
        .iter()
        .find(|item| item.id != wallura_core::desk::DESK_ID && item.src == bg)
    {
        if !item.title.trim().is_empty() {
            return item.title.clone();
        }
    }
    std::path::Path::new(bg)
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .unwrap_or_else(|| bg.to_string())
}

/// Vorschaubild des Hintergrunds als data-URI (die WebView2 lädt keine Pfade).
/// Läuft im Hintergrund, weil Videos erst einen Frame über mpv brauchen.
#[tauri::command]
pub async fn desk_background(app: AppHandle) -> Option<String> {
    let (source, mpv, root) = {
        let inner = lock(&app);
        (
            desk_source(&inner),
            inner.mpv.clone(),
            inner.paths.root.clone(),
        )
    };
    let source = source?;
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = media::desk_preview(mpv.as_deref(), &source, &root)?;
        Some(wallura_core::util::jpeg_data_uri(&bytes))
    })
    .await
    .ok()
    .flatten()
}

/// Hintergrund setzen (leer = eigene Datei entfernen).
#[tauri::command]
pub fn desk_set_background(app: AppHandle, src: String) -> Result<(), String> {
    let mut inner = lock(&app);
    desk_allowed(&inner)?;
    inner.cfg.desk.bg = src.trim().to_string();
    inner.save();
    let running = inner
        .cfg
        .assign
        .values()
        .any(|id| id == wallura_core::desk::DESK_ID);
    let label = desk_label(&inner);
    inner.set_status(if inner.cfg.desk.bg.is_empty() {
        format!("Eigene Datei entfernt – „{label}“ ist wieder der Hintergrund.")
    } else if running {
        format!("Hintergrund „{label}“ gewählt – zum Übernehmen erneut „Desktop anwenden“.")
    } else {
        format!("„{label}“ als Hintergrund gewählt – „Desktop anwenden“ startet ihn.")
    });
    drop(inner);
    emit(&app);
    Ok(())
}

/// Datei-Dialog für den Hintergrund (wallura.py:4511-4521).
#[tauri::command]
pub async fn desk_pick_background(app: AppHandle) -> Result<(), String> {
    desk_allowed(&lock(&app))?;
    let picked = app
        .dialog()
        .file()
        .set_title("Hintergrund für deinen Desktop wählen")
        .add_filter(
            "Videos & Bilder",
            &[
                "mp4", "webm", "mkv", "mov", "avi", "m4v", "gif", "jpg", "jpeg", "png", "webp",
                "bmp",
            ],
        )
        .add_filter("Alle Dateien", &["*"])
        .blocking_pick_file();
    let Some(path) = picked else {
        return Ok(());
    };
    desk_set_background(app, path.to_string())
}

/// Eigenen Desktop anwenden: Eintrag `desk` anlegen/aktualisieren und starten
/// (wallura.py:4702-4712). Das Overlay-Skript setzt der Wallpaper-Thread.
#[tauri::command]
pub fn desk_apply(app: AppHandle) -> Result<(), String> {
    let id = wallura_core::desk::DESK_ID.to_string();
    {
        let mut inner = lock(&app);
        desk_allowed(&inner)?;
        let source = desk_source(&inner).ok_or_else(|| {
            "Kein Hintergrund gefunden – bitte ein Motiv oder eine Datei wählen.".to_string()
        })?;
        let kind = wallura_core::library::detect_kind(&source).to_string();
        if let Some(item) = inner.cfg.items.iter_mut().find(|item| item.id == id) {
            item.src = source;
            item.kind = kind;
            item.title = "Mein Desktop".into();
        } else {
            let mut item = Item::new_local(&source);
            item.id = id.clone();
            item.kind = kind;
            item.title = "Mein Desktop".into();
            inner.cfg.items.push(item);
        }
        inner.save();
        inner.set_status("Eigener Desktop wird angewendet …");
        inner.send(WallpaperCmd::Apply { id: id.clone(), all: true });
    }
    emit(&app);
    let handle = app.clone();
    std::thread::spawn(move || remake_one(&handle, wallura_core::desk::DESK_ID));
    Ok(())
}

/// Vorschau als 1920×1080-PNG aus der Oberfläche übernehmen und als Wallpaper
/// in der Bibliothek ablegen (wallura.py:4722-4751).
#[tauri::command]
pub fn desk_export(app: AppHandle, png: String) -> Result<(), String> {
    desk_allowed(&lock(&app))?;
    let bytes = wallura_core::util::decode_data_uri(&png)
        .ok_or_else(|| "Das Bild konnte nicht gelesen werden.".to_string())?;
    if !bytes.starts_with(b"\x89PNG") {
        return Err("Das Bild ist keine PNG-Datei.".into());
    }
    let title = format!(
        "Mein Desktop {}",
        chrono::Local::now().format("%d.%m. %H-%M")
    );
    let mut inner = lock(&app);
    let downloads = inner.paths.downloads();
    std::fs::create_dir_all(&downloads).map_err(|e| e.to_string())?;
    let path = downloads.join(format!("{title}.png"));
    wallura_core::util::write_atomic(&path, &bytes).map_err(|e| e.to_string())?;
    let mut item = Item::new_local(&path.to_string_lossy());
    item.title = title.clone();
    let item_id = item.id.clone();
    inner.cfg.items.push(item);
    inner.save();
    inner.set_status(format!(
        "Wallpaper „{title}“ gespeichert – es liegt jetzt in der Bibliothek."
    ));
    drop(inner);
    emit(&app);
    let handle = app.clone();
    std::thread::spawn(move || remake_one(&handle, &item_id));
    Ok(())
}

/// Eigenen Desktop beenden (wallura.py:4714-4721).
#[tauri::command]
pub fn desk_stop(app: AppHandle) -> Result<(), String> {
    let mut inner = lock(&app);
    let desk_id = wallura_core::desk::DESK_ID;
    inner.cfg.assign.retain(|_, id| id != desk_id);
    inner.save();
    let mut remaining: Vec<String> = Vec::new();
    for id in inner.cfg.assign.values() {
        if !remaining.contains(id) {
            remaining.push(id.clone());
        }
    }
    inner.send(WallpaperCmd::StopAll);
    for id in remaining {
        inner.send(WallpaperCmd::Apply { id, all: false });
    }
    inner.set_status("Eigener Desktop beendet.");
    drop(inner);
    emit(&app);
    Ok(())
}
