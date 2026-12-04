//! Widgets auf dem Wallpaper als mpv-ASS-Overlay (Vorlage `wallura_widgets.py`).
//!
//! Warum ASS und kein eigenes Fenster? Die Widgets sollen über dem Wallpaper,
//! aber **hinter** den Desktop-Symbolen liegen und keinen Klick abfangen. In
//! 2.3.0 zeichnet mpv sie in den Videoframe (`osd-overlay`, Id 28; Id 27 gehört
//! der Desk-Uhr). Genau so bleibt es hier: die Funktionen bauen ASS-Zeilen, die
//! App schickt sie über die mpv-Pipe.
//!
//! Alle Maße sind aus 1080p abgeleitet und werden mit `H / 1080` skaliert.

use crate::config::WidgetsCfg;
use crate::media::{
    battery_color, fmt_time, ping_color, BatteryState, MediaSnapshot, PingState, ACCENT_RGB,
    MUTED_RGB, OK_RGB, PANEL_RGB, TEXT_RGB,
};

/// Overlay-Id der Widgets (`OVL_ID`, wallura_widgets.py:46).
pub const OVL_ID: u32 = 28;

/// Zustand, aus dem die Widgets gezeichnet werden.
#[derive(Debug, Clone, Default)]
pub struct WidgetState {
    pub battery: Option<BatteryState>,
    pub ping: PingState,
    pub media: MediaSnapshot,
}

/// RGB -> ASS-Farbe (BBGGRR).
pub fn ass_color((r, g, b): (u8, u8, u8)) -> String {
    format!("&H{b:02X}{g:02X}{r:02X}&")
}

/// ASS-Deckkraft: 0 = deckend, 255 = unsichtbar.
pub fn ass_alpha(alpha: u32) -> String {
    if alpha == 0 {
        String::new()
    } else {
        format!("\\1a&H{:02X}&", alpha.min(255))
    }
}

/// ASS kennt `{`, `}` als Tags und `\` als Escape.
pub fn ass_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '{' => out.push('('),
            '}' => out.push(')'),
            '\\' => out.push('/'),
            c if (c as u32) < 32 => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// Eine ASS-Zeile ohne Rand und Schatten.
#[allow(clippy::too_many_arguments)]
pub fn ass_text(
    text: &str,
    x: f64,
    y: f64,
    size: f64,
    rgb: (u8, u8, u8),
    font: &str,
    bold: bool,
    align: u8,
    alpha: u32,
) -> String {
    format!(
        "{{\\an{align}\\pos({},{})\\fs{}\\c{}{}\\bord0\\shad0\\b{}\\fn{}}}{}",
        x as i64,
        y as i64,
        (size as i64).max(8),
        ass_color(rgb),
        ass_alpha(alpha),
        if bold { 1 } else { 0 },
        font,
        ass_escape(text)
    )
}

fn rounded_path(w: i32, h: i32, radius: i32) -> String {
    let r = radius.min(w / 2).min(h / 2).max(0);
    if r == 0 {
        format!("m 0 0 l {w} 0 {w} {h} 0 {h}")
    } else {
        format!(
            "m {r} 0 l {} 0 b {w} 0 {w} {r} {w} {r} l {w} {} b {w} {h} {} {h} {} {h} l {r} {h} b 0 {h} 0 {} 0 {} l 0 {r} b 0 0 {r} 0 {r} 0",
            w - r,
            h - r,
            w - r,
            w - r,
            h - r,
            h - r
        )
    }
}

/// Gefülltes, abgerundetes Rechteck.
pub fn ass_rect(x: f64, y: f64, w: f64, h: f64, rgb: (u8, u8, u8), alpha: u32, radius: i32) -> String {
    let (x, y) = (x as i32, y as i32);
    let (w, h) = ((w as i32).max(1), (h as i32).max(1));
    format!(
        "{{\\an7\\pos({x},{y})\\p1\\c{}{}\\bord0\\shad0}}{}{{\\p0}}",
        ass_color(rgb),
        ass_alpha(alpha),
        rounded_path(w, h, radius)
    )
}

/// Nur die Kontur eines abgerundeten Rechtecks (Glas-Kante).
pub fn ass_rect_stroke(
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    rgb: (u8, u8, u8),
    alpha: u32,
    radius: i32,
    width: i32,
) -> String {
    let (x, y) = (x as i32, y as i32);
    let (w, h) = ((w as i32).max(1), (h as i32).max(1));
    format!(
        "{{\\an7\\pos({x},{y})\\p1\\1a&HFF&\\bord{}\\3c{}\\3a&H{:02X}&\\shad0}}{}{{\\p0}}",
        width.max(1),
        ass_color(rgb),
        alpha.min(255),
        rounded_path(w, h, radius)
    )
}

fn circle_points(radius: i32, segments: i32) -> String {
    let mut points = Vec::with_capacity(segments as usize);
    for index in 0..segments {
        let angle = 2.0 * std::f64::consts::PI * f64::from(index) / f64::from(segments);
        points.push(format!(
            "{} {}",
            radius + (f64::from(radius) * angle.cos()) as i32,
            radius + (f64::from(radius) * angle.sin()) as i32
        ));
    }
    format!("m {}", points.join(" l "))
}

/// Kreis als ASS-Polygon (Vinyl-Scheibe).
pub fn ass_circle(cx: f64, cy: f64, radius: i32, rgb: (u8, u8, u8)) -> String {
    format!(
        "{{\\an7\\pos({},{})\\p1\\c{}\\bord0\\shad0}}{}{{\\p0}}",
        (cx as i32) - radius,
        (cy as i32) - radius,
        ass_color(rgb),
        circle_points(radius, 28)
    )
}

/// Kreis nur als Kontur – die Rillen der Vinyl-Scheibe.
pub fn ass_circle_ring(
    cx: f64,
    cy: f64,
    radius: i32,
    rgb: (u8, u8, u8),
    alpha: u32,
    width: i32,
) -> String {
    format!(
        "{{\\an7\\pos({},{})\\p1\\1a&HFF&\\bord{}\\3c{}\\3a&H{:02X}&\\shad0}}{}{{\\p0}}",
        (cx as i32) - radius,
        (cy as i32) - radius,
        width.max(1),
        ass_color(rgb),
        alpha.min(255),
        circle_points(radius, 40)
    )
}

/// Baut die ASS-Zeilen für ein Monitor-Overlay.
///
/// Leere Liste = Overlay ausblenden.
pub fn build_events(
    widgets: &WidgetsCfg,
    state: &WidgetState,
    width: i32,
    height: i32,
) -> Vec<String> {
    let w = width.max(320);
    let h = height.max(240);
    let scale = f64::from(h) / 1080.0;
    let margin = (f64::from(w.min(h)) * 0.045).max(18.0) as i32;
    let font = "Segoe UI";
    let mut events: Vec<String> = Vec::new();

    if widgets.music {
        let media = &state.media;
        let active = media.active;
        let card_w = (430.0 * scale) as i32;
        let card_h = (134.0 * scale) as i32;
        let x = margin;
        let y = h - margin - card_h;
        let radius = (22.0 * scale) as i32;
        events.push(ass_rect(
            x as f64,
            y as f64,
            card_w as f64,
            card_h as f64,
            PANEL_RGB,
            0x54,
            radius,
        ));
        events.push(ass_rect_stroke(
            x as f64,
            y as f64,
            card_w as f64,
            card_h as f64,
            (255, 255, 255),
            0xE8,
            radius,
            1,
        ));
        events.push(ass_rect(
            (x + radius) as f64,
            (y + 1) as f64,
            (card_w - 2 * radius) as f64,
            (1.0 * scale).max(1.0),
            (255, 255, 255),
            0xC8,
            1,
        ));
        events.push(ass_rect(
            x as f64,
            (y + (18.0 * scale) as i32) as f64,
            (3.0 * scale).max(2.0),
            (card_h - (36.0 * scale) as i32) as f64,
            ACCENT_RGB,
            0x60,
            2,
        ));

        let vinyl_cx = x + (66.0 * scale) as i32;
        let vinyl_cy = y + card_h / 2;
        let vinyl_r = (46.0 * scale) as i32;
        events.push(ass_circle(vinyl_cx as f64, vinyl_cy as f64, vinyl_r, (10, 12, 18)));
        for (factor, ring_alpha) in [(0.94, 0x38), (0.78, 0x42), (0.60, 0x4C), (0.44, 0x54)] {
            events.push(ass_circle_ring(
                vinyl_cx as f64,
                vinyl_cy as f64,
                (f64::from(vinyl_r) * factor) as i32,
                (150, 170, 200),
                ring_alpha,
                (scale as i32).max(1),
            ));
        }
        events.push(ass_circle(
            vinyl_cx as f64,
            vinyl_cy as f64,
            (f64::from(vinyl_r) * 0.30) as i32,
            ACCENT_RGB,
        ));
        events.push(ass_circle(
            vinyl_cx as f64,
            vinyl_cy as f64,
            (f64::from(vinyl_r) * 0.06) as i32,
            (10, 12, 18),
        ));

        let tx = x + (132.0 * scale) as i32;
        if active {
            let title = if media.title.trim().is_empty() {
                "Unbekannter Titel".to_string()
            } else {
                media.title.trim().to_string()
            };
            let artist = media.artist.trim().to_string();
            let title = crate::media::shorten(&title, 32);
            let artist = crate::media::shorten(&artist, 38);
            events.push(ass_text(
                "JETZT LÄUFT",
                tx as f64,
                (y + (16.0 * scale) as i32) as f64,
                14.0 * scale,
                (112, 124, 142),
                font,
                true,
                7,
                0,
            ));
            events.push(ass_text(
                &title,
                tx as f64,
                (y + (34.0 * scale) as i32) as f64,
                29.0 * scale,
                TEXT_RGB,
                font,
                true,
                7,
                0,
            ));
            let artist = if artist.is_empty() {
                "Unbekannter Künstler".to_string()
            } else {
                artist
            };
            events.push(ass_text(
                &artist,
                tx as f64,
                (y + (70.0 * scale) as i32) as f64,
                19.0 * scale,
                ACCENT_RGB,
                font,
                false,
                7,
                0,
            ));

            let line_y = y + card_h - (24.0 * scale) as i32;
            let bar_w = card_w - (150.0 * scale) as i32;
            events.push(ass_rect(
                tx as f64,
                line_y as f64,
                bar_w.max(3) as f64,
                (4.0 * scale).max(3.0),
                (72, 78, 94),
                0x3C,
                2,
            ));
            let fraction = media.fraction();
            let filled = ((bar_w as f64 * fraction) as i32).max(2);
            events.push(ass_rect(
                tx as f64,
                line_y as f64,
                filled as f64,
                (4.0 * scale).max(3.0),
                ACCENT_RGB,
                0,
                2,
            ));
            if fraction > 0.0 {
                events.push(ass_circle(
                    (tx + filled) as f64,
                    (line_y + (2.0 * scale) as i32) as f64,
                    (3.0 * scale).max(2.0) as i32,
                    ACCENT_RGB,
                ));
            }
            events.push(ass_text(
                &format!("{} / {}", fmt_time(media.position), fmt_time(media.duration)),
                (tx + bar_w + (10.0 * scale) as i32) as f64,
                (line_y - (8.0 * scale) as i32) as f64,
                16.0 * scale,
                MUTED_RGB,
                font,
                false,
                7,
                0,
            ));
            events.push(ass_text(
                if media.playing { "⏸" } else { "▶" },
                (x + card_w - (30.0 * scale) as i32) as f64,
                (y + (16.0 * scale) as i32) as f64,
                19.0 * scale,
                MUTED_RGB,
                "Segoe UI Symbol",
                false,
                7,
                0,
            ));
        } else {
            events.push(ass_text(
                "Keine Wiedergabe",
                tx as f64,
                (y + (36.0 * scale) as i32) as f64,
                24.0 * scale,
                TEXT_RGB,
                font,
                true,
                7,
                0,
            ));
            events.push(ass_text(
                "Musik starten – das Widget zeigt Titel und Künstler.",
                tx as f64,
                (y + (72.0 * scale) as i32) as f64,
                16.0 * scale,
                MUTED_RGB,
                font,
                false,
                7,
                0,
            ));
        }
    }

    let card_w2 = (216.0 * scale) as i32;
    let mut cursor_y = h - margin;
    let card_radius = (16.0 * scale) as i32;

    if widgets.ping {
        let ms = state.ping.ms;
        let card_h = (58.0 * scale) as i32;
        let x2 = w - margin - card_w2;
        let y2 = cursor_y - card_h;
        events.push(ass_rect(
            x2 as f64,
            y2 as f64,
            card_w2 as f64,
            card_h as f64,
            PANEL_RGB,
            0x54,
            card_radius,
        ));
        events.push(ass_rect_stroke(
            x2 as f64,
            y2 as f64,
            card_w2 as f64,
            card_h as f64,
            (255, 255, 255),
            0xE8,
            card_radius,
            1,
        ));
        let (value, color, host) = match ms {
            None => ("–".to_string(), MUTED_RGB, "keine Verbindung".to_string()),
            Some(ms) => (
                format!("{} ms", ms.round() as i64),
                ping_color(Some(ms)),
                state
                    .ping
                    .host
                    .chars()
                    .take(24)
                    .collect::<String>(),
            ),
        };
        events.push(ass_circle(
            (x2 + (22.0 * scale) as i32) as f64,
            (y2 + card_h / 2) as f64,
            (4.0 * scale).max(3.0) as i32,
            color,
        ));
        events.push(ass_text(
            "PING",
            (x2 + (36.0 * scale) as i32) as f64,
            (y2 + (10.0 * scale) as i32) as f64,
            12.0 * scale,
            (112, 124, 142),
            font,
            true,
            7,
            0,
        ));
        events.push(ass_text(
            &value,
            (x2 + (36.0 * scale) as i32) as f64,
            (y2 + (25.0 * scale) as i32) as f64,
            19.0 * scale,
            color,
            font,
            true,
            7,
            0,
        ));
        events.push(ass_text(
            &host,
            (x2 + card_w2 - (14.0 * scale) as i32) as f64,
            (y2 + (22.0 * scale) as i32) as f64,
            13.0 * scale,
            MUTED_RGB,
            font,
            false,
            9,
            0,
        ));
        cursor_y = y2 - (8.0 * scale) as i32;
    }

    if widgets.battery {
        let card_h = (70.0 * scale) as i32;
        let x3 = w - margin - card_w2;
        let y3 = cursor_y - card_h;
        events.push(ass_rect(
            x3 as f64,
            y3 as f64,
            card_w2 as f64,
            card_h as f64,
            PANEL_RGB,
            0x54,
            card_radius,
        ));
        events.push(ass_rect_stroke(
            x3 as f64,
            y3 as f64,
            card_w2 as f64,
            card_h as f64,
            (255, 255, 255),
            0xE8,
            card_radius,
            1,
        ));
        events.push(ass_text(
            "AKKU",
            (x3 + (16.0 * scale) as i32) as f64,
            (y3 + (10.0 * scale) as i32) as f64,
            12.0 * scale,
            (112, 124, 142),
            font,
            true,
            7,
            0,
        ));
        match state.battery {
            None => events.push(ass_text(
                "Kein Akku erkannt",
                (x3 + (16.0 * scale) as i32) as f64,
                (y3 + (28.0 * scale) as i32) as f64,
                15.0 * scale,
                MUTED_RGB,
                font,
                false,
                7,
                0,
            )),
            Some(battery) => {
                let percent = battery.percent.unwrap_or(100).clamp(0, 100);
                let color = battery_color(percent);
                events.push(ass_text(
                    &format!("{percent} %"),
                    (x3 + (16.0 * scale) as i32) as f64,
                    (y3 + (26.0 * scale) as i32) as f64,
                    22.0 * scale,
                    TEXT_RGB,
                    font,
                    true,
                    7,
                    0,
                ));
                if battery.charging {
                    events.push(ass_text(
                        "lädt",
                        (x3 + card_w2 - (16.0 * scale) as i32) as f64,
                        (y3 + (30.0 * scale) as i32) as f64,
                        13.0 * scale,
                        OK_RGB,
                        font,
                        false,
                        9,
                        0,
                    ));
                }
                let bar_w = card_w2 - (32.0 * scale) as i32;
                let bar_h = (5.0 * scale).max(4.0) as i32;
                let bx = x3 + (16.0 * scale) as i32;
                let by = y3 + card_h - (18.0 * scale) as i32;
                events.push(ass_rect(
                    bx as f64,
                    by as f64,
                    bar_w.max(3) as f64,
                    bar_h as f64,
                    (64, 70, 84),
                    0x40,
                    bar_h / 2,
                ));
                events.push(ass_rect(
                    bx as f64,
                    by as f64,
                    ((bar_w as f64 * percent as f64 / 100.0) as i32).max(3) as f64,
                    bar_h as f64,
                    color,
                    0,
                    bar_h / 2,
                ));
            }
        }
    }

    events
}

/// Sollen die Widgets überhaupt gezeichnet werden? (wallura_widgets.py:397-403)
///
/// In 2.3.0 hängt das zusätzlich an Premium (`NEW_FEATURES_PREMIUM = False`,
/// also für alle frei) und an einem laufenden mpv.
pub fn wanted(widgets: &WidgetsCfg) -> bool {
    widgets.music || widgets.battery || widgets.ping
}

/// Monitor-Auswahl: `None` = alle (wallura_widgets.py:406-410).
pub fn allowed_monitors(widgets: &WidgetsCfg) -> Option<Vec<usize>> {
    if widgets.monitors.is_empty() {
        None
    } else {
        Some(
            widgets
                .monitors
                .iter()
                .filter(|value| **value >= 0)
                .map(|value| *value as usize)
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn widgets() -> WidgetsCfg {
        WidgetsCfg {
            music: true,
            battery: true,
            ping: true,
            clock_style: "Gestapelt".into(),
            monitors: Vec::new(),
            ping_host: "1.1.1.1:443".into(),
            clock_24h: true,
        }
    }

    #[test]
    fn ass_colors_are_bbggrr() {
        assert_eq!(ass_color((92, 200, 255)), "&HFFC85C&");
        assert_eq!(ass_color((17, 19, 25)), "&H191311&");
        assert_eq!(ass_alpha(0), "");
        assert_eq!(ass_alpha(0x54), "\\1a&H54&");
    }

    #[test]
    fn ass_escaping_never_breaks_a_line() {
        assert_eq!(ass_escape("{tag} und \\"), "(tag) und /");
        assert_eq!(ass_escape("Zeile\nzwei"), "Zeile zwei");
        let escaped = ass_text("a{b}", 10.0, 20.0, 16.0, TEXT_RGB, "Segoe UI", false, 7, 0);
        assert!(escaped.ends_with("}a(b)"), "{escaped}");
        let line = ass_text("Titel", 10.0, 20.0, 16.0, TEXT_RGB, "Segoe UI", true, 7, 0);
        assert!(line.starts_with("{\\an7\\pos(10,20)\\fs16\\c&HF9F5F3&"));
        assert!(line.ends_with("\\b1\\fnSegoe UI}Titel"));
    }

    #[test]
    fn nothing_is_drawn_without_widgets() {
        let mut cfg = widgets();
        cfg.music = false;
        cfg.battery = false;
        cfg.ping = false;
        assert!(build_events(&cfg, &WidgetState::default(), 1920, 1080).is_empty());
        assert!(!wanted(&cfg));
    }

    #[test]
    fn empty_state_draws_the_calm_placeholders() {
        let cfg = widgets();
        let events = build_events(&cfg, &WidgetState::default(), 1920, 1080);
        let joined = events.join("\n");
        assert!(joined.contains("Keine Wiedergabe"));
        assert!(joined.contains("Musik starten – das Widget zeigt Titel und Künstler."));
        assert!(joined.contains("Kein Akku erkannt"));
        assert!(joined.contains("keine Verbindung"));
        // Musik-Karte, Ping-Karte und Akku-Karte: je eine Fläche (Alpha 0x54)
        // aus PANEL_RGB (17,19,25) -> &H191311&.
        assert_eq!(
            events
                .iter()
                .filter(|line| line.contains("\\p1\\c&H191311&\\1a&H54&"))
                .count(),
            3
        );
    }

    #[test]
    fn playing_media_shows_title_artist_and_times() {
        let cfg = widgets();
        let state = WidgetState {
            media: MediaSnapshot {
                active: true,
                playing: true,
                title: "Ein Titel".into(),
                artist: "Ein Künstler".into(),
                position: 30.0,
                duration: 120.0,
                ..MediaSnapshot::empty()
            },
            ..WidgetState::default()
        };
        let joined = build_events(&cfg, &state, 1920, 1080).join("\n");
        assert!(joined.contains("JETZT LÄUFT"));
        assert!(joined.contains("Ein Titel"));
        assert!(joined.contains("Ein Künstler"));
        assert!(joined.contains("0:30 / 2:00"));
        assert!(joined.contains("⏸"));
    }

    #[test]
    fn long_titles_are_shortened_like_230() {
        let cfg = widgets();
        let state = WidgetState {
            media: MediaSnapshot {
                active: true,
                title: "T".repeat(40),
                artist: "A".repeat(40),
                ..MediaSnapshot::empty()
            },
            ..WidgetState::default()
        };
        let joined = build_events(&cfg, &state, 1920, 1080).join("\n");
        assert!(joined.contains(&format!("{}…", "T".repeat(31))));
        assert!(joined.contains(&format!("{}…", "A".repeat(37))));
    }

    #[test]
    fn geometry_scales_with_the_monitor() {
        let cfg = widgets();
        let full = build_events(&cfg, &WidgetState::default(), 1920, 1080);
        let small = build_events(&cfg, &WidgetState::default(), 1280, 720);
        let rect = |events: &[String]| -> String {
            events
                .iter()
                .find(|line| line.contains("\\p1\\c&H191311&"))
                .cloned()
                .unwrap_or_default()
        };
        assert!(rect(&full).contains("\\pos(48,898)"));
        assert!(rect(&small).contains("\\pos(32,599)"));
    }

    #[test]
    fn monitor_selection() {
        let mut cfg = widgets();
        assert_eq!(allowed_monitors(&cfg), None);
        cfg.monitors = vec![1, -1, 2];
        assert_eq!(allowed_monitors(&cfg), Some(vec![1, 2]));
    }
}
