//! Start und öffentliche Schnittstelle des Handy-Dashboards.
//!
//! ```text
//! Handy (Browser)  ──HTTP/WS im lokalen Netz──►  wallura-dash (axum)
//!                                                     │
//!                                     Freigabe, Token, Grenzen
//!                                                     ▼
//!                                          Wallura (Tauri) führt aus
//! ```
//!
//! Standardmäßig **aus** (`dashboard.json` → `"enabled": false`). Der Server
//! hört nur auf privaten Adressen: jede Anfrage von einer öffentlichen Adresse
//! wird mit 403 abgewiesen, zusätzlich braucht jede Aktion ein Gerätetoken.

pub mod actions;
pub mod server;
pub mod state;
pub mod stats;

use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use tokio::sync::oneshot;

pub use state::{AllowedApp, Device, Live, PairCode, Store, ACTIONS, DEFAULT_PORT, PROFILES};
pub use stats::Usage;

/// Wird von der App gesetzt: führt Aktionen aus, die Wallpaper betreffen.
pub type Executor = Arc<dyn Fn(&str) -> Result<String, String> + Send + Sync>;

pub struct Inner {
    pub dir: PathBuf,
    pub store: RwLock<Store>,
    pub live: RwLock<Live>,
    pub cover: Mutex<Option<Vec<u8>>>,
    pub pair: Mutex<Option<PairCode>>,
    pub limits: Mutex<std::collections::HashMap<String, Vec<i64>>>,
    pub pair_attempts: Mutex<std::collections::HashMap<String, Vec<i64>>>,
    pub stats: Mutex<stats::Sampler>,
    pub handler: RwLock<Option<Executor>>,
    pub port: u16,
    pub running: AtomicBool,
}

impl Inner {
    pub fn store(&self) -> std::sync::RwLockReadGuard<'_, Store> {
        self.store.read().unwrap_or_else(|err| err.into_inner())
    }

    pub fn store_mut(&self) -> std::sync::RwLockWriteGuard<'_, Store> {
        self.store.write().unwrap_or_else(|err| err.into_inner())
    }

    pub fn live(&self) -> std::sync::RwLockReadGuard<'_, Live> {
        self.live.read().unwrap_or_else(|err| err.into_inner())
    }

    /// Gerät zum Token, oder `None` (dann 401).
    pub fn device(&self, token: &str) -> Option<Device> {
        if token.is_empty() {
            return None;
        }
        self.store().device_for_token(token).cloned()
    }

    pub fn execute(&self, command: &str) -> Result<String, String> {
        if let Some(result) = actions::run_local(command) {
            return result;
        }
        let handler = self
            .handler
            .read()
            .unwrap_or_else(|err| err.into_inner())
            .clone();
        match handler {
            Some(handler) => handler(command),
            None => Err("Wallura führt gerade nichts aus.".to_string()),
        }
    }
}

/// Laufender Server. Beim Ablegen (Drop) wird er beendet.
pub struct Dashboard {
    pub inner: Arc<Inner>,
    shutdown: Mutex<Option<oneshot::Sender<()>>>,
    thread: Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl Dashboard {
    /// Startet den Server im Hintergrund. `bind` ist die Adresse, auf der
    /// gelauscht wird (Standard: alle Schnittstellen, Port aus der Datei).
    pub fn start(dir: &Path, port: u16) -> Result<Self, String> {
        let store = Store::load(dir);
        let inner = Arc::new(Inner {
            dir: dir.to_path_buf(),
            store: RwLock::new(store),
            live: RwLock::new(Live::default()),
            cover: Mutex::new(None),
            pair: Mutex::new(None),
            limits: Mutex::new(Default::default()),
            pair_attempts: Mutex::new(Default::default()),
            stats: Mutex::new(stats::Sampler::new()),
            handler: RwLock::new(None),
            port,
            running: AtomicBool::new(false),
        });
        let (tx, rx) = oneshot::channel::<()>();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();
        let worker = inner.clone();
        let thread = std::thread::Builder::new()
            .name("wallura-dash".to_string())
            .spawn(move || {
                server::run(worker, port, ready_tx, rx);
            })
            .map_err(|err| format!("Dashboard-Thread ließ sich nicht starten: {err}"))?;
        match ready_rx.recv_timeout(std::time::Duration::from_secs(10)) {
            Ok(Ok(())) => Ok(Self {
                inner,
                shutdown: Mutex::new(Some(tx)),
                thread: Mutex::new(Some(thread)),
            }),
            Ok(Err(err)) => {
                let _ = thread.join();
                Err(err)
            }
            Err(_) => Err("Der Dashboard-Server meldet sich nicht.".to_string()),
        }
    }

    pub fn port(&self) -> u16 {
        self.inner.port
    }

    /// Adressen, unter denen das Handy die Seite erreicht.
    pub fn urls(&self) -> Vec<String> {
        let port = self.inner.port;
        let mut urls: Vec<String> = server::lan_addresses()
            .into_iter()
            .map(|ip| format!("http://{ip}:{port}"))
            .collect();
        urls.push(format!("http://127.0.0.1:{port}"));
        urls
    }

    /// Wiedergabe-Stand für die Kachel setzen (von der App gepflegt).
    pub fn set_live(&self, live: Live) {
        *self.inner.live.write().unwrap_or_else(|err| err.into_inner()) = live;
    }

    /// Aktuelles Vorschaubild (JPEG) für `/api/cover`.
    pub fn set_cover(&self, bytes: Option<Vec<u8>>) {
        *self.inner.cover.lock().unwrap_or_else(|err| err.into_inner()) = bytes;
    }

    pub fn set_executor(&self, handler: Executor) {
        *self
            .inner
            .handler
            .write()
            .unwrap_or_else(|err| err.into_inner()) = Some(handler);
    }

    /// Neuen Einmal-Code erzeugen (alter Code wird ungültig).
    pub fn new_pair_code(&self) -> PairCode {
        let pair = PairCode::new(chrono::Utc::now().timestamp());
        *self.inner.pair.lock().unwrap_or_else(|err| err.into_inner()) = Some(pair.clone());
        state::log(&self.inner.dir, "Kopplungscode erzeugt (gültig 5 Minuten)");
        pair
    }

    /// QR-Code als SVG für die Einstellungsseite.
    pub fn pair_svg(&self, url: &str) -> String {
        use qrcode::render::svg;
        let code = qrcode::QrCode::new(url.as_bytes());
        match code {
            Ok(code) => code
                .render::<svg::Color>()
                .min_dimensions(180, 180)
                .dark_color(svg::Color("#e9f2ff"))
                .light_color(svg::Color("#111319"))
                .build(),
            Err(_) => String::new(),
        }
    }

    pub fn stop(&self) {
        if let Some(tx) = self.shutdown.lock().unwrap_or_else(|err| err.into_inner()).take() {
            let _ = tx.send(());
        }
        if let Some(thread) = self.thread.lock().unwrap_or_else(|err| err.into_inner()).take() {
            let _ = thread.join();
        }
        self.inner.running.store(false, Ordering::SeqCst);
    }
}

impl Drop for Dashboard {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Adresse des Rechners im lokalen Netz (für QR-Code und Anzeige).
pub fn primary_url(port: u16) -> String {
    server::lan_addresses()
        .into_iter()
        .next()
        .map(|ip| format!("http://{ip}:{port}"))
        .unwrap_or_else(|| format!("http://127.0.0.1:{port}"))
}

/// Kopplungs-URL, die im QR-Code steht.
pub fn pair_url(port: u16) -> String {
    format!("{}/?koppeln=1", primary_url(port))
}

/// Prüft eine Peer-Adresse (für Tests und die Handler).
pub fn peer_allowed(peer: SocketAddr) -> bool {
    state::is_private(&IpAddr::from(peer.ip()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_point_to_the_local_network() {
        let port = 8765;
        let url = primary_url(port);
        assert!(url.starts_with("http://"), "{url}");
        assert!(url.ends_with(":8765"), "{url}");
        assert!(pair_url(port).contains("koppeln=1"));
    }

    #[test]
    fn public_peers_are_rejected() {
        assert!(peer_allowed("192.168.1.5:5000".parse().unwrap()));
        assert!(!peer_allowed("8.8.8.8:5000".parse().unwrap()));
    }
}
