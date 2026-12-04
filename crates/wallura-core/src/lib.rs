//! Wallura – gemeinsame Logik der Rust-Fassung.
//!
//! Alle Regeln stammen aus Wallura 2.3.0 (`wallura.py`, Tag `v2.3.0`). Die
//! Detailinventur steht in `docs/inventory/`. Dieses Crate enthält keinen
//! Windows-Code, damit es überall gebaut und getestet werden kann.

pub mod accounts;
pub mod admin;
pub mod config;
pub mod desk;
mod desk_lua;
pub mod http;
pub mod layout;
pub mod library;
pub mod media;
pub mod mpv;
pub mod notch;
pub mod options;
pub mod paths;
pub mod schedule;
pub mod tools;
pub mod update;
pub mod util;
pub mod widgets;

/// Höchste Version, die dieses Programm als „sich selbst“ meldet.
pub const APP_NAME: &str = "Wallura";
pub const APP_VERSION: &str = "4.2.1";
pub const CLOUD_URL: &str = "https://wallura-konten-1jomkz.freebuff.site";
pub const GITHUB_REPO: &str = "MorreTv/Wallura";
pub const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Wallura";
