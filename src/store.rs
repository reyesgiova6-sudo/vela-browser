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
    /// Envía DNT y Sec-GPC en las peticiones web.
    pub send_dnt: bool,
    /// Intenta convertir http:// en https:// al navegar (modo solo HTTPS).
    pub https_only: bool,
    /// Muestra accesos directos en la nueva pestaña.
    pub show_top_sites: bool,
    /// Muestra los contadores de bloqueo en la nueva pestaña.
    pub show_newtab_stats: bool,
    /// "editorial" | "minimal"
    pub newtab_style: String,
    /// Muestra la barra de favoritos bajo la barra de direcciones.
    pub show_bookmarks_bar: bool,
    /// Fondo de la nueva pestaña: "default" | "aurora" | "waves" | "particles" | "stars" | "grid" | "image"
    pub newtab_bg: String,
    /// Animar los fondos de la nueva pestaña.
    pub newtab_bg_animated: bool,
    /// Velo de oscurecido sobre el fondo (0-80 %).
    pub newtab_bg_dim: u8,
    /// Abrir las pestañas nuevas justo después de la actual.
    pub new_tab_after_current: bool,
    /// Alt+Tab cambia de pestaña dentro de Vela (experimental).
    pub alt_tab_tabs: bool,
    /// Animaciones y transiciones de la interfaz.
    pub animations: bool,
    /// Sugerencias del omnibox.
    pub suggest_tabs: bool,
    pub suggest_bookmarks: bool,
    pub suggest_history: bool,
    pub suggest_sites: bool,
    /// Carpeta de descargas personalizada; vacío = carpeta Descargas del sistema.
    pub download_dir: String,
    /// Buscar actualizaciones en GitHub al iniciar.
    pub auto_check_updates: bool,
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
            send_dnt: true,
            https_only: false,
            show_top_sites: true,
            show_newtab_stats: true,
            newtab_style: "editorial".into(),
            show_bookmarks_bar: true,
            newtab_bg: "default".into(),
            newtab_bg_animated: true,
            newtab_bg_dim: 25,
            new_tab_after_current: false,
            alt_tab_tabs: false,
            animations: true,
            suggest_tabs: true,
            suggest_bookmarks: true,
            suggest_history: true,
            suggest_sites: true,
            download_dir: String::new(),
            auto_check_updates: true,
            shield_exceptions: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    /// "amber" | "mint" | "sky" | "rose" | "violet" | "lime" | "ocean" | "slate"
    pub color: String,
    pub emoji: String,
    pub created_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfileRegistry {
    pub active: String,
    pub profiles: Vec<Profile>,
}

impl Default for ProfileRegistry {
    fn default() -> Self {
        Self {
            active: "default".into(),
            profiles: vec![default_profile()],
        }
    }
}

pub fn default_profile() -> Profile {
    Profile {
        id: "default".into(),
        name: "Principal".into(),
        color: "amber".into(),
        emoji: "✦".into(),
        created_at: now_secs(),
    }
}

pub const PROFILE_COLORS: &[&str] = &["amber", "mint", "sky", "rose", "violet", "lime", "ocean", "slate"];
pub const PROFILE_EMOJIS: &[&str] = &["✦", "🚀", "🌙", "🌿", "🎧", "📚", "💼", "🎮", "✈️", "☕", "🔭", "🎨"];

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
    pub global_root: PathBuf,
    pub profile_id: String,
    pub persistent: bool,
}

/// Directorio raíz de datos de Vela (contiene `profiles.json` y `profiles/`).
pub fn global_data_root() -> PathBuf {
    std::env::var("VELA_DATA_DIR")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            dirs::data_local_dir()
                .unwrap_or_else(|| std::env::temp_dir())
                .join("Vela")
        })
}

fn write_json_file<T: Serialize>(path: &Path, value: &T) -> bool {
    let tmp = path.with_extension("json.tmp");
    let Ok(text) = serde_json::to_string(value) else {
        return false;
    };
    if fs::write(&tmp, text).is_err() {
        return false;
    }
    let _ = fs::remove_file(path);
    fs::rename(&tmp, path).is_ok()
}

/// Carga el registro de perfiles; si no existe, crea el perfil predeterminado
/// y migra los datos de la versión 0.1 (que vivían en la raíz) a `profiles/default`.
pub fn ensure_registry_at(base: &Path) -> ProfileRegistry {
    let _ = fs::create_dir_all(base);
    let path = base.join("profiles.json");
    if let Ok(text) = fs::read_to_string(&path) {
        if let Ok(mut reg) = serde_json::from_str::<ProfileRegistry>(&text) {
            if reg.profiles.is_empty() {
                reg = ProfileRegistry::default();
            }
            if !reg.profiles.iter().any(|p| p.id == reg.active) {
                reg.active = reg.profiles[0].id.clone();
            }
            return reg;
        }
    }

    let reg = ProfileRegistry::default();
    let default_dir = base.join("profiles").join("default");
    let _ = fs::create_dir_all(&default_dir);

    // Migración desde 0.1: mover archivos y WebView2 de la raíz al perfil Principal.
    for name in [
        "settings.json",
        "bookmarks.json",
        "history.json",
        "downloads.json",
        "stats.json",
        "session.json",
    ] {
        let src = base.join(name);
        let dst = default_dir.join(name);
        if src.exists() && !dst.exists() {
            if fs::rename(&src, &dst).is_err() {
                let _ = fs::copy(&src, &dst);
                let _ = fs::remove_file(&src);
            }
        }
    }
    let old_wv = base.join("WebView2");
    let new_wv = default_dir.join("WebView2");
    if old_wv.exists() && !new_wv.exists() {
        if fs::rename(&old_wv, &new_wv).is_err() {
            copy_dir_best_effort(&old_wv, &new_wv);
            let _ = fs::remove_dir_all(&old_wv);
        }
    }

    let _ = write_json_file(&path, &reg);
    reg
}

fn copy_dir_best_effort(src: &Path, dst: &Path) {
    let _ = fs::create_dir_all(dst);
    let Ok(entries) = fs::read_dir(src) else {
        return;
    };
    for entry in entries.flatten() {
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_dir_best_effort(&from, &to);
        } else {
            let _ = fs::copy(&from, &to);
        }
    }
}

pub fn load_registry_at(base: &Path) -> ProfileRegistry {
    ensure_registry_at(base)
}

pub fn save_registry_at(base: &Path, reg: &ProfileRegistry) -> bool {
    let _ = fs::create_dir_all(base);
    write_json_file(&base.join("profiles.json"), reg)
}

pub fn profile_slug(base: &Path, name: &str) -> String {
    let mut slug = String::new();
    for ch in name.trim().to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
        } else if (ch.is_whitespace() || ch == '-' || ch == '_') && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_matches('-').to_string();
    let base_slug = if slug.is_empty() { "perfil".to_string() } else { slug.chars().take(24).collect() };
    let mut candidate = base_slug.clone();
    let mut i = 2;
    while base.join("profiles").join(&candidate).exists() {
        candidate = format!("{base_slug}-{i}");
        i += 1;
    }
    candidate
}

pub fn resolve_download_dir(settings: &Settings) -> PathBuf {
    let custom = settings.download_dir.trim();
    if custom.is_empty() {
        downloads_dir()
    } else {
        PathBuf::from(custom)
    }
}

impl Storage {
    pub fn open(private: bool, requested_profile: Option<&str>) -> Self {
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
            return Self {
                root: root.clone(),
                global_root: root,
                profile_id: "private".into(),
                persistent: false,
            };
        }

        // Permite aislar todos los perfiles en desarrollo, pruebas o uso portable.
        let base = global_data_root();
        let _ = fs::create_dir_all(&base);
        let mut registry = ensure_registry_at(&base);
        let chosen = requested_profile
            .map(|s| s.trim().to_string())
            .filter(|id| !id.is_empty() && registry.profiles.iter().any(|p| p.id == *id))
            .unwrap_or_else(|| {
                if registry.profiles.iter().any(|p| p.id == registry.active) {
                    registry.active.clone()
                } else {
                    registry.profiles[0].id.clone()
                }
            });
        if registry.active != chosen {
            registry.active = chosen.clone();
            let _ = save_registry_at(&base, &registry);
        }
        let root = base.join("profiles").join(&chosen);
        let _ = fs::create_dir_all(&root);
        Self {
            root,
            global_root: base,
            profile_id: chosen,
            persistent: true,
        }
    }

    pub fn profile_dir(&self) -> PathBuf {
        let p = self.root.join("WebView2");
        let _ = fs::create_dir_all(&p);
        p
    }

    /// Carpeta raíz del perfil (settings.json, bookmarks.json, fondo propio…).
    pub fn root_dir(&self) -> PathBuf {
        self.root.clone()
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
