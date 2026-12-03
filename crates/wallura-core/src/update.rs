//! Update-Prüfung gegen GitHub-Releases (Inventur 05).
//!
//! Vorlage: `wallura.py:1204-1268`. Prüfsumme, Größenprüfung und die
//! Asset-Auswahl sind unverändert übernommen.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub version: String,
    pub url: String,
    pub digest: String,
    pub page: String,
}

/// `parse_version` (wallura.py:1204-1206): erste vier Zifferngruppen.
pub fn parse_version(text: &str) -> (u32, u32, u32, u32) {
    let mut numbers = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        if ch.is_ascii_digit() {
            current.push(ch);
        } else if !current.is_empty() {
            numbers.push(current.clone());
            current.clear();
            if numbers.len() == 4 {
                break;
            }
        }
    }
    if !current.is_empty() && numbers.len() < 4 {
        numbers.push(current);
    }
    let mut parts = [0u32; 4];
    for (index, value) in numbers.iter().take(4).enumerate() {
        parts[index] = value.parse().unwrap_or(0);
    }
    (parts[0], parts[1], parts[2], parts[3])
}

pub fn is_newer(tag: &str, current: &str) -> bool {
    parse_version(tag) > parse_version(current)
}

/// Repo-Prüfung aus `_check_update` (wallura.py:4915-4916).
pub fn valid_repo(repo: &str) -> bool {
    if repo.starts_with("DEIN-") {
        return false;
    }
    let mut parts = repo.split('/');
    let (Some(owner), Some(name), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    !owner.is_empty()
        && !name.is_empty()
        && owner.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '-'))
        && name.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// Asset-Auswahl (wallura.py:1213-1219). Liefert nur etwas, wenn `tag_name`
/// höher als `current` ist.
pub fn pick_asset(release: &serde_json::Value, current: &str) -> Option<Asset> {
    let tag = release.get("tag_name").and_then(|v| v.as_str())?;
    if !is_newer(tag, current) {
        return None;
    }
    for asset in release.get("assets").and_then(|v| v.as_array())? {
        let name = asset.get("name").and_then(|v| v.as_str()).unwrap_or_default();
        let url = asset
            .get("browser_download_url")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        if name.to_lowercase().ends_with("setup.exe") && url.starts_with("https://github.com/") {
            return Some(Asset {
                version: tag.trim_start_matches(['v', 'V']).to_string(),
                url: url.to_string(),
                digest: asset
                    .get("digest")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                page: release
                    .get("html_url")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
            });
        }
    }
    None
}

/// `check_update` (wallura.py:1209-1220).
pub fn check(repo: &str, current: &str) -> Result<Option<Asset>, String> {
    if !valid_repo(repo) {
        return Err("Update-Quelle nicht eingestellt: in wallura.py GITHUB_REPO auf „name/repo“ setzen.".to_string());
    }
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(15))
        .build();
    let response = agent
        .get(&url)
        .set("User-Agent", crate::USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|err| format!("Update-Suche fehlgeschlagen: {err}"))?;
    let raw = response
        .into_string()
        .map_err(|err| format!("Update-Suche fehlgeschlagen: {err}"))?;
    let value: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|err| format!("Update-Suche fehlgeschlagen: {err}"))?;
    Ok(pick_asset(&value, current))
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|err| err.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        let read = file.read(&mut buffer).map_err(|err| err.to_string())?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(crate::util::hex(&hasher.finalize()))
}

fn sha256_ok(path: &Path, digest: &str) -> bool {
    if !digest.to_lowercase().starts_with("sha256:") {
        // GitHub liefert nicht für jedes Asset eine Prüfsumme.
        return true;
    }
    match sha256_file(path) {
        Ok(actual) => actual.to_lowercase() == digest[7..].to_lowercase(),
        Err(_) => false,
    }
}

pub fn installer_path(dir: &Path, version: &str) -> PathBuf {
    dir.join(format!("Wallura-Setup-{version}.exe"))
}

/// `download_update` (wallura.py:1233-1254).
pub fn download(
    asset: &Asset,
    dir: &Path,
    current: &str,
    progress: &mut dyn FnMut(u8),
) -> Result<PathBuf, String> {
    let _ = current;
    fs::create_dir_all(dir).map_err(|err| format!("Update-Download fehlgeschlagen: {err}"))?;
    let dest = installer_path(dir, &asset.version);
    if dest.exists() && sha256_ok(&dest, &asset.digest) {
        progress(100);
        return Ok(dest);
    }
    let tmp = dest.with_extension("part");
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(30))
        .timeout_read(Duration::from_secs(30))
        .build();
    let response = agent
        .get(&asset.url)
        .set("User-Agent", crate::USER_AGENT)
        .call()
        .map_err(|err| format!("Update-Download fehlgeschlagen: {err}"))?;
    let total = response
        .header("Content-Length")
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0);
    let mut reader = response.into_reader();
    let mut file = fs::File::create(&tmp).map_err(|err| {
        format!("Update-Download fehlgeschlagen: {err}")
    })?;
    let mut buffer = vec![0u8; 1 << 16];
    let mut done: u64 = 0;
    loop {
        let read = match reader.read(&mut buffer) {
            Ok(read) => read,
            Err(err) => {
                drop(file);
                let _ = fs::remove_file(&tmp);
                return Err(format!("Update-Download fehlgeschlagen: {err}"));
            }
        };
        if read == 0 {
            break;
        }
        if let Err(err) = file.write_all(&buffer[..read]) {
            drop(file);
            let _ = fs::remove_file(&tmp);
            return Err(format!("Update-Download fehlgeschlagen: {err}"));
        }
        done += read as u64;
        if total > 0 {
            let percent = done.saturating_mul(100).checked_div(total).unwrap_or(0);
            progress(percent.min(100) as u8);
        }
    }
    file.flush()
        .map_err(|err| format!("Update-Download fehlgeschlagen: {err}"))?;
    drop(file);
    let size = fs::metadata(&tmp).map(|meta| meta.len()).unwrap_or(0);
    if size < 1_000_000 || !sha256_ok(&tmp, &asset.digest) {
        let _ = fs::remove_file(&tmp);
        return Err("Download beschädigt (Prüfsumme stimmt nicht)".to_string());
    }
    fs::rename(&tmp, &dest).map_err(|err| {
        let _ = fs::remove_file(&tmp);
        format!("Update-Download fehlgeschlagen: {err}")
    })?;
    Ok(dest)
}

/// `cleanup_old_updates` (wallura.py:1257-1267).
pub fn cleanup(dir: &Path, current: &str) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let pattern = regex::Regex::new(r"Setup-([\d.]+)\.exe$").expect("feste Regex");
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let old = name.ends_with(".part")
            || pattern
                .captures(&name)
                .map(|caps| parse_version(&caps[1]) <= parse_version(current))
                .unwrap_or(false);
        if old {
            let _ = fs::remove_file(&path);
        }
    }
}

pub const INSTALLER_ARGS: [&str; 3] = ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"];

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn versions_follow_230_including_prerelease_suffix() {
        assert_eq!(parse_version("v2.3.0"), (2, 3, 0, 0));
        assert_eq!(parse_version("v2.2.5"), (2, 2, 5, 0));
        assert_eq!(parse_version("v3.0.0-test2"), (3, 0, 0, 2));
        assert_eq!(parse_version("v3.0.0"), (3, 0, 0, 0));
        assert_eq!(parse_version("2.3.0-beta"), (2, 3, 0, 0));
        assert_eq!(parse_version("ohne"), (0, 0, 0, 0));
        assert!(is_newer("v4.0.0", "2.3.0"));
        assert!(!is_newer("v2.3.0", "2.3.0"));
        assert!(!is_newer("v2.2.0", "2.3.0"));
    }

    #[test]
    fn repo_validation() {
        assert!(valid_repo("MorreTv/Wallura"));
        assert!(valid_repo("a/b.c"));
        assert!(!valid_repo("DEIN-NAME/DEIN-REPO"));
        assert!(!valid_repo("nur-ein-name"));
        assert!(!valid_repo("a/b/c"));
        assert!(!valid_repo("a b/c"));
    }

    #[test]
    fn asset_selection_needs_github_setup_exe_and_newer_version() {
        let release = json!({
            "tag_name": "v4.0.0",
            "html_url": "https://github.com/MorreTv/Wallura/releases/tag/v4.0.0",
            "assets": [
                {"name": "Wallura-Setup.exe", "browser_download_url": "https://example.com/x.exe", "digest": "sha256:aa"},
                {"name": "Wallura-Setup.EXE", "browser_download_url": "https://github.com/MorreTv/Wallura/releases/download/v4.0.0/Wallura-Setup.exe", "digest": "sha256:bb"},
                {"name": "Quelle.zip", "browser_download_url": "https://github.com/MorreTv/Wallura/archive.zip"}
            ]
        });
        let asset = pick_asset(&release, "2.3.0").expect("Asset");
        assert_eq!(asset.version, "4.0.0");
        assert_eq!(asset.digest, "sha256:bb");
        assert_eq!(asset.page, "https://github.com/MorreTv/Wallura/releases/tag/v4.0.0");
        assert!(asset.url.starts_with("https://github.com/"));
        assert!(pick_asset(&release, "4.0.0").is_none());
    }

    #[test]
    fn release_without_matching_asset_yields_nothing() {
        let release = json!({
            "tag_name": "v4.0.0",
            "assets": [{"name": "Wallura.zip", "browser_download_url": "https://github.com/x/y.zip"}]
        });
        assert!(pick_asset(&release, "2.3.0").is_none());
    }

    #[test]
    fn sha256_matches_known_value() {
        let dir = std::env::temp_dir().join(format!("wallura-update-{}", crate::util::new_id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.bin");
        fs::write(&path, b"abc").unwrap();
        assert_eq!(
            sha256_file(&path).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(sha256_ok(&path, ""));
        assert!(sha256_ok(&path, "md5:egal"));
        assert!(sha256_ok(
            &path,
            "sha256:BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD"
        ));
        assert!(!sha256_ok(&path, "sha256:00"));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn cleanup_removes_parts_and_old_installers_but_keeps_new() {
        let dir = std::env::temp_dir().join(format!("wallura-update-{}", crate::util::new_id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("Wallura-Setup-2.0.0.exe"), b"alt").unwrap();
        fs::write(dir.join("Wallura-Setup-4.0.0.exe"), b"neu").unwrap();
        fs::write(dir.join("Wallura-Setup-5.0.0.exe"), b"zukunft").unwrap();
        fs::write(dir.join("Wallura-Setup-5.0.0.exe.part"), b"halb").unwrap();
        fs::write(dir.join("notiz.txt"), b"bleibt").unwrap();
        fs::create_dir_all(dir.join("Unterordner")).unwrap();

        cleanup(&dir, "4.0.0");

        // 2.3.0 löscht alles bis einschließlich der laufenden Version.
        assert!(!dir.join("Wallura-Setup-2.0.0.exe").exists());
        assert!(!dir.join("Wallura-Setup-4.0.0.exe").exists());
        assert!(dir.join("Wallura-Setup-5.0.0.exe").exists());
        assert!(!dir.join("Wallura-Setup-5.0.0.exe.part").exists());
        assert!(dir.join("notiz.txt").exists());
        assert!(dir.join("Unterordner").exists());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn installer_path_and_arguments_are_unchanged() {
        let dir = Path::new("C:\\x");
        assert_eq!(
            installer_path(dir, "4.0.0"),
            PathBuf::from("C:\\x").join("Wallura-Setup-4.0.0.exe")
        );
        assert_eq!(INSTALLER_ARGS, ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"]);
    }
}
