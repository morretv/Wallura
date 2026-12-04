//! Notch-Inhalte (Pille und Panel) – Texte und Werte aus `wallura_notch.py`.
//!
//! Hier steht nur, *was* angezeigt wird; gezeichnet wird in der Oberfläche
//! (`app/ui/notch.html`) und das Fenster führt `app/src-tauri/src/notch.rs`.

use crate::config::WidgetsCfg;
use crate::media::{
    clock_24h, date_line, fmt_time, BatteryState, MediaSnapshot, PingState, BAD_RGB, DIM_RGB,
    MUTED_RGB, OK_RGB, TEXT_RGB, WARN_RGB,
};
use chrono::{DateTime, Local};

/// Die vier Reiter (`wallura_notch.py:52-55`).
pub const TABS: [(&str, &str); 4] = [
    ("musik", "Musik"),
    ("widgets", "Widgets"),
    ("links", "Schnellzugriff"),
    ("info", "Info"),
];

/// Die elf Schnellzugriffe (`wallura_notch.py:62-73`): (Text, Glyphe, Ziel).
///
/// Leeres Ziel = Wallura-Fenster öffnen (`show_app`); „Desktop-Extras“ öffnet
/// wie in 2.3.0 ebenfalls das Fenster (`_extras` ruft `_app`).
pub const LINKS: [(&str, char, &str); 11] = [
    ("YouTube", '\u{E714}', "https://www.youtube.com"),
    ("Ordner", '\u{E8B7}', "shell:Downloads"),
    ("Einstellungen", '\u{E713}', "ms-settings:"),
    ("Sound", '\u{E767}', "ms-settings:sound"),
    ("Netzwerk", '\u{E774}', "ms-settings:network"),
    ("Mitteilungen", '\u{EA8F}', "ms-settings:notifications"),
    ("Zwischenablage", '\u{E77F}', "ms-settings:clipboard"),
    ("Telefon", '\u{E8EA}', "ms-settings:mobile-devices"),
    ("Bluetooth", '\u{E702}', "ms-settings:bluetooth"),
    ("Wallura öffnen", '\u{E71D}', ""),
    ("Desktop-Extras", '\u{E790}', ""),
];

/// Hinweiszeilen im Reiter „Info“ (`wallura_notch.py:566-570`).
pub const INFO_LINES: [&str; 4] = [
    "Klicks erreichen den Notch, ohne der laufenden App den Fokus zu nehmen.",
    "Bei Vollbild-Apps blenden sich Leiste und Notch automatisch aus.",
    "Der Infobereich öffnet Netzwerk, Sound und Mitteilungen in Windows.",
    "Alles lässt sich unter Einstellungen → Desktop-Extras abschalten.",
];

pub const INFO_SUB: &str = "Notch, Taskleiste und Widgets sind eigene Designs von Wallura.";

/// Maße aus `wallura_notch.py:89-90`.
pub const COLLAPSED_W: f64 = 252.0;
pub const COLLAPSED_H: f64 = 40.0;
pub const PANEL_W: f64 = 600.0;
pub const PANEL_H: f64 = 452.0;

/// Eine Karte im Reiter „Widgets“ (2×2, 122 px hoch).
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub label: &'static str,
    pub value: String,
    pub sub: String,
    pub color: (u8, u8, u8),
    /// Nur bei der Akku-Karte: Füllstand für die 16 Segmente.
    pub fill: Option<i64>,
}

/// Die vier Karten (`wallura_notch.py:489-503`).
pub fn cards(
    widgets: &WidgetsCfg,
    battery: Option<BatteryState>,
    ping: &PingState,
    now: DateTime<Local>,
) -> Vec<Card> {
    let (battery_value, battery_sub, battery_color) = match battery {
        None => ("–".to_string(), "Kein Akku erkannt".to_string(), MUTED_RGB),
        Some(state) => (
            match state.percent {
                Some(percent) => format!("{percent} %"),
                None => "–".to_string(),
            },
            if state.charging {
                "wird geladen".to_string()
            } else {
                "im Akkubetrieb".to_string()
            },
            if state.charging { OK_RGB } else { TEXT_RGB },
        ),
    };

    let (ping_value, ping_sub, ping_color) = match ping.ms {
        None => ("–".to_string(), "keine Verbindung".to_string(), MUTED_RGB),
        Some(ms) => (
            format!("{} ms", (ms).round() as i64),
            ping.host.chars().take(26).collect::<String>(),
            match ms {
                ms if ms < 60.0 => OK_RGB,
                ms if ms < 150.0 => WARN_RGB,
                _ => BAD_RGB,
            },
        ),
    };

    let mut on: Vec<&str> = Vec::new();
    if widgets.music {
        on.push("Musik");
    }
    if widgets.battery {
        on.push("Akku");
    }
    if widgets.ping {
        on.push("Ping");
    }

    vec![
        Card {
            label: "AKKU",
            value: battery_value,
            sub: battery_sub,
            color: battery_color,
            fill: battery.and_then(|state| state.percent),
        },
        Card {
            label: "PING",
            value: ping_value,
            sub: ping_sub,
            color: ping_color,
            fill: None,
        },
        Card {
            label: "UHRZEIT",
            value: clock_24h(now),
            sub: date_line(now),
            color: TEXT_RGB,
            fill: None,
        },
        Card {
            label: "WIDGETS",
            value: format!("{} von 3", on.len()),
            sub: format!(
                "{}\nDay-Clock: {}",
                if on.is_empty() {
                    "alle aus".to_string()
                } else {
                    on.join(" · ")
                },
                widgets.clock_style
            ),
            color: if on.is_empty() { MUTED_RGB } else { TEXT_RGB },
            fill: None,
        },
    ]
}

/// Beschriftung über dem Titel im Musik-Reiter.
pub fn music_kicker(media: &MediaSnapshot) -> &'static str {
    if media.active {
        "JETZT LÄUFT"
    } else {
        "MUSIK"
    }
}

/// Zeile unter dem Titel im Musik-Reiter.
pub fn music_artist_or_hint(media: &MediaSnapshot) -> String {
    if media.active {
        media.notch_artist()
    } else {
        "Starte Musik in einer App – Titel, Künstler und Cover erscheinen hier.".to_string()
    }
}

/// Zeiten unter dem Fortschritt: links Position, rechts Dauer.
pub fn music_times(media: &MediaSnapshot) -> (String, String) {
    (fmt_time(media.position), fmt_time(media.duration))
}

/// Untertitel des Reiters Musik (`wallura_notch.py:461-463`).
pub const MUSIC_HINT: &str =
    "Die Tasten steuern den aktiven Player – Leertaste pausiert ebenfalls.";

/// Rahmenfarbe für die Statuszeile (Glasfläche).
pub const KICKER_COLOR: (u8, u8, u8) = DIM_RGB;

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn widgets() -> WidgetsCfg {
        WidgetsCfg {
            music: true,
            battery: false,
            ping: true,
            clock_style: "Gestapelt".into(),
            monitors: Vec::new(),
            ping_host: "1.1.1.1:443".into(),
            clock_24h: true,
        }
    }

    fn now() -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, 3, 9, 7, 0).unwrap()
    }

    #[test]
    fn cards_show_the_230_texts() {
        let battery = BatteryState {
            percent: Some(64),
            charging: true,
            minutes: Some(120),
        };
        let ping = PingState {
            ms: Some(23.6),
            ok: true,
            host: "1.1.1.1:443".into(),
            error: String::new(),
        };
        let cards = cards(&widgets(), Some(battery), &ping, now());
        assert_eq!(cards.len(), 4);
        assert_eq!(cards[0].label, "AKKU");
        assert_eq!(cards[0].value, "64 %");
        assert_eq!(cards[0].sub, "wird geladen");
        assert_eq!(cards[0].color, OK_RGB);
        assert_eq!(cards[0].fill, Some(64));
        assert_eq!(cards[1].value, "24 ms");
        assert_eq!(cards[1].color, OK_RGB);
        assert_eq!(cards[2].value, "09:07");
        assert_eq!(cards[2].sub, "Donnerstag, 3. Dezember");
        assert_eq!(cards[3].value, "2 von 3");
        assert_eq!(cards[3].sub, "Musik · Ping\nDay-Clock: Gestapelt");
        assert_eq!(cards[3].color, TEXT_RGB);
    }

    #[test]
    fn empty_states_are_calm_not_errors() {
        let mut w = widgets();
        w.music = false;
        w.ping = false;
        let ping = PingState::default();
        let cards = cards(&w, None, &ping, now());
        assert_eq!(cards[0].value, "–");
        assert_eq!(cards[0].sub, "Kein Akku erkannt");
        assert_eq!(cards[0].color, MUTED_RGB);
        assert_eq!(cards[1].sub, "keine Verbindung");
        assert_eq!(cards[3].value, "0 von 3");
        assert_eq!(cards[3].sub, "alle aus\nDay-Clock: Gestapelt");
        assert_eq!(cards[3].color, MUTED_RGB);
    }

    #[test]
    fn music_texts_fall_back_like_230() {
        let mut media = MediaSnapshot::empty();
        assert_eq!(music_kicker(&media), "MUSIK");
        assert!(music_artist_or_hint(&media).starts_with("Starte Musik"));
        assert_eq!(music_times(&media), ("0:00".to_string(), "0:00".to_string()));
        media.active = true;
        media.playing = true;
        media.title = "Titel".into();
        media.artist = "Künstler".into();
        media.position = 65.0;
        media.duration = 200.0;
        assert_eq!(music_kicker(&media), "JETZT LÄUFT");
        assert_eq!(music_artist_or_hint(&media), "Künstler");
        assert_eq!(music_times(&media), ("1:05".to_string(), "3:20".to_string()));
    }

    #[test]
    fn links_and_tabs_are_complete() {
        assert_eq!(TABS.len(), 4);
        assert_eq!(TABS[2].1, "Schnellzugriff");
        assert_eq!(LINKS.len(), 11);
        assert_eq!(LINKS[0].0, "YouTube");
        assert_eq!(LINKS[0].2, "https://www.youtube.com");
        assert_eq!(LINKS[4].2, "ms-settings:network");
        assert_eq!(LINKS[9].0, "Wallura öffnen");
        assert!(LINKS[9].2.is_empty());
        assert_eq!(INFO_LINES.len(), 4);
    }

    #[test]
    fn geometry_matches_the_pill_and_panel() {
        assert_eq!((COLLAPSED_W, COLLAPSED_H), (252.0, 40.0));
        assert_eq!((PANEL_W, PANEL_H), (600.0, 452.0));
    }
}
