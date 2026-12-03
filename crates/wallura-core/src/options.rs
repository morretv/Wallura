//! Feste Auswahlwerte mit ihren deutschen Beschriftungen (2.3.0).
//!
//! Quelle: wallura.py:144-250. Beschriftung → Wert, wie in den Menüs.

pub const FIT_MAP: [(&str, &str); 3] = [
    ("Füllen (zuschneiden)", "cover"),
    ("Einpassen (Balken)", "contain"),
    ("Strecken", "stretch"),
];

pub const QUALITIES: [&str; 4] = ["720", "1080", "1440", "2160"];

pub const FPS_MAP: [(&str, i64); 4] = [
    ("Original", 0),
    ("60 FPS", 60),
    ("30 FPS", 30),
    ("24 FPS (sparsam)", 24),
];

pub const ROTATE_MAP: [(&str, i64); 6] = [
    ("Aus", 0),
    ("Alle 5 Minuten", 5),
    ("Alle 15 Minuten", 15),
    ("Alle 30 Minuten", 30),
    ("Jede Stunde", 60),
    ("Alle 3 Stunden", 180),
];

pub const SPEED_MAP: [(&str, f64); 6] = [
    ("0,5×", 0.5),
    ("0,75×", 0.75),
    ("Normal", 1.0),
    ("1,25×", 1.25),
    ("1,5×", 1.5),
    ("2×", 2.0),
];

pub const BRIGHT_MAP: [(&str, i64); 4] = [
    ("100 %", 100),
    ("85 %", 85),
    ("70 %", 70),
    ("50 %", 50),
];

pub const ICON_STYLES: [&str; 6] = ["Blau", "Neon", "Violett", "Gold", "Mint", "Anthrazit"];

pub const BAR_STYLES: [&str; 3] = ["Blase", "Leiste", "Kreis"];
pub const BAR_SIDES: [&str; 3] = ["Aus", "Links", "Rechts"];

pub const LOOKS: [&str; 4] = ["Standard", "Mitternacht", "Neon", "Ruhig"];

pub const DESK_THEMES: [&str; 4] = ["Anime-Dämmerung", "Neon-Auto", "Bergmorgen", "Neon-Wellen"];
pub const DESK_POS: [&str; 5] = [
    "Unten links",
    "Unten rechts",
    "Unten mitte",
    "Oben links",
    "Oben rechts",
];
pub const DESK_COLORS: [&str; 6] = ["Weiß", "Anthrazit", "Akzent", "Gold", "Mint", "Rosé"];

// ------------------------------------------------------------------ Abbildungen

pub fn label_for<'a, T: PartialEq + Copy>(map: &'a [(&'a str, T)], value: T) -> &'a str {
    map.iter()
        .find(|(_, v)| *v == value)
        .map(|(l, _)| *l)
        .unwrap_or(map[0].0)
}

pub fn value_for<T: Copy>(map: &[(&str, T)], label: &str) -> Option<T> {
    map.iter().find(|(l, _)| *l == label).map(|(_, v)| *v)
}

pub fn fit_label(value: &str) -> &'static str {
    FIT_MAP
        .iter()
        .find(|(_, v)| *v == value)
        .map(|(l, _)| *l)
        .unwrap_or("Füllen (zuschneiden)")
}

pub fn fps_value(label: &str) -> i64 {
    value_for(&FPS_MAP, label).unwrap_or(30)
}

pub fn rotate_value(label: &str) -> i64 {
    value_for(&ROTATE_MAP, label).unwrap_or(0)
}

pub fn speed_value(label: &str) -> f64 {
    value_for(&SPEED_MAP, label).unwrap_or(1.0)
}

pub fn bright_value(label: &str) -> i64 {
    value_for(&BRIGHT_MAP, label).unwrap_or(100)
}

/// Werte, die 2.3.0 beim Laden akzeptiert (sonst Standard).
pub fn valid_fps(value: i64) -> bool {
    FPS_MAP.iter().any(|(_, v)| *v == value)
}

pub fn valid_rotate(value: i64) -> bool {
    ROTATE_MAP.iter().any(|(_, v)| *v == value)
}

pub fn valid_speed(value: f64) -> bool {
    SPEED_MAP.iter().any(|(_, v)| (*v - value).abs() < f64::EPSILON)
}

pub fn valid_brightness(value: i64) -> bool {
    BRIGHT_MAP.iter().any(|(_, v)| *v == value)
}

pub fn valid_quality(value: &str) -> bool {
    QUALITIES.contains(&value)
}

pub fn contains(values: &[&str], value: &str) -> bool {
    values.contains(&value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_are_bidirectional() {
        assert_eq!(fit_label("contain"), "Einpassen (Balken)");
        assert_eq!(fps_value("24 FPS (sparsam)"), 24);
        assert_eq!(rotate_value("Alle 3 Stunden"), 180);
        assert_eq!(speed_value("1,25×"), 1.25);
        assert_eq!(bright_value("50 %"), 50);
        assert!(valid_fps(30));
        assert!(!valid_fps(45));
        assert!(valid_speed(1.0));
        assert!(!valid_speed(1.1));
        assert!(valid_brightness(85));
        assert!(!valid_brightness(90));
        assert!(valid_quality("2160"));
        assert!(!valid_quality("480"));
    }

    #[test]
    fn unknown_labels_fall_back_to_defaults() {
        assert_eq!(fps_value("quatsch"), 30);
        assert_eq!(rotate_value("quatsch"), 0);
        assert_eq!(speed_value("quatsch"), 1.0);
        assert_eq!(bright_value("quatsch"), 100);
        assert_eq!(fit_label("quatsch"), "Füllen (zuschneiden)");
    }
}
