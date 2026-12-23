use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{Local, TimeZone};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

static ID_COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn today_key() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

pub fn new_id(prefix: &str) -> String {
    let n = ID_COUNTER.fetch_add(1, Ordering::Relaxed);
    let micros = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_micros() as u64)
        .unwrap_or(0);
    format!("{prefix}{micros:x}{n:x}")
}

pub fn local_time_label(ts: i64) -> String {
    Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|d| d.format("%H:%M").to_string())
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Modelos persistidos
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// "dark" | "light" | "system"
    pub theme: String,
    /// "amber" | "mint" | "sky" | "rose" | "violet"
    pub accent: String,
    /// id de motor de búsqueda (ver urls::ENGINES)
    pub search_engine: String,
    pub shield_enabled: bool,
    pub strict_tracking: bool,
    pub restore_session: bool,
    /// Dominios donde el usuario desactivó el escudo.
    pub shield_exceptions: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            accent: "amber".into(),
            search_engine: "ddg".into(),
            shield_enabled: true,
            strict_tracking: true,
            restore_session: true,
            shield_exceptions: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bookmark {
    pub id: String,
    pub title: String,
    pub url: String,
    pub added_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: String,
    pub title: String,
    pub url: String,
    pub favicon: Option<String>,
    pub visited_at: i64,
    pub visit_count: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DownloadItem {
    pub id: String,
    pub url: String,
    pub filename: String,
    pub path: String,
    /// "downloading" | "done" | "failed"
    pub state: String,
    pub started_at: i64,
    pub finished_at: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Stats {
    pub total_blocked: u64,
    pub daily: BTreeMap<String, u32>,
}

impl Default for Stats {
    fn default() -> Self {
        Self {
            total_blocked: 0,
            daily: BTreeMap::new(),
        }
    }
}

impl Stats {
    pub fn today(&self) -> u32 {
        self.daily.get(&today_key()).copied().unwrap_or(0)
    }

    pub fn add_blocked(&mut self, n: u32) {
        if n == 0 {
            return;
        }
        self.total_blocked = self.total_blocked.saturating_add(n as u64);
        *self.daily.entry(today_key()).or_insert(0) += n;
        // Conserva como máximo 120 días de historial de conteo.
        while self.daily.len() > 120 {
            if let Some(first) = self.daily.keys().next().cloned() {
                self.daily.remove(&first);
            } else {
                break;
            }
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Session {
    pub tabs: Vec<String>,
    pub active: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TopSite {
    pub url: String,
    pub title: String,
    pub favicon: Option<String>,
    pub host: String,
    pub visits: u32,
    pub score: f64,
}

// ---------------------------------------------------------------------------
// Almacenamiento local
// ---------------------------------------------------------------------------

pub struct Storage {
    pub root: PathBuf,
    pub persistent: bool,
}

impl Storage {
    pub fn open(private: bool) -> Self {
        if private {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let root = std::env::temp_dir().join(format!(
                "VelaPrivate-{}-{}",
                std::process::id(),
                nanos
            ));
            let _ = fs::create_dir_all(&root);
            Self {
                root,
                persistent: false,
            }
        } else {
            // Permite aislar el perfil en desarrollo, pruebas o uso portable.
            let base = std::env::var("VELA_DATA_DIR")
                .ok()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| {
                    dirs::data_local_dir()
                        .unwrap_or_else(|| std::env::temp_dir())
                        .join("Vela")
                });
            let _ = fs::create_dir_all(&base);
            Self {
                root: base,
                persistent: true,
            }
        }
    }

    pub fn profile_dir(&self) -> PathBuf {
        let p = self.root.join("WebView2");
        let _ = fs::create_dir_all(&p);
        p
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    fn load<T: DeserializeOwned + Default>(&self, name: &str) -> T {
        if !self.persistent {
            return T::default();
        }
        let path = self.path(name);
        match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(_) => T::default(),
        }
    }

    fn save<T: Serialize>(&self, name: &str, value: &T) -> bool {
        if !self.persistent {
            return true;
        }
        let path = self.path(name);
        let tmp = self.path(&format!("{name}.tmp"));
        let Ok(text) = serde_json::to_string(value) else {
            return false;
        };
        if fs::write(&tmp, text).is_err() {
            return false;
        }
        let _ = fs::remove_file(&path);
        fs::rename(&tmp, &path).is_ok()
    }

    pub fn load_settings(&self) -> Settings {
        let s: Settings = self.load("settings.json");
        s
    }
    pub fn save_settings(&self, s: &Settings) {
        let _ = self.save("settings.json", s);
    }

    pub fn load_bookmarks(&self) -> Vec<Bookmark> {
        self.load("bookmarks.json")
    }
    pub fn save_bookmarks(&self, b: &[Bookmark]) {
        let _ = self.save("bookmarks.json", &b);
    }

    pub fn load_history(&self) -> Vec<HistoryEntry> {
        self.load("history.json")
    }
    pub fn save_history(&self, h: &[HistoryEntry]) {
        let _ = self.save("history.json", &h);
    }

    pub fn load_downloads(&self) -> Vec<DownloadItem> {
        self.load("downloads.json")
    }
    pub fn save_downloads(&self, d: &[DownloadItem]) {
        let _ = self.save("downloads.json", &d);
    }

    pub fn load_stats(&self) -> Stats {
        self.load("stats.json")
    }
    pub fn save_stats(&self, s: &Stats) {
        let _ = self.save("stats.json", &s);
    }

    pub fn load_session(&self) -> Session {
        self.load("session.json")
    }
    pub fn save_session(&self, s: &Session) {
        let _ = self.save("session.json", &s);
    }

    pub fn cleanup(&self) {
        if !self.persistent {
            let _ = fs::remove_dir_all(&self.root);
        }
    }
}

/// Directorio de descargas del usuario (con subcarpeta Vela).
pub fn downloads_dir() -> PathBuf {
    let base = dirs::download_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
        .unwrap_or_else(|| std::env::temp_dir());
    base
}

pub fn sanitize_filename(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        let bad = matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || ch.is_control();
        out.push(if bad { '_' } else { ch });
    }
    let trimmed = out.trim().trim_matches('.').trim();
    let mut result: String = trimmed.chars().take(120).collect();
    if result.is_empty() {
        result = "descarga".into();
    }
    // Nombres reservados de Windows.
    let stem = result.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "COM1" | "COM2" | "COM3" | "COM4" | "COM5" | "COM6"
            | "COM7" | "COM8" | "COM9" | "LPT1" | "LPT2" | "LPT3" | "LPT4" | "LPT5" | "LPT6"
            | "LPT7" | "LPT8" | "LPT9"
    );
    if reserved {
        result = format!("archivo_{result}");
    }
    result
}

/// Devuelve una ruta libre dentro de `dir` para `filename`, añadiendo (1), (2)…
pub fn unique_path(dir: &Path, filename: &str) -> PathBuf {
    let safe = sanitize_filename(filename);
    let candidate = dir.join(&safe);
    if !candidate.exists() {
        return candidate;
    }
    let path = Path::new(&safe);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("descarga");
    let ext = path.extension().and_then(|s| s.to_str());
    for i in 1..10_000 {
        let name = match ext {
            Some(ext) if !ext.is_empty() => format!("{stem} ({i}).{ext}"),
            _ => format!("{stem} ({i})"),
        };
        let p = dir.join(name);
        if !p.exists() {
            return p;
        }
    }
    dir.join(format!("{stem}-{}", now_secs()))
}

// ---------------------------------------------------------------------------
// Historial, favoritos y sitios frecuentes
// ---------------------------------------------------------------------------

pub fn add_history(history: &mut Vec<HistoryEntry>, url: &str, title: &str, favicon: Option<String>) {
    if history.len() >= 2500 {
        history.truncate(2400);
    }
    let now = now_secs();
    if let Some(pos) = history.iter().position(|h| h.url == url) {
        let mut entry = history.remove(pos);
        entry.visited_at = now;
        entry.visit_count = entry.visit_count.saturating_add(1);
        if !title.trim().is_empty() {
            entry.title = title.trim().to_string();
        }
        if favicon.is_some() {
            entry.favicon = favicon;
        }
        history.insert(0, entry);
        return;
    }
    history.insert(
        0,
        HistoryEntry {
            id: new_id("h"),
            title: if title.trim().is_empty() {
                url.to_string()
            } else {
                title.trim().to_string()
            },
            url: url.to_string(),
            favicon,
            visited_at: now,
            visit_count: 1,
        },
    );
}

pub fn update_history_title(history: &mut [HistoryEntry], url: &str, title: &str) -> bool {
    let title = title.trim();
    if title.is_empty() {
        return false;
    }
    if let Some(entry) = history.iter_mut().find(|h| h.url == url) {
        if entry.title != title {
            entry.title = title.to_string();
            return true;
        }
    }
    false
}

pub fn update_history_favicon(history: &mut [HistoryEntry], url: &str, favicon: &str) -> bool {
    if favicon.is_empty() {
        return false;
    }
    if let Some(entry) = history.iter_mut().find(|h| h.url == url) {
        if entry.favicon.as_deref() != Some(favicon) {
            entry.favicon = Some(favicon.to_string());
            return true;
        }
    }
    false
}

pub fn top_sites(history: &[HistoryEntry], bookmarks: &[Bookmark], limit: usize) -> Vec<TopSite> {
    let now = now_secs() as f64;
    let mut sites: Vec<TopSite> = Vec::new();
    let mut seen_hosts: Vec<String> = Vec::new();

    // Favoritos primero: son intencionales.
    for b in bookmarks.iter().rev() {
        if sites.len() >= limit {
            break;
        }
        let host = crate::urls::host_of(&b.url);
        if host.is_empty() {
            continue;
        }
        sites.push(TopSite {
            url: b.url.clone(),
            title: b.title.clone(),
            favicon: history
                .iter()
                .find(|h| h.url == b.url)
                .and_then(|h| h.favicon.clone()),
            host: host.clone(),
            visits: 0,
            score: 1_000_000.0,
        });
        if !seen_hosts.contains(&host) {
            seen_hosts.push(host);
        }
    }

    let mut ranked: Vec<TopSite> = history
        .iter()
        .filter_map(|h| {
            let host = crate::urls::host_of(&h.url);
            if host.is_empty() {
                return None;
            }
            let age_days = ((now - h.visited_at as f64) / 86_400.0).max(0.0);
            let recency = 1.0 / (1.0 + age_days / 7.0);
            let score = (h.visit_count as f64) * 10.0 + recency * 25.0;
            Some(TopSite {
                url: h.url.clone(),
                title: h.title.clone(),
                favicon: h.favicon.clone(),
                host,
                visits: h.visit_count,
                score,
            })
        })
        .collect();
    ranked.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));

    for site in ranked {
        if sites.len() >= limit {
            break;
        }
        if seen_hosts.iter().any(|h| h == &site.host) {
            continue;
        }
        // Evita duplicar URLs de favoritos.
        if sites.iter().any(|s| s.url == site.url) {
            continue;
        }
        seen_hosts.push(site.host.clone());
        sites.push(site);
    }
    sites
}

/// URLs que se pueden restaurar desde la sesión anterior.
pub fn is_restorable_url(raw: &str) -> bool {
    let lower = raw.trim().to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("file://")
}

/// Formatea una fecha local legible para el README/CLI.
#[allow(dead_code)]
pub fn format_local(ts: i64, fmt: &str) -> String {
    Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|d| d.format(fmt).to_string())
        .unwrap_or_default()
}
