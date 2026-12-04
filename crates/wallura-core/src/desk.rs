//! Eigener Desktop: Hintergrund, Auswahl und Live-Overlay.
//!
//! Vorlage ist Wallura 2.3.0 (`wallura.py:150-158`, `1538-1546`, `1584-1810`,
//! `4702-4751`). Das Overlay selbst zeichnet mpv über ein Lua-Skript, damit Uhr
//! und Datum auf dem Desktop weiterlaufen – genau wie in der Python-Fassung.

use std::path::{Path, PathBuf};

use crate::config::DeskCfg;
use crate::desk_lua::DESK_LUA_BODY;

/// Eintrag in der Bibliothek, der den eigenen Desktop darstellt (2.3.0).
pub const DESK_ID: &str = "desk";

/// Mitgelieferte Motive (wallura.py:150-151).
pub const THEMES: [(&str, &str); 4] = [
    ("Anime-Dämmerung", "anime.jpg"),
    ("Neon-Auto", "auto.jpg"),
    ("Bergmorgen", "natur.jpg"),
    ("Neon-Wellen", "neon.jpg"),
];

/// Ecken für das Overlay (wallura.py:152-153).
pub const POSITIONS: [(&str, &str); 5] = [
    ("Unten links", "bl"),
    ("Unten rechts", "br"),
    ("Unten mitte", "bc"),
    ("Oben links", "tl"),
    ("Oben rechts", "tr"),
];

/// Schriftfarben (wallura.py:154-155).
pub const COLORS: [(&str, &str); 6] = [
    ("Weiß", "FFFFFF"),
    ("Anthrazit", "16181D"),
    ("Akzent", "FFC24C"),
    ("Gold", "3FBFF5"),
    ("Mint", "C0F07E"),
    ("Rosé", "AE6FFF"),
];

/// Day-Clock-Stile (Reihenfolge wie in 2.3.0).
pub const STYLES: [&str; 4] = ["Gestapelt", "Uhr groß", "Kompakt", "Nur Uhrzeit"];

/// Bilddatei eines mitgelieferten Motivs; unbekannte Namen fallen auf Anime zurück.
pub fn theme_file(theme: &str) -> &'static str {
    THEMES
        .iter()
        .find(|(name, _)| *name == theme)
        .map(|(_, file)| *file)
        .unwrap_or("anime.jpg")
}

/// Name des Motivs zu einer Bilddatei (für die Anzeige „Eigene Datei“).
pub fn theme_name(file: &str) -> Option<&'static str> {
    THEMES
        .iter()
        .find(|(_, candidate)| *candidate == file)
        .map(|(name, _)| *name)
}

/// Farbe als ASS-Hexwert (ohne `#`).
pub fn color_hex(label: &str) -> &'static str {
    COLORS
        .iter()
        .find(|(name, _)| *name == label)
        .map(|(_, hex)| *hex)
        .unwrap_or("FFFFFF")
}

/// Positionskürzel (`bl`, `bc`, …).
pub fn position_code(label: &str) -> &'static str {
    POSITIONS
        .iter()
        .find(|(name, _)| *name == label)
        .map(|(_, code)| *code)
        .unwrap_or("bl")
}

pub fn is_url(src: &str) -> bool {
    let lower = src.trim().to_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

/// Bild/Video des eigenen Desktops: eigene Datei/Link vor mitgeliefertem Motiv
/// (wallura.py:1538-1546). Leer, wenn keine Datei gefunden wurde – die App
/// schreibt dann das eingebettete Motiv.
pub fn background(desk: &DeskCfg, assets: &Path) -> String {
    let bg = desk.bg.trim();
    if !bg.is_empty() && (is_url(bg) || Path::new(bg).exists()) {
        return bg.to_string();
    }
    let asset = assets.join("desktop").join(theme_file(&desk.theme));
    if asset.exists() {
        return asset.to_string_lossy().to_string();
    }
    String::new()
}

/// Text als gültiges Lua-String-Literal (wallura.py:1812-1830).
pub fn lua_literal(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 32 => out.push(' '),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Das komplette Overlay-Skript für eine Auflösung (wallura.py:1832-1866).
pub fn lua_source(
    desk: &DeskCfg,
    style: &str,
    use_24h: bool,
    width: u32,
    height: u32,
    offset_seconds: i32,
) -> String {
    let size = desk.size.clamp(32, 140);
    let text: String = {
        let joined = desk.text.split_whitespace().collect::<Vec<_>>().join(" ");
        joined.chars().take(80).collect()
    };
    let style = if STYLES.contains(&style) {
        style
    } else {
        "Gestapelt"
    };
    let header = format!(
        "local CFG = {{clock = {}, date = {}, text = {}, pos = {}, color = {}, font = {}, \
         offset = {}, size = {}, style = {}, h24 = {}, w = {}, h = {}}}\n",
        if desk.clock { "true" } else { "false" },
        if desk.date { "true" } else { "false" },
        lua_literal(&text),
        lua_literal(position_code(&desk.pos)),
        lua_literal(color_hex(&desk.color)),
        lua_literal(&desk.font),
        offset_seconds,
        size,
        lua_literal(style),
        if use_24h { "true" } else { "false" },
        width,
        height,
    );
    format!("{header}{DESK_LUA_BODY}")
}

/// Schreibt das Skript für genau diese Auflösung und liefert den Pfad mit `/`
/// (wallura.py:1868-1878). mpv liest die Datei beim Start.
pub fn write_script(
    dir: &Path,
    desk: &DeskCfg,
    style: &str,
    use_24h: bool,
    width: u32,
    height: u32,
) -> Option<PathBuf> {
    let width = width.max(1);
    let height = height.max(1);
    let offset = chrono::Local::now().offset().local_minus_utc();
    let source = lua_source(desk, style, use_24h, width, height, offset);
    let path = dir.join(format!("desk_{width}x{height}.lua"));
    let up_to_date = std::fs::read_to_string(&path)
        .map(|text| text == source)
        .unwrap_or(false);
    if !up_to_date {
        std::fs::create_dir_all(dir).ok()?;
        std::fs::write(&path, source).ok()?;
    }
    Some(PathBuf::from(path.to_string_lossy().replace('\\', "/")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desk() -> DeskCfg {
        DeskCfg {
            bg: String::new(),
            theme: "Bergmorgen".into(),
            clock: true,
            date: true,
            text: "Fokus \"heute\" \\ los".into(),
            pos: "Unten rechts".into(),
            color: "Gold".into(),
            font: "Segoe UI Semibold".into(),
            size: 88,
        }
    }

    #[test]
    fn themes_and_maps_match_230() {
        assert_eq!(theme_file("Anime-Dämmerung"), "anime.jpg");
        assert_eq!(theme_file("Neon-Auto"), "auto.jpg");
        assert_eq!(theme_file("Bergmorgen"), "natur.jpg");
        assert_eq!(theme_file("Neon-Wellen"), "neon.jpg");
        assert_eq!(theme_file("Unbekannt"), "anime.jpg");
        assert_eq!(theme_name("natur.jpg"), Some("Bergmorgen"));
        assert_eq!(color_hex("Gold"), "3FBFF5");
        assert_eq!(color_hex("Weiß"), "FFFFFF");
        assert_eq!(position_code("Unten mitte"), "bc");
        assert_eq!(position_code("Oben rechts"), "tr");
        assert_eq!(position_code("Irgendwo"), "bl");
    }

    #[test]
    fn background_prefers_own_file_then_theme() {
        let dir = std::env::temp_dir().join(format!("wallura-desk-{}", std::process::id()));
        let desktop = dir.join("desktop");
        std::fs::create_dir_all(&desktop).unwrap();
        std::fs::write(desktop.join("natur.jpg"), b"x").unwrap();
        let mut cfg = desk();
        assert_eq!(
            background(&cfg, &dir),
            desktop.join("natur.jpg").to_string_lossy()
        );
        let own = dir.join("eigen.jpg");
        std::fs::write(&own, b"x").unwrap();
        cfg.bg = own.to_string_lossy().to_string();
        assert_eq!(background(&cfg, &dir), cfg.bg);
        cfg.bg = "https://example.com/a.mp4".into();
        assert_eq!(background(&cfg, &dir), "https://example.com/a.mp4");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn lua_literal_escapes_quotes_and_backslashes() {
        assert_eq!(lua_literal("a\"b\\c\nd"), "\"a\\\"b\\\\c\\nd\"");
        assert_eq!(lua_literal("tab\tund\u{7}"), "\"tab\\tund \"");
    }

    #[test]
    fn lua_source_carries_the_desktop_settings() {
        let source = lua_source(&desk(), "Kompakt", false, 2560, 1440, 7200);
        assert!(source.starts_with("local CFG = {"));
        assert!(source.contains("pos = \"br\""));
        assert!(source.contains("color = \"3FBFF5\""));
        assert!(source.contains("font = \"Segoe UI Semibold\""));
        assert!(source.contains("offset = 7200"));
        assert!(source.contains("size = 88"));
        assert!(source.contains("style = \"Kompakt\""));
        assert!(source.contains("h24 = false"));
        assert!(source.contains("w = 2560"));
        assert!(source.contains("h = 1440"));
        assert!(source.contains("text = \"Fokus \\\"heute\\\" \\\\ los\""));
        // Das Overlay selbst kommt unverändert aus 2.3.0.
        assert!(source.contains("osd-overlay"));
        assert!(source.contains("mp.add_periodic_timer(1.0, safe_draw)"));
        // Unbekannter Stil fällt auf „Gestapelt“ zurück.
        assert!(lua_source(&desk(), "Quatsch", true, 1920, 1080, 0).contains("style = \"Gestapelt\""));
    }

    #[test]
    fn script_is_written_per_resolution_and_reused() {
        let dir = std::env::temp_dir().join(format!("wallura-desk-script-{}", std::process::id()));
        let path = write_script(&dir, &desk(), "Gestapelt", true, 1920, 1080).expect("Skript");
        assert!(path.to_string_lossy().ends_with("desk_1920x1080.lua"));
        assert!(!path.to_string_lossy().contains('\\'));
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("w = 1920"));
        // Zweiter Aufruf schreibt nichts neu, liefert aber denselben Pfad.
        let again = write_script(&dir, &desk(), "Gestapelt", true, 1920, 1080).expect("Skript");
        assert_eq!(again, path);
        std::fs::remove_dir_all(&dir).ok();
    }
}
