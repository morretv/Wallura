//! Lokale Konten: Datei, Passwort-Hash, Sitzung (Inventur 04, Abschnitt 1).

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

use crate::util::{hex, read_json, write_atomic};

pub const ADMIN_NAME: &str = "MorreTv";
pub const GAST: &str = "Gast";
pub const PASSWORD_ROUNDS: u32 = 200_000;
pub const MIN_PW_LEN: usize = 4;
pub const MIN_ADMIN_PW_LEN: usize = 10;
pub const RESERVED_NAMES: [&str; 7] = [
    "MorreTv",
    "admin",
    "administrator",
    "root",
    "system",
    "wallura",
    "support",
];

pub fn role_label(role: &str) -> &'static str {
    match role {
        "admin" => "Administrator",
        _ => "Nutzer",
    }
}

/// Namensform für Vergleiche: NFKC, Kleinschreibung, ohne Leerzeichen/Punkt/
/// Unterstrich/Bindestrich (wallura_admin.py:40-46).
pub fn name_key(name: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let normalized: String = name.nfkc().collect();
    normalized
        .to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '.' | '_' | '-'))
        .collect()
}

pub fn is_reserved(name: &str) -> bool {
    let key = name_key(name);
    !key.is_empty() && RESERVED_NAMES.iter().any(|n| name_key(n) == key)
}

pub fn is_admin_name(name: &str) -> bool {
    name_key(name) == name_key(ADMIN_NAME)
}

/// Namensregel `^[A-Za-z0-9._-]{2,32}$`.
pub fn valid_name(name: &str) -> bool {
    let chars: Vec<char> = name.chars().collect();
    (2..=32).contains(&chars.len())
        && chars
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

// ----------------------------------------------------------------------- Hash

/// `pbkdf2_sha256$200000$<salt-hex>$<digest-hex>` (wallura.py:515-518).
pub fn hash_password(password: &str) -> String {
    use rand::RngCore;
    let mut salt = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut salt);
    let mut digest = [0u8; 32];
    pbkdf2::pbkdf2::<hmac::Hmac<sha2::Sha256>>(
        password.as_bytes(),
        &salt,
        PASSWORD_ROUNDS,
        &mut digest,
    )
    .expect("PBKDF2 mit gültiger Länge");
    format!(
        "pbkdf2_sha256${PASSWORD_ROUNDS}${}${}",
        hex(&salt),
        hex(&digest)
    )
}

/// `_password_ok` (wallura.py:521-529): genau vier Teile, fester Algorithmus,
/// Vergleich in konstanter Zeit.
pub fn password_ok(password: &str, stored: &str) -> bool {
    use subtle::ConstantTimeEq;
    let parts: Vec<&str> = stored.split('$').collect();
    if parts.len() != 4 || parts[0] != "pbkdf2_sha256" {
        return false;
    }
    let Ok(rounds) = parts[1].parse::<u32>() else {
        return false;
    };
    let (Some(salt), Some(expected)) = (unhex(parts[2]), unhex(parts[3])) else {
        return false;
    };
    if expected.len() != 32 {
        return false;
    }
    let mut digest = [0u8; 32];
    if pbkdf2::pbkdf2::<hmac::Hmac<sha2::Sha256>>(password.as_bytes(), &salt, rounds, &mut digest)
        .is_err()
    {
        return false;
    }
    digest.ct_eq(&expected[..]).into()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() / 2);
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let pair = std::str::from_utf8(&bytes[i..i + 2]).ok()?;
        out.push(u8::from_str_radix(pair, 16).ok()?);
        i += 2;
    }
    Some(out)
}

// ----------------------------------------------------------------------- Datei

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct User {
    pub name: String,
    #[serde(default)]
    pub pw: String,
    /// Lokal immer `user`; `admin` kommt nie aus einer Datei.
    #[serde(default = "user_role")]
    pub role: String,
    #[serde(default)]
    pub premium: bool,
    #[serde(default)]
    pub created: i64,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn user_role() -> String {
    "user".into()
}

impl User {
    pub fn role_label(&self) -> &'static str {
        role_label(&self.role)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Accounts {
    #[serde(default)]
    pub users: BTreeMap<String, User>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum AccountError {
    BadName,
    ShortPassword,
    Reserved,
    Exists,
    Missing,
    WrongPassword,
    SamePassword,
    SaveFailed,
}

impl AccountError {
    /// Wörtliche Texte aus wallura.py:578-597 und 5232-5262.
    pub fn text(&self) -> String {
        match self {
            AccountError::BadName => {
                "Name: 2–32 Zeichen, nur Buchstaben, Zahlen, Punkt, _ und -".into()
            }
            AccountError::ShortPassword => "Das Passwort braucht mindestens 4 Zeichen.".into(),
            AccountError::Reserved => format!(
                "„{ADMIN_NAME}“ ist dem Administrator vorbehalten. Administrator wird man über die Server-Anmeldung als „{ADMIN_NAME}“, nicht über ein lokales Konto."
            ),
            AccountError::Exists => "Diesen Benutzernamen gibt es schon.".into(),
            AccountError::Missing => "Name oder Passwort ist falsch.".into(),
            AccountError::WrongPassword => "Das Passwort ist falsch.".into(),
            AccountError::SamePassword => "Die neuen Passwörter sind nicht gleich.".into(),
            AccountError::SaveFailed => "Die Konten-Datei ließ sich nicht speichern.".into(),
        }
    }

    pub fn reserved_text(name: &str) -> String {
        format!(
            "„{name}“ ist dem Administrator vorbehalten. Administrator wird man über die Server-Anmeldung als „{ADMIN_NAME}“, nicht über ein lokales Konto."
        )
    }
}

impl Accounts {
    pub fn load(path: &Path) -> Self {
        let Some(value) = read_json(path) else {
            return Accounts::default();
        };
        let Some(users) = value.get("users").and_then(|v| v.as_object()) else {
            return Accounts::default();
        };
        let mut out = Accounts::default();
        for (key, entry) in users {
            let Some(mut user) = serde_json::from_value::<User>(entry.clone()).ok() else {
                continue;
            };
            if user.pw.is_empty() {
                continue;
            }
            let key = key.trim().to_lowercase();
            if key.is_empty() {
                continue;
            }
            // Rollen aus der Datei werden ausdrücklich ignoriert.
            user.role = "user".into();
            out.users.insert(key, user);
        }
        out
    }

    pub fn save(&self, path: &Path) -> bool {
        match serde_json::to_string_pretty(self) {
            Ok(text) => write_atomic(path, text.as_bytes()).is_ok(),
            Err(_) => false,
        }
    }

    /// `create_account` (wallura.py:575-598): `role` wird bewusst ignoriert.
    pub fn create(&mut self, name: &str, password: &str, _role: &str) -> Result<(), AccountError> {
        if !valid_name(name) {
            return Err(AccountError::BadName);
        }
        if password.chars().count() < MIN_PW_LEN {
            return Err(AccountError::ShortPassword);
        }
        if is_reserved(name) {
            return Err(AccountError::Reserved);
        }
        let key = name.trim().to_lowercase();
        if self.users.contains_key(&key) {
            return Err(AccountError::Exists);
        }
        let user = User {
            name: name.trim().to_string(),
            pw: hash_password(password),
            role: "user".into(),
            premium: false,
            created: crate::util::now_unix(),
            extra: Map::new(),
        };
        self.users.insert(key.clone(), user);
        Ok(())
    }

    /// `authenticate` (wallura.py:600-604).
    pub fn authenticate(&self, name: &str, password: &str) -> Option<User> {
        let key = name.trim().to_lowercase();
        let user = self.users.get(&key)?;
        if password_ok(password, &user.pw) {
            Some(user.clone())
        } else {
            None
        }
    }

    pub fn delete(&mut self, name: &str) -> bool {
        self.users.remove(&name.trim().to_lowercase()).is_some()
    }

    pub fn set_premium(&mut self, name: &str, premium: bool) -> bool {
        match self.users.get_mut(&name.trim().to_lowercase()) {
            Some(user) => {
                user.premium = premium;
                true
            }
            None => false,
        }
    }

    /// Passwort ändern mit Prüfung des aktuellen Passworts.
    pub fn change_password(
        &mut self,
        name: &str,
        current: &str,
        new: &str,
        repeat: &str,
    ) -> Result<(), AccountError> {
        let key = name.trim().to_lowercase();
        let Some(user) = self.users.get(&key) else {
            return Err(AccountError::Missing);
        };
        if !password_ok(current, &user.pw) {
            return Err(AccountError::WrongPassword);
        }
        if new.chars().count() < MIN_PW_LEN {
            return Err(AccountError::ShortPassword);
        }
        if new != repeat {
            return Err(AccountError::SamePassword);
        }
        let hash = hash_password(new);
        if let Some(user) = self.users.get_mut(&key) {
            user.pw = hash;
        }
        Ok(())
    }

    /// Passwort zurücksetzen (Administrator, ohne altes Passwort).
    pub fn reset_password(&mut self, name: &str, new: &str, repeat: &str) -> Result<(), AccountError> {
        if new.chars().count() < MIN_PW_LEN {
            return Err(AccountError::ShortPassword);
        }
        if new != repeat {
            return Err(AccountError::SamePassword);
        }
        let key = name.trim().to_lowercase();
        let Some(user) = self.users.get_mut(&key) else {
            return Err(AccountError::Missing);
        };
        user.pw = hash_password(new);
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.users.is_empty()
    }

    /// Alle Rollen auf `user` zurücksetzen (`_migrate_admin`).
    pub fn reset_roles(&mut self) -> bool {
        let mut changed = false;
        for user in self.users.values_mut() {
            if user.role != "user" {
                user.role = "user".into();
                changed = true;
            }
        }
        changed
    }
}

// --------------------------------------------------------------------- Sitzung

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Session {
    pub user: String,
    pub fp: String,
}

/// Fingerabdruck des Passwort-Hashes (wallura.py:668-670).
pub fn fingerprint(pw_hash: &str) -> String {
    use sha2::Digest;
    let digest = sha2::Sha256::digest(pw_hash.as_bytes());
    hex(&digest)[..16].to_string()
}

pub fn save_session(path: &Path, user: &User) -> bool {
    let session = Session {
        user: user.name.trim().to_lowercase(),
        fp: fingerprint(&user.pw),
    };
    match serde_json::to_string_pretty(&session) {
        Ok(text) => write_atomic(path, text.as_bytes()).is_ok(),
        Err(_) => false,
    }
}

/// `load_session` (wallura.py:696-711): Konto **und** Fingerabdruck müssen passen.
pub fn load_session(path: &Path, accounts: &Accounts) -> Option<User> {
    let value = read_json(path)?;
    let session: Session = serde_json::from_value(value).ok()?;
    let user = accounts.users.get(&session.user.trim().to_lowercase())?;
    if fingerprint(&user.pw) == session.fp {
        Some(user.clone())
    } else {
        clear_session(path);
        None
    }
}

pub fn clear_session(path: &Path) {
    let _ = std::fs::remove_file(path);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_format_matches_230() {
        let hash = hash_password("geheim");
        let parts: Vec<&str> = hash.split('$').collect();
        assert_eq!(parts.len(), 4);
        assert_eq!(parts[0], "pbkdf2_sha256");
        assert_eq!(parts[1], "200000");
        assert_eq!(parts[2].len(), 32);
        assert_eq!(parts[3].len(), 64);
        assert!(password_ok("geheim", &hash));
        assert!(!password_ok("falsch", &hash));
        assert!(!password_ok("geheim", "kaputt"));
        assert!(!password_ok("geheim", "md5$1$00$00"));
    }

    #[test]
    fn name_rules_and_reserved_names() {
        assert!(valid_name("Mauro"));
        assert!(valid_name("a.b_c-d1"));
        assert!(!valid_name("a"));
        assert!(!valid_name("mit leer"));
        assert!(!valid_name(&"x".repeat(33)));
        assert!(is_reserved("MorreTv"));
        assert!(is_reserved("morre.tv"));
        assert!(is_reserved("MORRE_TV"));
        assert!(is_reserved("admin"));
        assert!(!is_reserved("Mauro"));
        assert!(!is_reserved(""));
        assert!(is_admin_name("morre_tv"));
    }

    #[test]
    fn accounts_create_and_authenticate() {
        let mut acc = Accounts::default();
        acc.create("Mauro", "1234", "admin").unwrap();
        // Rolle aus dem Aufruf wird ignoriert.
        assert_eq!(acc.users["mauro"].role, "user");
        assert!(acc.authenticate("mauro", "1234").is_some());
        assert!(acc.authenticate("MAURO", "1234").is_some());
        assert!(acc.authenticate("Mauro", "falsch").is_none());
        assert_eq!(acc.create("Mauro", "1234", "user").unwrap_err(), AccountError::Exists);
        assert_eq!(acc.create("MorreTv", "1234", "user").unwrap_err(), AccountError::Reserved);
        assert_eq!(acc.create("A", "1234", "user").unwrap_err(), AccountError::BadName);
        assert_eq!(acc.create("Neu", "123", "user").unwrap_err(), AccountError::ShortPassword);
    }

    #[test]
    fn roles_from_file_are_ignored() {
        let dir = std::env::temp_dir().join(format!("wallura-test-{}", crate::util::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("accounts.json");
        let hash = hash_password("1234");
        std::fs::write(
            &path,
            format!(
                r#"{{"users":{{"morretv":{{"name":"MorreTv","pw":"{hash}","role":"admin"}},"ohne":{{"name":"Ohne"}}}}}}"#
            ),
        )
        .unwrap();
        let acc = Accounts::load(&path);
        assert_eq!(acc.users["morretv"].role, "user");
        assert!(!acc.users.contains_key("ohne"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn session_requires_matching_fingerprint() {
        let dir = std::env::temp_dir().join(format!("wallura-test-{}", crate::util::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut acc = Accounts::default();
        acc.create("Mauro", "1234", "user").unwrap();
        let path = dir.join("session.json");
        assert!(save_session(&path, &acc.users["mauro"]));
        let user = load_session(&path, &acc).unwrap();
        assert_eq!(user.name, "Mauro");
        // Passwortänderung macht die Sitzung ungültig.
        acc.change_password("Mauro", "1234", "5678", "5678").unwrap();
        assert!(load_session(&path, &acc).is_none());
        assert!(!path.exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn change_password_checks_current_and_repeat() {
        let mut acc = Accounts::default();
        acc.create("Mauro", "1234", "user").unwrap();
        assert_eq!(
            acc.change_password("Mauro", "falsch", "5678", "5678").unwrap_err(),
            AccountError::WrongPassword
        );
        assert_eq!(
            acc.change_password("Mauro", "1234", "5678", "9999").unwrap_err(),
            AccountError::SamePassword
        );
        assert_eq!(
            acc.change_password("Mauro", "1234", "123", "123").unwrap_err(),
            AccountError::ShortPassword
        );
        acc.change_password("Mauro", "1234", "5678", "5678").unwrap();
        assert!(acc.authenticate("Mauro", "5678").is_some());
    }

    #[test]
    fn reset_roles_reports_change() {
        let mut acc = Accounts::default();
        acc.create("Mauro", "1234", "user").unwrap();
        acc.users.get_mut("mauro").unwrap().role = "admin".into();
        assert!(acc.reset_roles());
        assert_eq!(acc.users["mauro"].role, "user");
        assert!(!acc.reset_roles());
    }
}
