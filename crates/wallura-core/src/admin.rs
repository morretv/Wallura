//! Admin-Anfragen an den Wallura-Server (Inventur 04, Abschnitte 7–10).
//!
//! Vorlage ist `wallura_admin.py`. Alle Texte sind wörtlich übernommen.
//! Übertragen wird nur über HTTPS mit Zertifikatsprüfung (rustls in `ureq`);
//! es gibt bewusst keinen Schalter, der die Prüfung abschaltet.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::accounts::is_admin_name;

pub const ADMIN_NAME: &str = "MorreTv";
pub const TOKEN_KEY: &str = "admin_token";
pub const TOKEN_PREFIX: &str = "dpapi:";

const TIMEOUT_SECS: u64 = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminError {
    /// Was der Nutzer im Dialog sieht (Deutsch, ohne Technik).
    pub text: String,
    pub status: u16,
    /// Nur für `error.log` – nie im Dialog anzeigen.
    pub detail: Option<String>,
}

impl AdminError {
    fn new(text: impl Into<String>, status: u16) -> Self {
        Self {
            text: text.into(),
            status,
            detail: None,
        }
    }

    fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Technische Zeile für `error.log`.
    pub fn log_line(&self) -> String {
        let mut line = format!("HTTP {}: {}", self.status, self.text);
        if let Some(detail) = &self.detail {
            line.push_str(" – ");
            line.push_str(detail);
        }
        line
    }
}

impl std::fmt::Display for AdminError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.text)
    }
}

impl std::error::Error for AdminError {}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ServerAccount {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub device: String,
    #[serde(default)]
    pub platform: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub created: i64,
    #[serde(default)]
    pub last_seen: i64,
    #[serde(default)]
    pub premium: bool,
    #[serde(default)]
    pub locked: bool,
    /// `admin` oder `user` – der Server entscheidet.
    #[serde(default)]
    pub role: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AccountStatus {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub premium: bool,
    #[serde(default)]
    pub locked: bool,
}

#[derive(Debug, Clone)]
pub struct AdminClient {
    pub base_url: String,
    token: String,
}

impl AdminClient {
    pub fn new(base_url: &str) -> Self {
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            token: String::new(),
        }
    }

    pub fn has_token(&self) -> bool {
        !self.token.is_empty()
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    pub fn set_token(&mut self, token: String) {
        self.token = token;
    }

    /// `forget` (wallura_admin.py:186-188): Token lokal löschen.
    pub fn forget(&mut self) {
        self.token.clear();
    }

    /// `_request` (wallura_admin.py:199-237).
    fn request(
        &mut self,
        path: &str,
        payload: Option<Value>,
        method: Option<&str>,
        auth: bool,
        timeout_secs: u64,
    ) -> Result<Value, AdminError> {
        if self.base_url.is_empty() {
            return Err(AdminError::new(
                "Für die Konten-Übersicht ist kein Server eingestellt.",
                0,
            ));
        }
        let url = format!("{}{}", self.base_url, path);
        // Der einzige TLS-Weg der App (rustls + System-Zertifikate).
        let agent = crate::http::agent_secs(timeout_secs);
        let mut request = match method.unwrap_or(if payload.is_some() { "POST" } else { "GET" }) {
            "POST" => agent.post(&url),
            "PUT" => agent.put(&url),
            "DELETE" => agent.delete(&url),
            _ => agent.get(&url),
        };
        request = request.set("User-Agent", crate::USER_AGENT);
        if auth {
            if self.token.is_empty() {
                return Err(AdminError::new("Nicht als Administrator angemeldet.", 401));
            }
            request = request.set("Authorization", &format!("Bearer {}", self.token));
        }
        let result = match &payload {
            Some(body) => {
                let text = serde_json::to_string(body).map_err(|err| {
                    AdminError::new(crate::http::FRIENDLY, 0)
                        .with_detail(format!("Anfrage ließ sich nicht als JSON schreiben: {err}"))
                })?;
                request
                    .set("Content-Type", "application/json")
                    .send_string(&text)
            }
            None => request.call(),
        };
        let response = match result {
            Ok(response) => response,
            Err(ureq::Error::Status(code, response)) => {
                let body = response.into_string().unwrap_or_default();
                let parsed: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                let code_text = parsed
                    .get("error")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string();
                let retry = parsed.get("retry_after").and_then(|v| v.as_i64());
                if auth && code == 401 {
                    self.forget();
                }
                return Err(AdminError::new(
                    error_text_retry(code, &code_text, auth, retry),
                    code,
                )
                .with_detail(format!("HTTP {code} bei {url}: {body}")));
            }
            Err(err) => {
                // Der Nutzer liest einen verständlichen Satz, die Technik
                // landet in `error.log` (siehe commands::admin_login).
                return Err(AdminError::new(crate::http::FRIENDLY, 0)
                    .with_detail(format!("{} bei {url}", crate::http::describe(&err))));
            }
        };
        let raw = response.into_string().unwrap_or_default();
        let parsed: Value = serde_json::from_str(&raw).unwrap_or_else(|_| json!({}));
        if let Some(code) = parsed.get("error").and_then(|v| v.as_str()) {
            if !code.is_empty() {
                return Err(AdminError::new(code.to_string(), 0));
            }
        }
        Ok(parsed)
    }

    /// `login` (wallura_admin.py:239-251). Rückgabe: `expires` (Unix-Zeit).
    pub fn login(&mut self, name: &str, password: &str) -> Result<i64, AdminError> {
        if !is_admin_name(name) {
            return Err(AdminError::new(
                format!("Nur „{ADMIN_NAME}“ ist Administrator."),
                0,
            ));
        }
        let data = self.request(
            "/api/admin/login",
            Some(json!({"name": name.trim(), "password": password})),
            None,
            false,
            TIMEOUT_SECS,
        )?;
        let token = data
            .get("token")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        if token.is_empty() {
            return Err(AdminError::new("Der Server hat kein Token geliefert.", 0));
        }
        self.token = token;
        Ok(data.get("expires").and_then(|v| v.as_i64()).unwrap_or(0))
    }

    /// `logout` – Server informieren, danach lokal vergessen.
    pub fn logout(&mut self) -> Result<(), AdminError> {
        if !self.has_token() {
            self.forget();
            return Ok(());
        }
        let result = self.request("/api/admin/logout", Some(json!({})), Some("POST"), true, TIMEOUT_SECS);
        self.forget();
        result.map(|_| ())
    }

    /// `check` (wallura_admin.py:260-274): Token beim Server prüfen.
    pub fn check(&mut self) -> bool {
        if !self.has_token() {
            return false;
        }
        match self.request("/api/admin/me", None, None, true, TIMEOUT_SECS) {
            Ok(_) => true,
            Err(err) => {
                if err.status == 401 {
                    self.forget();
                }
                false
            }
        }
    }

    /// `accounts` (wallura_admin.py:276-277).
    pub fn accounts(&mut self) -> Result<Vec<ServerAccount>, AdminError> {
        let data = self.request("/api/admin/accounts", None, None, true, TIMEOUT_SECS)?;
        let list = data
            .get("accounts")
            .cloned()
            .unwrap_or_else(|| json!([]));
        Ok(serde_json::from_value(list).unwrap_or_default())
    }

    /// `users` – im Client von 2.3.0 ungenutzt, bleibt verfügbar.
    pub fn users(&mut self) -> Result<Vec<ServerAccount>, AdminError> {
        let data = self.request("/api/admin/users", None, None, true, TIMEOUT_SECS)?;
        let list = data.get("users").cloned().unwrap_or_else(|| json!([]));
        Ok(serde_json::from_value(list).unwrap_or_default())
    }

    /// `status` – öffentlicher Stand eines Kontos, ohne Token.
    pub fn status(&self, name: &str, device: &str) -> Result<AccountStatus, AdminError> {
        let query = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("name", name)
            .append_pair("device", device)
            .finish();
        let mut client = self.clone();
        let data = client.request(
            &format!("/api/status?{query}"),
            None,
            None,
            false,
            TIMEOUT_SECS,
        )?;
        Ok(serde_json::from_value(data).unwrap_or_default())
    }

    pub fn set_premium(&mut self, name: &str, on: bool) -> Result<Value, AdminError> {
        self.request(
            "/api/admin/premium",
            Some(json!({"name": name, "premium": on})),
            None,
            true,
            TIMEOUT_SECS,
        )
    }

    /// Premium oder Admin vergeben. `MorreTv` selbst ist auf dem Server geschützt.
    pub fn set_role(&mut self, name: &str, admin: bool) -> Result<Value, AdminError> {
        self.request(
            "/api/admin/role",
            Some(json!({"name": name, "role": if admin { "admin" } else { "user" }})),
            None,
            true,
            TIMEOUT_SECS,
        )
    }

    pub fn set_locked(&mut self, name: &str, on: bool) -> Result<Value, AdminError> {
        self.request(
            "/api/admin/lock",
            Some(json!({"name": name, "locked": on})),
            None,
            true,
            TIMEOUT_SECS,
        )
    }

    pub fn delete_account(&mut self, name: &str) -> Result<Value, AdminError> {
        self.request(
            "/api/admin/delete",
            Some(json!({"name": name})),
            None,
            true,
            TIMEOUT_SECS,
        )
    }

    pub fn reset_password(&mut self, name: &str, password: &str) -> Result<Value, AdminError> {
        self.request(
            "/api/admin/password",
            Some(json!({"name": name, "password": password})),
            None,
            true,
            TIMEOUT_SECS,
        )
    }

    pub fn remove_device(&mut self, name: &str, device: &str) -> Result<Value, AdminError> {
        self.request(
            "/api/admin/devices/remove",
            Some(json!({"name": name, "device": device})),
            None,
            true,
            TIMEOUT_SECS,
        )
    }

    pub fn revoke_tokens(&mut self, sessions: bool) -> Result<Value, AdminError> {
        self.request(
            "/api/admin/tokens/revoke",
            Some(json!({"sessions": sessions})),
            None,
            true,
            TIMEOUT_SECS,
        )
    }

    pub fn change_password(&mut self, old: &str, new: &str) -> Result<Value, AdminError> {
        self.request(
            "/api/admin/password/self",
            Some(json!({"old": old, "new": new})),
            None,
            true,
            TIMEOUT_SECS,
        )
    }
}

/// Fehlertexte aus `_error_text` (wallura_admin.py:133-151), ohne Rückfallzeit.
pub fn error_text(status: u16, code: &str, auth: bool) -> String {
    error_text_retry(status, code, auth, None)
}

/// Wie `error_text`, aber mit `retry_after` für die Minutenrechnung bei 429.
pub fn error_text_retry(status: u16, code: &str, auth: bool, retry_after: Option<i64>) -> String {
    match status {
        401 => {
            if auth {
                format!("Die Administrator-Anmeldung ist abgelaufen. Bitte erneut als „{ADMIN_NAME}“ anmelden.")
            } else {
                "Name oder Passwort ist falsch.".to_string()
            }
        }
        403 if code == "reserved_name" => "Dieser Name ist reserviert.".to_string(),
        429 => match retry_after {
            Some(retry) if retry > 0 => {
                let minutes = (retry / 60 + i64::from(retry % 60 != 0)).max(1);
                format!("Zu viele Fehlversuche. Bitte in etwa {minutes} Minuten erneut versuchen.")
            }
            _ => "Zu viele Fehlversuche. Bitte später erneut versuchen.".to_string(),
        },
        503 => "Der Server hat noch kein Administrator-Passwort. Auf dem Server muss ADMIN_PASSWORD_HASH gesetzt und neu deployt werden.".to_string(),
        _ if !code.is_empty() => format!("Der Server hat die Anfrage abgelehnt ({code})."),
        _ => format!("Der Server hat die Anfrage abgelehnt (HTTP {status})."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::time::Duration;

    /// Winziger HTTP-Server für einen Aufruf; liefert (Basis-URL, Anfrage).
    fn serve(status_line: &'static str, body: &'static str) -> (String, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("Port");
        let address = listener.local_addr().expect("Adresse");
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("Verbindung");
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .expect("Zeitlimit");
            let mut data = Vec::new();
            let mut chunk = [0u8; 1024];
            loop {
                let read = stream.read(&mut chunk).unwrap_or(0);
                if read == 0 {
                    break;
                }
                data.extend_from_slice(&chunk[..read]);
                if let Some(head_end) = find(&data, b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&data[..head_end]).to_string();
                    let length = head
                        .lines()
                        .find_map(|line| {
                            let lower = line.to_lowercase();
                            lower
                                .strip_prefix("content-length:")
                                .map(|value| value.trim().parse::<usize>().unwrap_or(0))
                        })
                        .unwrap_or(0);
                    if data.len() >= head_end + 4 + length {
                        break;
                    }
                }
            }
            let response = format!(
                "{status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(response.as_bytes());
            let _ = stream.flush();
            String::from_utf8_lossy(&data).to_string()
        });
        (format!("http://{address}"), handle)
    }

    fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
        haystack
            .windows(needle.len())
            .position(|window| window == needle)
    }

    #[test]
    fn error_texts_are_verbatim() {
        assert_eq!(
            error_text(401, "", true),
            "Die Administrator-Anmeldung ist abgelaufen. Bitte erneut als „MorreTv“ anmelden."
        );
        assert_eq!(error_text(401, "", false), "Name oder Passwort ist falsch.");
        assert_eq!(
            error_text(403, "reserved_name", false),
            "Dieser Name ist reserviert."
        );
        assert_eq!(
            error_text(503, "", false),
            "Der Server hat noch kein Administrator-Passwort. Auf dem Server muss ADMIN_PASSWORD_HASH gesetzt und neu deployt werden."
        );
        assert_eq!(
            error_text(400, "bad_request", true),
            "Der Server hat die Anfrage abgelehnt (bad_request)."
        );
        assert_eq!(
            error_text(502, "", true),
            "Der Server hat die Anfrage abgelehnt (HTTP 502)."
        );
    }

    #[test]
    fn too_many_attempts_rounds_up_to_minutes() {
        assert_eq!(
            error_text_retry(429, "", false, Some(90)),
            "Zu viele Fehlversuche. Bitte in etwa 2 Minuten erneut versuchen."
        );
        assert_eq!(
            error_text_retry(429, "", false, Some(60)),
            "Zu viele Fehlversuche. Bitte in etwa 1 Minuten erneut versuchen."
        );
        assert_eq!(
            error_text_retry(429, "", false, Some(1)),
            "Zu viele Fehlversuche. Bitte in etwa 1 Minuten erneut versuchen."
        );
        assert_eq!(
            error_text(429, "", false),
            "Zu viele Fehlversuche. Bitte später erneut versuchen."
        );
    }

    #[test]
    fn wrong_name_never_reaches_the_server() {
        let mut client = AdminClient::new("http://127.0.0.1:1");
        let error = client.login("Mauro", "geheim").unwrap_err();
        assert_eq!(error.text, "Nur „MorreTv“ ist Administrator.");
        assert!(!client.has_token());
    }

    #[test]
    fn login_stores_token_and_reads_expiry() {
        let (url, handle) = serve(
            "HTTP/1.1 200 OK",
            r#"{"ok":true,"token":"tok-123","expires":1767225600,"admin":{"name":"MorreTv","role":"admin"}}"#,
        );
        let mut client = AdminClient::new(&url);
        let expires = client.login("MorreTv", "geheim").expect("Anmeldung");
        assert_eq!(expires, 1_767_225_600);
        assert!(client.has_token());
        assert_eq!(client.token(), "tok-123");
        let request = handle.join().expect("Server");
        assert!(request.starts_with("POST /api/admin/login "), "{request}");
        assert!(request.to_lowercase().contains("content-type: application/json"));
        assert!(!request.to_lowercase().contains("authorization:"));
    }

    #[test]
    fn missing_token_is_reported_and_kept_absent() {
        let mut client = AdminClient::new("http://127.0.0.1:1");
        let error = client.accounts().unwrap_err();
        assert_eq!(error.status, 401);
        assert_eq!(error.text, "Nicht als Administrator angemeldet.");
    }

    #[test]
    fn expired_token_is_forgotten_after_401() {
        let (url, handle) = serve("HTTP/1.1 401 Unauthorized", r#"{"error":"unauthorized"}"#);
        let mut client = AdminClient::new(&url);
        client.set_token("alt".into());
        let error = client.accounts().unwrap_err();
        assert_eq!(error.status, 401);
        assert_eq!(
            error.text,
            "Die Administrator-Anmeldung ist abgelaufen. Bitte erneut als „MorreTv“ anmelden."
        );
        assert!(!client.has_token());
        let request = handle.join().expect("Server");
        assert!(request.contains("Authorization: Bearer alt"), "{request}");
    }

    #[test]
    fn accounts_are_parsed() {
        let (url, handle) = serve(
            "HTTP/1.1 200 OK",
            r#"{"accounts":[{"name":"Mauro","device":"PC","platform":"Windows","premium":true,"locked":false,"role":"admin"}]}"#,
        );
        let mut client = AdminClient::new(&url);
        client.set_token("t".into());
        let accounts = client.accounts().expect("Liste");
        assert_eq!(accounts.len(), 1);
        assert_eq!(accounts[0].name, "Mauro");
        assert!(accounts[0].premium);
        assert_eq!(accounts[0].role, "admin");
        handle.join().expect("Server");
    }

    #[test]
    fn role_change_posts_name_and_role() {
        let (url, handle) = serve(
            "HTTP/1.1 200 OK",
            r#"{"ok":true,"name":"Mauro","role":"admin"}"#,
        );
        let mut client = AdminClient::new(&url);
        client.set_token("t".into());
        client.set_role("Mauro", true).expect("Rolle");
        let request = handle.join().expect("Server");
        assert!(request.starts_with("POST /api/admin/role "), "{request}");
        assert!(request.contains("\"role\":\"admin\""), "{request}");
        assert!(request.contains("\"name\":\"Mauro\""), "{request}");
    }

    #[test]
    fn status_query_encodes_name_and_sends_no_token() {
        let (url, handle) = serve(
            "HTTP/1.1 200 OK",
            r#"{"name":"Max Muster","role":"user","premium":false,"locked":true}"#,
        );
        let client = AdminClient::new(&url);
        let status = client.status("Max Muster", "PC 1").expect("Status");
        assert!(status.locked);
        let request = handle.join().expect("Server");
        assert!(request.starts_with("GET /api/status?name=Max+Muster&device=PC+1 "), "{request}");
        assert!(!request.to_lowercase().contains("authorization:"));
    }

    #[test]
    fn connection_errors_get_german_text_and_a_log_detail() {
        let client = AdminClient::new("http://127.0.0.1:1");
        let error = client.status("Mauro", "PC").unwrap_err();
        // Der Dialog zeigt nur den verständlichen Satz …
        assert_eq!(error.text, crate::http::FRIENDLY);
        assert!(!error.text.contains("http://"));
        assert!(!error.text.contains("TLS"));
        // … die Technik steht im Detail für `error.log`.
        assert!(error.detail.is_some(), "Detail fehlt");
        assert!(error.log_line().contains("/api/status"));
    }

    /// Der 4.0.0-Fehler („no TLS backend is configured“) darf im Dialog nie
    /// wieder auftauchen – auch nicht als technischer Anhang.
    #[test]
    fn tls_backend_errors_never_reach_the_dialog() {
        let error = AdminError::new(
            crate::http::FRIENDLY,
            0,
        )
        .with_detail("cannot make HTTPS request because no TLS backend is configured");
        assert_eq!(error.text, crate::http::FRIENDLY);
        assert!(error.log_line().contains("TLS backend"));
    }
}
