//! Zentrales Layout für alle Desktop-Elemente eines Monitors.
//!
//! Vorlage: `wallura_layout.py` aus 2.3.0 – Formeln, Anker, Mindestabstand und
//! Ausweichreihenfolge sind unverändert übernommen. In 2.3.0 lagen Notch,
//! Leiste, Desktop-Overlay und Widgets zuerst unabhängig voneinander und
//! überdeckten sich auf kleinen Bildschirmen, bei 150 % oder im Hochformat.
//! Hier entscheidet **eine** Stelle, wo jedes Element sitzt.
//!
//! * Gerechnet wird im Arbeitsbereich des Monitors (ohne Windows-Leiste).
//! * Jedes Element hat einen Anker (`tc`, `bc`, `bl`, …), eine Größe in Pixeln
//!   und eine Priorität (höher zuerst).
//! * Passt die Wunschposition nicht, sucht der Verteiler die nächste freie
//!   Stelle – erst entlang der Ankerkante, dann an den übrigen Ankern, zuletzt
//!   im Raster (zur Not verkleinert).
//!
//! Das Modul kennt weder Windows noch Oberfläche, damit es überall geprüft
//! werden kann (`cargo test -p wallura-core layout`).

use std::collections::BTreeMap;

use serde_json::Value;

/// Mindestabstand zwischen Elementen (px bei 100 %).
pub const GAP: i32 = 16;

/// Erlaubte Anker: senkrecht (`t`/`m`/`b`), waagerecht (`l`/`c`/`r`).
pub const ANCHORS: [&str; 9] = ["tc", "bc", "tl", "tr", "bl", "br", "ml", "mr", "mc"];

/// Standardgrößen aus `wallura_layout.py:24-33` (px bei 100 %).
pub const ELEMENT_SIZES: [(&str, i32, i32); 9] = [
    ("notch", 600, 452),
    ("notch_pill", 180, 36),
    ("bar", 420, 56),
    // 2.3.0 reserviert hier 68 px, die seitliche Leiste ist laut `_bar_size`
    // aber 72 px breit (4 px Überlappung). Hier steht die echte Breite.
    ("bar_side", 72, 320),
    ("desk", 360, 160),
    ("music", 320, 92),
    ("battery", 220, 60),
    ("ping", 200, 60),
    ("clock", 260, 120),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(&self) -> i32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }

    pub fn moved(&self, dx: i32, dy: i32) -> Self {
        Self::new(self.x + dx, self.y + dy, self.w, self.h)
    }

    /// Überlappung mit Mindestabstand (0 = nur Berührung ist in Ordnung).
    pub fn intersects(&self, other: &Rect, pad: i32) -> bool {
        !(self.right() + pad <= other.x
            || other.right() + pad <= self.x
            || self.bottom() + pad <= other.y
            || other.bottom() + pad <= self.y)
    }

    pub fn inside(&self, area: &Rect) -> bool {
        self.x >= area.x
            && self.y >= area.y
            && self.right() <= area.right()
            && self.bottom() <= area.bottom()
    }

    pub fn clamped(&self, area: &Rect) -> Self {
        let w = self.w.min(area.w);
        let h = self.h.min(area.h);
        let x = self.x.max(area.x).min(area.right() - w);
        let y = self.y.max(area.y).min(area.bottom() - h);
        Self::new(x, y, w, h)
    }

    pub fn as_tuple(&self) -> (i32, i32, i32, i32) {
        (self.x, self.y, self.w, self.h)
    }
}

/// Pixel bei 100 % → Pixel bei `scale` (0,5 bis 3,0 begrenzt), wie `scale_px`.
pub fn scale_px(value: i32, scale: f64, minimum: i32) -> i32 {
    let factor = if scale.is_finite() {
        scale.clamp(0.5, 3.0)
    } else {
        1.0
    };
    ((value as f64) * factor).round().max(minimum as f64) as i32
}

pub fn gap_px(scale: f64) -> i32 {
    scale_px(GAP, scale, 8)
}

pub fn monitor_area(rect: (i32, i32, i32, i32)) -> Option<Rect> {
    let (x, y, w, h) = rect;
    if w <= 0 || h <= 0 {
        return None;
    }
    Some(Rect::new(x, y, w, h))
}

/// Ein Element, das platziert werden soll.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub key: String,
    pub anchor: String,
    pub w: i32,
    pub h: i32,
    pub priority: i32,
}

fn anchor_ok(anchor: &str) -> bool {
    ANCHORS.contains(&anchor)
}

fn preferred(anchor: &str, area: &Rect, size: (i32, i32), gap: i32) -> Rect {
    let (w, h) = size;
    let vertical = anchor.chars().next().unwrap_or('t');
    let horizontal = anchor.chars().nth(1).unwrap_or('c');
    let x = match horizontal {
        'l' => area.x + gap,
        'c' => area.x + (area.w - w).max(0) / 2,
        _ => area.right() - w - gap,
    };
    let y = match vertical {
        't' => area.y + gap,
        'm' => area.y + (area.h - h).max(0) / 2,
        _ => area.bottom() - h - gap,
    };
    Rect::new(x, y, w, h)
}

/// Wunschposition, dann entlang der Ankerkante nach innen, dann andere Anker.
fn candidates(anchor: &str, area: &Rect, size: (i32, i32), gap: i32, steps: i32) -> Vec<Rect> {
    let (w, h) = size;
    let base = preferred(anchor, area, size, gap);
    let mut out = vec![base];
    let vertical = anchor.chars().next().unwrap_or('t');
    let horizontal = anchor.chars().nth(1).unwrap_or('c');
    if vertical == 't' || vertical == 'b' {
        let direction = if vertical == 't' { 1 } else { -1 };
        for i in 1..=steps {
            out.push(base.moved(0, direction * i * (h + gap)));
            if horizontal == 'c' {
                for sign in [-1, 1] {
                    out.push(base.moved(
                        sign * i * (w + gap),
                        direction * i * (h + gap),
                    ));
                }
            }
        }
    } else {
        let direction = if vertical == 'l' { 1 } else { -1 };
        for i in 1..=steps {
            out.push(base.moved(direction * i * (w + gap), 0));
            out.push(base.moved(direction * i * (w + gap), i * (h + gap)));
            out.push(base.moved(direction * i * (w + gap), -i * (h + gap)));
        }
    }
    for other in ANCHORS {
        if other == anchor {
            continue;
        }
        let alt = preferred(other, area, size, gap);
        out.push(alt);
        let other_vertical = other.chars().next().unwrap_or('t');
        if other_vertical == 't' || other_vertical == 'b' {
            let direction = if other_vertical == 't' { 1 } else { -1 };
            for i in 1..=steps {
                out.push(alt.moved(0, direction * i * (h + gap)));
            }
        } else {
            let direction = if other_vertical == 'l' { 1 } else { -1 };
            for i in 1..=steps {
                out.push(alt.moved(direction * i * (w + gap), 0));
            }
        }
    }
    out
}

/// Letzter Ausweg: Raster absuchen, zur Not das Element verkleinern.
fn scan_free(area: &Rect, placed: &[Rect], size: (i32, i32), gap: i32) -> Option<Rect> {
    const FACTORS: [f64; 7] = [1.0, 0.85, 0.7, 0.55, 0.4, 0.3, 0.2];
    let step = gap.max(8);
    for factor in FACTORS {
        let w = ((size.0 as f64 * factor) as i32).max(1);
        let h = ((size.1 as f64 * factor) as i32).max(1);
        if w > area.w || h > area.h {
            continue;
        }
        let mut y = area.y;
        while y + h <= area.bottom() {
            let mut x = area.x;
            while x + w <= area.right() {
                let candidate = Rect::new(x, y, w, h);
                if !placed.iter().any(|other| candidate.intersects(other, 0)) {
                    return Some(candidate);
                }
                x += step;
            }
            y += step;
        }
        if placed.is_empty() {
            return Some(Rect::new(area.x, area.y, w, h));
        }
    }
    None
}

/// Elemente überlappungsfrei platzieren – `resolve()` aus 2.3.0.
pub fn resolve(items: &[Item], area: Rect, gap: i32) -> BTreeMap<String, Rect> {
    let gap = gap.max(0);
    let mut order: Vec<&Item> = items.iter().collect();
    order.sort_by(|a, b| (-a.priority, a.key.clone()).cmp(&(-b.priority, b.key.clone())));
    let mut placed: BTreeMap<String, Rect> = BTreeMap::new();
    let mut taken: Vec<Rect> = Vec::new();
    for item in order {
        let size = (item.w.max(1), item.h.max(1));
        let anchor = if anchor_ok(&item.anchor) {
            item.anchor.clone()
        } else {
            "tc".to_string()
        };
        let mut choice = None;
        for candidate in candidates(&anchor, &area, size, gap, 12) {
            if !candidate.inside(&area) {
                continue;
            }
            if taken.iter().any(|other| candidate.intersects(other, 0)) {
                continue;
            }
            choice = Some(candidate);
            break;
        }
        let choice = choice
            .or_else(|| scan_free(&area, &taken, size, gap))
            // Nichts passt (extrem kleiner Arbeitsbereich): wenigstens im
            // Bereich halten – 2.3.0 macht es genauso.
            .unwrap_or_else(|| preferred(&anchor, &area, size, gap).clamped(&area));
        taken.push(choice);
        placed.insert(item.key.clone(), choice);
    }
    placed
}

fn size_of(name: &str, scale: f64) -> (i32, i32) {
    let entry = ELEMENT_SIZES
        .iter()
        .find(|(key, _, _)| *key == name)
        .copied()
        .unwrap_or(("bar", 420, 56));
    (scale_px(entry.1, scale, 1), scale_px(entry.2, scale, 1))
}

fn flag(object: Option<&Value>, key: &str, default: bool) -> bool {
    match object.and_then(|value| value.get(key)) {
        Some(Value::Bool(value)) => *value,
        Some(Value::Number(value)) => value.as_f64().map(|n| n != 0.0).unwrap_or(default),
        Some(Value::String(value)) => !value.is_empty() && value != "0" && value != "false",
        _ => default,
    }
}

fn number(object: Option<&Value>, key: &str, default: i64) -> i64 {
    match object.and_then(|value| value.get(key)) {
        Some(Value::Number(value)) => value.as_i64().unwrap_or(default),
        Some(Value::String(value)) => value.trim().parse().unwrap_or(default),
        _ => default,
    }
}

fn text(object: Option<&Value>, key: &str) -> String {
    object
        .and_then(|value| value.get(key))
        .and_then(|value| value.as_str())
        .unwrap_or_default()
        .to_string()
}

/// Elemente aus der Config für einen Monitor (`element_items` aus 2.3.0).
///
/// Liest nur die Schalter, die es wirklich gibt: Notch, Leiste, eigener Desktop
/// und die drei Widgets. Fehlende Werte bedeuten „aus“.
pub fn element_items(cfg: &Value, scale: f64, notch_expanded: bool, monitor: usize) -> Vec<Item> {
    let notch = cfg.get("notch");
    let bar = cfg.get("bar");
    let desk = cfg.get("desk");
    let widgets = cfg.get("widgets");
    let mut items = Vec::new();
    let monitor = monitor as i64;

    if flag(notch, "on", false) && number(notch, "monitor", 0) == monitor {
        let (w, h) = size_of(
            if notch_expanded { "notch" } else { "notch_pill" },
            scale,
        );
        items.push(Item {
            key: "notch".into(),
            anchor: "tc".into(),
            w,
            h,
            priority: 9,
        });
    }

    if flag(bar, "on", false) && number(bar, "monitor", 0) == monitor {
        let side = text(bar, "side");
        let (anchor, name, priority) = if side == "Links" || side == "Rechts" {
            (
                if side == "Links" { "ml" } else { "mr" },
                "bar_side",
                8,
            )
        } else {
            ("bc", "bar", 8)
        };
        let (w, h) = size_of(name, scale);
        items.push(Item {
            key: "bar".into(),
            anchor: anchor.into(),
            w,
            h,
            priority,
        });
    }

    // 2.3.0: `if desk and desk.get("clock", True) or desk.get("date") or text`
    let desk_present = desk.map(|value| value.as_object().map(|o| !o.is_empty()).unwrap_or(false))
        .unwrap_or(false);
    let desk_clock = flag(desk, "clock", true);
    let desk_date = flag(desk, "date", false);
    let desk_text = text(desk, "text");
    if (desk_present && desk_clock) || desk_date || !desk_text.trim().is_empty() {
        let (w, h) = size_of("desk", scale);
        let mut anchor = match text(desk, "pos").as_str() {
            "bl" => "bl",
            "br" => "br",
            "bc" => "bc",
            "tl" => "tl",
            "tr" => "tr",
            _ => "bl",
        };
        if anchor == "bc" && flag(bar, "on", false) {
            // Der eigene Desktop weicht der Leiste aus.
            anchor = "br";
        }
        items.push(Item {
            key: "desk".into(),
            anchor: anchor.into(),
            w,
            h,
            priority: 4,
        });
    }

    for (name, anchor, priority) in [
        ("music", "bl", 3),
        ("battery", "br", 2),
        ("ping", "tr", 1),
    ] {
        if flag(widgets, name, false) {
            let (w, h) = size_of(name, scale);
            items.push(Item {
                key: name.into(),
                anchor: anchor.into(),
                w,
                h,
                priority,
            });
        }
    }

    let clock_style = text(widgets, "clock_style");
    if !clock_style.is_empty() {
        let (w, h) = size_of("clock", scale);
        items.push(Item {
            key: "clock".into(),
            anchor: "tl".into(),
            w,
            h,
            priority: 3,
        });
    }

    items
}

/// Fertiges Layout für einen Monitor (`layout_for` aus 2.3.0).
pub fn layout_for(
    cfg: &Value,
    work: Rect,
    scale: f64,
    notch_expanded: bool,
    monitor: usize,
) -> BTreeMap<String, Rect> {
    resolve(
        &element_items(cfg, scale, notch_expanded, monitor),
        work,
        gap_px(scale),
    )
}

/// Rechteck der schwebenden Leiste, wie `_bar_size` in 2.3.0.
pub fn bar_size(style: &str, side: &str, apps: usize, media: bool, status: bool) -> (i32, i32) {
    if side == "Links" || side == "Rechts" {
        // `_bar_side_height`: Rand, Mini-Player, Trennlinie, drei Knöpfe,
        // Programme, Infobereich, Home/Schließen, Rand.
        let mut height = 14;
        if media {
            height += 48 + 10 + 48 + 12 + 12;
        }
        height += 3 * 50;
        if apps > 0 {
            height += 8 + apps as i32 * 50;
        }
        if status {
            height += 8 + 4 * 50;
        }
        height += 4 + 2 * 50 + 12;
        return (72, height.max(240));
    }
    if style == "Kreis" {
        return (72, 72);
    }
    let chip = if style == "Leiste" { 36 } else { 38 };
    let media_width = if media { 2 * chip + 12 } else { 0 };
    let status_width = if status { 4 * chip + 12 } else { 0 };
    let apps_width = if apps > 0 {
        14 + apps as i32 * 38
    } else {
        0
    };
    (
        26 + 5 * chip + media_width + status_width + apps_width,
        if style == "Leiste" { 52 } else { 62 },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn area(width: i32, height: i32) -> Rect {
        Rect::new(0, 0, width, height)
    }

    fn all_on() -> Value {
        json!({
            "bar": { "on": true, "style": "Blase", "side": "Aus", "apps": true,
                     "media": true, "status": true, "taskbar": true, "monitor": 0 },
            "notch": { "on": true, "monitor": 0, "glass": true },
            "desk": { "clock": true, "date": true, "text": "", "pos": "bl", "size": 72 },
            "widgets": { "music": true, "battery": true, "ping": true,
                         "clock_style": "Gestapelt", "clock_24h": true }
        })
    }

    #[test]
    fn rect_math_matches_python() {
        let a = Rect::new(0, 0, 100, 50);
        let b = Rect::new(100, 0, 50, 50);
        assert!(!a.intersects(&b, 0)); // Berührung ist keine Überlappung
        assert!(a.intersects(&b.moved(-1, 0), 0));
        assert!(a.inside(&area(200, 200)));
        assert!(!Rect::new(150, 0, 100, 50).inside(&area(200, 200)));
        assert_eq!(Rect::new(150, 0, 100, 50).clamped(&area(200, 200)).x, 100);
        let c = Rect::new(600, 300, 600, 452);
        assert_eq!(c.clamped(&area(800, 400)), Rect::new(200, 0, 600, 400));
    }

    #[test]
    fn scale_and_gap_follow_230() {
        assert_eq!(scale_px(62, 1.0, 0), 62);
        assert_eq!(scale_px(62, 1.5, 0), 93);
        assert_eq!(scale_px(62, 1.25, 0), 78); // 77,5 → 78 (kaufmännisch)
        assert_eq!(scale_px(62, 3.0, 0), 186);
        assert_eq!(scale_px(62, 9.0, 0), 186); // auf 3,0 begrenzt
        assert_eq!(scale_px(4, 1.0, 8), 8); // Mindestgröße
        assert_eq!(gap_px(1.0), 16);
        assert_eq!(gap_px(1.5), 24);
        assert_eq!(gap_px(0.1), 8);
    }

    #[test]
    fn bar_sizes_match_230() {
        // wallura.py:5755-5768
        assert_eq!(bar_size("Blase", "Aus", 0, true, true), (468, 62));
        assert_eq!(bar_size("Leiste", "Aus", 0, true, true), (446, 52));
        assert_eq!(bar_size("Kreis", "Aus", 3, true, true), (72, 72));
        assert_eq!(bar_size("Blase", "Aus", 2, false, false), (306, 62));
        // `_bar_side_height` mit zwei Programmen
        assert_eq!(bar_size("Leiste", "Links", 2, true, true), (72, 726));
        assert_eq!(bar_size("Leiste", "Rechts", 0, false, false), (72, 280));
    }

    #[test]
    fn elements_are_placed_at_their_anchors() {
        let cfg = all_on();
        let placed = layout_for(&cfg, area(1920, 1040), 1.0, false, 0);
        // Leiste unten mittig, 16 px über dem Rand.
        let bar = placed["bar"];
        assert_eq!(bar.h, 56);
        assert_eq!(bar.y + bar.h, 1040 - 16);
        assert_eq!(bar.x + bar.w / 2, 960);
        // Notch oben mittig.
        let notch = placed["notch"];
        assert_eq!(notch.y, 16);
        assert_eq!(notch.x + notch.w / 2, 960);
        // Ping oben rechts, Akku unten rechts, Musik unten links.
        assert_eq!(placed["ping"].x + placed["ping"].w, 1920 - 16);
        assert_eq!(placed["battery"].x + placed["battery"].w, 1920 - 16);
        assert_eq!(placed["music"].x, 16);
        // Die Uhr oben links.
        assert_eq!(placed["clock"].y, 16);
        assert_eq!(placed["clock"].x, 16);
    }

    #[test]
    fn desk_moves_away_from_the_bar_at_bottom_center() {
        let mut cfg = all_on();
        cfg["desk"]["pos"] = json!("bc");
        let placed = layout_for(&cfg, area(1920, 1040), 1.0, false, 0);
        let desk = placed["desk"];
        let bar = placed["bar"];
        assert!(!desk.intersects(&bar, 0), "desk {desk:?} bar {bar:?}");
    }

    #[test]
    fn nothing_overlaps_on_common_resolutions() {
        for (width, height) in [
            (1280, 720),
            (1920, 1080),
            (2560, 1440),
            (3840, 2160),
            (1080, 1920),
        ] {
            for scale in [1.0, 1.5] {
                for (style, side) in [("Blase", "Aus"), ("Leiste", "Aus"), ("Kreis", "Aus"),
                                      ("Blase", "Links"), ("Blase", "Rechts")] {
                    let mut cfg = all_on();
                    cfg["bar"]["style"] = json!(style);
                    cfg["bar"]["side"] = json!(side);
                    let work = area(width, height);
                    let placed = layout_for(&cfg, work, scale, false, 0);
                    let keys: Vec<&String> = placed.keys().collect();
                    for (index, key) in keys.iter().enumerate() {
                        let rect = placed[*key];
                        assert!(
                            rect.inside(&work),
                            "{key} ragt aus {width}x{height} bei {scale}: {rect:?}"
                        );
                        for other in keys.iter().skip(index + 1) {
                            assert!(
                                !rect.intersects(&placed[*other], 0),
                                "{key} überlappt {other} bei {width}x{height} ×{scale} ({style}/{side}): {rect:?} / {:?}",
                                placed[*other]
                            );
                        }
                    }
                    assert_eq!(placed.len(), 7, "alle Elemente müssen platziert sein");
                }
            }
        }
    }

    #[test]
    fn expanded_notch_stays_inside_and_does_not_overlap() {
        for (width, height) in [(1920, 1080), (2560, 1440), (3840, 2160)] {
            let cfg = all_on();
            let work = area(width, height);
            let placed = layout_for(&cfg, work, 1.0, true, 0);
            let keys: Vec<&String> = placed.keys().collect();
            for (index, key) in keys.iter().enumerate() {
                let rect = placed[*key];
                assert!(rect.inside(&work), "{key} ragt aus {width}x{height}: {rect:?}");
                for other in keys.iter().skip(index + 1) {
                    assert!(
                        !rect.intersects(&placed[*other], 0),
                        "{key} überlappt {other} bei {width}x{height}"
                    );
                }
            }
        }
    }

    #[test]
    fn other_monitors_get_no_elements() {
        let mut cfg = all_on();
        cfg["bar"]["monitor"] = json!(1);
        cfg["notch"]["monitor"] = json!(1);
        let placed = layout_for(&cfg, area(1920, 1080), 1.0, false, 0);
        assert!(!placed.contains_key("bar"));
        assert!(!placed.contains_key("notch"));
        // Der Desk gehört zum Monitor 0 (kein monitor-Schlüssel in 2.3.0).
        assert!(placed.contains_key("desk"));
    }

    #[test]
    fn empty_config_places_nothing() {
        let placed = layout_for(&json!({}), area(1920, 1080), 1.0, false, 0);
        assert!(placed.is_empty());
    }

    #[test]
    fn side_bar_is_tall_and_centered() {
        let mut cfg = all_on();
        cfg["bar"]["side"] = json!("Links");
        let placed = layout_for(&cfg, area(1920, 1040), 1.0, false, 0);
        let bar = placed["bar"];
        assert_eq!(bar.w, 72);
        assert_eq!(bar.x, 16);
        assert!(bar.y > 0 && bar.y + bar.h < 1040);
    }

    #[test]
    fn tight_area_shrinks_instead_of_overlapping() {
        // 640×360 bei 100 %: Notch, Leiste, Desk und drei Widgets passen nicht
        // alle in Wunschgröße – der Verteiler muss verkleinern, nie überdecken.
        let cfg = all_on();
        let work = area(640, 360);
        let placed = layout_for(&cfg, work, 1.0, false, 0);
        let keys: Vec<&String> = placed.keys().collect();
        for (index, key) in keys.iter().enumerate() {
            let rect = placed[*key];
            assert!(rect.inside(&work), "{key} ragt aus 640×360: {rect:?}");
            for other in keys.iter().skip(index + 1) {
                assert!(
                    !rect.intersects(&placed[*other], 0),
                    "{key} überlappt {other}: {rect:?} / {:?}",
                    placed[*other]
                );
            }
        }
    }
}
