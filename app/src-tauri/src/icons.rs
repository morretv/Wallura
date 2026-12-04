//! Symbole aus 2.3.0 – erzeugt von `tools/make_icons.py`.
//!
//! In 2.3.0 wird das Symbol zur Laufzeit gezeichnet (`make_icon(size, style)`),
//! damit es in jeder Größe scharf ist und die Farbe aus `cfg["icon"]` folgt.
//! Hier liegen dieselben Bilder als Dateien: für jede Größe, die Windows
//! anfordert (16, 20, 24, 32, 40, 48, 64 px) und für jeden Stil aus
//! `ICON_STYLES`. Der Infobereich bekommt damit **passende** Pixel statt eines
//! herunterskalierten 256er-Bildes (das war der unscharfe Fehler in 4.0.0).

use tauri::image::Image;

/// Stilname aus `cfg["icon"]` als Dateinamensteil.
pub fn slug(style: &str) -> &'static str {
    match style {
        "Neon" => "neon",
        "Violett" => "violett",
        "Gold" => "gold",
        "Mint" => "mint",
        "Anthrazit" => "anthrazit",
        _ => "blau",
    }
}

macro_rules! tray_bytes {
    ($slug:literal) => {
        |size: u32| -> Option<&'static [u8]> {
            match size {
                16 => Some(include_bytes!(concat!("../icons/tray-", $slug, "-16.png"))),
                20 => Some(include_bytes!(concat!("../icons/tray-", $slug, "-20.png"))),
                24 => Some(include_bytes!(concat!("../icons/tray-", $slug, "-24.png"))),
                32 => Some(include_bytes!(concat!("../icons/tray-", $slug, "-32.png"))),
                40 => Some(include_bytes!(concat!("../icons/tray-", $slug, "-40.png"))),
                48 => Some(include_bytes!(concat!("../icons/tray-", $slug, "-48.png"))),
                64 => Some(include_bytes!(concat!("../icons/tray-", $slug, "-64.png"))),
                _ => None,
            }
        }
    };
}

fn bytes_for(style: &str, size: u32) -> Option<&'static [u8]> {
    match slug(style) {
        "neon" => tray_bytes!("neon")(size),
        "violett" => tray_bytes!("violett")(size),
        "gold" => tray_bytes!("gold")(size),
        "mint" => tray_bytes!("mint")(size),
        "anthrazit" => tray_bytes!("anthrazit")(size),
        _ => tray_bytes!("blau")(size),
    }
}

/// Nächstgrößere vorhandene Größe für die aktuelle Skalierung.
pub fn size_for_scale(scale: f64) -> u32 {
    let needed = (16.0 * scale).round().max(1.0) as u32;
    [16u32, 20, 24, 32, 40, 48, 64]
        .into_iter()
        .find(|size| *size >= needed)
        .unwrap_or(64)
}

/// Symbol für Infobereich und Fenster in der passenden Größe.
pub fn image(style: &str, scale: f64) -> Image<'static> {
    let size = size_for_scale(scale);
    let bytes = bytes_for(style, size)
        .or_else(|| bytes_for("blau", size))
        .unwrap_or(include_bytes!("../icons/tray-blau-32.png"));
    Image::from_bytes(bytes).expect("eingebettetes Symbol")
}

/// Symbol für Fenster und Infobereich neu setzen (nach `cfg["icon"]`).
pub fn refresh(app: &tauri::AppHandle) {
    use tauri::Manager;
    let style = app
        .try_state::<crate::state::AppState>()
        .map(|state| state.inner.lock().unwrap().cfg.icon.clone())
        .unwrap_or_else(|| "Blau".to_string());
    let scale = app
        .primary_monitor()
        .ok()
        .flatten()
        .map(|monitor| monitor.scale_factor())
        .unwrap_or(1.0);
    let icon = image(&style, scale);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_icon(icon.clone());
    }
    if let Some(tray) = app.tray_by_id("main") {
        let _ = tray.set_icon(Some(icon));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_picks_native_sizes() {
        assert_eq!(size_for_scale(1.0), 16);
        assert_eq!(size_for_scale(1.25), 20);
        assert_eq!(size_for_scale(1.5), 24);
        assert_eq!(size_for_scale(1.75), 32);
        assert_eq!(size_for_scale(2.0), 32);
        assert_eq!(size_for_scale(4.0), 64);
    }

    #[test]
    fn every_style_has_every_size() {
        for style in ["Blau", "Neon", "Violett", "Gold", "Mint", "Anthrazit"] {
            for size in [16u32, 20, 24, 32, 40, 48, 64] {
                assert!(
                    bytes_for(style, size).is_some(),
                    "Symbol fehlt: {style} {size}"
                );
            }
        }
    }
}
