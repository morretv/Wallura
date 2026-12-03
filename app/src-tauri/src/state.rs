//! Gemeinsamer Zustand der App: Config, Konten, Admin, Werkzeuge, Monitore.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::Mutex;

use serde_json::{json, Value};
use wallura_core::accounts::{self, Accounts, Session, User};
use wallura_core::admin::{AdminClient, ServerAccount};
use wallura_core::config::Config;
use wallura_core::library::stats;
use wallura_core::paths::{self, Paths};
use wallura_core::update::Asset;
use wallura_core::{APP_VERSION, CLOUD_URL, GITHUB_REPO};
use wallura_win as win;

/// Meldungen an den Wallpaper-Thread. Einige Varianten sind schon Teil des
/// Protokolls, werden von der Oberfläche aber noch nicht ausgelöst.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum WallpaperCmd {
    Apply { id: String, all: bool },
    ApplyNight { id: String },
    StopAll,
    StopMonitor(usize),
    TogglePause,
    SetPaused(bool),
    Volume(i64),
    Next,
    Random { only_fav: bool },
    Screenshot,
    RestartPlaying,
    Quit,
}

#[derive(Debug, Clone)]
pub struct PlayingInfo {
    pub monitor: usize,
    pub id: String,
    pub title: String,
}

pub struct Inner {
    pub paths: Paths,
    pub cfg: Config,
    pub accounts: Accounts,
    pub user: Option<User>,
    pub remember: bool,
    pub admin: AdminClient,
    pub admin_accounts: Vec<ServerAccount>,
    pub admin_notice: bool,
    pub cloud_status: String,
    pub status: String,
    pub paused: bool,
    pub playing: Vec<PlayingInfo>,
    pub download: Option<(String, u8)>,
    pub update: Option<Asset>,
    pub update_path: Option<PathBuf>,
    pub mpv: Option<PathBuf>,
    pub ytdlp: Option<PathBuf>,
    pub monitors: Vec<win::MonitorInfo>,
    pub recent: Vec<String>,
    pub last_night: Option<BTreeMap<String, String>>,
    pub tx: Option<Sender<WallpaperCmd>>,
}

pub struct AppState {
    pub inner: Mutex<Inner>,
}

impl AppState {
    pub fn new(paths: Paths) -> Self {
        let _ = paths.ensure();
        let loaded = Config::load(&paths.config());
        let mut cfg = loaded.config;
        if loaded.migrated || !paths.config().exists() {
            cfg.save(&paths.config());
        }
        if cfg.autostart {
            // Anzeige kommt aus der Registry; gespeicherter Wert bleibt.
            win::migrate_autostart();
        }

        let mut accounts = Accounts::load(&paths.accounts());
        let admin_notice = accounts.reset_roles();
        if admin_notice {
            accounts.save(&paths.accounts());
        }
        let session: Option<Session> = wallura_core::util::read_json(&paths.session())
            .and_then(|value| serde_json::from_value(value).ok());
        let user = session
            .as_ref()
            .and_then(|_| accounts::load_session(&paths.session(), &accounts));
        let remember = session.is_some() && user.is_some();

        // Alter `cloud_token` wird entfernt (2.3.0, _migrate_admin).
        let mut removed_legacy = false;
        if cfg.extra.remove("cloud_token").is_some() {
            removed_legacy = true;
            cfg.save(&paths.config());
        }

        let mut admin = AdminClient::new(CLOUD_URL);
        let token = win::unprotect(&cfg.admin_token);
        if !token.is_empty() {
            admin.set_token(token);
        }
        let mpv = paths::find_tool("mpv", &paths.tools(), &exe_dir());
        let ytdlp = paths::find_tool("yt-dlp", &paths.tools(), &exe_dir());
        let monitors = win::monitors();

        Self {
            inner: Mutex::new(Inner {
                paths,
                cfg,
                accounts,
                user,
                remember,
                admin,
                admin_accounts: Vec::new(),
                admin_notice: admin_notice || removed_legacy,
                cloud_status: String::new(),
                status: "Bereit.".into(),
                paused: false,
                playing: Vec::new(),
                download: None,
                update: None,
                update_path: None,
                mpv,
                ytdlp,
                monitors,
                recent: Vec::new(),
                last_night: None,
                tx: None,
            }),
        }
    }
}

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

impl Inner {
    pub fn save(&self) {
        self.cfg.save(&self.paths.config());
    }

    pub fn is_premium(&self) -> bool {
        self.user
            .as_ref()
            .map(|u| u.premium)
            .unwrap_or(false)
    }

    /// Adminfunktionen hängen nur am Server-Token (Fix aus docs/ADMIN-FEHLER.md).
    pub fn is_admin(&self) -> bool {
        self.admin.has_token()
    }

    pub fn send(&self, cmd: WallpaperCmd) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(cmd);
        }
    }

    pub fn set_status(&mut self, text: impl Into<String>) {
        self.status = text.into();
    }

    /// Admintoken setzen und – wenn DPAPI verfügbar ist – verschlüsselt ablegen.
    pub fn store_admin_token(&mut self, token: &str) {
        self.admin.set_token(token.to_string());
        let blob = win::protect(token);
        if !blob.is_empty() {
            self.cfg.admin_token = blob;
        } else {
            self.cfg.admin_token.clear();
        }
        self.save();
    }

    pub fn forget_admin_token(&mut self) {
        self.admin.forget();
        self.cfg.admin_token.clear();
        self.save();
    }

    /// Antwort für `invoke("state")` – Form siehe app/ui/app.js.
    pub fn state_json(&self) -> Value {
        let total = self.cfg.items.len();
        let stat = stats(&self.cfg.items);
        let mb = (stat.local_bytes as f64 / (1024.0 * 1024.0) * 10.0).round() / 10.0;
        let users: Vec<Value> = self
            .accounts
            .users
            .values()
            .map(|user| {
                json!({
                    "name": user.name,
                    "premium": user.premium,
                    "role": user.role,
                    "is_me": self.user.as_ref().map(|me| me.name.eq_ignore_ascii_case(&user.name)).unwrap_or(false),
                })
            })
            .collect();
        json!({
            "version": APP_VERSION,
            "config": serde_json::to_value(&self.cfg).unwrap_or(Value::Null),
            "monitors": self.monitors.iter().map(|m| json!({
                "index": m.index, "x": m.rect.x, "y": m.rect.y,
                "width": m.rect.width, "height": m.rect.height, "primary": m.primary,
            })).collect::<Vec<_>>(),
            "account": self.user.as_ref().map(|user| json!({
                "name": user.name, "role": user.role, "premium": user.premium,
            })),
            "is_premium": self.is_premium(),
            "is_admin": self.is_admin(),
            "admin_accounts": self.admin_accounts,
            "admin_notice": self.admin_notice,
            "cloud_status": self.cloud_status,
            "tools": { "mpv": self.mpv.is_some(), "ytdlp": self.ytdlp.is_some() },
            "playing": self.playing.iter().map(|p| json!({
                "monitor": p.monitor, "id": p.id, "title": p.title,
            })).collect::<Vec<_>>(),
            "paused": self.paused,
            "status": self.status,
            "update": self.update.as_ref().map(|a| json!({"version": a.version})),
            "download": self.download.as_ref().map(|(id, percent)| json!({"id": id, "percent": percent})),
            "users": users,
            "stats": { "mb": mb, "text": stat.text() },
            "data_dir": self.paths.root.to_string_lossy(),
            "repo": GITHUB_REPO,
            "total": total,
        })
    }
}
