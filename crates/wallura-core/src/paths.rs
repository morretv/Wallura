//! Datenordner (`%APPDATA%\Wallura`) und Werkzeugsuche.

use std::path::{Path, PathBuf};

pub const DATA_DIR_NAME: &str = "Wallura";
pub const LEGACY_DIR_NAME: &str = "LiveWall";

/// Unterordner, die 2.3.0 beim Start anlegt (wallura.py:71-84).
pub const SUBDIRS: [&str; 4] = ["downloads", "thumbs", "tools", "update"];

#[derive(Debug, Clone)]
pub struct Paths {
    pub root: PathBuf,
}

impl Paths {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// `%APPDATA%\Wallura`; ohne APPDATA der übergebene Rückfall.
    pub fn data_dir(fallback: &Path) -> PathBuf {
        match std::env::var_os("APPDATA") {
            Some(appdata) if !appdata.is_empty() => Path::new(&appdata).join(DATA_DIR_NAME),
            _ => fallback.join(DATA_DIR_NAME),
        }
    }

    pub fn legacy_dir(fallback: &Path) -> PathBuf {
        match std::env::var_os("APPDATA") {
            Some(appdata) if !appdata.is_empty() => Path::new(&appdata).join(LEGACY_DIR_NAME),
            _ => fallback.join(LEGACY_DIR_NAME),
        }
    }

    pub fn config(&self) -> PathBuf {
        self.root.join("config.json")
    }
    pub fn accounts(&self) -> PathBuf {
        self.root.join("accounts.json")
    }
    pub fn session(&self) -> PathBuf {
        self.root.join("session.json")
    }
    pub fn downloads(&self) -> PathBuf {
        self.root.join("downloads")
    }
    pub fn thumbs(&self) -> PathBuf {
        self.root.join("thumbs")
    }
    pub fn tools(&self) -> PathBuf {
        self.root.join("tools")
    }
    pub fn update(&self) -> PathBuf {
        self.root.join("update")
    }
    pub fn error_log(&self) -> PathBuf {
        self.root.join("error.log")
    }
    pub fn thumb(&self, id: &str) -> PathBuf {
        self.thumbs().join(format!("{id}.jpg"))
    }

    pub fn ensure(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.root)?;
        for dir in SUBDIRS {
            std::fs::create_dir_all(self.root.join(dir))?;
        }
        Ok(())
    }
}

/// Einmaliger Umzug `%APPDATA%\LiveWall` → `%APPDATA%\Wallura`
/// (wallura.py:74-79). Fehler bleiben still.
pub fn migrate_legacy_dir(legacy: &Path, target: &Path) -> bool {
    if target.exists() || !legacy.is_dir() {
        return false;
    }
    if let Some(parent) = target.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::rename(legacy, target).is_ok()
}

/// Pfade in `items[].src` vom alten Ordner auf den neuen umschreiben
/// (wallura.py:382-388).
pub fn rewrite_legacy_path(src: &str, legacy: &Path, target: &Path) -> Option<String> {
    if !target.is_dir() {
        return None;
    }
    let old = legacy.to_string_lossy().to_string();
    if old.is_empty() || !src.to_lowercase().contains(&old.to_lowercase()) {
        return None;
    }
    let new = target.to_string_lossy().to_string();
    // Ersetzt alle Vorkommen, ohne Rücksicht auf Groß-/Kleinschreibung.
    let mut result = String::with_capacity(src.len());
    let haystack = src.to_lowercase();
    let needle = old.to_lowercase();
    let mut start = 0usize;
    while let Some(pos) = haystack[start..].find(&needle) {
        let abs = start + pos;
        result.push_str(&src[start..abs]);
        result.push_str(&new);
        start = abs + old.len();
    }
    result.push_str(&src[start..]);
    if result == src {
        None
    } else {
        Some(result)
    }
}

/// Suchreihenfolge aus wallura.py:866-874.
pub fn find_tool(name: &str, data_tools: &Path, app_dir: &Path) -> Option<PathBuf> {
    let exe = format!("{name}.exe");
    let mut candidates = vec![data_tools.join(&exe), app_dir.join("tools").join(&exe), app_dir.join(&exe)];
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        candidates.push(
            Path::new(&local)
                .join("Microsoft")
                .join("WinGet")
                .join("Links")
                .join(&exe),
        );
    }
    for candidate in candidates {
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    which(name)
}

fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        for candidate in [dir.join(name), dir.join(format!("{name}.exe"))] {
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrite_only_inside_legacy_dir() {
        let legacy = Path::new("C:\\Users\\a\\AppData\\Roaming\\LiveWall");
        let target = Path::new("C:\\Users\\a\\AppData\\Roaming\\Wallura");
        // target existiert im Test nicht -> kein Umschreiben
        assert_eq!(rewrite_legacy_path("C:\\x\\LiveWall\\a.mp4", legacy, target), None);
    }

    #[test]
    fn subdirs_are_the_four_of_230() {
        assert_eq!(SUBDIRS, ["downloads", "thumbs", "tools", "update"]);
    }
}
