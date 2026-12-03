//! Vorschaubilder, Link-Metadaten und Downloads (Inventur 02, Abschnitte 5–8).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use image::ImageEncoder;
use serde_json::Value;
use wallura_core::library::Item;
use wallura_core::USER_AGENT;
use wallura_win as win;

/// 480×270, JPEG-Qualität 85 (wallura.py:1063-1066).
pub const THUMB_W: u32 = 480;
pub const THUMB_H: u32 = 270;

pub fn make_thumb(mpv: Option<&Path>, item: &Item, thumbs: &Path) -> Option<PathBuf> {
    let target = thumbs.join(format!("{}.jpg", item.id));
    if target.exists() {
        return Some(target);
    }
    if item.kind != "local" {
        return None;
    }
    let source = Path::new(&item.src);
    if !source.exists() {
        return None;
    }
    let extension = source
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    if matches!(extension.as_str(), "jpg" | "jpeg" | "png" | "webp" | "bmp" | "gif") {
        if resize_to(source, &target).is_ok() {
            return Some(target);
        }
        return None;
    }
    let mpv = mpv?;
    let outdir = std::env::temp_dir().join(format!("wallura-thumb-{}", item.id));
    let _ = std::fs::create_dir_all(&outdir);
    let mut child = Command::new(mpv)
        .args([
            "--no-config",
            "--no-audio",
            "--hwdec=no",
            "--vo=image",
            "--vo-image-format=jpg",
        ])
        .arg(format!("--vo-image-outdir={}", outdir.to_string_lossy()))
        .args(["--start=10%", "--frames=1", "--no-terminal"])
        .arg(&item.src)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let deadline = std::time::Instant::now() + Duration::from_secs(45);
    while std::time::Instant::now() < deadline {
        if let Ok(Some(_)) = child.try_wait() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = child.kill();
    let mut produced = None;
    if let Ok(entries) = std::fs::read_dir(&outdir) {
        for entry in entries.flatten() {
            if entry.path().extension().and_then(|e| e.to_str()) == Some("jpg") {
                produced = Some(entry.path());
                break;
            }
        }
    }
    let result = produced.and_then(|path| resize_to(&path, &target).ok().map(|_| target.clone()));
    let _ = std::fs::remove_dir_all(&outdir);
    result
}

fn resize_to(source: &Path, target: &Path) -> Result<(), String> {
    let image = image::open(source).map_err(|e| e.to_string())?;
    let fitted = image.resize_to_fill(THUMB_W, THUMB_H, image::imageops::FilterType::Triangle);
    let mut buffer = Vec::new();
    let rgb = fitted.to_rgb8();
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buffer, 85);
    encoder
        .write_image(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|e| e.to_string())?;
    if let Some(parent) = target.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    wallura_core::util::write_atomic(target, &buffer).map_err(|e| e.to_string())
}

/// Titel und Miniatur eines Links (wallura.py:1091-1116).
pub fn fetch_meta(url: &str) -> Option<(String, Option<String>)> {
    let lower = url.to_lowercase();
    if lower.contains("youtube.com") || lower.contains("youtu.be") {
        let api = format!(
            "https://www.youtube.com/oembed?format=json&url={}",
            urlencoding(url)
        );
        let text = http_get(&api, 20).ok()?;
        let value: Value = serde_json::from_str(&text).ok()?;
        let title = value.get("title")?.as_str()?.to_string();
        let id = youtube_id(url)?;
        return Some((
            title,
            Some(format!("https://img.youtube.com/vi/{id}/mqdefault.jpg")),
        ));
    }
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let name = path.rsplit('/').next().unwrap_or("").to_string();
    if !name.is_empty() && name.contains('.') {
        if let Some(stem) = name.rsplit_once('.').map(|(a, _)| a.to_string()) {
            return Some((stem, None));
        }
    }
    let host = url
        .split("://")
        .nth(1)
        .and_then(|rest| rest.split('/').next())
        .unwrap_or(url)
        .to_string();
    Some((host, None))
}

fn youtube_id(url: &str) -> Option<String> {
    if let Some(rest) = url.split("youtu.be/").nth(1) {
        return Some(rest.split(['?', '&', '/']).next()?.to_string());
    }
    let query = url.split('?').nth(1)?;
    for part in query.split('&') {
        if let Some(value) = part.strip_prefix("v=") {
            return Some(value.to_string());
        }
    }
    None
}

fn urlencoding(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

pub fn http_get(url: &str, timeout: u64) -> Result<String, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(timeout))
        .user_agent(USER_AGENT)
        .build();
    match agent.get(url).call() {
        Ok(response) => response.into_string().map_err(|e| e.to_string()),
        Err(err) => Err(err.to_string()),
    }
}

/// Lädt eine Miniatur herunter und legt sie als `<id>.jpg` ab.
pub fn download_thumb(url: &str, target: &Path) -> bool {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(30))
        .user_agent(USER_AGENT)
        .build();
    let Ok(response) = agent.get(url).call() else {
        return false;
    };
    let mut bytes = Vec::new();
    if std::io::Read::read_to_end(&mut response.into_reader(), &mut bytes).is_err() {
        return false;
    }
    image::load_from_memory(&bytes)
        .and_then(|image| {
            let fitted =
                image.resize_to_fill(THUMB_W, THUMB_H, image::imageops::FilterType::Triangle);
            let mut buffer = Vec::new();
            let rgb = fitted.to_rgb8();
            let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buffer, 85);
            encoder
                .write_image(
                    rgb.as_raw(),
                    rgb.width(),
                    rgb.height(),
                    image::ExtendedColorType::Rgb8,
                )
                .map(|_| buffer)
                .map_err(|e| image::ImageError::IoError(std::io::Error::other(e.to_string())))
        })
        .ok()
        .map(|buffer| wallura_core::util::write_atomic(target, &buffer).is_ok())
        .unwrap_or(false)
}

/// yt-dlp-Argumente (wallura.py:1146-1157).
pub fn ytdlp_args(url: &str, quality: &str, target: &Path, ffmpeg: Option<&Path>) -> Vec<String> {
    let mut args = vec![
        "--no-playlist".to_string(),
        "--newline".to_string(),
        "--no-warnings".to_string(),
        "--progress-template".to_string(),
        "download:%(progress._percent_str)s".to_string(),
    ];
    if ffmpeg.is_some() {
        args.push("-f".into());
        args.push(format!("bv*[height<=?{quality}]+ba/b[height<=?{quality}]/b"));
        args.push("--merge-output-format".into());
        args.push("mp4".into());
        if let Some(ffmpeg) = ffmpeg.and_then(|p| p.parent()) {
            args.push("--ffmpeg-location".into());
            args.push(ffmpeg.to_string_lossy().to_string());
        }
    } else {
        args.push("-f".into());
        args.push(format!("b[height<=?{quality}][ext=mp4]/b[height<=?{quality}]/b"));
    }
    args.push("-o".into());
    args.push(target.to_string_lossy().to_string());
    args.push(url.to_string());
    args
}

pub fn percent_from_line(line: &str) -> Option<u8> {
    let cleaned = line.trim().trim_end_matches('%').trim();
    let number: f64 = cleaned.parse().ok()?;
    Some(number.clamp(0.0, 100.0).round() as u8)
}

/// Bereich `downloads/` – nur dort löscht 2.3.0 lokale Dateien mit.
pub fn is_in_downloads(path: &str, downloads: &Path) -> bool {
    let path = Path::new(path);
    let Ok(path) = path.canonicalize() else {
        return false;
    };
    match downloads.canonicalize() {
        Ok(root) => path.starts_with(root),
        Err(_) => false,
    }
}

pub fn tool(name: &str, data_tools: &Path) -> Option<PathBuf> {
    let dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_default();
    wallura_core::paths::find_tool(name, data_tools, &dir)
}

pub fn kill_job(child: &std::process::Child) {
    win::assign_to_kill_job(child);
}
