//! Importación local de favoritos e historial desde otros navegadores.
//!
//! - Chromium (Chrome, Edge, Brave, Chromium, Vivaldi, Opera): `Bookmarks` JSON y `History` SQLite.
//! - Firefox: `places.sqlite` (marcadores e historial).
//! - Archivo HTML de favoritos (formato Netscape, exportado por cualquier navegador).
//!
//! Todo se lee en copias temporales: los navegadores de origen no se modifican.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::Connection;
use serde::Serialize;

use crate::store::now_secs;
use crate::urls::clean_url;

#[derive(Clone, Debug, Serialize)]
pub struct ImportSource {
    pub id: String,
    pub browser: String,
    pub browser_name: String,
    pub profile: String,
    pub bookmarks: usize,
    pub history: usize,
}

#[derive(Clone, Debug, Serialize, Default)]
pub struct ImportDone {
    pub id: String,
    pub bookmarks_added: usize,
    pub history_added: usize,
    pub skipped: usize,
    pub message: String,
}

#[derive(Clone, Debug)]
pub struct BookmarkSeed {
    pub title: String,
    pub url: String,
}

#[derive(Clone, Debug)]
pub struct HistorySeed {
    pub title: String,
    pub url: String,
    pub visited_at: i64,
    pub visit_count: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Payload {
    pub bookmarks: Vec<BookmarkSeed>,
    pub history: Vec<HistorySeed>,
}

enum SourceKind {
    Chromium { profile_dir: PathBuf },
    Firefox { profile_dir: PathBuf },
}

fn local_app_data() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
}

fn roaming_app_data() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(PathBuf::from)
}

fn chromium_browsers() -> Vec<(&'static str, &'static str, PathBuf)> {
    // Raíz de pruebas: permite probar la importación con datos simulados sin tocar
    // los perfiles reales del equipo.
    if let Some(root) = std::env::var_os("VELA_IMPORT_TEST_ROOT") {
        let root = PathBuf::from(root);
        return vec![
            ("chrome", "Google Chrome", root.join("chrome").join("User Data")),
            ("edge", "Microsoft Edge", root.join("edge").join("User Data")),
        ];
    }
    let mut out = Vec::new();
    if let Some(local) = local_app_data() {
        out.push(("chrome", "Google Chrome", local.join("Google").join("Chrome").join("User Data")));
        out.push(("edge", "Microsoft Edge", local.join("Microsoft").join("Edge").join("User Data")));
        out.push(("brave", "Brave", local.join("BraveSoftware").join("Brave-Browser").join("User Data")));
        out.push(("chromium", "Chromium", local.join("Chromium").join("User Data")));
        out.push(("vivaldi", "Vivaldi", local.join("Vivaldi").join("User Data")));
    }
    if let Some(roaming) = roaming_app_data() {
        out.push(("opera", "Opera", roaming.join("Opera Software").join("Opera Stable")));
    }
    out
}

fn firefox_profile_dirs() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(test_root) = std::env::var_os("VELA_IMPORT_TEST_ROOT") {
        roots.push(PathBuf::from(test_root).join("firefox").join("Profiles"));
    } else if let Some(roaming) = roaming_app_data() {
        roots.push(roaming.join("Mozilla").join("Firefox").join("Profiles"));
    }
    let mut out = Vec::new();
    for root in roots {
        let Ok(entries) = fs::read_dir(&root) else { continue };
        let mut dirs: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir() && p.join("places.sqlite").exists())
            .collect();
        dirs.sort();
        out.extend(dirs);
    }
    out
}

fn chromium_profile_dirs(user_data: &Path) -> Vec<PathBuf> {
    if !user_data.is_dir() {
        return Vec::new();
    }
    // Opera usa directamente la carpeta del perfil (sin subcarpeta Default).
    if user_data.join("Bookmarks").exists() || user_data.join("History").exists() {
        return vec![user_data.to_path_buf()];
    }
    let mut defaults = Vec::new();
    let mut others = Vec::new();
    let Ok(entries) = fs::read_dir(user_data) else {
        return Vec::new();
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let has_data = path.join("Bookmarks").exists() || path.join("History").exists();
        if !has_data {
            continue;
        }
        if name == "Default" {
            defaults.push(path);
        } else if name.starts_with("Profile ") {
            others.push(path);
        }
    }
    others.sort_by_key(|p| {
        p.file_name()
            .and_then(|s| s.to_str())
            .and_then(|s| s.trim_start_matches("Profile ").parse::<u32>().ok())
            .unwrap_or(u32::MAX)
    });
    defaults.extend(others);
    defaults
}

fn profile_display_names(user_data: &Path) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Ok(text) = fs::read_to_string(user_data.join("Local State")) else {
        return map;
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        return map;
    };
    if let Some(cache) = value.pointer("/profile/info_cache").and_then(|v| v.as_object()) {
        for (key, info) in cache {
            if let Some(name) = info.get("name").and_then(|v| v.as_str()) {
                if !name.trim().is_empty() {
                    map.insert(key.clone(), name.trim().to_string());
                }
            }
        }
    }
    map
}

fn chromium_profile_name(user_data: &Path, profile_dir: &Path) -> String {
    let key = profile_dir
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("Default");
    if let Some(name) = profile_display_names(user_data).get(key) {
        return name.clone();
    }
    match key {
        "Default" => "Principal".into(),
        "Opera Stable" => "Principal".into(),
        other if other.starts_with("Profile ") => format!("Perfil {}", &other[8..]),
        other => other.to_string(),
    }
}

fn profile_key(profile_dir: &Path) -> String {
    profile_dir
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("Default")
        .to_string()
}

fn locate_source(id: &str) -> Option<SourceKind> {
    let (browser, key) = id.split_once("::")?;
    if key.is_empty() || key.contains(['/', '\\', ':']) {
        return None;
    }
    if browser == "firefox" {
        let dir = firefox_profile_dirs()
            .into_iter()
            .find(|p| profile_key(p) == key)?;
        return Some(SourceKind::Firefox { profile_dir: dir });
    }
    for (bid, _, user_data) in chromium_browsers() {
        if bid != browser {
            continue;
        }
        if let Some(dir) = chromium_profile_dirs(&user_data)
            .into_iter()
            .find(|p| profile_key(p) == key)
        {
            return Some(SourceKind::Chromium { profile_dir: dir });
        }
    }
    None
}

// ---------------------------------------------------------------------------
// SQLite
// ---------------------------------------------------------------------------

fn copy_sqlite_and_read<T>(src: &Path, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Option<T> {
    if !src.exists() {
        return None;
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("vela-import-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&dir).ok()?;
    let db = dir.join("import.sqlite");
    let result = (|| {
        fs::copy(src, &db).ok()?;
        for suffix in ["-wal", "-shm"] {
            let sidecar = PathBuf::from(format!("{}{}", src.display(), suffix));
            if sidecar.exists() {
                let _ = fs::copy(&sidecar, dir.join(format!("import.sqlite{suffix}")));
            }
        }
        let conn = Connection::open(&db).ok()?;
        let _ = conn.busy_timeout(std::time::Duration::from_millis(400));
        f(&conn).ok()
    })();
    let _ = fs::remove_dir_all(&dir);
    result
}

fn chromium_history_count(path: &Path) -> usize {
    if !path.exists() {
        return 0;
    }
    copy_sqlite_and_read(path, |conn| {
        conn.query_row(
            "SELECT COUNT(*) FROM urls WHERE url LIKE 'http://%' OR url LIKE 'https://%'",
            [],
            |row| row.get::<_, i64>(0),
        )
        .map(|n| n.max(0) as usize)
    })
    .unwrap_or(0)
}

fn firefox_history_count(path: &Path) -> usize {
    if !path.exists() {
        return 0;
    }
    copy_sqlite_and_read(path, |conn| {
        conn.query_row(
            "SELECT COUNT(*) FROM moz_places WHERE last_visit_date IS NOT NULL AND (url LIKE 'http://%' OR url LIKE 'https://%')",
            [],
            |row| row.get::<_, i64>(0),
        )
        .map(|n| n.max(0) as usize)
    })
    .unwrap_or(0)
}

fn chromium_history(path: &Path) -> Vec<HistorySeed> {
    let Some(rows) = copy_sqlite_and_read(path, |conn| {
        let mut stmt = conn.prepare(
            "SELECT COALESCE(title, ''), url, COALESCE(last_visit_time, 0), COALESCE(visit_count, 1) \
             FROM urls WHERE url LIKE 'http://%' OR url LIKE 'https://%' \
             ORDER BY last_visit_time DESC LIMIT 3000",
        )?;
        let mapped = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in mapped.flatten() {
            out.push(row);
        }
        Ok(out)
    }) else {
        return Vec::new();
    };
    let now = now_secs();
    rows.into_iter()
        .filter_map(|(title, url, chrome_us, visits)| {
            let url = clean_url(&url);
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                return None;
            }
            // Chrome/Edge: microsegundos desde 1601-01-01.
            let secs = chrome_us / 1_000_000 - 11_644_473_600;
            let visited_at = if secs > 0 && secs < now + 86_400 { secs } else { now };
            Some(HistorySeed {
                title: if title.trim().is_empty() { crate::urls::title_from_url(&url) } else { title.trim().to_string() },
                url,
                visited_at,
                visit_count: visits.clamp(1, 100_000) as u32,
            })
        })
        .collect()
}

fn firefox_history(path: &Path) -> Vec<HistorySeed> {
    let Some(rows) = copy_sqlite_and_read(path, |conn| {
        let mut stmt = conn.prepare(
            "SELECT COALESCE(title, ''), url, COALESCE(last_visit_date, 0), COALESCE(visit_count, 1) \
             FROM moz_places WHERE last_visit_date IS NOT NULL AND (url LIKE 'http://%' OR url LIKE 'https://%') \
             ORDER BY last_visit_date DESC LIMIT 3000",
        )?;
        let mapped = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in mapped.flatten() {
            out.push(row);
        }
        Ok(out)
    }) else {
        return Vec::new();
    };
    let now = now_secs();
    rows.into_iter()
        .filter_map(|(title, url, ff_us, visits)| {
            let url = clean_url(&url);
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                return None;
            }
            // Firefox: microsegundos desde 1970-01-01.
            let secs = ff_us / 1_000_000;
            let visited_at = if secs > 0 && secs < now + 86_400 { secs } else { now };
            Some(HistorySeed {
                title: if title.trim().is_empty() { crate::urls::title_from_url(&url) } else { title.trim().to_string() },
                url,
                visited_at,
                visit_count: visits.clamp(1, 100_000) as u32,
            })
        })
        .collect()
}

fn firefox_bookmarks(path: &Path) -> Vec<BookmarkSeed> {
    let Some(rows) = copy_sqlite_and_read(path, |conn| {
        let mut stmt = conn.prepare(
            "SELECT COALESCE(b.title, ''), p.url FROM moz_bookmarks b \
             JOIN moz_places p ON p.id = b.fk \
             WHERE b.type = 1 AND (p.url LIKE 'http://%' OR p.url LIKE 'https://%')",
        )?;
        let mapped = stmt.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))?;
        let mut out = Vec::new();
        for row in mapped.flatten() {
            out.push(row);
        }
        Ok(out)
    }) else {
        return Vec::new();
    };
    rows.into_iter()
        .filter_map(|(title, url)| {
            let url = clean_url(&url);
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                return None;
            }
            let title = if title.trim().is_empty() { crate::urls::title_from_url(&url) } else { title.trim().to_string() };
            Some(BookmarkSeed { title, url })
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Favoritos de Chromium (Bookmarks JSON) y HTML exportado
// ---------------------------------------------------------------------------

fn collect_bookmark_folder(node: &serde_json::Value, out: &mut Vec<BookmarkSeed>) {
    match node.get("type").and_then(|v| v.as_str()) {
        Some("url") => {
            if let Some(url) = node.get("url").and_then(|v| v.as_str()) {
                let url = clean_url(url);
                if url.starts_with("http://") || url.starts_with("https://") {
                    let title = node.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
                    let title = if title.is_empty() { crate::urls::title_from_url(&url) } else { title.to_string() };
                    out.push(BookmarkSeed { title, url });
                }
            }
        }
        Some("folder") => {
            if let Some(children) = node.get("children").and_then(|v| v.as_array()) {
                for child in children {
                    collect_bookmark_folder(child, out);
                }
            }
        }
        _ => {
            if let Some(children) = node.get("children").and_then(|v| v.as_array()) {
                for child in children {
                    collect_bookmark_folder(child, out);
                }
            }
        }
    }
}

pub fn chromium_bookmarks(path: &Path) -> Vec<BookmarkSeed> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(roots) = value.get("roots").and_then(|v| v.as_object()) {
        for root in roots.values() {
            collect_bookmark_folder(root, &mut out);
        }
    }
    out
}

fn decode_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'&' {
            if let Some(semi_rel) = input[i..].find(';') {
                if semi_rel <= 10 {
                    let entity = &input[i + 1..i + semi_rel];
                    let replacement = match entity.to_ascii_lowercase().as_str() {
                        "amp" => Some('&'),
                        "lt" => Some('<'),
                        "gt" => Some('>'),
                        "quot" => Some('"'),
                        "apos" | "#39" => Some('\''),
                        "nbsp" => Some(' '),
                        other if other.starts_with("#x") => u32::from_str_radix(&other[2..], 16).ok().and_then(char::from_u32),
                        other if other.starts_with('#') => other[1..].parse::<u32>().ok().and_then(char::from_u32),
                        _ => None,
                    };
                    if let Some(ch) = replacement {
                        out.push(ch);
                        i += semi_rel + 1;
                        continue;
                    }
                }
            }
        }
        let ch = input[i..].chars().next().unwrap_or('\u{fffd}');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn strip_tags(input: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    decode_entities(&out).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Extrae favoritos de un archivo HTML en formato Netscape (Chrome, Edge, Firefox, Safari…).
pub fn parse_bookmarks_html(content: &str) -> Vec<BookmarkSeed> {
    let lower = content.to_ascii_lowercase();
    let bytes = content.as_bytes();
    let mut out = Vec::new();
    let mut pos = 0usize;
    while let Some(rel) = lower[pos..].find("<a ") {
        let start = pos + rel;
        let Some(tag_end_rel) = lower[start..].find('>') else { break };
        let tag_end = start + tag_end_rel;
        let Some(close_rel) = lower[tag_end..].find("</a>") else { break };
        let close = tag_end + close_rel;
        let tag = &content[start..tag_end];
        let tag_lower = &lower[start..tag_end];
        let href = if let Some(hpos) = tag_lower.find("href") {
            let after = &tag[hpos + 4..];
            let after_trim = after.trim_start();
            if let Some(rest) = after_trim.strip_prefix('=') {
                let rest = rest.trim_start();
                let quote = rest.chars().next().unwrap_or('"');
                if quote == '"' || quote == '\'' {
                    rest[1..].split(quote).next().unwrap_or("").to_string()
                } else {
                    rest.split(|c: char| c.is_whitespace() || c == '>').next().unwrap_or("").to_string()
                }
            } else {
                String::new()
            }
        } else {
            String::new()
        };
        let href = decode_entities(href.trim());
        if href.starts_with("http://") || href.starts_with("https://") {
            let url = clean_url(&href);
            let title_raw = &content[tag_end + 1..close];
            let title = strip_tags(title_raw);
            let title = if title.is_empty() { crate::urls::title_from_url(&url) } else { title };
            out.push(BookmarkSeed { title, url });
        }
        pos = close + 4;
        if pos >= bytes.len() {
            break;
        }
    }
    out
}

// ---------------------------------------------------------------------------
// API pública
// ---------------------------------------------------------------------------

fn count_chromium_bookmarks(path: &Path) -> usize {
    chromium_bookmarks(path).len()
}

pub fn detect_sources() -> Vec<ImportSource> {
    let mut out = Vec::new();
    for (bid, bname, user_data) in chromium_browsers() {
        for profile_dir in chromium_profile_dirs(&user_data) {
            let key = profile_key(&profile_dir);
            let bookmarks_path = profile_dir.join("Bookmarks");
            let history_path = profile_dir.join("History");
            let bookmarks = count_chromium_bookmarks(&bookmarks_path);
            let history = chromium_history_count(&history_path);
            if bookmarks == 0 && history == 0 {
                continue;
            }
            out.push(ImportSource {
                id: format!("{bid}::{key}"),
                browser: bid.to_string(),
                browser_name: bname.to_string(),
                profile: chromium_profile_name(&user_data, &profile_dir),
                bookmarks,
                history,
            });
        }
    }
    for dir in firefox_profile_dirs() {
        let key = profile_key(&dir);
        let places = dir.join("places.sqlite");
        let bookmarks = firefox_bookmarks(&places).len();
        let history = firefox_history_count(&places);
        if bookmarks == 0 && history == 0 {
            continue;
        }
        out.push(ImportSource {
            id: format!("firefox::{key}"),
            browser: "firefox".to_string(),
            browser_name: "Mozilla Firefox".to_string(),
            profile: if key.ends_with(".default-release") {
                "Principal".into()
            } else {
                key.clone()
            },
            bookmarks,
            history,
        });
    }
    out
}

pub fn load_payload(id: &str) -> Result<Payload, String> {
    match locate_source(id).ok_or_else(|| "No se encontró el navegador o perfil de origen.".to_string())? {
        SourceKind::Chromium { profile_dir } => {
            let bookmarks = chromium_bookmarks(&profile_dir.join("Bookmarks"));
            let history = chromium_history(&profile_dir.join("History"));
            Ok(Payload { bookmarks, history })
        }
        SourceKind::Firefox { profile_dir } => {
            let places = profile_dir.join("places.sqlite");
            let bookmarks = firefox_bookmarks(&places);
            let history = firefox_history(&places);
            Ok(Payload { bookmarks, history })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsea_favoritos_html() {
        let html = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
<DL><p>
  <DT><A HREF="https://example.com/a?b=1&amp;utm_source=x" ADD_DATE="1">Ejemplo &amp; m&#225;s</A>
  <DT><A HREF="javascript:alert(1)">No</A>
  <DT><A HREF='https://rust-lang.org/'>Rust <b>Lang</b></A>
</DL>"#;
        let items = parse_bookmarks_html(html);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].url, "https://example.com/a?b=1");
        assert_eq!(items[0].title, "Ejemplo & más");
        assert_eq!(items[1].url, "https://rust-lang.org/");
        assert_eq!(items[1].title, "Rust Lang");
    }

    #[test]
    fn lee_bookmarks_json_de_chromium() {
        let json = r#"{"roots":{"bookmark_bar":{"type":"folder","children":[
            {"type":"url","name":"Ejemplo","url":"https://example.com/"},
            {"type":"folder","name":"Sub","children":[{"type":"url","name":"Rust","url":"https://rust-lang.org/"}]}
        ]}}}"#;
        let dir = std::env::temp_dir().join(format!("vela-test-bm-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("Bookmarks");
        fs::write(&path, json).unwrap();
        let items = chromium_bookmarks(&path);
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(items.len(), 2);
        assert!(items.iter().any(|b| b.url == "https://rust-lang.org/"));
    }
}
