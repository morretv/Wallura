//! Bibliothek: Einträge, Suche, Filter, Sortierung, Import/Export.
//!
//! Alle Regeln aus wallura.py (Inventur: docs/inventory/02-bibliothek.md).

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeSet;

use crate::util::{as_bool, as_f64, as_i64, collapse_spaces, new_id, now_unix, shorten};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub src: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub plays: i64,
    #[serde(default)]
    pub fav: bool,
    /// Zeitpunkt des Hinzufügens (Unix-Zeit, in 2.3.0 `time.time()`).
    #[serde(default)]
    pub added: f64,
    /// Alle übrigen Felder bleiben beim Speichern erhalten (`clean = dict(item)`).
    #[serde(flatten, default)]
    pub extra: Map<String, Value>,
}

impl Item {
    pub fn new_local(path: &str) -> Self {
        let stem = std::path::Path::new(path)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string());
        Self {
            id: new_id(),
            src: path.to_string(),
            kind: "local".into(),
            title: stem,
            plays: 0,
            fav: false,
            added: now_unix() as f64,
            extra: Map::new(),
        }
    }

    pub fn kind_label(&self) -> &'static str {
        kind_label(&self.kind)
    }

    pub fn short_title(&self, max: usize) -> String {
        shorten(&self.title, max)
    }
}

pub fn kind_label(kind: &str) -> &'static str {
    match kind {
        "local" => "Lokal",
        "youtube" => "YouTube",
        "web" => "Web",
        _ => "?",
    }
}

/// `detect_kind` (wallura.py:851-855).
pub fn detect_kind(src: &str) -> &'static str {
    let lower = src.to_lowercase();
    if lower.contains("youtube.com") || lower.contains("youtu.be") {
        "youtube"
    } else if lower.starts_with("http://") || lower.starts_with("https://") {
        "web"
    } else {
        "local"
    }
}

/// `_clean_item` (wallura.py:355-369): Pflichtfelder `id` und `src`.
pub fn clean_item(value: &Value) -> Option<Item> {
    let obj = value.as_object()?;
    let id = obj.get("id")?.as_str()?.to_string();
    let src = obj.get("src")?.as_str()?.to_string();
    if id.is_empty() || src.is_empty() {
        return None;
    }
    let kind = match obj.get("kind").and_then(|v| v.as_str()) {
        Some(kind @ ("local" | "youtube" | "web")) => kind.to_string(),
        _ => detect_kind(&src).to_string(),
    };
    let title = match obj.get("title").and_then(|v| v.as_str()) {
        Some(title) if !title.is_empty() => title.to_string(),
        _ => src.clone(),
    };
    let mut extra = obj.clone();
    for key in ["id", "src", "kind", "title", "plays", "fav", "added"] {
        extra.remove(key);
    }
    Some(Item {
        id,
        src,
        kind,
        title,
        plays: as_i64(obj.get("plays"), 0).max(0),
        fav: as_bool(obj.get("fav"), false),
        added: as_f64(obj.get("added"), 0.0),
        extra,
    })
}

/// `KIND_FILTER` (wallura.py:250).
pub fn kind_filter(label: &str) -> Option<&'static str> {
    match label {
        "Alle" => None,
        "★ Favoriten" => Some("fav"),
        "Lokal" => Some("local"),
        "YouTube" => Some("youtube"),
        "Web" => Some("web"),
        _ => None,
    }
}

pub const KIND_FILTER_LABELS: [&str; 5] = ["Alle", "★ Favoriten", "Lokal", "YouTube", "Web"];

/// `SORTS` (wallura.py:220-221).
pub const SORTS: [(&str, &str); 4] = [
    ("Zuletzt hinzugefügt", "new"),
    ("Titel A–Z", "az"),
    ("Meistgesehen", "plays"),
    ("Favoriten zuerst", "fav"),
];

pub fn sort_value(label: &str) -> &'static str {
    SORTS
        .iter()
        .find(|(l, _)| *l == label)
        .map(|(_, v)| *v)
        .unwrap_or("new")
}

pub fn sort_label(value: &str) -> &'static str {
    SORTS
        .iter()
        .find(|(_, v)| *v == value)
        .map(|(l, _)| *l)
        .unwrap_or("Zuletzt hinzugefügt")
}

/// Reihenfolge aus wallura.py:3937-3944.
pub fn sort_items(items: &mut [Item], sort: &str) {
    match sort {
        "az" => items.sort_by_key(|a| a.title.to_lowercase()),
        "plays" => items.sort_by(|a, b| {
            b.plays
                .cmp(&a.plays)
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        }),
        "fav" => items.sort_by(|a, b| {
            b.fav
                .cmp(&a.fav)
                .then_with(|| b.plays.cmp(&a.plays))
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        }),
        _ => items.sort_by(|a, b| {
            b.added
                .partial_cmp(&a.added)
                .unwrap_or(std::cmp::Ordering::Equal)
        }),

    }
}

/// Suche über Titel **und** Quelle, ohne Groß-/Kleinschreibung
/// (wallura.py:3926-3935).
pub fn matches(item: &Item, query: &str, filter: Option<&str>) -> bool {
    let needle = query.trim().to_lowercase();
    if !needle.is_empty() {
        let title = item.title.to_lowercase();
        let src = item.src.to_lowercase();
        if !title.contains(&needle) && !src.contains(&needle) {
            return false;
        }
    }
    match filter {
        Some("fav") => item.fav,
        Some(kind) => item.kind == kind,
        None => true,
    }
}

/// Sichtbare Liste: Suche + Filter + Sortierung.
pub fn visible(items: &[Item], query: &str, filter: Option<&str>, sort: &str) -> Vec<Item> {
    let mut out: Vec<Item> = items
        .iter()
        .filter(|item| matches(item, query, filter))
        .cloned()
        .collect();
    sort_items(&mut out, sort);
    out
}

/// Zählertext (wallura.py:3823-3826).
pub fn counter_text(total: usize, shown: usize, filtered: bool) -> String {
    if total == 0 {
        String::new()
    } else if filtered {
        format!("{shown} von {total}")
    } else {
        format!("{total} Wallpaper")
    }
}

// ------------------------------------------------------------------ Link hinzufügen

#[derive(Debug, PartialEq, Eq)]
pub enum LinkError {
    Empty,
    NotALink,
    Duplicate,
}

impl LinkError {
    /// Wörtliche Texte aus wallura.py:4343-4356.
    pub fn text(&self) -> &'static str {
        match self {
            LinkError::Empty => "Bitte einen Link eingeben oder einfügen.",
            LinkError::NotALink => "Das sieht nicht nach einem Link aus (https://…).",
            LinkError::Duplicate => "Dieser Link ist schon in der Bibliothek.",
        }
    }
}

/// Bereinigt und prüft einen Link (wallura.py:4341-4356).
pub fn normalize_link(raw: &str, existing: &[Item]) -> Result<(String, &'static str), LinkError> {
    let text = collapse_spaces(raw);
    if text.is_empty() {
        return Err(LinkError::Empty);
    }
    let mut link = text;
    if !link.to_lowercase().starts_with("http://") && !link.to_lowercase().starts_with("https://") {
        // "name.tld..." gilt als Link, wenn es wie eine Domain aussieht und
        // nicht als Datei existiert.
        let looks_domain = link.contains('.') && !link.contains(' ') && !std::path::Path::new(&link).exists();
        if looks_domain {
            link = format!("https://{link}");
        } else {
            return Err(LinkError::NotALink);
        }
    }
    if existing
        .iter()
        .any(|item| item.src.to_lowercase() == link.to_lowercase())
    {
        return Err(LinkError::Duplicate);
    }
    Ok((link.clone(), detect_kind(&link)))
}

/// Titel beim Hinzufügen: erst die URL (2.3.0), wird im Hintergrund ersetzt.
pub fn link_item(link: &str, kind: &str) -> Item {
    Item {
        id: new_id(),
        src: link.to_string(),
        kind: kind.to_string(),
        title: link.to_string(),
        plays: 0,
        fav: false,
        added: now_unix() as f64,
        extra: Map::new(),
    }
}

// ------------------------------------------------------------------ Titel ändern

#[derive(Debug, PartialEq, Eq)]
pub enum TitleError {
    Empty,
}

impl TitleError {
    pub fn text(&self) -> &'static str {
        match self {
            TitleError::Empty => "Der Titel darf nicht leer sein.",
        }
    }
}

/// Titel auf 120 Zeichen begrenzt (wallura.py:3984).
pub fn clean_title(raw: &str) -> Result<String, TitleError> {
    let text = collapse_spaces(raw);
    if text.is_empty() {
        return Err(TitleError::Empty);
    }
    let chars: Vec<char> = text.chars().collect();
    Ok(if chars.len() > 120 {
        chars.into_iter().take(120).collect()
    } else {
        text
    })
}

// ------------------------------------------------------------------ Import/Export

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryFile {
    pub app: String,
    pub version: String,
    pub items: Vec<Value>,
}

pub fn export_file(items: &[Item], version: &str) -> Value {
    let items: Vec<Value> = items
        .iter()
        .map(|item| serde_json::to_value(item).unwrap_or(Value::Null))
        .collect();
    serde_json::json!({"app": "Wallura", "version": version, "items": items})
}

/// Import: doppelte `src` werden übersprungen, neue IDs, `plays` = 0.
/// Rückgabe: (importierte Einträge, Anzahl).
pub fn import_items(value: &Value, existing: &[Item]) -> (Vec<Item>, usize) {
    let raw = match value.get("items").and_then(|v| v.as_array()) {
        Some(items) => items,
        None => return (Vec::new(), 0),
    };
    let mut seen: BTreeSet<String> = existing.iter().map(|i| i.src.to_lowercase()).collect();
    let mut added = Vec::new();
    for entry in raw {
        // Beim Import darf die ID fehlen (2.3.0 vergibt dann eine neue).
        let mut value = entry.clone();
        if let Some(obj) = value.as_object_mut() {
            let has_id = obj.get("id").and_then(|v| v.as_str()).is_some_and(|s| !s.is_empty());
            if !has_id {
                obj.insert("id".into(), Value::String(new_id()));
            }
        }
        let Some(mut item) = clean_item(&value) else { continue };
        let key = item.src.to_lowercase();
        if key.is_empty() || seen.contains(&key) {
            continue;
        }
        seen.insert(key);
        item.id = new_id();
        item.plays = 0;
        item.added = now_unix() as f64;
        added.push(item);
    }
    let count = added.len();
    (added, count)
}

/// Doppelte anhand `(kind, src.lower())` entfernen (wallura.py:4239-4257).
pub fn remove_duplicates(items: &mut Vec<Item>) -> usize {
    let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
    let before = items.len();
    items.retain(|item| seen.insert((item.kind.clone(), item.src.to_lowercase())));
    before - items.len()
}

pub fn remove_favorites(items: &mut Vec<Item>) -> usize {
    let before = items.len();
    items.retain(|item| !item.fav);
    before - items.len()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stats {
    pub total: usize,
    pub favorites: usize,
    pub local: usize,
    pub local_bytes: u64,
    pub most_used: Option<(String, i64)>,
}

impl Stats {
    /// Statistikzeile aus wallura.py:4175-4194.
    pub fn text(&self) -> String {
        let mb = self.local_bytes as f64 / (1024.0 * 1024.0);
        let mut text = format!(
            "{} Wallpaper · {} Favoriten · {} lokal · {:.0} MB",
            self.total, self.favorites, self.local, mb
        );
        if let Some((title, plays)) = &self.most_used {
            text.push_str(&format!(" · meistgesehen: {title} ({plays}×)"));
        }
        text
    }
}

pub fn stats(items: &[Item]) -> Stats {
    let mut local_bytes = 0u64;
    let mut local = 0usize;
    for item in items {
        if item.kind == "local" {
            local += 1;
            if let Ok(meta) = std::fs::metadata(&item.src) {
                local_bytes += meta.len();
            }
        }
    }
    let most_used = items
        .iter()
        .filter(|item| item.plays > 0)
        .max_by_key(|item| item.plays)
        .map(|item| (item.title.clone(), item.plays));
    Stats {
        total: items.len(),
        favorites: items.iter().filter(|item| item.fav).count(),
        local,
        local_bytes,
        most_used,
    }
}

// ------------------------------------------------------------------ Zufall

/// Zufällige Auswahl, die die letzten drei nicht wiederholt
/// (wallura.py:3989-3996).
pub fn pick_random(items: &[Item], recent: &[String]) -> Option<Item> {
    use rand::seq::SliceRandom;
    if items.is_empty() {
        return None;
    }
    let candidates: Vec<&Item> = items
        .iter()
        .filter(|item| !recent.iter().any(|id| id == &item.id))
        .collect();
    let pool: Vec<&Item> = if candidates.is_empty() {
        items.iter().collect()
    } else {
        candidates
    };
    pool.choose(&mut rand::thread_rng()).map(|item| (*item).clone())
}

/// „Nächstes“ in der Playlist (wallura.py:4075-4084).
pub fn next_in_playlist(playlist: &[Item], current_id: Option<&str>) -> Option<Item> {
    if playlist.is_empty() {
        return None;
    }
    let index = current_id
        .and_then(|id| playlist.iter().position(|item| item.id == id))
        .map(|pos| (pos + 1) % playlist.len())
        .unwrap_or(0);
    Some(playlist[index].clone())
}

// ------------------------------------------------------------------ Nacht-Auswahl

/// Einträge für „Tag/Nacht-Wallpaper“: „Aus“ + erste 60 Titel (28 Zeichen),
/// bei Doppelung 22 Zeichen + ID-Präfix (wallura.py:3411-3423).
pub fn night_choices(items: &[Item]) -> Vec<(String, String)> {
    let mut out = vec![("Aus".to_string(), String::new())];
    for item in items.iter().take(60) {
        let title = shorten(&item.title, 28);
        if out.iter().any(|(label, _)| label == &title) {
            let short = format!("{} ({})", shorten(&item.title, 22), &item.id[..item.id.len().min(6)]);
            out.push((short, item.id.clone()));
        } else {
            out.push((title, item.id.clone()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn item(id: &str, title: &str, kind: &str, plays: i64, fav: bool, added: f64) -> Item {
        Item {
            id: id.into(),
            src: format!("{title}.mp4"),
            kind: kind.into(),
            title: title.into(),
            plays,
            fav,
            added,
            extra: Map::new(),
        }
    }

    #[test]
    fn clean_item_keeps_unknown_fields_and_fills_defaults() {
        let value = json!({"id":"a1","src":"C:\\v\\x.mp4","extra_key":{"x":1}});
        let item = clean_item(&value).unwrap();
        assert_eq!(item.kind, "local");
        assert_eq!(item.title, "C:\\v\\x.mp4");
        assert_eq!(item.extra.get("extra_key").unwrap()["x"], 1);
        // Pflichtfelder
        assert!(clean_item(&json!({"id":"a1"})).is_none());
        assert!(clean_item(&json!({"id":"","src":"x"})).is_none());
    }

    #[test]
    fn kind_detection_matches_230() {
        assert_eq!(detect_kind("https://youtu.be/abc"), "youtube");
        assert_eq!(detect_kind("https://www.youtube.com/watch?v=1"), "youtube");
        assert_eq!(detect_kind("https://example.com/a.mp4"), "web");
        assert_eq!(detect_kind("C:\\videos\\a.mp4"), "local");
    }

    #[test]
    fn search_covers_title_and_source_case_insensitively() {
        let mut a = item("1", "Nacht", "local", 0, false, 1.0);
        a.src = "D:\\Wald.mp4".into();
        assert!(matches(&a, "nacht", None));
        assert!(matches(&a, "WALD", None));
        assert!(!matches(&a, "tag", None));
        // reine Leerzeichen suchen nichts
        assert!(matches(&a, "   ", None));
    }

    #[test]
    fn filters_and_sorting_follow_230() {
        let items = vec![
            item("1", "b", "local", 5, true, 1.0),
            item("2", "A", "web", 9, false, 3.0),
            item("3", "c", "local", 1, true, 2.0),
        ];
        let new = visible(&items, "", None, "new");
        assert_eq!(new.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["2", "3", "1"]);
        let az = visible(&items, "", None, "az");
        assert_eq!(az[0].title, "A");
        let plays = visible(&items, "", None, "plays");
        assert_eq!(plays[0].id, "2");
        let fav = visible(&items, "", None, "fav");
        assert_eq!(fav.iter().filter(|i| i.fav).count(), 2);
        assert_eq!(visible(&items, "", kind_filter("Lokal"), "new").len(), 2);
        assert_eq!(visible(&items, "", kind_filter("★ Favoriten"), "new").len(), 2);
    }

    #[test]
    fn counters_use_230_texts() {
        assert_eq!(counter_text(0, 0, false), "");
        assert_eq!(counter_text(4, 4, false), "4 Wallpaper");
        assert_eq!(counter_text(4, 2, true), "2 von 4");
    }

    #[test]
    fn links_get_https_and_are_rejected_when_duplicate() {
        assert_eq!(normalize_link("  ", &[]).unwrap_err(), LinkError::Empty);
        assert_eq!(
            normalize_link("das ist kein link", &[]).unwrap_err(),
            LinkError::NotALink
        );
        let (link, kind) = normalize_link("youtu.be/abc", &[]).unwrap();
        assert_eq!(link, "https://youtu.be/abc");
        assert_eq!(kind, "youtube");
        let (link, kind) = normalize_link("https://example.com/v.mp4", &[]).unwrap();
        assert_eq!(kind, "web");
        let mut used = item("1", "x", "web", 0, false, 0.0);
        used.src = link.clone();
        assert_eq!(
            normalize_link(&link.to_uppercase(), &[used]).unwrap_err(),
            LinkError::Duplicate
        );
    }

    #[test]
    fn title_is_trimmed_and_limited() {
        assert_eq!(clean_title("  Neuer   Titel ").unwrap(), "Neuer Titel");
        assert_eq!(clean_title("").unwrap_err(), TitleError::Empty);
        let long = "x".repeat(200);
        assert_eq!(clean_title(&long).unwrap().chars().count(), 120);
    }

    #[test]
    fn import_skips_duplicates_and_resets_counters() {
        let existing = vec![item("1", "x", "local", 3, false, 0.0)];
        let value = json!({"items":[
            {"id":"old","src":"x.mp4","title":"X","plays":8},
            {"src":"new.mp4","title":"Neu"},
        ]});
        let (added, count) = import_items(&value, &existing);
        assert_eq!(count, 1);
        assert_eq!(added[0].title, "Neu");
        assert_eq!(added[0].plays, 0);
        assert_ne!(added[0].id, "old");
    }

    #[test]
    fn duplicates_are_removed_by_kind_and_source() {
        let mut items = vec![
            item("1", "a", "web", 0, false, 0.0),
            item("2", "b", "local", 0, false, 0.0),
        ];
        items[1].src = "A.mp4".into();
        items[0].src = "a.mp4".into();
        assert_eq!(remove_duplicates(&mut items), 0);
        let mut dup = vec![item("1", "a", "web", 0, false, 0.0), item("2", "a", "web", 0, false, 0.0)];
        dup[1].src = dup[0].src.to_uppercase();
        assert_eq!(remove_duplicates(&mut dup), 1);
    }

    #[test]
    fn playlist_wraps_and_random_avoids_recent() {
        let items = vec![item("1", "a", "local", 0, false, 0.0), item("2", "b", "local", 0, false, 0.0)];
        assert_eq!(next_in_playlist(&items, Some("1")).unwrap().id, "2");
        assert_eq!(next_in_playlist(&items, Some("2")).unwrap().id, "1");
        assert_eq!(next_in_playlist(&items, None).unwrap().id, "1");
        assert!(next_in_playlist(&[], None).is_none());
        let picked = pick_random(&items, &["1".to_string()]).unwrap();
        assert_eq!(picked.id, "2");
        assert!(pick_random(&[], &[]).is_none());
    }
}
