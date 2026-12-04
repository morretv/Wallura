//! Wallpaper-Worker: ein mpv-Prozess pro Monitor, Einbetten ins Desktop-
//! Fenster, Pause, Neustart, automatischer Wechsel (Inventur 03).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use chrono::Timelike;
use tauri::{AppHandle, Emitter, Manager};
use wallura_core::config::Config;
use wallura_core::library::{next_in_playlist, pick_random, visible, Item};
use wallura_core::mpv::{self, MpvOptions, MpvProcess, RestartDecision, RestartWatch};
use wallura_core::schedule;
use wallura_win as win;

use crate::state::{AppState, PlayingInfo, WallpaperCmd};

struct Instance {
    id: String,
    title: String,
    process: MpvProcess,
    watch: RestartWatch,
    args: Vec<String>,
    pipe: PathBuf,
    log: PathBuf,
    auto_paused: bool,
}

pub fn start(app: AppHandle) {
    thread::spawn(move || run(app));
}

fn run(app: AppHandle) {
    let (tx, rx) = mpsc::channel::<WallpaperCmd>();
    {
        let state = app.state::<AppState>();
        let mut inner = state.inner.lock().unwrap();
        inner.tx = Some(tx);
    }
    let mut player = Player::default();
    let mut last_rotate = Instant::now();
    let mut last_night = Instant::now();
    loop {
        match rx.recv_timeout(Duration::from_secs(1)) {
            Ok(WallpaperCmd::Quit) => {
                player.stop_all(&app);
                return;
            }
            Ok(cmd) => player.handle(&app, cmd),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                player.stop_all(&app);
                return;
            }
        }
        player.tick(&app, &mut last_rotate, &mut last_night);
    }
}

impl Default for Player {
    fn default() -> Self {
        Self {
            instances: HashMap::new(),
            manual_pause: false,
        }
    }
}

struct Player {
    instances: HashMap<usize, Instance>,
    manual_pause: bool,
}

impl Player {
    fn handle(&mut self, app: &AppHandle, cmd: WallpaperCmd) {
        match cmd {
            WallpaperCmd::Apply { id, all } => self.apply(app, &id, all),
            WallpaperCmd::ApplyNight { id } => self.apply(app, &id, false),
            WallpaperCmd::StopAll => self.stop_all(app),
            WallpaperCmd::StopMonitor(index) => self.stop_monitor(app, index),
            WallpaperCmd::TogglePause => self.set_pause(app, !self.manual_pause),
            WallpaperCmd::SetPaused(paused) => self.set_pause(app, paused),
            WallpaperCmd::Volume(volume) => {
                for instance in self.instances.values_mut() {
                    instance.process.set_volume(volume);
                }
            }
            WallpaperCmd::Next => {
                let (targets, playlist) = match snapshot(app) {
                    Some(value) => value,
                    None => return,
                };
                let current = self
                    .instances
                    .get(&targets.first().copied().unwrap_or(0))
                    .map(|i| i.id.clone());
                if let Some(next) = next_in_playlist(&playlist, current.as_deref()) {
                    self.apply(app, &next.id, false);
                }
            }
            WallpaperCmd::Random { only_fav } => {
                let (_, playlist) = match snapshot(app) {
                    Some(value) => value,
                    None => return,
                };
                let state = app.state::<AppState>();
                let recent = state.inner.lock().unwrap().recent.clone();
                let pool: Vec<Item> = if only_fav {
                    playlist.into_iter().filter(|item| item.fav).collect()
                } else {
                    playlist
                };
                if pool.is_empty() {
                    set_status(
                        app,
                        if only_fav {
                            "Keine Favoriten in der aktuellen Auswahl."
                        } else {
                            "Keine Wallpaper in der aktuellen Auswahl."
                        },
                    );
                    return;
                }
                if let Some(item) = pick_random(&pool, &recent) {
                    {
                        let state = app.state::<AppState>();
                        let mut inner = state.inner.lock().unwrap();
                        inner.recent.push(item.id.clone());
                        if inner.recent.len() > 3 {
                            inner.recent.remove(0);
                        }
                    }
                    self.apply(app, &item.id, false);
                }
            }
            WallpaperCmd::Screenshot => self.screenshot(app),
            WallpaperCmd::RestartPlaying => {
                let ids: Vec<String> = self.instances.values().map(|i| i.id.clone()).collect();
                if let Some(id) = ids.first() {
                    self.apply(app, id, true);
                }
            }
            _ => {}
        }
    }

    fn set_pause(&mut self, app: &AppHandle, paused: bool) {
        self.manual_pause = paused;
        for instance in self.instances.values_mut() {
            instance.process.pause(paused);
        }
        {
            let state = app.state::<AppState>();
            let mut inner = state.inner.lock().unwrap();
            inner.paused = paused;
            inner.set_status(if paused {
                "Pausiert."
            } else if self.instances.is_empty() {
                "Kein Wallpaper aktiv – zuerst eines anwenden."
            } else {
                "Läuft weiter."
            });
        }
        emit(app);
    }

    /// Wendet ein Wallpaper auf die gewählten Monitore an (wallura.py:4390-4417).
    fn apply(&mut self, app: &AppHandle, id: &str, all: bool) {
        let (cfg, paths, mpv, monitors, ytdlp) = {
            let state = app.state::<AppState>();
            let inner = state.inner.lock().unwrap();
            (
                inner.cfg.clone(),
                inner.paths.clone(),
                inner.mpv.clone(),
                inner.monitors.clone(),
                inner.ytdlp.clone(),
            )
        };
        let Some(item) = cfg.items.iter().find(|item| item.id == id).cloned() else {
            set_status(app, "Das Wallpaper gibt es nicht mehr.");
            return;
        };
        if mpv.is_none() {
            set_status(
                app,
                "mpv fehlt – bitte unter Einstellungen auf „Tools installieren“ klicken.",
            );
            return;
        }
        if item.kind == "local" && !std::path::Path::new(&item.src).exists() {
            set_status(app, format!("Datei nicht gefunden: {}", item.src));
            return;
        }
        let targets: Vec<usize> = if all {
            (0..monitors.len()).collect()
        } else {
            cfg.target_indices(monitors.len())
        };
        if targets.is_empty() {
            set_status(app, "Kein Monitor gefunden.");
            return;
        }
        set_status(app, format!("Starte „{}“ …", item.title));

        let mpv_exe = mpv.unwrap();
        let mut ok_targets = Vec::new();
        for &monitor in &targets {
            // Der eigene Desktop wird bei jedem Anwenden neu gestartet, damit
            // geänderter Hintergrund und neue Overlay-Einstellungen greifen.
            if item.id != wallura_core::desk::DESK_ID
                && self
                    .instances
                    .get(&monitor)
                    .map(|i| i.id == item.id)
                    .unwrap_or(false)
            {
                ok_targets.push(monitor);
                continue;
            }
            if let Some(mut old) = self.instances.remove(&monitor) {
                old.process.stop();
            }
            let pid = std::process::id();
            let pipe = PathBuf::from(mpv::pipe_path(pid, monitor));
            let log = paths.root.join(format!("mpv_{monitor}.log"));
            let mut opts = MpvOptions::from_config(&cfg, pid, monitor, &item.src, log.clone());
            opts.ytdl_path = ytdlp.clone();
            opts.fps_script = mpv::write_fps_script(&paths.root);
            // Eigener Desktop: Uhr, Datum und Text zeichnet das Lua-Overlay
            // (wallura.py:1868-1878, 4702-4712).
            if item.id == wallura_core::desk::DESK_ID {
                let rect = monitors.get(monitor).map(|m| m.rect).unwrap_or_default();
                opts.desk_script = wallura_core::desk::write_script(
                    &paths.root,
                    &cfg.desk,
                    &cfg.widgets.clock_style,
                    cfg.widgets.clock_24h,
                    rect.width.max(1) as u32,
                    rect.height.max(1) as u32,
                );
            }
            opts.paused = self.manual_pause || auto_pause(&cfg);
            let args = mpv::base_args(&opts, item.kind == "local");
            match MpvProcess::spawn(
                &mpv_exe,
                &args,
                pipe.clone(),
                monitor,
                log.clone(),
                Duration::from_secs(5),
            ) {
                Ok(mut process) => {
                    let pid = process.pid();
                    win::assign_to_kill_job(process.raw_child());
                    let mut embedded = false;
                    if let Some(hwnd) = win::find_mpv_window(pid, Duration::from_secs(30)) {
                        let rect = monitors
                            .get(monitor)
                            .map(|m| m.rect)
                            .unwrap_or_default();
                        for attempt in 0..6 {
                            let parent = win::desktop_parent();
                            let placed = match parent {
                                Ok((parent, progman)) => {
                                    win::embed(hwnd, parent, rect, progman).is_ok()
                                }
                                Err(_) => false,
                            };
                            if placed {
                                embedded = true;
                                break;
                            }
                            thread::sleep(Duration::from_secs(1));
                            let _ = attempt;
                        }
                    }
                    if embedded {
                        ok_targets.push(monitor);
                        self.instances.insert(
                            monitor,
                            Instance {
                                id: item.id.clone(),
                                title: item.title.clone(),
                                process,
                                watch: RestartWatch::new(monitor),
                                args,
                                pipe,
                                log,
                                auto_paused: false,
                            },
                        );
                    } else {
                        let tail = process.log_tail();
                        process.stop();
                        let text = if tail.is_empty() {
                            format!("Einbetten in den Desktop fehlgeschlagen: Monitor {}", monitor + 1)
                        } else {
                            format!(
                                "Einbetten in den Desktop fehlgeschlagen: Monitor {} ({tail})",
                                monitor + 1
                            )
                        };
                        set_status(app, text);
                    }
                }
                Err(err) => {
                    let tail = win::log_tail(&log);
                    let text = if tail.is_empty() {
                        format!("mpv konnte auf Monitor {} nicht starten. {err}", monitor + 1)
                    } else {
                        format!("mpv konnte auf Monitor {} nicht starten. {tail}", monitor + 1)
                    };
                    set_status(app, text);
                }
            }
        }

        if ok_targets.is_empty() {
            self.publish(app);
            return;
        }
        {
            let state = app.state::<AppState>();
            let mut inner = state.inner.lock().unwrap();
            for &monitor in &ok_targets {
                inner
                    .cfg
                    .assign
                    .insert(monitor.to_string(), item.id.clone());
            }
            if let Some(entry) = inner.cfg.items.iter_mut().find(|i| i.id == item.id) {
                entry.plays += 1;
                entry.extra.insert(
                    "last_used".into(),
                    serde_json::json!(wallura_core::util::now_unix()),
                );
            }
            let single = ok_targets.len() == 1 && inner.monitors.len() > 1;
            let suffix = if single {
                format!(" (Monitor {})", ok_targets[0] + 1)
            } else {
                String::new()
            };
            inner.set_status(format!("Aktiv: {}{suffix}", item.title));
            inner.save();
        }
        self.publish(app);
        emit(app);
    }

    fn stop_all(&mut self, app: &AppHandle) {
        let targets: Vec<usize> = self.instances.keys().copied().collect();
        for monitor in targets {
            if let Some(mut instance) = self.instances.remove(&monitor) {
                instance.process.stop();
            }
        }
        {
            let state = app.state::<AppState>();
            let mut inner = state.inner.lock().unwrap();
            inner.cfg.assign.clear();
            inner.set_status("Wallpaper gestoppt.");
            inner.save();
        }
        win::refresh_wallpaper();
        self.publish(app);
        emit(app);
    }

    fn stop_monitor(&mut self, app: &AppHandle, monitor: usize) {
        if let Some(mut instance) = self.instances.remove(&monitor) {
            instance.process.stop();
        }
        {
            let state = app.state::<AppState>();
            let mut inner = state.inner.lock().unwrap();
            inner.cfg.assign.remove(&monitor.to_string());
            inner.set_status(format!("Monitor {} gestoppt.", monitor + 1));
            inner.save();
        }
        win::refresh_wallpaper();
        self.publish(app);
        emit(app);
    }

    fn screenshot(&mut self, app: &AppHandle) {
        let state = app.state::<AppState>();
        let dir = state.inner.lock().unwrap().paths.root.join("screenshots");
        let _ = std::fs::create_dir_all(&dir);
        if self.instances.is_empty() {
            set_status(app, "Kein Wallpaper aktiv – Screenshot nicht möglich.");
            return;
        }
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
        for (monitor, instance) in self.instances.iter_mut() {
            let path = dir.join(format!("Wallura-{stamp}-Monitor{}.png", monitor + 1));
            instance.process.screenshot(&path);
        }
        open_dir(&dir);
        set_status(app, "Screenshot gespeichert.");
    }

    /// 1-Sekunden-Prüfungen: Absturz, Pause, Wechsel, Tag/Nacht.
    fn tick(&mut self, app: &AppHandle, last_rotate: &mut Instant, last_night: &mut Instant) {
        let (cfg, monitors) = {
            let state = app.state::<AppState>();
            let inner = state.inner.lock().unwrap();
            (inner.cfg.clone(), inner.monitors.clone())
        };

        // Abstürze
        let crashed: Vec<usize> = self
            .instances
            .iter_mut()
            .filter_map(|(monitor, instance)| {
                if instance.process.is_running() {
                    None
                } else {
                    Some(*monitor)
                }
            })
            .collect();
        for monitor in crashed {
            let decision = self
                .instances
                .get_mut(&monitor)
                .map(|instance| instance.watch.record_now())
                .unwrap_or(RestartDecision::GiveUp);
            match decision {
                RestartDecision::Restart => {
                    let mpv = self.mpv_for(app);
                    if let Some(instance) = self.instances.get_mut(&monitor) {
                        if let Some(mpv) = mpv {
                            let _ = instance.process.stop();
                            if let Ok(process) = MpvProcess::spawn(
                                &mpv,
                                &instance.args,
                                instance.pipe.clone(),
                                monitor,
                                instance.log.clone(),
                                Duration::from_secs(5),
                            ) {
                                let pid = process.pid();
                                win::assign_to_kill_job(process.raw_child());
                                if let Some(hwnd) =
                                    win::find_mpv_window(pid, Duration::from_secs(30))
                                {
                                    if let Ok((parent, progman)) = win::desktop_parent() {
                                        let rect =
                                            monitors.get(monitor).map(|m| m.rect).unwrap_or_default();
                                        let _ = win::embed(hwnd, parent, rect, progman);
                                    }
                                }
                                instance.process = process;
                            }
                        }
                    }
                }
                RestartDecision::GiveUp => {
                    if let Some(mut instance) = self.instances.remove(&monitor) {
                        instance.process.stop();
                        set_status(app, instance.watch.message());
                    }
                    win::refresh_wallpaper();
                }
            }
        }

        // Automatische Pause (Vollbild, Sperre, Akku)
        let auto = auto_pause(&cfg);
        for instance in self.instances.values_mut() {
            if auto != instance.auto_paused && !self.manual_pause {
                instance.auto_paused = auto;
                instance.process.pause(auto);
            }
        }
        // Maximierte Fenster: nur der betroffene Monitor pausiert.
        let covered = win::covered_monitors(&monitors);
        for (monitor, instance) in self.instances.iter_mut() {
            if self.manual_pause || auto {
                continue;
            }
            let should = covered.contains(monitor);
            if should != instance.auto_paused {
                instance.auto_paused = should;
                instance.process.pause(should);
            }
        }

        // Automatischer Wechsel
        let hour = chrono::Local::now().hour();
        let minutes = cfg.rotate_min;
        if schedule::rotation_allowed(minutes, hour, win::fullscreen_app_active())
            && last_rotate.elapsed() >= Duration::from_secs((minutes * 60) as u64)
        {
            *last_rotate = Instant::now();
            let playlist = playlist(&cfg);
            let current = self.instances.values().next().map(|i| i.id.clone());
            if let Some(next) = next_in_playlist(&playlist, current.as_deref()) {
                self.apply(app, &next.id, false);
            }
        }

        // Tag/Nacht
        if last_night.elapsed() >= Duration::from_secs(300) {
            *last_night = Instant::now();
            if !cfg.night_id.is_empty() {
                let night = schedule::night_active(hour);
                let active = {
                    let state = app.state::<AppState>();
                    let inner = state.inner.lock().unwrap();
                    inner.last_night.is_some()
                };
                if night && !active && cfg.items.iter().any(|i| i.id == cfg.night_id) {
                    let backup = cfg.assign.clone();
                    {
                        let state = app.state::<AppState>();
                        let mut inner = state.inner.lock().unwrap();
                        inner.last_night = Some(backup);
                    }
                    self.apply(app, &cfg.night_id, false);
                } else if !night && active {
                    let backup = {
                        let state = app.state::<AppState>();
                        let mut inner = state.inner.lock().unwrap();
                        inner.last_night.take()
                    };
                    if let Some(backup) = backup {
                        {
                            let state = app.state::<AppState>();
                            let mut inner = state.inner.lock().unwrap();
                            inner.cfg.assign = backup;
                            inner.set_status("Tag-Wallpaper wieder aktiv.");
                        }
                        if let Some(first) = self.instances.values().next().map(|i| i.id.clone()) {
                            self.apply(app, &first, true);
                        }
                    }
                }
            }
        }
    }

    fn mpv_for(&self, app: &AppHandle) -> Option<PathBuf> {
        let state = app.state::<AppState>();
        let mpv = state.inner().inner.lock().unwrap().mpv.clone();
        mpv
    }

    fn publish(&self, app: &AppHandle) {
        let playing: Vec<PlayingInfo> = self
            .instances
            .iter()
            .map(|(monitor, instance)| PlayingInfo {
                monitor: *monitor,
                id: instance.id.clone(),
                title: instance.title.clone(),
            })
            .collect();
        {
            let state = app.state::<AppState>();
            let mut inner = state.inner.lock().unwrap();
            inner.playing = playing;
            inner.paused = self.manual_pause;
        }
        emit(app);
    }
}

fn auto_pause(cfg: &Config) -> bool {
    win::fullscreen_app_active()
        || win::session_locked()
        || (cfg.pause_battery && win::on_battery())
}

fn snapshot(app: &AppHandle) -> Option<(Vec<usize>, Vec<Item>)> {
    let state = app.state::<AppState>();
    let inner = state.inner.lock().unwrap();
    let targets = inner.cfg.target_indices(inner.monitors.len());
    let playlist = playlist(&inner.cfg);
    Some((targets, playlist))
}

fn playlist(cfg: &Config) -> Vec<Item> {
    let filter = wallura_core::library::kind_filter(&cfg.last_kind);
    let mut items = visible(&cfg.items, "", filter, &cfg.sort);
    if cfg.fav_playlist {
        let favs: Vec<Item> = items.iter().filter(|item| item.fav).cloned().collect();
        if !favs.is_empty() {
            items = favs;
        }
    }
    items
}

fn set_status(app: &AppHandle, text: impl Into<String>) {
    {
        let state = app.state::<AppState>();
        let mut inner = state.inner.lock().unwrap();
        inner.set_status(text);
    }
    emit(app);
}

pub fn emit(app: &AppHandle) {
    let _ = app.emit("state", ());
}

pub fn open_dir(path: &std::path::Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(path).spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = path;
    }
}
