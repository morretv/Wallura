//! `config.json` – Standardwerte, Reparaturen beim Laden, atomares Speichern.
//!
//! Quelle: wallura.py:252-511, Inventur docs/inventory/01-einstellungen.md.
//!
//! Zwei Regeln sind wichtig und werden hier eingehalten:
//! * Unbekannte Schlüssel der **obersten** Ebene bleiben erhalten.
//! * `bar`, `notch`, `widgets` und `desk` werden aus festen Schlüssellisten
//!   neu aufgebaut – unbekannte Unterschlüssel gehen dabei verloren, genau wie
//!   in 2.3.0.

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

use crate::library::{clean_item, Item};
use crate::options;
use crate::util::{as_bool, as_f64, as_i64, as_string, collapse_spaces, write_atomic};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BarCfg {
    pub on: bool,
    pub style: String,
    pub side: String,
    pub apps: bool,
    pub media: bool,
    pub status: bool,
    pub taskbar: bool,
    pub monitor: i64,
    pub x: Option<i64>,
    pub y: Option<i64>,
}

impl Default for BarCfg {
    fn default() -> Self {
        Self {
            on: false,
            style: "Blase".into(),
            side: "Aus".into(),
            apps: true,
            media: true,
            status: true,
            taskbar: true,
            monitor: 0,
            x: None,
            y: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NotchCfg {
    pub on: bool,
    pub monitor: i64,
    pub glass: bool,
}

impl Default for NotchCfg {
    fn default() -> Self {
        Self { on: false, monitor: 0, glass: true }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WidgetsCfg {
    pub music: bool,
    pub battery: bool,
    pub ping: bool,
    pub clock_style: String,
    pub monitors: Vec<i64>,
    pub ping_host: String,
    pub clock_24h: bool,
}

impl Default for WidgetsCfg {
    fn default() -> Self {
        Self {
            music: false,
            battery: false,
            ping: false,
            clock_style: "Gestapelt".into(),
            monitors: Vec::new(),
            ping_host: "1.1.1.1:443".into(),
            clock_24h: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeskCfg {
    pub bg: String,
    pub theme: String,
    pub clock: bool,
    pub date: bool,
    pub text: String,
    pub pos: String,
    pub color: String,
    pub font: String,
    pub size: i64,
}

impl Default for DeskCfg {
    fn default() -> Self {
        Self {
            bg: String::new(),
            theme: "Anime-Dämmerung".into(),
            clock: true,
            date: true,
            text: String::new(),
            pos: "Unten links".into(),
            color: "Weiß".into(),
            font: "Segoe UI".into(),
            size: 72,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Config {
    pub items: Vec<Item>,
    /// Alt (vor 1.1); wird zu `assign` migriert.
    pub current: Option<String>,
    pub assign: BTreeMap<String, String>,
    pub volume: i64,
    pub fit: String,
    pub monitor: String,
    pub quality: String,
    pub fps_limit: i64,
    pub rotate_min: i64,
    pub sort: String,
    pub fav_playlist: bool,
    pub quiet_hours: bool,
    pub pause_battery: bool,
    pub random_start: bool,
    pub notify_rotate: bool,
    pub speed: f64,
    pub flip: bool,
    pub rotate180: bool,
    pub brightness: i64,
    pub grayscale: bool,
    pub night_id: String,
    pub last_kind: String,
    pub pause_fullscreen: bool,
    pub autostart: bool,
    pub auto_update: bool,
    pub update_repo: String,
    pub admin_token: String,
    pub appearance: String,
    pub icon: String,
    pub bar: BarCfg,
    pub notch: NotchCfg,
    pub widgets: WidgetsCfg,
    pub look: String,
    pub desk: DeskCfg,
    /// Unbekannte Schlüssel der obersten Ebene (bleiben beim Speichern erhalten).
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            current: None,
            assign: BTreeMap::new(),
            volume: 0,
            fit: "cover".into(),
            monitor: "all".into(),
            quality: "1080".into(),
            fps_limit: 30,
            rotate_min: 0,
            sort: "new".into(),
            fav_playlist: false,
            quiet_hours: false,
            pause_battery: false,
            random_start: false,
            notify_rotate: true,
            speed: 1.0,
            flip: false,
            rotate180: false,
            brightness: 100,
            grayscale: false,
            night_id: String::new(),
            last_kind: "Alle".into(),
            pause_fullscreen: true,
            autostart: false,
            auto_update: true,
            update_repo: String::new(),
            admin_token: String::new(),
            appearance: "Glas".into(),
            icon: "Blau".into(),
            bar: BarCfg::default(),
            notch: NotchCfg::default(),
            widgets: WidgetsCfg::default(),
            look: "Standard".into(),
            desk: DeskCfg::default(),
            extra: Map::new(),
        }
    }
}

const KNOWN_KEYS: [&str; 37] = [
    "items",
    "current",
    "assign",
    "volume",
    "fit",
    "monitor",
    "quality",
    "fps_limit",
    "rotate_min",
    "sort",
    "fav_playlist",
    "quiet_hours",
    "pause_battery",
    "random_start",
    "notify_rotate",
    "speed",
    "flip",
    "rotate180",
    "brightness",
    "grayscale",
    "night_id",
    "last_kind",
    "pause_fullscreen",
    "autostart",
    "auto_update",
    "update_repo",
    "admin_token",
    "appearance",
    "icon",
    "bar",
    "notch",
    "widgets",
    "look",
    "desk",
    // Zusatzfelder, die 2.3.0 kennt und schreibt:
    "accounts_hint",
    "admin_hint",
    "cloud_hint",
];

/// Ergebnis von `Config::load`.
#[derive(Debug, Clone)]
pub struct Loaded {
    pub config: Config,
    /// `current` wurde nach `assign` migriert (muss gespeichert werden).
    pub migrated: bool,
}

impl Config {
    /// Baut die Config aus beliebigem JSON; unbekannte Schlüssel wandern nach
    /// `extra`. Falsche Typen werden wie in 2.3.0 repariert.
    pub fn from_value(value: &Value) -> Self {
        let mut cfg = Config::default();
        let Some(obj) = value.as_object() else {
            return cfg;
        };

        if let Some(items) = obj.get("items").and_then(|v| v.as_array()) {
            cfg.items = items.iter().filter_map(clean_item).collect();
        }
        cfg.current = as_string(obj.get("current")).filter(|s| !s.is_empty());
        cfg.assign = parse_assign(obj.get("assign"));

        cfg.volume = as_i64(obj.get("volume"), 0).clamp(0, 100);
        cfg.fit = match as_string(obj.get("fit")).as_deref() {
            Some("cover") => "cover".into(),
            Some("contain") => "contain".into(),
            Some("stretch") => "stretch".into(),
            _ => "cover".into(),
        };
        cfg.monitor = match obj.get("monitor") {
            Some(Value::Number(n)) => n.to_string(),
            Some(Value::String(s)) if !s.is_empty() => s.clone(),
            _ => "all".into(),
        };
        cfg.quality = match as_string(obj.get("quality")) {
            Some(q) if options::valid_quality(&q) => q,
            _ => "1080".into(),
        };
        let fps = as_i64(obj.get("fps_limit"), 30);
        cfg.fps_limit = if options::valid_fps(fps) { fps } else { 30 };
        let rotate = as_i64(obj.get("rotate_min"), 0);
        cfg.rotate_min = if options::valid_rotate(rotate) { rotate } else { 0 };
        let sort = as_string(obj.get("sort")).unwrap_or_else(|| "new".into());
        cfg.sort = if crate::library::SORTS.iter().any(|(_, v)| *v == sort) {
            sort
        } else {
            "new".into()
        };
        let speed = as_f64(obj.get("speed"), 1.0);
        cfg.speed = if options::valid_speed(speed) { speed } else { 1.0 };
        let brightness = as_i64(obj.get("brightness"), 100);
        cfg.brightness = if options::valid_brightness(brightness) {
            brightness
        } else {
            100
        };
        cfg.update_repo = as_string(obj.get("update_repo")).unwrap_or_default();

        cfg.fav_playlist = as_bool(obj.get("fav_playlist"), false);
        cfg.quiet_hours = as_bool(obj.get("quiet_hours"), false);
        cfg.pause_battery = as_bool(obj.get("pause_battery"), false);
        cfg.random_start = as_bool(obj.get("random_start"), false);
        cfg.notify_rotate = as_bool(obj.get("notify_rotate"), true);
        cfg.flip = as_bool(obj.get("flip"), false);
        cfg.rotate180 = as_bool(obj.get("rotate180"), false);
        cfg.grayscale = as_bool(obj.get("grayscale"), false);
        cfg.pause_fullscreen = as_bool(obj.get("pause_fullscreen"), true);
        cfg.autostart = as_bool(obj.get("autostart"), false);
        cfg.auto_update = as_bool(obj.get("auto_update"), true);

        cfg.night_id = as_string(obj.get("night_id")).unwrap_or_default();
        cfg.admin_token = as_string(obj.get("admin_token")).unwrap_or_default();
        cfg.appearance = match as_string(obj.get("appearance")).as_deref() {
            Some("Einfach") => "Einfach".into(),
            _ => "Glas".into(),
        };
        let icon = as_string(obj.get("icon")).unwrap_or_else(|| "Blau".into());
        cfg.icon = if options::ICON_STYLES.contains(&icon.as_str()) {
            icon
        } else {
            "Blau".into()
        };
        let last_kind = as_string(obj.get("last_kind")).unwrap_or_else(|| "Alle".into());
        cfg.last_kind = if crate::library::KIND_FILTER_LABELS.contains(&last_kind.as_str()) {
            last_kind
        } else {
            "Alle".into()
        };
        let look = as_string(obj.get("look")).unwrap_or_else(|| "Standard".into());
        cfg.look = if options::LOOKS.contains(&look.as_str()) {
            look
        } else {
            "Standard".into()
        };

        cfg.bar = parse_bar(obj.get("bar"));
        cfg.notch = parse_notch(obj.get("notch"));
        cfg.widgets = parse_widgets(obj.get("widgets"));
        cfg.desk = parse_desk(obj.get("desk"));

        for (key, val) in obj {
            if !KNOWN_KEYS.contains(&key.as_str()) && key != "desk" {
                cfg.extra.insert(key.clone(), val.clone());
            }
        }
        cfg
    }

    /// `_migrate_config` (wallura.py:2999-3011): `current` → `assign`.
    pub fn migrate_current(&mut self) -> bool {
        if !self.assign.is_empty() || self.current.is_none() {
            return false;
        }
        let Some(current) = self.current.clone() else {
            return false;
        };
        let target = if self.monitor == "all" {
            None
        } else {
            self.monitor.parse::<i64>().ok()
        };
        match target {
            Some(index) => {
                self.assign.insert(index.to_string(), current);
            }
            None => {
                // Ohne Monitorliste bleibt nur der Eintrag "0"; der Aufrufer
                // ersetzt ihn beim Start durch alle erkannten Monitore.
                self.assign.insert("0".into(), current);
            }
        }
        self.current = None;
        true
    }

    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }

    /// Lädt `config.json`. Fehler und kaputte Dateien ergeben die Standardwerte
    /// (2.3.0 liest dann ebenfalls mit `DEFAULTS` weiter).
    pub fn load(path: &Path) -> Loaded {
        let mut cfg = match std::fs::read_to_string(path) {
            Ok(text) => match serde_json::from_str::<Value>(&text) {
                Ok(value) => Config::from_value(&value),
                Err(_) => Config::default(),
            },
            Err(_) => Config::default(),
        };
        let migrated = cfg.migrate_current();
        Loaded { config: cfg, migrated }
    }

    /// `save_config` (wallura.py:506-511): schreibt immer die ganze Datei.
    pub fn save(&self, path: &Path) -> bool {
        let text = match serde_json::to_string_pretty(self) {
            Ok(text) => text,
            Err(_) => return false,
        };
        write_atomic(path, text.as_bytes()).is_ok()
    }

    /// Zuweisungen auf vorhandene Monitore begrenzen (wallura.py:2001-2002).
    pub fn assign_for_monitor(&self, index: i64) -> Option<&str> {
        self.assign.get(&index.to_string()).map(|s| s.as_str())
    }

    pub fn monitor_target(&self) -> MonitorTarget {
        if self.monitor == "all" {
            MonitorTarget::All
        } else if let Ok(index) = self.monitor.parse::<i64>() {
            MonitorTarget::Index(index)
        } else {
            MonitorTarget::All
        }
    }

    /// Zielindizes wie `_target_indices` (wallura.py:3027-3034).
    pub fn target_indices(&self, monitors: usize) -> Vec<usize> {
        match self.monitor_target() {
            MonitorTarget::All => (0..monitors).collect(),
            MonitorTarget::Index(i) if i >= 0 && (i as usize) < monitors => vec![i as usize],
            MonitorTarget::Index(_) => Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorTarget {
    All,
    Index(i64),
}

fn parse_assign(value: Option<&Value>) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if let Some(obj) = value.and_then(|v| v.as_object()) {
        for (key, val) in obj {
            if key.chars().all(|c| c.is_ascii_digit()) && !key.is_empty() {
                if let Some(text) = val.as_str() {
                    out.insert(key.clone(), text.to_string());
                }
            }
        }
    }
    out
}

fn parse_bar(value: Option<&Value>) -> BarCfg {
    let obj = value.and_then(|v| v.as_object());
    let get = |key: &str| obj.and_then(|o| o.get(key));
    let default = BarCfg::default();
    let style = as_string(get("style")).unwrap_or(default.style);
    let side = as_string(get("side")).unwrap_or(default.side);
    BarCfg {
        on: as_bool(get("on"), false),
        style: if options::BAR_STYLES.contains(&style.as_str()) {
            style
        } else {
            "Blase".into()
        },
        side: if options::BAR_SIDES.contains(&side.as_str()) {
            side
        } else {
            "Aus".into()
        },
        apps: as_bool(get("apps"), true),
        media: as_bool(get("media"), true),
        status: as_bool(get("status"), true),
        taskbar: as_bool(get("taskbar"), true),
        monitor: as_i64(get("monitor"), 0).max(0),
        x: get("x").and_then(|v| v.as_i64()),
        y: get("y").and_then(|v| v.as_i64()),
    }
}

fn parse_notch(value: Option<&Value>) -> NotchCfg {
    let obj = value.and_then(|v| v.as_object());
    let get = |key: &str| obj.and_then(|o| o.get(key));
    NotchCfg {
        on: as_bool(get("on"), false),
        monitor: as_i64(get("monitor"), 0).max(0),
        glass: as_bool(get("glass"), true),
    }
}

fn parse_widgets(value: Option<&Value>) -> WidgetsCfg {
    let obj = value.and_then(|v| v.as_object());
    let get = |key: &str| obj.and_then(|o| o.get(key));
    let mut monitors: Vec<i64> = Vec::new();
    if let Some(list) = get("monitors").and_then(|v| v.as_array()) {
        for entry in list {
            if let Some(number) = entry.as_i64() {
                if number >= 0 && !monitors.contains(&number) {
                    monitors.push(number);
                }
            }
        }
    }
    let host = as_string(get("ping_host")).unwrap_or_else(|| "1.1.1.1:443".into());
    let host: String = host.trim().chars().take(120).collect();
    WidgetsCfg {
        music: as_bool(get("music"), false),
        battery: as_bool(get("battery"), false),
        ping: as_bool(get("ping"), false),
        clock_style: as_string(get("clock_style")).unwrap_or_else(|| "Gestapelt".into()),
        monitors,
        ping_host: if host.is_empty() {
            "1.1.1.1:443".into()
        } else {
            host
        },
        clock_24h: as_bool(get("clock_24h"), true),
    }
}

fn parse_desk(value: Option<&Value>) -> DeskCfg {
    let obj = value.and_then(|v| v.as_object());
    let get = |key: &str| obj.and_then(|o| o.get(key));
    let default = DeskCfg::default();
    let theme = as_string(get("theme")).unwrap_or(default.theme);
    let pos = as_string(get("pos")).unwrap_or(default.pos);
    let color = as_string(get("color")).unwrap_or(default.color);
    let text = collapse_spaces(&as_string(get("text")).unwrap_or_default());
    let text: String = text.chars().take(80).collect();
    DeskCfg {
        bg: as_string(get("bg")).unwrap_or_default(),
        theme: if options::DESK_THEMES.contains(&theme.as_str()) {
            theme
        } else {
            "Anime-Dämmerung".into()
        },
        clock: as_bool(get("clock"), true),
        date: as_bool(get("date"), true),
        text,
        pos: if options::DESK_POS.contains(&pos.as_str()) {
            pos
        } else {
            "Unten links".into()
        },
        color: if options::DESK_COLORS.contains(&color.as_str()) {
            color
        } else {
            "Weiß".into()
        },
        font: as_string(get("font")).unwrap_or_else(|| "Segoe UI".into()),
        size: as_i64(get("size"), 72).clamp(32, 140),
    }
}

/// Nur für Tests und Werkzeuge: die Standardwerte als JSON.
pub fn defaults_json() -> Value {
    json!(Config::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_230() {
        let cfg = Config::default();
        assert_eq!(cfg.volume, 0);
        assert_eq!(cfg.fit, "cover");
        assert_eq!(cfg.quality, "1080");
        assert_eq!(cfg.fps_limit, 30);
        assert_eq!(cfg.rotate_min, 0);
        assert_eq!(cfg.speed, 1.0);
        assert_eq!(cfg.brightness, 100);
        assert_eq!(cfg.monitor, "all");
        assert!(cfg.pause_fullscreen);
        assert!(cfg.notify_rotate);
        assert!(cfg.auto_update);
        assert_eq!(cfg.last_kind, "Alle");
        assert_eq!(cfg.icon, "Blau");
        assert_eq!(cfg.bar.style, "Blase");
        assert_eq!(cfg.bar.side, "Aus");
        assert!(cfg.bar.taskbar);
        assert!(cfg.notch.glass);
        assert_eq!(cfg.widgets.clock_style, "Gestapelt");
        assert_eq!(cfg.widgets.ping_host, "1.1.1.1:443");
        assert_eq!(cfg.desk.size, 72);
        assert_eq!(cfg.desk.theme, "Anime-Dämmerung");
    }

    #[test]
    fn unknown_top_level_keys_survive_roundtrip() {
        let raw = json!({"volume": 20, "mein_schluessel": {"a": 1}, "future": true});
        let cfg = Config::from_value(&raw);
        let out = cfg.to_value();
        assert_eq!(out["mein_schluessel"]["a"], 1);
        assert_eq!(out["future"], true);
        assert_eq!(out["volume"], 20);
    }

    #[test]
    fn unknown_nested_keys_are_dropped_like_230() {
        let raw = json!({"bar": {"on": true, "geheim": 1}});
        let cfg = Config::from_value(&raw);
        let out = cfg.to_value();
        assert_eq!(out["bar"]["on"], true);
        assert!(out["bar"].get("geheim").is_none());
    }

    #[test]
    fn invalid_values_are_repaired() {
        let raw = json!({
            "fit": "schräg", "volume": 500, "quality": "480", "fps_limit": 45,
            "rotate_min": 7, "speed": 1.1, "brightness": 90, "sort": "x",
            "icon": "Pink", "last_kind": "Musik", "look": "X",
            "monitor": 2, "widgets": {"monitors": [2, 2, -1, 0]},
            "desk": {"size": 999, "text": "  ein   Text  "},
            "assign": {"0": "a", "x": "b", "1": 5},
        });
        let cfg = Config::from_value(&raw);
        assert_eq!(cfg.fit, "cover");
        assert_eq!(cfg.volume, 100);
        assert_eq!(cfg.quality, "1080");
        assert_eq!(cfg.fps_limit, 30);
        assert_eq!(cfg.rotate_min, 0);
        assert_eq!(cfg.speed, 1.0);
        assert_eq!(cfg.brightness, 100);
        assert_eq!(cfg.sort, "new");
        assert_eq!(cfg.icon, "Blau");
        assert_eq!(cfg.last_kind, "Alle");
        assert_eq!(cfg.look, "Standard");
        assert_eq!(cfg.monitor, "2");
        assert_eq!(cfg.widgets.monitors, vec![2, 0]);
        assert_eq!(cfg.desk.size, 140);
        assert_eq!(cfg.desk.text, "ein Text");
        assert_eq!(cfg.assign.len(), 1);
        assert_eq!(cfg.assign["0"], "a");
    }

    #[test]
    fn bool_strings_are_normalized() {
        let raw = json!({"flip": "JA", "grayscale": "off", "random_start": "1"});
        let cfg = Config::from_value(&raw);
        assert!(cfg.flip);
        assert!(!cfg.grayscale);
        assert!(cfg.random_start);
    }

    #[test]
    fn current_is_migrated_to_assign_once() {
        let raw = json!({"current": "abc", "monitor": "1"});
        let cfg = Config::from_value(&raw);
        let mut cfg = cfg;
        assert!(cfg.migrate_current());
        assert_eq!(cfg.assign["1"], "abc");
        assert!(cfg.current.is_none());
        assert!(!cfg.migrate_current());
    }

    #[test]
    fn save_is_atomic_and_loads_back() {
        let dir = std::env::temp_dir().join(format!("wallura-test-{}", crate::util::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        let mut cfg = Config {
            volume: 42,
            ..Config::default()
        };
        cfg.extra.insert("bleibt".into(), json!(7));
        assert!(cfg.save(&path));
        assert!(!dir.join("config.json.tmp").exists());
        let loaded = Config::load(&path);
        assert_eq!(loaded.config.volume, 42);
        assert_eq!(loaded.config.extra["bleibt"], 7);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn broken_file_falls_back_to_defaults() {
        let dir = std::env::temp_dir().join(format!("wallura-test-{}", crate::util::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        std::fs::write(&path, "{kaputt").unwrap();
        let loaded = Config::load(&path);
        assert_eq!(loaded.config, Config::default());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn targets_follow_monitor_selection() {
        let mut cfg = Config::default();
        assert_eq!(cfg.target_indices(2), vec![0, 1]);
        cfg.monitor = "1".into();
        assert_eq!(cfg.target_indices(2), vec![1]);
        cfg.monitor = "5".into();
        assert!(cfg.target_indices(2).is_empty());
    }
}
