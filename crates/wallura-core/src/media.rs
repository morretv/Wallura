//! Medien, Akku, Ping und Uhr – die Daten, die Notch und Widgets anzeigen.
//!
//! Vorlage: `wallura_media.py`. Alles hier ist reine Logik ohne Windows-Aufrufe
//! und damit überall testbar; die Windows-Anbindung (SMTC, Akku) steht in
//! `wallura-win`, das Messen des Pings macht dieses Modul selbst.

use chrono::{DateTime, Datelike, Local, Timelike};

/// Farben aus `wallura_widgets.py:36-43`.
pub const ACCENT_RGB: (u8, u8, u8) = (92, 200, 255);
pub const TEXT_RGB: (u8, u8, u8) = (243, 245, 249);
pub const MUTED_RGB: (u8, u8, u8) = (141, 150, 168);
/// `wallura_theme.py:36` – etwas weicher als `MUTED_RGB`.
pub const DIM_RGB: (u8, u8, u8) = (110, 120, 136);
pub const OK_RGB: (u8, u8, u8) = (126, 240, 192);
pub const WARN_RGB: (u8, u8, u8) = (245, 191, 63);
pub const BAD_RGB: (u8, u8, u8) = (255, 111, 126);
pub const PANEL_RGB: (u8, u8, u8) = (17, 19, 25);

/// Notch-Farben aus `wallura_theme.py:43-47`.
pub const CHIP: &str = "#1A2130";
pub const CHIP_HOVER: &str = "#232C3E";
pub const CHIP_ACTIVE: &str = "#12344A";
pub const CHIP_BORDER: &str = "#2C374A";
pub const CHIP_BORDER_ACTIVE: &str = "#3E7FA8";

pub const WEEK: [&str; 7] = [
    "Montag",
    "Dienstag",
    "Mittwoch",
    "Donnerstag",
    "Freitag",
    "Samstag",
    "Sonntag",
];

pub const MONTH: [&str; 12] = [
    "Januar",
    "Februar",
    "März",
    "April",
    "Mai",
    "Juni",
    "Juli",
    "August",
    "September",
    "Oktober",
    "November",
    "Dezember",
];

/// Ein Stand der Medienanzeige – dieselben Schlüssel wie `wallura_media.py:40`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MediaSnapshot {
    pub active: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub app: String,
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
    /// Rohdaten des Covers (JPEG/PNG), wie SMTC sie liefert.
    pub cover: Option<Vec<u8>>,
    pub stamp: f64,
}

impl MediaSnapshot {
    /// `empty_media()` (wallura_media.py:35-38).
    pub fn empty() -> Self {
        Self::default()
    }

    /// Beschriftung der zugeklappten Pille (`wallura_notch.py:268-279`).
    pub fn pill_label(&self) -> &str {
        let title = self.title.trim();
        if self.active && !title.is_empty() {
            title
        } else {
            "Wallura"
        }
    }

    /// Gekürzter Titel für die Pille: ab 25 Zeichen 24 + „…“ (wallura_notch.py:272).
    pub fn pill_text(&self) -> String {
        let label = self.pill_label();
        shorten(label, 24)
    }

    /// Titel/Künstler mit Rückfalltexten für den Notch (`wallura_notch.py:387-390`).
    pub fn notch_title(&self) -> String {
        let title = self.title.trim();
        if title.is_empty() {
            "Unbekannter Titel".to_string()
        } else {
            title.to_string()
        }
    }

    pub fn notch_artist(&self) -> String {
        let artist = self.artist.trim();
        let artist = if artist.is_empty() {
            "Unbekannter Künstler"
        } else {
            artist
        };
        // wallura_notch.py:392: artist[:44]
        artist.chars().take(44).collect()
    }

    /// Fortschritt 0…1 (`wallura_notch.py:396-398`).
    pub fn fraction(&self) -> f64 {
        if self.duration > 0.0 {
            (self.position / self.duration).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

/// `title[:max-1] + "…"`, in Zeichen gezählt.
pub fn shorten(text: &str, max: usize) -> String {
    let count = text.chars().count();
    if count <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// `fmt_time` / `fmt_seconds`: `m:ss`, nie negativ (wallura_notch.py:80-86).
pub fn fmt_time(seconds: f64) -> String {
    let value = if seconds.is_finite() && seconds > 0.0 {
        seconds as i64
    } else {
        0
    };
    format!("{}:{:02}", value / 60, value % 60)
}

/// Akkuzustand (`wallura_media.py:298-330`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatteryState {
    pub percent: Option<i64>,
    pub charging: bool,
    pub minutes: Option<i64>,
}

/// Ping-Zustand (`wallura_media.py:321-360`).
#[derive(Debug, Clone, PartialEq)]
pub struct PingState {
    pub ms: Option<f64>,
    pub ok: bool,
    pub host: String,
    pub error: String,
}

impl Default for PingState {
    fn default() -> Self {
        Self {
            ms: None,
            ok: false,
            host: "1.1.1.1:443".to_string(),
            error: String::new(),
        }
    }
}

impl PingState {
    pub fn value(&self) -> String {
        match self.ms {
            Some(ms) => format!("{} ms", (ms).round() as i64),
            None => "–".to_string(),
        }
    }

    pub fn color(&self) -> (u8, u8, u8) {
        ping_color(self.ms)
    }
}

/// `ping_color` (wallura_widgets.py:139-146): < 60 grün, < 150 gelb, sonst rot.
pub fn ping_color(ms: Option<f64>) -> (u8, u8, u8) {
    match ms {
        None => MUTED_RGB,
        Some(ms) if ms < 60.0 => OK_RGB,
        Some(ms) if ms < 150.0 => WARN_RGB,
        Some(_) => BAD_RGB,
    }
}

/// Akku-Farbe im Widget (wallura_widgets.py:322): > 30 grün, > 12 gelb, sonst rot.
pub fn battery_color(percent: i64) -> (u8, u8, u8) {
    if percent > 30 {
        OK_RGB
    } else if percent > 12 {
        WARN_RGB
    } else {
        BAD_RGB
    }
}

/// `split_host` (wallura_media.py:321-328): `host:port` oder nur `host`.
pub fn split_host(target: &str) -> (String, u16) {
    let target = target.trim();
    let target = if target.is_empty() {
        "1.1.1.1"
    } else {
        target
    };
    if target.matches(':').count() == 1 {
        if let Some((host, port)) = target.rsplit_once(':') {
            if let Ok(port) = port.parse::<u16>() {
                return (host.trim().to_string(), port);
            }
        }
    }
    (target.to_string(), 443)
}

/// TCP-Verbindungszeit in Millisekunden (wallura_media.py:345-360).
///
/// Kein ICMP: 2.3.0 misst den Verbindungsaufbau, weil das ohne Adminrechte
/// funktioniert.
pub fn probe(host: &str, port: u16, timeout: std::time::Duration) -> Option<f64> {
    use std::net::{TcpStream, ToSocketAddrs};
    let started = std::time::Instant::now();
    let addrs: Vec<_> = (host, port).to_socket_addrs().ok()?.collect();
    for addr in addrs {
        if TcpStream::connect_timeout(&addr, timeout).is_ok() {
            return Some(started.elapsed().as_secs_f64() * 1000.0);
        }
    }
    None
}

/// Uhrzeilen der Day-Clock (`wallura_media.py:396-416`).
///
/// Rückgabe: (Text, Größenfaktor, fett) – dieselben vier Stile wie in 2.3.0.
pub fn clock_lines(style: &str, now: DateTime<Local>, use_24h: bool) -> Vec<(String, f32, bool)> {
    let hour = now.hour();
    let clock = if use_24h {
        format!("{hour:02}:{:02}", now.minute())
    } else {
        let suffix = if hour < 12 { "AM" } else { "PM" };
        format!("{}:{:02} {suffix}", hour % 12, now.minute())
    };
    let short = format!(
        "{}, {}. {}",
        WEEK[now.weekday().num_days_from_monday() as usize],
        now.day(),
        MONTH[now.month0() as usize]
    );
    match style {
        "Uhr groß" => vec![(clock, 1.0, true), (short, 0.28, false)],
        "Kompakt" => vec![(format!("{clock}  ·  {short}"), 0.62, true)],
        "Nur Uhrzeit" => vec![(clock, 1.0, true)],
        _ => vec![
            (
                WEEK[now.weekday().num_days_from_monday() as usize].to_string(),
                0.34,
                false,
            ),
            (
                format!("{}. {}", now.day(), MONTH[now.month0() as usize]),
                0.44,
                true,
            ),
            (clock, 1.0, true),
        ],
    }
}

/// `HH:MM` in 24 Stunden (Pille, Kopf des Panels).
pub fn clock_24h(now: DateTime<Local>) -> String {
    format!("{:02}:{:02}", now.hour(), now.minute())
}

/// `Montag, 3. Dezember` (wallura_notch.py:305-307).
pub fn date_line(now: DateTime<Local>) -> String {
    format!(
        "{}, {}. {}",
        WEEK[now.weekday().num_days_from_monday() as usize],
        now.day(),
        MONTH[now.month0() as usize]
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(day: u32, hour: u32, minute: u32) -> DateTime<Local> {
        // 3. Dezember 2026 ist ein Donnerstag.
        Local
            .with_ymd_and_hms(2026, 12, day, hour, minute, 0)
            .unwrap()
    }

    #[test]
    fn times_match_230_formatting() {
        assert_eq!(fmt_time(0.0), "0:00");
        assert_eq!(fmt_time(5.0), "0:05");
        assert_eq!(fmt_time(61.0), "1:01");
        assert_eq!(fmt_time(599.9), "9:59");
        assert_eq!(fmt_time(-4.0), "0:00");
        assert_eq!(fmt_time(f64::NAN), "0:00");
    }

    #[test]
    fn titles_are_shortened_like_python() {
        assert_eq!(shorten("kurz", 24), "kurz");
        assert_eq!(shorten("x".repeat(24).as_str(), 24), "x".repeat(24));
        assert_eq!(shorten("x".repeat(25).as_str(), 24), format!("{}…", "x".repeat(23)));
        let mut media = MediaSnapshot::empty();
        assert_eq!(media.pill_text(), "Wallura");
        media.active = true;
        media.title = "Ein sehr langer Titel für die Pille".into();
        assert_eq!(media.pill_text(), "Ein sehr langer Titel f…");
        assert_eq!(media.notch_title(), "Ein sehr langer Titel für die Pille");
        media.title = "  ".into();
        assert_eq!(media.notch_title(), "Unbekannter Titel");
        assert_eq!(media.notch_artist(), "Unbekannter Künstler");
    }

    #[test]
    fn progress_is_clamped() {
        let mut media = MediaSnapshot::empty();
        assert_eq!(media.fraction(), 0.0);
        media.position = 30.0;
        media.duration = 120.0;
        assert!((media.fraction() - 0.25).abs() < 1e-9);
        media.position = 500.0;
        assert_eq!(media.fraction(), 1.0);
    }

    #[test]
    fn ping_colors_and_values() {
        assert_eq!(ping_color(None), MUTED_RGB);
        assert_eq!(ping_color(Some(12.0)), OK_RGB);
        assert_eq!(ping_color(Some(59.9)), OK_RGB);
        assert_eq!(ping_color(Some(60.0)), WARN_RGB);
        assert_eq!(ping_color(Some(149.0)), WARN_RGB);
        assert_eq!(ping_color(Some(150.0)), BAD_RGB);
        let mut ping = PingState::default();
        assert_eq!(ping.value(), "–");
        ping.ms = Some(42.4);
        assert_eq!(ping.value(), "42 ms");
    }

    #[test]
    fn battery_colors_follow_the_three_steps() {
        assert_eq!(battery_color(80), OK_RGB);
        assert_eq!(battery_color(31), OK_RGB);
        assert_eq!(battery_color(30), WARN_RGB);
        assert_eq!(battery_color(13), WARN_RGB);
        assert_eq!(battery_color(12), BAD_RGB);
        assert_eq!(battery_color(0), BAD_RGB);
    }

    #[test]
    fn ping_target_parsing() {
        assert_eq!(split_host("").0, "1.1.1.1");
        assert_eq!(split_host(""), (("1.1.1.1".to_string(), 443)));
        assert_eq!(split_host("example.com"), (("example.com".to_string(), 443)));
        assert_eq!(
            split_host("1.1.1.1:53"),
            ("1.1.1.1".to_string(), 53)
        );
        assert_eq!(
            split_host("2001:db8::1"),
            ("2001:db8::1".to_string(), 443)
        );
        assert_eq!(split_host("host:abc"), ("host:abc".to_string(), 443));
    }

    #[test]
    fn clock_styles_match_230() {
        let now = at(3, 7, 5);
        assert_eq!(
            clock_lines("Gestapelt", now, true),
            vec![
                ("Donnerstag".to_string(), 0.34, false),
                ("3. Dezember".to_string(), 0.44, true),
                ("07:05".to_string(), 1.0, true)
            ]
        );
        assert_eq!(
            clock_lines("Uhr groß", now, true),
            vec![
                ("07:05".to_string(), 1.0, true),
                ("Donnerstag, 3. Dezember".to_string(), 0.28, false)
            ]
        );
        assert_eq!(
            clock_lines("Kompakt", now, true),
            vec![("07:05  ·  Donnerstag, 3. Dezember".to_string(), 0.62, true)]
        );
        assert_eq!(
            clock_lines("Nur Uhrzeit", now, true),
            vec![("07:05".to_string(), 1.0, true)]
        );
        assert_eq!(
            clock_lines("Gestapelt", at(3, 13, 4), false)[2].0,
            "1:04 PM"
        );
        assert_eq!(clock_24h(now), "07:05");
        assert_eq!(date_line(now), "Donnerstag, 3. Dezember");
    }

    #[test]
    fn probe_measures_a_local_listener() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("Port");
        let port = listener.local_addr().unwrap().port();
        let ms = probe("127.0.0.1", port, std::time::Duration::from_millis(500));
        let ms = ms.expect("Messung");
        assert!((0.0..500.0).contains(&ms), "unplausibel: {ms}");
    }

    #[test]
    fn probe_reports_nothing_without_listener() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("Port");
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        assert!(probe("127.0.0.1", port, std::time::Duration::from_millis(200)).is_none());
    }
}
