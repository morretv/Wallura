//! Was das Handy auslösen darf – und was die App selbst ausführt.
//!
//! Grundsatz: Das Handy schickt nur eine **Kennung** (`media_next`,
//! `shutdown`, …). Der Server prüft die Freigabeliste, die Herkunft, das Token
//! und die Häufigkeit; erst danach führt die App etwas aus. Ein Befehl oder
//! Pfad vom Handy wird nie blind ausgeführt.

#[cfg(windows)]
use std::process::Command;

/// Sperren, Herunterfahren und Neustart kann die App ohne Hilfe erledigen.
/// `None` heißt: dafür braucht es die App (Wallpaper, Programme starten).
pub fn run_local(action: &str) -> Option<Result<String, String>> {
    match action {
        "lock" => Some(run_lock()),
        "shutdown" => Some(run_shutdown("/s")),
        "restart" => Some(run_shutdown("/r")),
        _ => None,
    }
}

#[cfg(windows)]
fn run_lock() -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    Command::new("rundll32.exe")
        .args(["user32.dll,LockWorkStation"])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| "PC gesperrt".to_string())
        .map_err(|err| format!("Sperren fehlgeschlagen: {err}"))
}

#[cfg(not(windows))]
fn run_lock() -> Result<String, String> {
    Err("Sperren geht nur unter Windows.".to_string())
}

#[cfg(windows)]
fn run_shutdown(flag: &str) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    Command::new("shutdown.exe")
        .args([flag, "/t", "0"])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| {
            if flag == "/r" {
                "Neustart läuft".to_string()
            } else {
                "Herunterfahren läuft".to_string()
            }
        })
        .map_err(|err| format!("Ausschalten fehlgeschlagen: {err}"))
}

#[cfg(not(windows))]
fn run_shutdown(_flag: &str) -> Result<String, String> {
    Err("Herunterfahren geht nur unter Windows.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_actions_are_not_executed_here() {
        for action in [
            "media_play_pause",
            "media_next",
            "media_previous",
            "wallpaper_next",
            "wallpaper_stop",
            "open_app",
            "unbekannt",
        ] {
            assert!(run_local(action).is_none(), "{action}");
        }
    }

    #[cfg(not(windows))]
    #[test]
    fn windows_only_actions_report_the_limit() {
        assert!(run_local("shutdown")
            .unwrap()
            .unwrap_err()
            .contains("nur unter Windows"));
        assert!(run_local("lock")
            .unwrap()
            .unwrap_err()
            .contains("nur unter Windows"));
    }
}
