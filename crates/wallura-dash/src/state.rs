//! Zustand des Handy-Dashboards: Kopplung, Geräte, Freigaben, Grenzen.
//!
//! Alles wird in `%APPDATA%\Wallura\dashboard.json` abgelegt – **nicht** in
//! `config.json`. Damit bleiben die Einstellungen von 2.3.0 unberührt, und ein
//! Zurückwechseln zu 2.3.0 findet keine fremden Schlüssel vor.

use std::collections::HashMap;
use std::net::IpAddr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Fester Port; im lokalen Netz gut merklich und frei.
pub const DEFAULT_PORT: u16 = 8765;
/// Gültigkeit des Einmal-Codes beim Koppeln.
pub const PAIR_TTL_SECS: i64 = 300;
/// Höchstens so viele Aktionen je Gerät im Zeitfenster.
pub const ACTION_LIMIT: usize = 20;
pub const ACTION_WINDOW_SECS: i64 = 60;
/// Höchstens so viele Kopplungsversuche je Adresse im Zeitfenster.
pub const PAIR_LIMIT: usize = 6;
pub const PAIR_WINDOW_SECS: i64 = 300;

/// Profile wie im Referenzvideo „Dein Schreibtisch“.
pub const PROFILES: [&str; 3] = ["Gaming", "Arbeit", "Klassisch"];

/// Aktionen, die das Handy auslösen darf, wenn der Nutzer sie freigibt.
// 2.3.0 kennt kein „vorheriges Wallpaper“ (die Leiste hat Pause, Weiter,
// Stopp) – deshalb gibt es auch hier keinen Knopf dafür.
pub const ACTIONS: [(&str, &str); 8] = [
    ("media_play_pause", "Wiedergabe pausieren/fortsetzen"),
    ("media_next", "Nächstes Wallpaper"),
    ("wallpaper_next", "Wallpaper weiter"),
    ("wallpaper_stop", "Wallpaper stoppen"),
    ("lock", "PC sperren"),
    ("shutdown", "PC herunterfahren"),
    ("restart", "PC neu starten"),
    ("open_app", "Freigegebenes Programm starten"),
];

/// Diese Aktionen sind gefährlich und deshalb **standardmäßig gesperrt**.
pub fn dangerous(action: &str) -> bool {
    matches!(action, "lock" | "shutdown" | "restart" | "open_app")
}

fn default_allow() -> Vec<String> {
    ["media_play_pause", "media_next", "wallpaper_next", "wallpaper_stop"]
        .iter()
        .map(|value| value.to_string())
        .collect()
}

/// Ein Programm, das vom Handy gestartet werden darf.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AllowedApp {
    pub id: String,
    pub label: String,
    pub program: String,
}

fn default_apps() -> Vec<AllowedApp> {
    vec![AllowedApp {
        id: "musik".to_string(),
        label: "Musik-App".to_string(),
        program: String::new(),
    }]
}

/// Ein gekoppeltes Handy. Das Token selbst wird **nicht** gespeichert, nur sein
/// SHA-256-Abdruck – wie bei einem Passwort.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub token_hash: String,
    pub created: i64,
    pub last_seen: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Store {
    pub enabled: bool,
    pub port: u16,
    pub profile: String,
    #[serde(default)]
    pub devices: Vec<Device>,
    #[serde(default = "default_allow")]
    pub allow: Vec<String>,
    #[serde(default = "default_apps")]
    pub apps: Vec<AllowedApp>,
}

impl Default for Store {
    fn default() -> Self {
        Self {
            enabled: false,
            port: DEFAULT_PORT,
            profile: "Gaming".to_string(),
            devices: Vec::new(),
            allow: default_allow(),
            apps: default_apps(),
        }
    }
}

impl Store {
    pub fn path(dir: &Path) -> PathBuf {
        dir.join("dashboard.json")
    }

    pub fn load(dir: &Path) -> Self {
        let mut store: Store = wallura_core::util::read_json(&Self::path(dir))
            .and_then(|value| serde_json::from_value(value).ok())
            .unwrap_or_default();
        if !PROFILES.contains(&store.profile.as_str()) {
            store.profile = "Gaming".to_string();
        }
        if store.port == 0 {
            store.port = DEFAULT_PORT;
        }
        store.allow.retain(|action| ACTIONS.iter().any(|(id, _)| id == action));
        store
    }

    pub fn save(&self, dir: &Path) {
        if let Ok(value) = serde_json::to_value(self) {
            wallura_core::util::write_json(&Self::path(dir), &value);
        }
    }

    pub fn allowed(&self, action: &str) -> bool {
        self.allow.iter().any(|entry| entry == action)
    }

    /// Gerät anhand des Tokens finden (Vergleich über den Abdruck).
    pub fn device_for_token(&self, token: &str) -> Option<&Device> {
        let hash = token_hash(token);
        self.devices.iter().find(|device| device.token_hash == hash)
    }
}

/// Einmal-Code für die Kopplung; gilt fünf Minuten und nur einmal.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PairCode {
    pub code: String,
    pub expires: i64,
}

impl PairCode {
    pub fn new(now: i64) -> Self {
        use rand::Rng;
        let code = format!("{:06}", rand::thread_rng().gen_range(0..1_000_000u32));
        Self {
            code,
            expires: now + PAIR_TTL_SECS,
        }
    }

    pub fn valid(&self, entered: &str, now: i64) -> bool {
        if now > self.expires {
            return false;
        }
        let left = self.code.as_bytes();
        let right = entered.trim().as_bytes();
        if left.len() != right.len() {
            return false;
        }
        use subtle::ConstantTimeEq;
        left.ct_eq(right).into()
    }
}

pub fn token_hash(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    wallura_core::util::hex(&hasher.finalize())
}

/// Neues Gerätetoken: 32 Byte Zufall als Hex (64 Zeichen).
pub fn new_token() -> String {
    use rand::RngCore;
    let mut raw = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut raw);
    wallura_core::util::hex(&raw)
}

pub fn new_device(name: &str, token: &str, now: i64) -> Device {
    Device {
        id: wallura_core::util::new_id(),
        name: name.trim().chars().take(40).collect(),
        token_hash: token_hash(token),
        created: now,
        last_seen: now,
    }
}

/// Nur private Adressen – kein Zugriff aus dem Internet.
pub fn is_private(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_private() || v4.is_loopback() || v4.is_link_local() || v4.is_unspecified()
        }
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_private(&IpAddr::V4(mapped));
            }
            // ::1, fc00::/7 (eindeutig lokal) und fe80::/10 (link-lokal)
            v6.is_loopback()
                || v6.is_unspecified()
                || (v6.segments()[0] & 0xfe00) == 0xfc00
                || (v6.segments()[0] & 0xffc0) == 0xfe80
        }
    }
}

/// Einfaches Zeitfenster: höchstens `limit` Treffer je `window` Sekunden.
pub fn take_hit(
    map: &mut HashMap<String, Vec<i64>>,
    key: &str,
    limit: usize,
    window: i64,
    now: i64,
) -> bool {
    let hits = map.entry(key.to_string()).or_default();
    hits.retain(|stamp| now - *stamp < window);
    if hits.len() >= limit {
        return false;
    }
    hits.push(now);
    true
}

/// Wiedergabe-Stand für die Kachel auf dem Handy.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Live {
    pub wallpaper: String,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    /// 0..1; 0 bedeutet „unbekannt“ (dann zeigt die Seite keinen Fortschritt).
    pub progress: f64,
    pub monitors: usize,
    pub cover: bool,
}

/// Schreibt eine Zeile nach `dashboard.log` (ohne Rückmeldung).
pub fn log(dir: &Path, text: &str) {
    use std::io::Write;
    let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    let line = format!("[{stamp}] {text}\n");
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("dashboard.log"))
    {
        let _ = file.write_all(line.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairing_code_is_six_digits_valid_once_and_expires() {
        let now = 1_000_000;
        let pair = PairCode::new(now);
        assert_eq!(pair.code.len(), 6);
        assert!(pair.code.chars().all(|c| c.is_ascii_digit()));
        assert!(pair.valid(&pair.code, now));
        assert!(pair.valid(&format!(" {} ", pair.code), now));
        assert!(!pair.valid("000000", now) || pair.code == "000000");
        assert!(!pair.valid(&pair.code, now + PAIR_TTL_SECS + 1));
        assert!(!pair.valid("12345", now));
    }

    #[test]
    fn tokens_are_random_and_only_stored_as_hash() {
        let first = new_token();
        let second = new_token();
        assert_eq!(first.len(), 64);
        assert_ne!(first, second);
        let device = new_device("Handy von Mauro", &first, 5);
        assert_eq!(device.token_hash, token_hash(&first));
        assert_ne!(device.token_hash, first);
        assert_eq!(device.name, "Handy von Mauro");
        let store = Store {
            devices: vec![device],
            ..Store::default()
        };
        assert!(store.device_for_token(&first).is_some());
        assert!(store.device_for_token(&second).is_none());
    }

    #[test]
    fn only_private_addresses_pass() {
        for allowed in ["192.168.1.20", "10.0.0.5", "172.16.4.9", "127.0.0.1", "::1", "fe80::1", "fd00::2"] {
            assert!(is_private(&allowed.parse().unwrap()), "{allowed}");
        }
        for denied in ["8.8.8.8", "1.1.1.1", "172.32.0.1", "203.0.113.9"] {
            assert!(!is_private(&denied.parse().unwrap()), "{denied}");
        }
        // IPv4-in-IPv6 (so sehen Verbindungen im Dual-Stack aus)
        assert!(is_private(&"::ffff:192.168.0.7".parse().unwrap()));
    }

    #[test]
    fn dangerous_actions_are_off_by_default() {
        let store = Store::default();
        assert!(!store.enabled);
        for (id, _) in ACTIONS {
            if dangerous(id) {
                assert!(!store.allowed(id), "{id} darf nicht voreingestellt sein");
            }
        }
        assert!(store.allowed("media_play_pause"));
    }

    #[test]
    fn rate_limit_window_counts_and_resets() {
        let mut map = HashMap::new();
        let now = 10_000;
        for _ in 0..ACTION_LIMIT {
            assert!(take_hit(&mut map, "geraet", ACTION_LIMIT, ACTION_WINDOW_SECS, now));
        }
        assert!(!take_hit(&mut map, "geraet", ACTION_LIMIT, ACTION_WINDOW_SECS, now));
        assert!(take_hit(
            &mut map,
            "geraet",
            ACTION_LIMIT,
            ACTION_WINDOW_SECS,
            now + ACTION_WINDOW_SECS + 1
        ));
    }

    #[test]
    fn store_round_trips_and_drops_unknown_actions() {
        let dir = std::env::temp_dir().join(format!("wallura-dash-{}", wallura_core::util::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut store = Store::default();
        store.enabled = true;
        store.profile = "Arbeit".to_string();
        store.allow.push("unfug".to_string());
        store.devices.push(new_device("Handy", &new_token(), 1));
        store.save(&dir);

        let loaded = Store::load(&dir);
        assert!(loaded.enabled);
        assert_eq!(loaded.profile, "Arbeit");
        assert_eq!(loaded.devices.len(), 1);
        assert!(!loaded.allowed("unfug"));
        assert_eq!(loaded.port, DEFAULT_PORT);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn unknown_profile_falls_back_to_gaming() {
        let dir = std::env::temp_dir().join(format!("wallura-dash-{}", wallura_core::util::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            Store::path(&dir),
            br#"{"enabled":true,"port":8765,"profile":"Unsinn","devices":[],"allow":[],"apps":[]}"#,
        )
        .unwrap();
        assert_eq!(Store::load(&dir).profile, "Gaming");
        std::fs::remove_dir_all(&dir).ok();
    }
}
