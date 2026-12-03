//! Werkzeuge: yt-dlp herunterladen, mpv über winget installieren
//! (Inventur 03, Abschnitt 6).

use std::path::{Path, PathBuf};
use std::time::Duration;

pub const YTDLP_URL: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe";

/// Lädt yt-dlp nach `<tools>/yt-dlp.exe` (atomar über `.tmp`).
pub fn install_ytdlp(tools: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(tools)
        .map_err(|err| format!("yt-dlp-Download fehlgeschlagen ({err})"))?;
    let dest = tools.join("yt-dlp.exe");
    let tmp = tools.join("yt-dlp.exe.tmp");
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(30))
        .timeout_read(Duration::from_secs(180))
        .build();
    let result = (|| -> Result<(), String> {
        let response = agent
            .get(YTDLP_URL)
            .set("User-Agent", crate::USER_AGENT)
            .call()
            .map_err(|err| err.to_string())?;
        let mut reader = response.into_reader();
        let mut file = std::fs::File::create(&tmp).map_err(|err| err.to_string())?;
        std::io::copy(&mut reader, &mut file).map_err(|err| err.to_string())?;
        Ok(())
    })();
    if let Err(err) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("yt-dlp-Download fehlgeschlagen ({err})"));
    }
    if let Err(err) = std::fs::rename(&tmp, &dest) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("yt-dlp-Download fehlgeschlagen ({err})"));
    }
    Ok(dest)
}

/// `mpv` über winget installieren (wallura.py:1192-1204).
pub fn install_mpv() -> Result<String, String> {
    install_mpv_impl()
}

#[cfg(windows)]
fn install_mpv_impl() -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use std::time::Instant;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let tools = crate::paths::Paths::data_dir(Path::new(".")).join("tools");
    for (package, flag) in [("shinchiro.mpv", "--id"), ("mpv", "--name")] {
        let mut child = Command::new("winget")
            .args([
                "install",
                "-e",
                flag,
                package,
                "--accept-source-agreements",
                "--accept-package-agreements",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|_| {
                format!(
                    "mpv konnte nicht installiert werden – mpv.exe bitte manuell nach {} kopieren",
                    tools.display()
                )
            })?;
        let started = Instant::now();
        let limit = Duration::from_secs(900);
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if started.elapsed() < limit => {
                    std::thread::sleep(Duration::from_millis(400));
                }
                _ => {
                    let _ = child.kill();
                    break;
                }
            }
        }
        if crate::paths::find_tool("mpv", &tools, Path::new(".")).is_some() {
            return Ok("mpv installiert".to_string());
        }
    }
    Err(format!(
        "mpv konnte nicht installiert werden – mpv.exe bitte manuell nach {} kopieren",
        tools.display()
    ))
}

#[cfg(not(windows))]
fn install_mpv_impl() -> Result<String, String> {
    Err("mpv lässt sich nur unter Windows über winget installieren.".to_string())
}

/// Zeile „mpv: gefunden · yt-dlp: fehlt“ (wallura.py:5123-5124).
pub fn tool_line(mpv: Option<&Path>, ytdlp: Option<&Path>) -> String {
    format!(
        "mpv: {} · yt-dlp: {}",
        if mpv.is_some() { "gefunden" } else { "fehlt" },
        if ytdlp.is_some() { "gefunden" } else { "fehlt" }
    )
}

/// „Fehlt noch: mpv, yt-dlp“ oder leer.
pub fn missing_banner(mpv: Option<&Path>, ytdlp: Option<&Path>) -> String {
    let mut missing = Vec::new();
    if mpv.is_none() {
        missing.push("mpv");
    }
    if ytdlp.is_none() {
        missing.push("yt-dlp");
    }
    if missing.is_empty() {
        String::new()
    } else {
        format!("Fehlt noch: {}", missing.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_line_and_banner_use_230_texts() {
        let mpv = Path::new("mpv.exe");
        let ytdlp = Path::new("yt-dlp.exe");
        assert_eq!(tool_line(Some(mpv), None), "mpv: gefunden · yt-dlp: fehlt");
        assert_eq!(
            tool_line(Some(mpv), Some(ytdlp)),
            "mpv: gefunden · yt-dlp: gefunden"
        );
        assert_eq!(
            missing_banner(Some(mpv), None),
            "Fehlt noch: yt-dlp"
        );
        assert_eq!(
            missing_banner(None, None),
            "Fehlt noch: mpv, yt-dlp"
        );
        assert_eq!(missing_banner(Some(mpv), Some(ytdlp)), "");
    }

    #[test]
    fn ytdlp_url_points_to_the_github_release() {
        assert_eq!(
            YTDLP_URL,
            "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe"
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn mpv_install_reports_the_platform_limit() {
        let error = install_mpv().unwrap_err();
        assert!(error.contains("nur unter Windows"), "{error}");
    }
}
