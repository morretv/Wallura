//! Der einzige HTTP-Client der App – für **alle** Netzwerkzugriffe.
//!
//! ## Warum dieses Modul existiert (Fehler in 4.0.0)
//!
//! In 4.0.0 war `ureq` mit `default-features = false` und nur dem Feature
//! `native-tls` eingebunden. Das Feature `native-tls` allein baut aber keinen
//! Verbinder: `ureq` benutzt ohne `.tls_config(...)`/`.tls_connector(...)` den
//! internen Platzhalter `NoTlsConfig`. Jede HTTPS-Anfrage scheiterte deshalb mit
//!
//! ```text
//! Unknown Scheme: cannot make HTTPS request because no TLS backend is configured
//! ```
//!
//! (belegt in `ureq-2.12.1/src/lib.rs:413-430`: `default_tls_config()` liefert
//! diesen Platzhalter genau dann, wenn das Feature `tls` fehlt).
//!
//! Deshalb legt **nur noch dieses Modul** TLS fest: rustls mit dem
//! Zertifikatsprüfer des Betriebssystems (`rustls-platform-verifier`) – unter
//! Windows also der Windows-Zertifikatsspeicher (auch für Unternehmens-Zertifikate
//! und Proxy-Zertifikate), unter Linux der System-Speicher. Ein Abschalten der
//! Prüfung gibt es nicht.
//!
//! Alle Aufrufer (Admin-Anmeldung, Konten, Premium-Abgleich, Updater, Downloads,
//! Werkzeuge, Link-Metadaten, Vorschaubilder) holen ihren Client hier.

use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use ureq::rustls::ClientConfig;

/// Voreingestelltes Zeitlimit in Sekunden (wie `TIMEOUT_SECS` in 2.3.0).
pub const TIMEOUT_SECS: u64 = 20;

/// Der Text, den der Nutzer sieht, wenn das Netz nicht mitspielt.
pub const FRIENDLY: &str = "Der Server ist nicht erreichbar. Prüfe deine Internetverbindung.";

/// Zertifikatsprüfung über den Speicher des Betriebssystems.
///
/// Wird einmal gebaut und danach geteilt; der Aufbau liest den Zertifikats-
/// speicher und ist deshalb nicht kostenlos.
pub fn tls_config() -> Arc<ClientConfig> {
    static CONFIG: OnceLock<Arc<ClientConfig>> = OnceLock::new();
    CONFIG
        .get_or_init(|| {
            use rustls_platform_verifier::BuilderVerifierExt;
            let config = ClientConfig::builder()
                .with_platform_verifier()
                .expect("Zertifikatsprüfer des Systems")
                .with_no_client_auth();
            Arc::new(config)
        })
        .clone()
}

/// Client mit Zeitlimits für Verbinden, Lesen und Schreiben.
pub fn agent(timeout: Duration) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(timeout)
        .timeout_read(timeout)
        .timeout_write(timeout)
        .user_agent(crate::USER_AGENT)
        .tls_config(tls_config())
        .build()
}

/// Kurzform für die üblichen 20 Sekunden.
pub fn default_agent() -> ureq::Agent {
    agent(Duration::from_secs(TIMEOUT_SECS))
}

/// Client mit eigener Wartezeit (Downloads brauchen länger).
pub fn agent_secs(secs: u64) -> ureq::Agent {
    agent(Duration::from_secs(secs))
}

/// Holt eine Seite als Text.
pub fn get_text(url: &str, secs: u64) -> Result<String, String> {
    let agent = agent_secs(secs);
    let mut request = agent.get(url);
    if url.contains("api.github.com") {
        request = request.set("Accept", "application/vnd.github+json");
    }
    let response = request.call().map_err(|err| describe(&err))?;
    response.into_string().map_err(|err| err.to_string())
}

/// Technische Beschreibung eines Fehlers – gehört nur in `error.log`.
pub fn describe(err: &ureq::Error) -> String {
    match err {
        ureq::Error::Status(code, response) => {
            format!("HTTP {} bei {}", code, response.get_url())
        }
        ureq::Error::Transport(transport) => transport.to_string(),
    }
}

/// Schreibt eine Zeile nach `error.log` (ohne Rückmeldung, ohne Panik).
pub fn log_error(root: &Path, context: &str, detail: &str) {
    let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    let line = format!("[{stamp}] {context}: {detail}\n");
    let path = root.join("error.log");
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    use std::io::Write;
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = file.write_all(line.as_bytes());
    }
}

/// Selbsttest mit dem **Produktions-Client**: zwei echte HTTPS-Anfragen.
///
/// Genau dieser Test hätte den Fehler aus 4.0.0 gefunden. Er läuft im
/// Release-Workflow vor dem Bauen; schlägt er fehl, gibt es kein Release.
pub fn selftest() -> Result<Vec<String>, String> {
    let mut lines = Vec::new();
    let agent = default_agent();

    let health = format!("{}/api/health", crate::CLOUD_URL);
    let response = agent
        .get(&health)
        .call()
        .map_err(|err| format!("{health}: {}", describe(&err)))?;
    let status = response.status();
    let body = response.into_string().unwrap_or_default();
    if status != 200 || !body.contains("\"ok\":true") {
        return Err(format!("{health}: HTTP {status} – {body}"));
    }
    lines.push(format!("Konten-Server: HTTPS 200 ({health})"));

    let releases = format!(
        "https://api.github.com/repos/{}/releases/latest",
        crate::GITHUB_REPO
    );
    let response = agent
        .get(&releases)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|err| format!("{releases}: {}", describe(&err)))?;
    let status = response.status();
    if !(200..300).contains(&status) {
        return Err(format!("{releases}: HTTP {status}"));
    }
    lines.push(format!("GitHub (Updater): HTTPS {status} ({releases})"));

    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn friendly_text_has_no_technology() {
        assert_eq!(
            FRIENDLY,
            "Der Server ist nicht erreichbar. Prüfe deine Internetverbindung."
        );
        assert!(!FRIENDLY.contains("https://"));
        assert!(!FRIENDLY.contains("TLS"));
    }

    /// Regressionstest für den 4.0.0-Fehler: Der Produktions-Client muss eine
    /// echte HTTPS-Anfrage schaffen. Ohne TLS-Rückende scheitert schon der
    /// Aufbau der Verbindung mit „no TLS backend is configured“.
    #[test]
    fn production_client_speaks_https() {
        let error = match default_agent().get("https://api.github.com/").call() {
            Ok(_) => return,
            Err(err) => describe(&err),
        };
        assert!(
            !error.contains("no TLS backend"),
            "Dem Client fehlt ein TLS-Rückende: {error}"
        );
        panic!("HTTPS-Anfrage fehlgeschlagen: {error}");
    }

    #[test]
    fn tls_config_is_built_once_and_shared() {
        let first = tls_config();
        let second = tls_config();
        assert!(Arc::ptr_eq(&first, &second));
    }

    #[test]
    fn log_error_appends_the_technical_detail() {
        let dir = std::env::temp_dir().join(format!("wallura-http-{}", crate::util::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        log_error(&dir, "Admin-Anmeldung", "HTTP 401 bei https://x/api/admin/login");
        log_error(&dir, "Updater", "dns error");
        let text = std::fs::read_to_string(dir.join("error.log")).unwrap();
        assert!(text.contains("Admin-Anmeldung: HTTP 401"));
        assert!(text.contains("Updater: dns error"));
        assert_eq!(text.lines().count(), 2);
        std::fs::remove_dir_all(&dir).ok();
    }
}
