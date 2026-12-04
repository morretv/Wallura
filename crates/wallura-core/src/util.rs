//! Kleine Helfer, die 2.3.0 an mehreren Stellen verwendet.

use std::fs;
use std::io;
use std::path::Path;

/// `_write_json` (wallura.py:337-345): erst `.tmp`, dann ersetzen.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!(
        "{}.tmp",
        path.extension()
            .and_then(|e| e.to_str())
            .unwrap_or("json")
    ));
    fs::write(&tmp, bytes)?;
    match fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(err) => {
            // Auf Windows schlägt rename fehl, wenn das Ziel gesperrt ist.
            let _ = fs::remove_file(path);
            let result = fs::rename(&tmp, path);
            if result.is_err() {
                let _ = fs::remove_file(&tmp);
            }
            result.map_err(|_| err)
        }
    }
}

/// `_read_json` – fehlende oder kaputte Dateien ergeben `None`.
pub fn read_json(path: &Path) -> Option<serde_json::Value> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn write_json(path: &Path, value: &serde_json::Value) -> bool {
    match serde_json::to_string_pretty(value) {
        Ok(text) => write_atomic(path, text.as_bytes()).is_ok(),
        Err(_) => false,
    }
}

/// `_as_bool` (wallura.py:350-357).
pub fn as_bool(value: Option<&serde_json::Value>, default: bool) -> bool {
    match value {
        None | Some(serde_json::Value::Null) => default,
        Some(serde_json::Value::Bool(b)) => *b,
        Some(serde_json::Value::Number(n)) => n.as_f64().map(|f| f != 0.0).unwrap_or(default),
        Some(serde_json::Value::String(s)) => match s.trim().to_lowercase().as_str() {
            "1" | "true" | "yes" | "on" | "ja" => true,
            _ => default,
        },
        _ => default,
    }
}

/// Ganzzahl aus beliebigem JSON, wie `int(...)` in Python.
pub fn as_i64(value: Option<&serde_json::Value>, default: i64) -> i64 {
    match value {
        Some(serde_json::Value::Number(n)) => n
            .as_i64()
            .or_else(|| n.as_f64().map(|f| f as i64))
            .unwrap_or(default),
        Some(serde_json::Value::String(s)) => s.trim().parse::<i64>().unwrap_or(default),
        Some(serde_json::Value::Bool(b)) => i64::from(*b),
        _ => default,
    }
}

pub fn as_f64(value: Option<&serde_json::Value>, default: f64) -> f64 {
    match value {
        Some(serde_json::Value::Number(n)) => n.as_f64().unwrap_or(default),
        Some(serde_json::Value::String(s)) => s.trim().replace(',', ".").parse().unwrap_or(default),
        Some(serde_json::Value::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        _ => default,
    }
}

pub fn as_string(value: Option<&serde_json::Value>) -> Option<String> {
    match value {
        Some(serde_json::Value::String(s)) => Some(s.clone()),
        _ => None,
    }
}

pub fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// 10 Hex-Zeichen, wie `secrets.token_hex(5)` in 2.3.0.
pub fn new_id() -> String {
    use rand::RngCore;
    let mut raw = [0u8; 5];
    rand::thread_rng().fill_bytes(&mut raw);
    hex(&raw)
}

/// JPEG-Bytes als data-URI. Die WebView2 lädt keine beliebigen Dateipfade,
/// deshalb gehen Vorschaubilder als data-URI an die Oberfläche.
/// `data:image/png;base64,...` wieder in Bytes verwandeln (Gegenstück zu
/// [`jpeg_data_uri`], für das gespeicherte Desk-Wallpaper aus der Oberfläche).
pub fn decode_data_uri(uri: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    let (_, payload) = uri.split_once(",")?;
    base64::engine::general_purpose::STANDARD.decode(payload).ok()
}

pub fn jpeg_data_uri(bytes: &[u8]) -> String {
    use base64::Engine;
    format!(
        "data:image/jpeg;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    )
}

pub fn now_unix() -> i64 {
    chrono::Utc::now().timestamp()
}

/// Mehrfache Leerzeichen zu einem, Ränder entfernt (2.3.0 macht das an
/// mehreren Stellen mit `re.sub(r"\s+", " ", text).strip()`).
pub fn collapse_spaces(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Kürzt auf `max` Zeichen und ergänzt `…` (wie `shorten` in wallura.py).
pub fn shorten(text: &str, max: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max {
        return text.to_string();
    }
    let keep = max.saturating_sub(1);
    let mut out: String = chars.into_iter().take(keep).collect();
    out.push('…');
    out
}
