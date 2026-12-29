use std::collections::VecDeque;
use std::fs;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tao::dpi::{PhysicalPosition, PhysicalSize};
use tao::event_loop::EventLoopProxy;
use tao::window::{Fullscreen, Theme as TaoTheme, Window};
use wry::{
    NewWindowResponse, PageLoadEvent, PermissionKind, PermissionResponse, Rect, Theme as WryTheme,
    WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows,
};

use crate::import::{self, ImportDone, ImportSource};
use crate::privacy::{self, is_upgradable_http, GlobalPrivacy, TabPrivacy};
use crate::scripts;
use crate::store::{
    self, add_history, is_restorable_url, top_sites, update_history_favicon, update_history_title,
    Bookmark, DownloadItem, HistoryEntry, Profile, ProfileRegistry, Session, Settings, Stats,
    Storage,
};
use crate::urls::{
    self, clean_url, engine_by_id, extract_filename, host_of, is_site_exception, is_web_url,
    parse_omnibox, title_from_url, ENGINES,
};
use crate::updater::{
    self, DownloadResult, ReleaseCheck, ReleaseInfo, UpdateArtifact, UpdateState,
};

pub const HEADER_H: f64 = 86.0;
pub const BOOKMARKS_H: f64 = 34.0;
pub const FIND_H: f64 = 46.0;

#[derive(Debug, Clone)]
pub enum AppEvent {
    ChromeIpc(String),
    PanelIpc(String),
    ContentIpc(u64, String),
    PageLoad {
        tab_id: u64,
        started: bool,
        url: String,
    },
    TitleChanged {
        tab_id: u64,
        title: String,
    },
    NavigateRequested {
        tab_id: u64,
        url: String,
    },
    NewTab {
        url: String,
    },
    DownloadStarted {
        id: String,
        url: String,
        filename: String,
        path: String,
    },
    DownloadFinished {
        url: String,
        path: Option<String>,
        success: bool,
    },
    Blocked {
        tab_id: u64,
    },
    PermissionDenied {
        kind: String,
    },
    OpenExternal {
        url: String,
    },
    HttpsUpgrade {
        tab_id: u64,
        url: String,
    },
    UpdateChecked(ReleaseCheck),
    UpdateDownloaded(DownloadResult),
    /// Una página entró o salió de pantalla completa (vídeo, juegos…).
    FullScreenChanged {
        tab_id: u64,
        fullscreen: bool,
    },
    /// Alt+Tab interceptado por el gancho de teclado (ajuste experimental).
    AltTab {
        backwards: bool,
    },
}

/// El gancho de Alt+Tab solo intercepta la tecla si el ajuste está activo y hay
/// más de una pestaña (lo mantiene `relayout`).
#[cfg(target_os = "windows")]
static ALT_TAB_ARMED: AtomicBool = AtomicBool::new(false);

#[cfg(target_os = "windows")]
pub fn alt_tab_armed() -> bool {
    ALT_TAB_ARMED.load(Ordering::Relaxed)
}

#[cfg(target_os = "windows")]
pub fn set_alt_tab_armed(armed: bool) {
    ALT_TAB_ARMED.store(armed, Ordering::Relaxed);
}

pub struct Tab {
    pub id: u64,
    pub url: String,
    pub title: String,
    pub favicon: Option<String>,
    pub loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub zoom: f64,
    pub reader: bool,
    pub can_reader: bool,
    pub blocked: u32,
    pub webview: Option<WebView>,
    pub privacy: Arc<TabPrivacy>,
    pub last_recorded_url: String,
}

impl Tab {
    fn new(id: u64, url: String, title: String, favicon: Option<String>) -> Self {
        Self {
            id,
            url,
            title,
            favicon,
            loading: false,
            can_go_back: false,
            can_go_forward: false,
            zoom: 1.0,
            reader: false,
            can_reader: false,
            blocked: 0,
            webview: None,
            privacy: Arc::new(TabPrivacy::new()),
            last_recorded_url: String::new(),
        }
    }

    fn is_newtab(&self) -> bool {
        self.url.is_empty()
    }
}

pub struct App {
    // Los WebViews deben destruirse antes que el WebContext.
    pub tabs: Vec<Tab>,
    /// WebView ligero para paneles flotantes sobre una página (misma UI, modo panel).
    pub panel_wv: Option<WebView>,
    pub chrome: WebView,
    pub context: WebContext,

    pub storage: Storage,
    pub private: bool,
    pub settings: Settings,
    pub profiles: Vec<Profile>,
    pub profile_id: String,
    pub download_dir: Arc<Mutex<PathBuf>>,
    pub update: UpdateState,
    pub update_release: Option<ReleaseInfo>,
    pub update_artifact: Option<UpdateArtifact>,
    pub update_manual_check: bool,
    pub update_auto_prompted: bool,
    pub bookmarks: Vec<Bookmark>,
    pub history: Vec<HistoryEntry>,
    pub downloads: Vec<DownloadItem>,
    pub stats: Stats,

    pub active: usize,
    pub next_tab_id: u64,
    pub closed_tabs: VecDeque<String>,
    pub proxy: EventLoopProxy<AppEvent>,
    pub global_privacy: Arc<GlobalPrivacy>,
    pub token: String,

    pub overlay_open: bool,
    pub find_open: bool,
    pub last_find: Option<(String, bool)>,
    pub chrome_ready: bool,
    pub window_size: PhysicalSize<u32>,
    pub scale_factor: f64,

    /// Panel flotante sobre la página (en vez de cubrir toda la ventana).
    pub panel_sheet: bool,
    pub sheet_w: f64,
    pub sheet_h: f64,
    /// Nombre del panel abierto y si vive en el WebView de paneles.
    pub panel_name: String,
    pub panel_section: Option<String>,
    pub panel_create: bool,
    pub panel_ready: bool,
    /// Selector rápido de pestañas (Ctrl+Tab / Alt+Tab).
    pub switcher_open: bool,
    pub switcher_tick: u64,
    /// Pestaña cuya página está en pantalla completa (vídeo, etc.).
    pub fullscreen_tab: Option<u64>,
    /// F11: pantalla completa de Vela.
    pub window_fullscreen: bool,
    /// Estado real de la ventana ante el sistema (evita llamadas repetidas).
    pub os_fullscreen: bool,
    /// Revisión de la imagen de fondo para romper la caché del WebView.
    pub newtab_bg_rev: u64,

    pub history_rev: u64,
    dirty_history: bool,
    dirty_session: bool,
    dirty_stats: bool,
    last_stats_save: Instant,
    pub quitting: bool,
}

fn random_token() -> String {
    let mut bytes = [0u8; 16];
    if getrandom::fill(&mut bytes).is_err() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let seed = nanos ^ ((std::process::id() as u128) << 64);
        bytes.copy_from_slice(&seed.to_le_bytes());
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn resolve_dark(theme: &str, window: &Window) -> bool {
    match theme {
        "light" => false,
        "dark" => true,
        _ => !matches!(window.theme(), TaoTheme::Light),
    }
}

fn wry_theme(dark: bool) -> WryTheme {
    if dark {
        WryTheme::Dark
    } else {
        WryTheme::Light
    }
}

fn tao_theme(theme: &str) -> Option<TaoTheme> {
    match theme {
        "dark" => Some(TaoTheme::Dark),
        "light" => Some(TaoTheme::Light),
        _ => None,
    }
}

fn bg_rgba(dark: bool) -> (u8, u8, u8, u8) {
    if dark {
        (11, 13, 16, 255)
    } else {
        (246, 241, 231, 255)
    }
}

/// Tamaño lógico (px) de la tarjeta flotante de cada panel cuando se abre
/// sobre una página. Se limita al tamaño de la ventana en `relayout`.
fn sheet_size_for(panel: &str) -> (f64, f64) {
    match panel {
        "menu" => (440.0, 660.0),
        "commands" => (800.0, 640.0),
        "shield" => (800.0, 780.0),
        "shortcuts" => (840.0, 740.0),
        "about" => (760.0, 700.0),
        "import" => (920.0, 780.0),
        "profiles" => (980.0, 800.0),
        "settings" => (1040.0, 880.0),
        "history" | "bookmarks" | "downloads" => (920.0, 780.0),
        _ => (940.0, 780.0),
    }
}

const JS_EXIT_FULLSCREEN: &str =
    "try { if (document.fullscreenElement && document.exitFullscreen) { document.exitFullscreen().catch(function(){}); } } catch (e) {}";

fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Exporta los favoritos al formato HTML Netscape que entienden todos los navegadores.
pub fn bookmarks_to_html(bookmarks: &[Bookmark]) -> String {
    let mut out = String::from(
        "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Favoritos de Vela</TITLE>\n<H1>Favoritos de Vela</H1>\n<DL><p>\n",
    );
    for b in bookmarks {
        out.push_str(&format!(
            "    <DT><A HREF=\"{}\" ADD_DATE=\"{}\">{}</A>\n",
            html_escape(&b.url),
            b.added_at,
            html_escape(&b.title)
        ));
    }
    out.push_str("</DL><p>\n");
    out
}

/// ¿Extensión potencialmente peligrosa (ejecutables, scripts, accesos directos)?
pub fn is_dangerous_filename(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    let Some((_, ext)) = lower.rsplit_once('.') else {
        return false;
    };
    matches!(
        ext,
        "exe" | "msi" | "msp" | "bat" | "cmd" | "com" | "scr" | "ps1" | "psm1" | "vbs" | "vbe"
            | "js" | "jse" | "wsf" | "wsh" | "hta" | "reg" | "lnk" | "jar" | "apk" | "pif"
            | "cpl" | "msc" | "dll" | "iso" | "img" | "url"
    )
}

fn write_profile_backup(
    registry: &std::path::Path,
    root: &std::path::Path,
    dest: &std::path::Path,
) -> Result<usize, String> {
    let file = fs::File::create(dest).map_err(|e| format!("no se pudo crear el ZIP: {e}"))?;
    let mut archive = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let mut count = 0usize;
    let mut entries: Vec<(&str, PathBuf)> = vec![("profiles.json", registry.to_path_buf())];
    for name in [
        "settings.json",
        "bookmarks.json",
        "history.json",
        "downloads.json",
        "stats.json",
        "session.json",
        "newtab-bg.img",
    ] {
        entries.push((name, root.join(name)));
    }
    for (name, path) in entries {
        let Ok(data) = fs::read(&path) else { continue };
        archive
            .start_file(name, options)
            .map_err(|e| format!("no se pudo escribir {name}: {e}"))?;
        archive
            .write_all(&data)
            .map_err(|e| format!("no se pudo escribir {name}: {e}"))?;
        count += 1;
    }
    if count == 0 {
        return Err("no hay datos del perfil para respaldar.".into());
    }
    archive.finish().map_err(|e| format!("no se pudo cerrar el ZIP: {e}"))?;
    Ok(count)
}

impl App {
    pub fn new(
        window: &Window,
        proxy: EventLoopProxy<AppEvent>,
        private: bool,
        profile: Option<String>,
        initial_urls: Vec<String>,
    ) -> Result<Self, String> {
        let storage = Storage::open(private, profile.as_deref());
        if !private {
            updater::cleanup_stale();
        }
        let settings = if private {
            Settings::default()
        } else {
            storage.load_settings()
        };
        let bookmarks = if private {
            Vec::new()
        } else {
            storage.load_bookmarks()
        };
        let history = if private {
            Vec::new()
        } else {
            storage.load_history()
        };
        let downloads = if private {
            Vec::new()
        } else {
            storage.load_downloads()
        };
        let stats = if private {
            Stats::default()
        } else {
            storage.load_stats()
        };

        let window_size = window.inner_size();
        let scale_factor = window.scale_factor();
        let dark = resolve_dark(&settings.theme, window);
        let token = random_token();
        let global_privacy = Arc::new(GlobalPrivacy::new(
            settings.shield_enabled,
            settings.send_dnt,
            settings.https_only,
        ));
        let download_dir = Arc::new(Mutex::new(store::resolve_download_dir(&settings)));
        let (profiles, profile_id) = if private {
            (Vec::new(), "private".to_string())
        } else {
            let registry = store::load_registry_at(&storage.global_root);
            (registry.profiles, storage.profile_id.clone())
        };

        let mut context = WebContext::new(Some(storage.profile_dir()));
        let bg_file = storage.root_dir().join("newtab-bg.img");

        // --- WebView de la interfaz (chrome) -------------------------------
        let chrome_proxy = proxy.clone();
        let bg_file_proto = bg_file.clone();
        let chrome = WebViewBuilder::new_with_web_context(&mut context)
            .with_custom_protocol("vela".into(), move |_id, request| {
                if request.uri().path().starts_with("/newtab-bg") {
                    return scripts::serve_profile_bg(&bg_file_proto);
                }
                scripts::serve_asset(request.uri().path())
            })
            .with_url("http://vela.localhost/index.html")
            .with_bounds(Rect {
                position: PhysicalPosition::new(0, 0).into(),
                size: PhysicalSize::new(window_size.width as i32, window_size.height as i32).into(),
            })
            .with_background_color(bg_rgba(dark))
            .with_theme(wry_theme(dark))
            .with_browser_accelerator_keys(false)
            .with_focused(true)
            .with_ipc_handler(move |request| {
                let _ = chrome_proxy.send_event(AppEvent::ChromeIpc(request.body().clone()));
            })
            .build_as_child(window)
            .map_err(|e| format!("No se pudo crear la interfaz de Vela: {e}"))?;

        // --- Pestañas iniciales --------------------------------------------
        let mut tabs: Vec<Tab> = Vec::new();
        let mut next_tab_id: u64 = 1;
        let mut active: usize = 0;

        let push_tab = |url: String, tabs: &mut Vec<Tab>, next_id: &mut u64| {
            let id = *next_id;
            *next_id += 1;
            let (title, favicon) = if url.is_empty() {
                ("Nueva pestaña".to_string(), None)
            } else if let Some(h) = history.iter().find(|h| h.url == url) {
                (h.title.clone(), h.favicon.clone())
            } else {
                (title_from_url(&url), None)
            };
            tabs.push(Tab::new(id, url, title, favicon));
        };

        if !initial_urls.is_empty() {
            for raw in initial_urls {
                let url = normalize_target(&raw, &settings.search_engine);
                if !url.is_empty() {
                    push_tab(url, &mut tabs, &mut next_tab_id);
                }
            }
        } else if !private && settings.restore_session {
            let session = storage.load_session();
            for raw in session.tabs.into_iter().take(40) {
                let url = if raw.is_empty() {
                    String::new()
                } else if is_restorable_url(&raw) {
                    clean_url(&raw)
                } else {
                    continue;
                };
                push_tab(url, &mut tabs, &mut next_tab_id);
            }
            if !tabs.is_empty() {
                active = session.active.min(tabs.len() - 1);
            }
        }
        if tabs.is_empty() {
            push_tab(String::new(), &mut tabs, &mut next_tab_id);
            active = 0;
        }

        let app = Self {
            tabs,
            panel_wv: None,
            chrome,
            context,
            storage,
            private,
            settings,
            profiles,
            profile_id,
            download_dir,
            update: UpdateState::default(),
            update_release: None,
            update_artifact: None,
            update_manual_check: false,
            update_auto_prompted: false,
            bookmarks,
            history,
            downloads,
            stats,
            active,
            next_tab_id,
            closed_tabs: VecDeque::new(),
            proxy,
            global_privacy,
            token,
            overlay_open: false,
            find_open: false,
            last_find: None,
            chrome_ready: false,
            window_size,
            scale_factor,
            panel_sheet: false,
            sheet_w: 940.0,
            sheet_h: 760.0,
            panel_name: String::new(),
            panel_section: None,
            panel_create: false,
            panel_ready: false,
            switcher_open: false,
            switcher_tick: 0,
            fullscreen_tab: None,
            window_fullscreen: false,
            os_fullscreen: false,
            newtab_bg_rev: 1,
            history_rev: 0,
            dirty_history: false,
            dirty_session: false,
            dirty_stats: false,
            last_stats_save: Instant::now() - Duration::from_secs(10),
            quitting: false,
        };
        Ok(app)
    }

    /// Título de la ventana según el modo y el perfil activo.
    pub fn window_title(&self) -> String {
        if self.private {
            return "Vela · Ventana privada".into();
        }
        match self.profiles.iter().find(|p| p.id == self.profile_id) {
            Some(p) if !(p.id == "default" && p.name == "Principal") => format!("Vela — {}", p.name),
            _ => "Vela".into(),
        }
    }

    /// Crea el WebView de la pestaña activa si aún no existe y ajusta el layout.
    pub fn start(&mut self, window: &Window) {
        self.ensure_active_webview(window);
        self.relayout(window, true);
    }

    // -----------------------------------------------------------------------
    // Utilidades de pestañas
    // -----------------------------------------------------------------------

    pub fn active_tab(&self) -> Option<&Tab> {
        self.tabs.get(self.active)
    }

    pub fn active_tab_id(&self) -> u64 {
        self.active_tab().map(|t| t.id).unwrap_or(0)
    }

    fn tab_index(&self, id: u64) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }

    fn active_webview(&self) -> Option<&WebView> {
        self.tabs.get(self.active).and_then(|t| t.webview.as_ref())
    }

    fn find_webview(&self, id: u64) -> Option<&WebView> {
        self.tab_index(id)
            .and_then(|i| self.tabs.get(i))
            .and_then(|t| t.webview.as_ref())
    }

    fn panel_float_active(&self) -> bool {
        self.overlay_open
            && !self.panel_name.is_empty()
            && self.panel_name != "omnibox"
            && self.active_tab().map(|t| !t.is_newtab()).unwrap_or(false)
    }

    fn full_chrome(&self) -> bool {
        (self.overlay_open && !self.panel_float_active())
            || self.switcher_open
            || self.active_tab().map(|t| t.is_newtab()).unwrap_or(true)
    }

    /// Sube el WebView del panel flotante por encima de la página.
    #[cfg(target_os = "windows")]
    fn raise_panel(&self) {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{SetWindowPos, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE};
        if let Some(wv) = &self.panel_wv {
            unsafe {
                let controller = wv.controller();
                let mut hwnd = HWND::default();
                if controller.ParentWindow(&mut hwnd).is_ok() {
                    let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    fn raise_panel(&self) {}

    /// Sube el WebView de la interfaz por encima de los WebViews de página.
    /// Solo se usa con la tarjeta flotante, que se superpone a la página.
    #[cfg(target_os = "windows")]
    fn raise_chrome(&self) {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{SetWindowPos, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE};
        unsafe {
            let controller = self.chrome.controller();
            let mut hwnd = HWND::default();
            if controller.ParentWindow(&mut hwnd).is_ok() {
                let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    fn raise_chrome(&self) {}

    /// Guarda si la pestaña indicada (o ninguna) puede seguir en pantalla completa.
    fn clear_fullscreen_if_not(&mut self, keep_tab: Option<u64>) {
        if let Some(id) = self.fullscreen_tab {
            if Some(id) != keep_tab {
                self.fullscreen_tab = None;
                if let Some(wv) = self.find_webview(id) {
                    let _ = wv.evaluate_script(JS_EXIT_FULLSCREEN);
                }
            }
        }
    }

    fn header_px(&self) -> i32 {
        let bar = if self.settings.show_bookmarks_bar { BOOKMARKS_H } else { 0.0 };
        ((HEADER_H + bar) * self.scale_factor).round() as i32
    }

    fn find_px(&self) -> i32 {
        (FIND_H * self.scale_factor).round() as i32
    }

    fn sync_shield_flags(&mut self) {
        let exceptions = self.settings.shield_exceptions.clone();
        let global_on = self.settings.shield_enabled;
        for tab in &mut self.tabs {
            let host = host_of(&tab.url);
            let off = is_site_exception(&host, &exceptions);
            tab.privacy.shield_off.store(off, Ordering::Relaxed);
            if let Some(wv) = &tab.webview {
                let cosmetic_on = global_on && !off;
                let _ = wv.evaluate_script(&scripts::cosmetic_js(cosmetic_on));
            }
        }
    }

    /// Ajusta posiciones y visibilidad de los WebViews según el modo actual.
    ///
    /// Modos:
    /// - Normal: interfaz arriba (cabecera + barra de favoritos) y página debajo.
    /// - Overlay de nueva pestaña u omnibox: interfaz a pantalla completa.
    /// - Panel flotante sobre una página: la interfaz sigue arriba y el panel se
    ///   dibuja en su propio WebView (modo panel) como tarjeta anclada a la
    ///   derecha bajo la barra, con la página visible alrededor.
    /// - Selector de pestañas: tarjeta flotante en la interfaz.
    /// - Pantalla completa de página (vídeo) o F11: solo la página, sin interfaz.
    pub fn relayout(&mut self, window: &Window, focus_content: bool) {
        let size = window.inner_size();
        self.window_size = size;
        self.scale_factor = window.scale_factor();
        let w = size.width.max(1) as i32;
        let h = size.height.max(1) as i32;
        let active = self.active;
        let active_id = self.tabs.get(active).map(|t| t.id).unwrap_or(0);
        let active_is_newtab = self.tabs.get(active).map(|t| t.is_newtab()).unwrap_or(true);
        let page_fs = active_id != 0 && self.fullscreen_tab == Some(active_id) && !active_is_newtab;
        let win_fs = self.window_fullscreen;

        // Pantalla completa real de la ventana (vídeo de la página o F11).
        let want_os_fullscreen = page_fs || win_fs;
        if want_os_fullscreen != self.os_fullscreen {
            self.os_fullscreen = want_os_fullscreen;
            if want_os_fullscreen {
                window.set_fullscreen(Some(Fullscreen::Borderless(window.current_monitor())));
            } else {
                window.set_fullscreen(None);
            }
        }
        #[cfg(target_os = "windows")]
        set_alt_tab_armed(self.settings.alt_tab_tabs && self.tabs.len() > 1);

        let overlay = self.overlay_open;
        let switcher = self.switcher_open;
        let panel_float = self.panel_float_active();
        let full = (overlay && !panel_float) || switcher || active_is_newtab;
        let sheet_switcher = switcher && !overlay && !active_is_newtab;
        let immersive = !overlay && !switcher && !active_is_newtab && (page_fs || win_fs);
        let scale = self.scale_factor;
        let header = self.header_px();

        if immersive {
            // Solo la página, a pantalla completa real (cubre barra de tareas).
            let _ = self.chrome.set_visible(false);
            if let Some(pwv) = &self.panel_wv {
                let _ = pwv.set_visible(false);
            }
            for (i, tab) in self.tabs.iter().enumerate() {
                if let Some(wv) = &tab.webview {
                    if i == active && !tab.url.is_empty() {
                        let _ = wv.set_bounds(Rect {
                            position: PhysicalPosition::new(0, 0).into(),
                            size: PhysicalSize::new(w, h).into(),
                        });
                        let _ = wv.set_visible(true);
                    } else {
                        let _ = wv.set_visible(false);
                    }
                }
            }
            if focus_content {
                if let Some(wv) = self.active_webview() {
                    let _ = wv.focus();
                }
            }
            return;
        }

        let _ = self.chrome.set_visible(true);

        if sheet_switcher {
            // Selector de pestañas como tarjeta centrada; la página sigue visible.
            if let Some(pwv) = &self.panel_wv {
                let _ = pwv.set_visible(false);
            }
            let margin = (28.0 * scale).round() as i32;
            let sw = ((620.0 * scale).round() as i32).min(w - 2 * margin).max(320.min(w));
            let sh = ((480.0 * scale).round() as i32).min(h - 2 * margin).max(220.min(h));
            let x = ((w - sw) / 2).max(0);
            let y = ((h - sh) / 2).max(0);
            let _ = self.chrome.set_bounds(Rect {
                position: PhysicalPosition::new(x, y).into(),
                size: PhysicalSize::new(sw.max(1), sh.max(1)).into(),
            });
            self.raise_chrome();
            for (i, tab) in self.tabs.iter().enumerate() {
                if let Some(wv) = &tab.webview {
                    if i == active && !tab.url.is_empty() {
                        let _ = wv.set_bounds(Rect {
                            position: PhysicalPosition::new(0, 0).into(),
                            size: PhysicalSize::new(w, h).into(),
                        });
                        let _ = wv.set_visible(true);
                    } else {
                        let _ = wv.set_visible(false);
                    }
                }
            }
            let _ = self.chrome.focus();
            return;
        }

        let chrome_h = if full {
            h
        } else if self.find_open {
            (header + self.find_px()).min(h)
        } else {
            header.min(h)
        };
        let _ = self.chrome.set_bounds(Rect {
            position: PhysicalPosition::new(0, 0).into(),
            size: PhysicalSize::new(w, chrome_h.max(1)).into(),
        });
        let mut active_visible = false;
        for (i, tab) in self.tabs.iter().enumerate() {
            if let Some(wv) = &tab.webview {
                let show = !full && i == active && !tab.url.is_empty();
                if show {
                    let _ = wv.set_bounds(Rect {
                        position: PhysicalPosition::new(0, chrome_h).into(),
                        size: PhysicalSize::new(w, (h - chrome_h).max(1)).into(),
                    });
                    let _ = wv.set_visible(true);
                    active_visible = true;
                } else {
                    let _ = wv.set_visible(false);
                }
            }
        }

        // Panel flotante (Ajustes, Escudo, Favoritos…) anclado a la derecha bajo
        // la barra de direcciones, sin ocultar la barra ni la página.
        if panel_float {
            if let Some(pwv) = &self.panel_wv {
                let margin = (12.0 * scale).round() as i32;
                let top = (chrome_h + (8.0 * scale).round() as i32).min((h - 140).max(0));
                let avail_h = (h - top - margin).max(140);
                let max_h = ((avail_h as f64) * 0.88).round() as i32;
                let pw = ((self.sheet_w * scale).round() as i32)
                    .min(w - 2 * margin)
                    .max(340.min(w));
                let ph = ((self.sheet_h * scale).round() as i32)
                    .min(max_h)
                    .max(150.min(avail_h));
                let px = (w - pw - margin).max(0);
                let _ = pwv.set_bounds(Rect {
                    position: PhysicalPosition::new(px, top).into(),
                    size: PhysicalSize::new(pw.max(1), ph.max(1)).into(),
                });
                let _ = pwv.set_visible(true);
                self.raise_panel();
                let _ = pwv.focus();
            }
        } else if let Some(pwv) = &self.panel_wv {
            let _ = pwv.set_visible(false);
        }

        if full {
            let _ = self.chrome.focus();
        } else if focus_content && active_visible && !panel_float {
            if let Some(wv) = self.active_webview() {
                let _ = wv.focus();
            }
        }
    }

    pub fn on_resize(&mut self, window: &Window) {
        self.relayout(window, false);
    }

    pub fn on_system_theme(&mut self, window: &Window) {
        if self.settings.theme == "system" {
            let dark = resolve_dark("system", window);
            let _ = self.chrome.set_theme(wry_theme(dark));
            let _ = self.chrome.set_background_color(bg_rgba(dark));
            for tab in &self.tabs {
                if let Some(wv) = &tab.webview {
                    let _ = wv.set_theme(wry_theme(dark));
                }
            }
            if let Some(pwv) = &self.panel_wv {
                let _ = pwv.set_theme(wry_theme(dark));
                let _ = pwv.set_background_color(bg_rgba(dark));
            }
            self.push_state();
        }
    }

    fn ensure_active_webview(&mut self, window: &Window) {
        let idx = self.active;
        self.ensure_webview(window, idx);
    }

    fn ensure_webview(&mut self, window: &Window, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        if self.tabs[idx].webview.is_some() || self.tabs[idx].url.is_empty() {
            return;
        }
        if let Err(err) = self.create_webview(window, idx) {
            eprintln!("[vela] no se pudo crear webview: {err}");
            self.toast(
                &format!("No se pudo abrir la página: {err}"),
                "error",
            );
            // La pestaña queda como nueva pestaña para no dejar un estado roto.
            if idx < self.tabs.len() {
                self.tabs[idx].url.clear();
                self.tabs[idx].title = "Nueva pestaña".into();
                self.tabs[idx].loading = false;
            }
        }
    }

    fn create_webview(&mut self, window: &Window, idx: usize) -> Result<(), String> {
        let tab_id = self.tabs[idx].id;
        let mut url = self.tabs[idx].url.clone();
        if self.settings.https_only {
            if let Some(upgraded) = is_upgradable_http(&url) {
                url = upgraded;
                self.tabs[idx].url = url.clone();
            }
        }
        let tab_priv = self.tabs[idx].privacy.clone();
        let global = self.global_privacy.clone();
        let global_nav = self.global_privacy.clone();
        let dl_dir_state = self.download_dir.clone();
        let token = self.token.clone();
        let proxy = self.proxy.clone();
        let dark = resolve_dark(&self.settings.theme, window);
        let init_script = scripts::content_init_script(&token);

        let proxy_nav = proxy.clone();
        let proxy_nw = proxy.clone();
        let proxy_title = proxy.clone();
        let proxy_load = proxy.clone();
        let proxy_dl = proxy.clone();
        let proxy_dlc = proxy.clone();
        let proxy_perm = proxy.clone();
        let proxy_ipc = proxy.clone();
        let token_ipc = token.clone();

        let builder = WebViewBuilder::new_with_web_context(&mut self.context)
            .with_url(&url)
            .with_bounds(Rect {
                position: PhysicalPosition::new(0, 0).into(),
                size: PhysicalSize::new(1, 1).into(),
            })
            .with_visible(false)
            .with_focused(false)
            .with_background_color(bg_rgba(dark))
            .with_theme(wry_theme(dark))
            .with_browser_accelerator_keys(false)
            .with_hotkeys_zoom(false)
            .with_general_autofill_enabled(false)
            .with_initialization_script(&init_script)
            .with_navigation_handler(move |nav_url: String| {
                if nav_url.starts_with("http://")
                    && global_nav.https_only.load(Ordering::Relaxed)
                {
                    if let Some(upgraded) = is_upgradable_http(&nav_url) {
                        let _ = proxy_nav.send_event(AppEvent::HttpsUpgrade {
                            tab_id,
                            url: upgraded,
                        });
                        return false;
                    }
                }
                if nav_url.starts_with("http://")
                    || nav_url.starts_with("https://")
                    || nav_url.starts_with("file://")
                    || nav_url.starts_with("data:")
                    || nav_url.starts_with("blob:")
                    || nav_url == "about:blank"
                {
                    let _ = proxy_nav.send_event(AppEvent::NavigateRequested {
                        tab_id,
                        url: nav_url,
                    });
                    true
                } else {
                    let _ = proxy_nav.send_event(AppEvent::OpenExternal { url: nav_url });
                    false
                }
            })
            .with_new_window_req_handler(move |new_url, _features| {
                let _ = proxy_nw.send_event(AppEvent::NewTab { url: new_url });
                NewWindowResponse::Deny
            })
            .with_document_title_changed_handler(move |title| {
                let _ = proxy_title.send_event(AppEvent::TitleChanged {
                    tab_id,
                    title,
                });
            })
            .with_on_page_load_handler(move |event, url| {
                let _ = proxy_load.send_event(AppEvent::PageLoad {
                    tab_id,
                    started: matches!(event, PageLoadEvent::Started),
                    url,
                });
            })
            .with_download_started_handler(move |dl_url, destination| {
                // WebView2 ya propone un nombre (Content-Disposition, atributo download…).
                // Lo respetamos si existe; si no, lo deducimos de la URL.
                let suggested = destination
                    .file_name()
                    .and_then(|s| s.to_str())
                    .map(store::sanitize_filename)
                    .filter(|s| !s.is_empty() && s != "descarga");
                let filename = suggested.unwrap_or_else(|| extract_filename(&dl_url));
                let dir = dl_dir_state
                    .lock()
                    .map(|d| d.clone())
                    .unwrap_or_else(|_| store::downloads_dir());
                let _ = fs::create_dir_all(&dir);
                let path = store::unique_path(&dir, &filename);
                *destination = path.clone();
                let actual_name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or(&filename)
                    .to_string();
                let _ = proxy_dl.send_event(AppEvent::DownloadStarted {
                    id: store::new_id("d"),
                    url: dl_url,
                    filename: actual_name,
                    path: path.to_string_lossy().to_string(),
                });
                true
            })
            .with_download_completed_handler(move |dl_url, path, success| {
                let _ = proxy_dlc.send_event(AppEvent::DownloadFinished {
                    url: dl_url,
                    path: path.map(|p| p.to_string_lossy().to_string()),
                    success,
                });
            })
            .with_permission_handler(move |kind: PermissionKind| {
                let _ = proxy_perm.send_event(AppEvent::PermissionDenied {
                    kind: kind.to_string(),
                });
                PermissionResponse::Deny
            })
            .with_ipc_handler(move |request| {
                let body = request.body().clone();
                if let Ok(value) = serde_json::from_str::<Value>(&body) {
                    let ok = value.get("source").and_then(Value::as_str) == Some("page")
                        && value.get("token").and_then(Value::as_str) == Some(token_ipc.as_str());
                    if ok {
                        let _ = proxy_ipc.send_event(AppEvent::ContentIpc(tab_id, body));
                    }
                }
            });

        let webview = builder
            .build_as_child(window)
            .map_err(|e| format!("WebView2: {e}"))?;

        if let Err(err) = privacy::apply_tracking_prevention(&webview, self.settings.strict_tracking) {
            eprintln!("[vela] {err}");
        }
        if let Err(err) = privacy::attach_blocker(
            &webview,
            tab_id,
            self.proxy.clone(),
            global,
            tab_priv,
        ) {
            eprintln!("[vela] {err}");
        }
        if let Err(err) = privacy::watch_fullscreen(&webview, tab_id, self.proxy.clone()) {
            eprintln!("[vela] {err}");
        }
        let _ = webview.set_theme(wry_theme(dark));
        let zoom = self.tabs[idx].zoom;
        let _ = webview.zoom(zoom);

        self.tabs[idx].webview = Some(webview);
        self.sync_shield_flags();
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Comunicación con la interfaz
    // -----------------------------------------------------------------------

    fn eval_chrome(&self, js: &str) {
        let _ = self.chrome.evaluate_script(js);
    }

    fn call_chrome(&self, method: &str, payload: &Value) {
        if !self.chrome_ready {
            return;
        }
        let json = serde_json::to_string(payload).unwrap_or_else(|_| "null".into());
        self.eval_chrome(&format!(
            "window.__vela && typeof window.__vela.{method} === 'function' && window.__vela.{method}({json});"
        ));
    }

    pub fn toast(&self, message: &str, tone: &str) {
        self.call_chrome(
            "onEvent",
            &json!({ "type": "toast", "message": message, "tone": tone }),
        );
    }

    fn command(&self, command: &str, data: Value) {
        let json = serde_json::to_string(&data).unwrap_or_else(|_| "null".into());
        let cmd = serde_json::to_string(command).unwrap_or_else(|_| "\"\"".into());
        self.eval_chrome(&format!(
            "window.__vela && typeof window.__vela.onCommand === 'function' && window.__vela.onCommand({cmd}, {json});"
        ));
    }

    fn build_state(&self) -> Value {
        let active = self.active_tab();
        let active_id = active.map(|t| t.id).unwrap_or(0);
        let tabs: Vec<Value> = self
            .tabs
            .iter()
            .map(|t| {
                json!({
                    "id": t.id,
                    "url": t.url,
                    "title": if t.title.is_empty() { "Nueva pestaña" } else { &t.title },
                    "favicon": t.favicon,
                    "loading": t.loading,
                    "canGoBack": t.can_go_back,
                    "canGoForward": t.can_go_forward,
                    "zoom": t.zoom,
                    "reader": t.reader,
                    "canReader": t.can_reader,
                    "blocked": t.privacy.blocked_count(),
                })
            })
            .collect();
        let host = active.map(|t| host_of(&t.url)).unwrap_or_default();
        let site_exception = is_site_exception(&host, &self.settings.shield_exceptions);
        let top = top_sites(&self.history, &self.bookmarks, 8);
        let downloads: Vec<&DownloadItem> = self.downloads.iter().take(40).collect();
        let domains: Vec<Value> = active
            .map(|t| {
                t.privacy
                    .top_domains(10)
                    .into_iter()
                    .map(|(d, c)| json!({ "domain": d, "count": c }))
                    .collect()
            })
            .unwrap_or_default();
        let full = self.full_chrome();
        let download_dir_effective = self
            .download_dir
            .lock()
            .map(|d| d.to_string_lossy().to_string())
            .unwrap_or_default();
        json!({
            "tabs": tabs,
            "activeTabId": active_id,
            "settings": &self.settings,
            "profiles": &self.profiles,
            "activeProfileId": &self.profile_id,
            "canManageProfiles": !self.private,
            "downloadDirEffective": download_dir_effective,
            "update": &self.update,
            "bookmarks": &self.bookmarks,
            "downloads": downloads,
            "topSites": top,
            "stats": {
                "blockedTotal": self.stats.total_blocked,
                "blockedToday": self.stats.today(),
                "daily": &self.stats.daily,
            },
            "shield": {
                "enabled": self.settings.shield_enabled,
                "strict": self.settings.strict_tracking,
                "blocklistSize": privacy::blocklist_len(),
                "siteHost": host,
                "siteException": site_exception,
                "blockedOnPage": active.map(|t| t.privacy.blocked_count()).unwrap_or(0),
                "domains": domains,
            },
            "private": self.private,
            "version": env!("CARGO_PKG_VERSION"),
            "full": full,
            "overlayOpen": self.overlay_open,
            "findOpen": self.find_open,
            "switcherOpen": self.switcher_open,
            "switcherTick": self.switcher_tick,
            "hasCustomBg": self.bg_file_path().exists(),
            "newtabBgRev": self.newtab_bg_rev,
            "canReopen": !self.closed_tabs.is_empty(),
            "historyCount": self.history.len(),
            "historyRev": self.history_rev,
            "searchEngines": ENGINES,
            "platform": "windows",
        })
    }

    fn call_panel(&self, method: &str, payload: &Value) {
        if !self.panel_ready {
            return;
        }
        if let Some(wv) = &self.panel_wv {
            let json = serde_json::to_string(payload).unwrap_or_else(|_| "null".into());
            let _ = wv.evaluate_script(&format!(
                "window.__vela && typeof window.__vela.{method} === 'function' && window.__vela.{method}({json});"
            ));
        }
    }

    fn call_panel_command(&self, command: &str, data: Value) {
        if !self.panel_ready {
            return;
        }
        if let Some(wv) = &self.panel_wv {
            let c = serde_json::to_string(command).unwrap_or_else(|_| "\"\"".into());
            let d = serde_json::to_string(&data).unwrap_or_else(|_| "null".into());
            let _ = wv.evaluate_script(&format!(
                "window.__vela && typeof window.__vela.onCommand === 'function' && window.__vela.onCommand({c}, {d});"
            ));
        }
    }

    pub fn push_state(&self) {
        if self.chrome_ready {
            self.call_chrome("onState", &self.build_state());
        }
        if self.panel_wv.is_some() && self.panel_ready {
            self.call_panel("onState", &self.build_state());
        }
    }

    fn send_init(&self) {
        let mut payload = self.build_state();
        if let Some(obj) = payload.as_object_mut() {
            obj.insert("history".into(), json!(self.history));
        }
        self.call_chrome("onInit", &payload);
    }

    fn send_init_to_panel(&self) {
        let mut payload = self.build_state();
        if let Some(obj) = payload.as_object_mut() {
            obj.insert("history".into(), json!(self.history));
            obj.insert(
                "panel".into(),
                json!({
                    "name": self.panel_name,
                    "section": self.panel_section,
                    "create": self.panel_create,
                    "open": self.overlay_open && self.panel_float_active(),
                }),
            );
        }
        self.call_panel("onInit", &payload);
    }

    fn send_history(&self) {
        self.call_chrome("onHistory", &json!(self.history));
        if self.panel_wv.is_some() && self.panel_ready {
            self.call_panel("onHistory", &json!(self.history));
        }
    }

    fn hide_panel_webview(&mut self) {
        if let Some(wv) = &self.panel_wv {
            let _ = wv.set_visible(false);
        }
    }

    /// Crea (una sola vez) el WebView que aloja los paneles flotantes sobre páginas.
    fn ensure_panel_webview(&mut self, window: &Window) {
        if self.panel_wv.is_some() {
            return;
        }
        let proxy = self.proxy.clone();
        let dark = resolve_dark(&self.settings.theme, window);
        let builder = WebViewBuilder::new_with_web_context(&mut self.context)
            .with_custom_protocol("vela".into(), |_id, request| {
                scripts::serve_asset(request.uri().path())
            })
            .with_url("http://vela.localhost/index.html?panel=1")
            .with_bounds(Rect {
                position: PhysicalPosition::new(0, 0).into(),
                size: PhysicalSize::new(1, 1).into(),
            })
            .with_visible(false)
            .with_background_color(bg_rgba(dark))
            .with_theme(wry_theme(dark))
            .with_browser_accelerator_keys(false)
            .with_focused(false)
            .with_ipc_handler(move |request| {
                let _ = proxy.send_event(AppEvent::PanelIpc(request.body().clone()));
            });
        match builder.build_as_child(window) {
            Ok(wv) => {
                self.panel_wv = Some(wv);
                self.panel_ready = false;
            }
            Err(err) => eprintln!("[vela] no se pudo crear el panel flotante: {err}"),
        }
    }

    /// Abre un panel: en el WebView flotante si hay una página activa, o a
    /// pantalla completa en la interfaz principal si es la nueva pestaña.
    fn open_panel_request(
        &mut self,
        panel: &str,
        section: Option<String>,
        create: bool,
        window: &Window,
    ) {
        self.overlay_open = true;
        self.find_open = false;
        self.switcher_open = false;
        self.panel_name = panel.to_string();
        self.panel_section = section.clone();
        self.panel_create = create;
        let active_is_newtab = self.active_tab().map(|t| t.is_newtab()).unwrap_or(true);
        let (sw, sh) = sheet_size_for(panel);
        self.sheet_w = sw;
        self.sheet_h = sh;
        if active_is_newtab {
            self.panel_sheet = false;
            self.hide_panel_webview();
            self.relayout(window, false);
            let _ = self.chrome.focus();
            self.push_state();
            self.command(
                "open_panel",
                json!({ "panel": panel, "section": section, "create": create }),
            );
        } else {
            self.panel_sheet = true;
            self.ensure_panel_webview(window);
            self.relayout(window, false);
            self.push_state();
            if self.panel_ready {
                self.call_panel_command(
                    "open_panel",
                    json!({ "panel": panel, "section": section, "create": create }),
                );
            }
        }
    }

    /// Omnibox: siempre en la interfaz principal (necesita la barra de direcciones).
    fn open_omnibox(&mut self, window: &Window) {
        self.overlay_open = true;
        self.find_open = false;
        self.switcher_open = false;
        self.panel_name = "omnibox".into();
        self.panel_section = None;
        self.panel_create = false;
        self.panel_sheet = false;
        self.hide_panel_webview();
        self.relayout(window, false);
        let _ = self.chrome.focus();
        self.push_state();
        self.command("focus_url", json!({}));
    }

    fn handle_panel_ipc(&mut self, raw: &str, window: &Window) {
        let Ok(value) = serde_json::from_str::<Value>(raw) else {
            return;
        };
        let cmd = value.get("cmd").and_then(Value::as_str).unwrap_or("");
        match cmd {
            "panel_ready" => {
                self.panel_ready = true;
                self.send_init_to_panel();
            }
            "panel_size" => {
                if let Some(w) = value.get("w").and_then(Value::as_f64) {
                    self.sheet_w = w.clamp(340.0, 1200.0);
                }
                if let Some(h) = value.get("h").and_then(Value::as_f64) {
                    self.sheet_h = h.clamp(140.0, 1600.0);
                }
                if self.panel_float_active() {
                    self.relayout(window, false);
                }
            }
            "overlay" => {
                let open = value.get("open").and_then(Value::as_bool).unwrap_or(false);
                if open {
                    if let Some(panel) = value.get("panel").and_then(Value::as_str) {
                        if !panel.is_empty() {
                            self.panel_name = panel.to_string();
                        }
                    }
                    self.overlay_open = true;
                    self.find_open = false;
                    self.switcher_open = false;
                    self.panel_sheet = true;
                    self.panel_section = value
                        .get("section")
                        .and_then(Value::as_str)
                        .map(|s| s.to_string());
                    self.panel_create = value.get("create").and_then(Value::as_bool).unwrap_or(false);
                    if let Some(w) = value.get("w").and_then(Value::as_f64) {
                        self.sheet_w = w.clamp(320.0, 1400.0);
                    }
                    if let Some(h) = value.get("h").and_then(Value::as_f64) {
                        self.sheet_h = h.clamp(140.0, 1600.0);
                    }
                    if self.panel_float_active() {
                        self.relayout(window, false);
                    }
                    self.push_state();
                } else {
                    self.overlay_open = false;
                    self.panel_sheet = false;
                    self.hide_panel_webview();
                    self.relayout(window, true);
                    self.push_state();
                }
            }
            _ => self.handle_chrome_ipc(raw, window),
        }
    }

    fn open_find(&mut self, window: &Window) {
        if self.active_tab().map(|t| t.is_newtab()).unwrap_or(true) {
            self.toast("No hay ninguna página para buscar.", "info");
            return;
        }
        self.overlay_open = false;
        self.switcher_open = false;
        self.find_open = true;
        self.relayout(window, false);
        let _ = self.chrome.focus();
        self.push_state();
        self.command("focus_find", json!({}));
    }

    // -----------------------------------------------------------------------
    // Navegación y pestañas
    // -----------------------------------------------------------------------

    fn remember_history(&mut self, tab_idx: usize) {
        if self.private {
            return;
        }
        let Some(tab) = self.tabs.get(tab_idx) else {
            return;
        };
        if !is_web_url(&tab.url) {
            return;
        }
        let url = tab.url.clone();
        let title = tab.title.clone();
        let favicon = tab.favicon.clone();
        let already = self
            .history
            .first()
            .map(|h| h.url == url)
            .unwrap_or(false)
            && self.tabs[tab_idx].last_recorded_url == url;
        if already {
            return;
        }
        add_history(&mut self.history, &url, &title, favicon);
        self.tabs[tab_idx].last_recorded_url = url;
        self.history_rev = self.history_rev.wrapping_add(1);
        self.dirty_history = true;
    }

    fn sync_blocked_delta(&mut self, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        let now = self.tabs[idx].privacy.blocked_count();
        let old = self.tabs[idx].blocked;
        if now > old {
            let delta = now - old;
            self.stats.add_blocked(delta);
            self.dirty_stats = true;
        }
        self.tabs[idx].blocked = now;
    }

    fn sync_tab_buttons(&mut self, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        let (back, forward) = match &self.tabs[idx].webview {
            Some(wv) => (
                wv.can_go_back().unwrap_or(false),
                wv.can_go_forward().unwrap_or(false),
            ),
            None => (false, false),
        };
        self.tabs[idx].can_go_back = back;
        self.tabs[idx].can_go_forward = forward;
    }

    fn navigate_active(&mut self, text: &str, window: &Window) {
        let mut url = parse_omnibox(text, &self.settings.search_engine);
        if url.is_empty() {
            return;
        }
        // Con Solo HTTPS, la URL se sube antes de crear/cargar el WebView:
        // así la navegación inicial ya es https y no se cancela la primera carga.
        if self.settings.https_only {
            if let Some(upgraded) = is_upgradable_http(&url) {
                url = upgraded;
            }
        }
        let idx = self.active;
        if idx >= self.tabs.len() {
            return;
        }
        self.overlay_open = false;
        self.find_open = false;
        let is_newtab = self.tabs[idx].is_newtab();
        self.tabs[idx].url = url.clone();
        self.tabs[idx].loading = true;
        self.tabs[idx].reader = false;
        self.tabs[idx].can_reader = false;
        self.tabs[idx].last_recorded_url.clear();
        self.tabs[idx].privacy.reset_page();
        self.tabs[idx].blocked = 0;
        if is_newtab {
            let (title, favicon) = self
                .history
                .iter()
                .find(|h| h.url == url)
                .map(|h| (h.title.clone(), h.favicon.clone()))
                .unwrap_or_else(|| (title_from_url(&url), None));
            self.tabs[idx].title = title;
            self.tabs[idx].favicon = favicon;
        }
        if self.tabs[idx].webview.is_none() {
            self.ensure_webview(window, idx);
        } else if let Some(wv) = &self.tabs[idx].webview {
            if let Err(err) = wv.load_url(&url) {
                eprintln!("[vela] load_url: {err}");
                self.toast("No se pudo iniciar la navegación.", "error");
            }
        }
        self.sync_shield_flags();
        self.dirty_session = true;
        self.relayout(window, true);
        self.push_state();
    }

    fn open_new_tab(&mut self, raw_url: Option<String>, activate: bool, window: &Window) {
        let mut url = match raw_url {
            Some(raw) if !raw.trim().is_empty() => normalize_target(raw.trim(), &self.settings.search_engine),
            _ => String::new(),
        };
        if self.settings.https_only {
            if let Some(upgraded) = is_upgradable_http(&url) {
                url = upgraded;
            }
        }
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        let (title, favicon) = if url.is_empty() {
            ("Nueva pestaña".to_string(), None)
        } else if let Some(h) = self.history.iter().find(|h| h.url == url) {
            (h.title.clone(), h.favicon.clone())
        } else {
            (title_from_url(&url), None)
        };
        // Si el ajuste está activo, la pestaña nueva nace junto a la actual.
        let insert_at = if self.settings.new_tab_after_current && !self.tabs.is_empty() {
            (self.active + 1).min(self.tabs.len())
        } else {
            self.tabs.len()
        };
        self.tabs.insert(insert_at, Tab::new(id, url, title, favicon));
        self.switcher_open = false;
        if activate {
            self.active = insert_at;
            self.overlay_open = false;
            self.find_open = false;
            self.clear_fullscreen_if_not(None);
            self.ensure_active_webview(window);
            self.sync_shield_flags();
            self.relayout(window, true);
        }
        self.dirty_session = true;
        self.push_state();
    }

    fn activate_tab(&mut self, id: u64, window: &Window) {
        let Some(idx) = self.tab_index(id) else {
            return;
        };
        self.active = idx;
        self.overlay_open = false;
        self.find_open = false;
        self.switcher_open = false;
        self.clear_fullscreen_if_not(Some(id));
        self.ensure_active_webview(window);
        self.sync_shield_flags();
        self.relayout(window, true);
        self.dirty_session = true;
        self.push_state();
    }

    fn close_tab(&mut self, id: Option<u64>, window: &Window) {
        let idx = match id {
            Some(id) => match self.tab_index(id) {
                Some(i) => i,
                None => return,
            },
            None => self.active,
        };
        if idx >= self.tabs.len() {
            return;
        }
        let removed = self.tabs.remove(idx);
        if self.fullscreen_tab == Some(removed.id) {
            self.fullscreen_tab = None;
        }
        if !self.private && is_web_url(&removed.url) {
            self.closed_tabs.push_front(removed.url.clone());
            while self.closed_tabs.len() > 25 {
                self.closed_tabs.pop_back();
            }
        }
        drop(removed);
        if self.tabs.is_empty() {
            self.quitting = true;
            return;
        }
        if idx < self.active {
            self.active -= 1;
        } else if idx == self.active {
            self.active = idx.min(self.tabs.len() - 1);
            self.ensure_active_webview(window);
        }
        self.overlay_open = false;
        self.find_open = false;
        self.switcher_open = false;
        self.clear_fullscreen_if_not(Some(self.active_tab_id()));
        self.sync_shield_flags();
        self.dirty_session = true;
        self.relayout(window, true);
        self.push_state();
    }

    fn reopen_closed_tab(&mut self, window: &Window) {
        if let Some(url) = self.closed_tabs.pop_front() {
            self.open_new_tab(Some(url), true, window);
        } else {
            self.toast("No hay pestañas cerradas para recuperar.", "info");
        }
    }

    /// Selector rápido de pestañas (Ctrl+Tab, Ctrl+Shift+Tab o Alt+Tab).
    fn cycle_tab(&mut self, delta: i32, window: &Window) {
        if self.tabs.len() < 2 {
            return;
        }
        let len = self.tabs.len() as i32;
        let next = ((self.active as i32 + delta) % len + len) % len;
        let id = self.tabs[next as usize].id;
        self.active = next as usize;
        self.overlay_open = false;
        self.find_open = false;
        self.switcher_open = true;
        self.switcher_tick = self.switcher_tick.wrapping_add(1);
        self.clear_fullscreen_if_not(Some(id));
        self.ensure_active_webview(window);
        self.sync_shield_flags();
        self.dirty_session = true;
        self.relayout(window, true);
        self.push_state();
    }

    fn reload_active(&mut self) {
        let idx = self.active;
        if idx >= self.tabs.len() {
            return;
        }
        if self.tabs[idx].is_newtab() {
            return;
        }
        self.tabs[idx].loading = true;
        if let Some(wv) = &self.tabs[idx].webview {
            let _ = wv.reload();
        }
        self.push_state();
    }

    fn stop_active(&mut self) {
        let idx = self.active;
        if let Some(wv) = self.tabs.get(idx).and_then(|t| t.webview.as_ref()) {
            let _ = wv.evaluate_script("try { window.stop(); } catch (e) {}");
        }
        if idx < self.tabs.len() {
            self.tabs[idx].loading = false;
        }
        self.push_state();
    }

    fn go_back(&mut self) {
        let idx = self.active;
        if let Some(wv) = self.tabs.get(idx).and_then(|t| t.webview.as_ref()) {
            if self.tabs[idx].can_go_back {
                let _ = wv.go_back();
            }
        }
    }

    fn go_forward(&mut self) {
        let idx = self.active;
        if let Some(wv) = self.tabs.get(idx).and_then(|t| t.webview.as_ref()) {
            if self.tabs[idx].can_go_forward {
                let _ = wv.go_forward();
            }
        }
    }

    fn toggle_bookmark(&mut self) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        if tab.url.is_empty() {
            self.toast("Abre una página para guardarla en favoritos.", "info");
            return;
        }
        let url = tab.url.clone();
        let title = if tab.title.trim().is_empty() {
            title_from_url(&url)
        } else {
            tab.title.clone()
        };
        if let Some(pos) = self.bookmarks.iter().position(|b| b.url == url) {
            self.bookmarks.remove(pos);
            self.storage.save_bookmarks(&self.bookmarks);
            self.toast("Favorito eliminado.", "info");
        } else {
            self.bookmarks.push(Bookmark {
                id: store::new_id("b"),
                title,
                url,
                added_at: store::now_secs(),
            });
            self.storage.save_bookmarks(&self.bookmarks);
            self.toast("Guardado en favoritos.", "success");
        }
        self.push_state();
    }

    fn adjust_zoom(&mut self, mode: &str) {
        let idx = self.active;
        if idx >= self.tabs.len() || self.tabs[idx].is_newtab() {
            return;
        }
        let z = match mode {
            "in" => (self.tabs[idx].zoom + 0.1).min(2.0),
            "out" => (self.tabs[idx].zoom - 0.1).max(0.5),
            _ => 1.0,
        };
        let z = (z * 10.0).round() / 10.0;
        self.tabs[idx].zoom = z;
        if let Some(wv) = &self.tabs[idx].webview {
            let _ = wv.zoom(z);
        }
        self.toast(&format!("Zoom {} %", (z * 100.0).round() as i32), "info");
        self.push_state();
    }

    fn toggle_reader(&mut self, window: &Window) {
        let idx = self.active;
        if idx >= self.tabs.len() || self.tabs[idx].is_newtab() {
            return;
        }
        self.overlay_open = false;
        self.find_open = false;
        self.relayout(window, true);
        let script = scripts::reader_script(&self.token);
        if let Some(wv) = &self.tabs[idx].webview {
            if let Err(err) = wv.evaluate_script(&script) {
                eprintln!("[vela] reader: {err}");
                self.toast("No se pudo activar el modo lectura.", "error");
            }
        }
        self.push_state();
    }

    fn apply_reader_state(&mut self, tab_idx: usize, open: bool) {
        if tab_idx < self.tabs.len() {
            self.tabs[tab_idx].reader = open;
            self.push_state();
        }
    }

    fn toggle_site_shield(&mut self, host_arg: Option<String>) {
        let host = host_arg
            .map(|h| h.trim().to_ascii_lowercase())
            .filter(|h| !h.is_empty())
            .unwrap_or_else(|| {
                self.active_tab()
                    .map(|t| host_of(&t.url))
                    .unwrap_or_default()
            });
        if host.is_empty() {
            return;
        }
        if is_site_exception(&host, &self.settings.shield_exceptions) {
            self.settings
                .shield_exceptions
                .retain(|e| !(host == *e || host.ends_with(&format!(".{e}"))));
            self.storage.save_settings(&self.settings);
            self.sync_shield_flags();
            self.toast(&format!("Escudo reactivado en {host}."), "success");
        } else {
            self.settings.shield_exceptions.push(host.clone());
            self.storage.save_settings(&self.settings);
            self.sync_shield_flags();
            self.toast(&format!("Escudo desactivado en {host}."), "warn");
        }
        self.push_state();
    }

    fn clear_browsing_data(&mut self) {
        match privacy::clear_browsing_data(&self.chrome) {
            Ok(_) => {
                self.toast("Cookies, caché y almacenamiento borrados.", "success");
            }
            Err(err) => {
                eprintln!("[vela] clear data: {err}");
                self.toast("No se pudieron borrar todos los datos.", "error");
            }
        }
    }

    fn spawn_vela(&self, args: &[String]) -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut cmd = Command::new(exe);
        // En pruebas locales con anfitrión Python, el proceso actual es pythonw.exe:
        // VELA_HOST_SCRIPT apunta al host que debe relanzarse con los mismos args.
        if let Ok(script) = std::env::var("VELA_HOST_SCRIPT") {
            let script = script.trim();
            if !script.is_empty() {
                cmd.arg(script);
            }
        }
        cmd.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn open_private_window(&self) {
        if let Err(err) = self.spawn_vela(&["--private".to_string()]) {
            self.toast(&format!("No se pudo abrir la ventana privada: {err}"), "error");
        }
    }

    // -----------------------------------------------------------------------
    // Perfiles
    // -----------------------------------------------------------------------

    fn registry(&self) -> ProfileRegistry {
        store::load_registry_at(&self.storage.global_root)
    }

    fn save_registry(&self, reg: &ProfileRegistry) -> bool {
        store::save_registry_at(&self.storage.global_root, reg)
    }

    fn clean_profile_fields(name: &str, emoji: &str, color: &str) -> Result<(String, String, String), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("El perfil necesita un nombre.".into());
        }
        if name.chars().count() > 36 {
            return Err("El nombre del perfil es demasiado largo (máx. 36).".into());
        }
        let emoji: String = emoji.trim().chars().take(4).collect();
        let emoji = if emoji.is_empty() { "✦".to_string() } else { emoji };
        let color = if store::PROFILE_COLORS.contains(&color) { color } else { "amber" };
        Ok((name.to_string(), emoji, color.to_string()))
    }

    fn create_profile(&mut self, name: &str, emoji: &str, color: &str) {
        if self.private {
            self.toast("Los perfiles no están disponibles en ventanas privadas.", "info");
            return;
        }
        let (name, emoji, color) = match Self::clean_profile_fields(name, emoji, color) {
            Ok(v) => v,
            Err(e) => { self.toast(&e, "warn"); return; }
        };
        let mut reg = self.registry();
        if reg.profiles.len() >= 12 {
            self.toast("Puedes tener como máximo 12 perfiles.", "warn");
            return;
        }
        if reg.profiles.iter().any(|p| p.name.eq_ignore_ascii_case(&name)) {
            self.toast("Ya existe un perfil con ese nombre.", "warn");
            return;
        }
        let id = store::profile_slug(&self.storage.global_root, &name);
        let dir = self.storage.global_root.join("profiles").join(&id);
        if fs::create_dir_all(&dir).is_err() {
            self.toast("No se pudo crear la carpeta del perfil.", "error");
            return;
        }
        reg.profiles.push(Profile {
            id: id.clone(),
            name,
            color,
            emoji,
            created_at: store::now_secs(),
        });
        if !self.save_registry(&reg) {
            let _ = fs::remove_dir_all(&dir);
            self.toast("No se pudo guardar el perfil.", "error");
            return;
        }
        match self.spawn_vela(&["--profile".to_string(), id.clone()]) {
            Ok(_) => {
                self.profiles = reg.profiles;
                self.quitting = true;
            }
            Err(err) => {
                reg.profiles.retain(|p| p.id != id);
                self.save_registry(&reg);
                let _ = fs::remove_dir_all(&dir);
                self.toast(&format!("No se pudo abrir el perfil nuevo: {err}"), "error");
            }
        }
    }

    fn switch_profile(&mut self, id: &str) {
        if self.private {
            self.toast("Los perfiles no están disponibles en ventanas privadas.", "info");
            return;
        }
        if id == self.profile_id {
            self.toast("Ya estás usando este perfil.", "info");
            return;
        }
        let mut reg = self.registry();
        if !reg.profiles.iter().any(|p| p.id == id) {
            self.toast("Ese perfil ya no existe.", "error");
            return;
        }
        let previous = reg.active.clone();
        reg.active = id.to_string();
        if !self.save_registry(&reg) {
            self.toast("No se pudo cambiar de perfil.", "error");
            return;
        }
        if let Err(err) = self.spawn_vela(&["--profile".to_string(), id.to_string()]) {
            reg.active = previous;
            self.save_registry(&reg);
            self.toast(&format!("No se pudo abrir el otro perfil: {err}"), "error");
            return;
        }
        self.quitting = true;
    }

    fn update_profile(&mut self, id: &str, name: &str, emoji: &str, color: &str, window: &Window) {
        let (name, emoji, color) = match Self::clean_profile_fields(name, emoji, color) {
            Ok(v) => v,
            Err(e) => { self.toast(&e, "warn"); return; }
        };
        let mut reg = self.registry();
        if reg.profiles.iter().any(|p| p.id != id && p.name.eq_ignore_ascii_case(&name)) {
            self.toast("Ya existe otro perfil con ese nombre.", "warn");
            return;
        }
        let Some(profile) = reg.profiles.iter_mut().find(|p| p.id == id) else {
            self.toast("Ese perfil ya no existe.", "error");
            return;
        };
        profile.name = name;
        profile.emoji = emoji;
        profile.color = color;
        if !self.save_registry(&reg) {
            self.toast("No se pudo guardar el perfil.", "error");
            return;
        }
        self.profiles = reg.profiles;
        if id == self.profile_id {
            window.set_title(&self.window_title());
        }
        self.push_state();
        self.toast("Perfil actualizado.", "success");
    }

    fn delete_profile(&mut self, id: &str) {
        if self.private {
            return;
        }
        if id == self.profile_id {
            self.toast("No puedes eliminar el perfil que estás usando.", "warn");
            return;
        }
        let mut reg = self.registry();
        if reg.profiles.len() <= 1 {
            self.toast("Debe quedar al menos un perfil.", "warn");
            return;
        }
        if !reg.profiles.iter().any(|p| p.id == id) {
            return;
        }
        let dir = self.storage.global_root.join("profiles").join(id);
        if dir.exists() {
            if let Err(err) = fs::remove_dir_all(&dir) {
                self.toast(&format!("No se pudo borrar el perfil (¿está abierto en otra ventana?): {err}"), "error");
                return;
            }
        }
        reg.profiles.retain(|p| p.id != id);
        if reg.active == id {
            reg.active = self.profile_id.clone();
        }
        if !self.save_registry(&reg) {
            self.toast("No se pudo actualizar la lista de perfiles.", "error");
            return;
        }
        self.profiles = reg.profiles;
        self.push_state();
        self.toast("Perfil eliminado.", "success");
    }

    // -----------------------------------------------------------------------
    // Importación desde otros navegadores
    // -----------------------------------------------------------------------

    fn send_import_sources(&self) {
        let sources: Vec<ImportSource> = import::detect_sources();
        self.call_chrome("onImportSources", &json!(sources));
    }

    fn import_source(&mut self, id: &str) {
        match import::load_payload(id) {
            Ok(payload) => {
                let done = self.merge_import(id, payload);
                self.finish_import(done);
            }
            Err(err) => self.toast(&err, "error"),
        }
    }

    fn import_html_file(&mut self, path: PathBuf) {
        let label = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("favoritos.html")
            .to_string();
        match fs::read_to_string(&path) {
            Ok(text) => {
                let bookmarks = import::parse_bookmarks_html(&text);
                let payload = import::Payload { bookmarks, history: Vec::new() };
                let mut done = self.merge_import("html", payload);
                done.message = format!(
                    "{} favoritos importados de «{}» ({} ya existían).",
                    done.bookmarks_added, label, done.skipped
                );
                self.finish_import(done);
            }
            Err(err) => self.toast(&format!("No se pudo leer el archivo: {err}"), "error"),
        }
    }

    fn merge_import(&mut self, id: &str, payload: import::Payload) -> ImportDone {
        let now = store::now_secs();
        let mut bookmarks_added = 0usize;
        let mut history_added = 0usize;
        let mut skipped = 0usize;
        let mut history_changed = false;

        for seed in payload.bookmarks {
            let url = clean_url(&seed.url);
            if !is_web_url(&url) {
                skipped += 1;
                continue;
            }
            if self.bookmarks.iter().any(|b| b.url == url) {
                skipped += 1;
                continue;
            }
            let title = if seed.title.trim().is_empty() {
                title_from_url(&url)
            } else {
                seed.title.trim().to_string()
            };
            self.bookmarks.push(Bookmark {
                id: store::new_id("b"),
                title,
                url,
                added_at: now,
            });
            bookmarks_added += 1;
        }

        for seed in payload.history {
            let url = clean_url(&seed.url);
            if !is_web_url(&url) {
                skipped += 1;
                continue;
            }
            let title = if seed.title.trim().is_empty() {
                title_from_url(&url)
            } else {
                seed.title.trim().to_string()
            };
            let visited_at = if seed.visited_at > 0 { seed.visited_at } else { now };
            let visits = seed.visit_count.max(1);
            if let Some(entry) = self.history.iter_mut().find(|h| h.url == url) {
                let newer_time = visited_at > entry.visited_at;
                let more_visits = visits > entry.visit_count;
                if newer_time {
                    entry.visited_at = visited_at;
                }
                if more_visits {
                    entry.visit_count = visits;
                }
                if entry.title.trim().is_empty() || entry.title == entry.url {
                    entry.title = title;
                    history_changed = true;
                }
                if newer_time || more_visits {
                    history_changed = true;
                }
                skipped += 1;
            } else {
                self.history.push(HistoryEntry {
                    id: store::new_id("h"),
                    title,
                    url,
                    favicon: None,
                    visited_at,
                    visit_count: visits,
                });
                history_added += 1;
                history_changed = true;
            }
        }

        if bookmarks_added > 0 {
            self.storage.save_bookmarks(&self.bookmarks);
        }
        if history_changed {
            self.history.sort_by(|a, b| b.visited_at.cmp(&a.visited_at));
            self.history.truncate(2500);
            self.history_rev = self.history_rev.wrapping_add(1);
            self.dirty_history = true;
        }
        let _ = now;
        ImportDone {
            id: id.to_string(),
            bookmarks_added,
            history_added,
            skipped,
            message: format!(
                "{} favoritos y {} páginas de historial importados ({} ya existían).",
                bookmarks_added, history_added, skipped
            ),
        }
    }

    fn finish_import(&mut self, done: ImportDone) {
        self.flush_dirty();
        if self.overlay_open {
            self.send_history();
        }
        self.push_state();
        self.call_chrome("onImportDone", &json!(done));
        if done.bookmarks_added > 0 || done.history_added > 0 {
            self.toast(&done.message, "success");
        } else {
            self.toast("No había datos nuevos que importar.", "info");
        }
    }

    fn choose_import_file(&mut self) {
        let picked = rfd::FileDialog::new()
            .add_filter("Favoritos HTML", &["html", "htm"])
            .set_title("Elegir favoritos exportados (.html)")
            .pick_file();
        if let Some(path) = picked {
            self.import_html_file(path);
        }
    }

    fn choose_download_dir(&mut self) {
        let picked = rfd::FileDialog::new()
            .set_title("Elegir carpeta de descargas")
            .pick_folder();
        if let Some(dir) = picked {
            self.settings.download_dir = dir.to_string_lossy().to_string();
            self.apply_download_dir();
            self.storage.save_settings(&self.settings);
            self.push_state();
            self.toast("Carpeta de descargas actualizada.", "success");
        }
    }

    fn reset_download_dir(&mut self) {
        self.settings.download_dir.clear();
        self.apply_download_dir();
        self.storage.save_settings(&self.settings);
        self.push_state();
        self.toast("Se usará la carpeta Descargas del sistema.", "info");
    }

    fn apply_download_dir(&self) {
        if let Ok(mut guard) = self.download_dir.lock() {
            *guard = store::resolve_download_dir(&self.settings);
        }
    }

    // -----------------------------------------------------------------------
    // Actualizador (GitHub Releases)
    // -----------------------------------------------------------------------

    fn spawn_update_check(&mut self, manual: bool) {
        if self.private {
            if manual {
                self.toast("Las ventanas privadas no buscan actualizaciones.", "info");
            }
            return;
        }
        if matches!(self.update.status.as_str(), "checking" | "downloading" | "applying") {
            return;
        }
        if !manual && !self.settings.auto_check_updates {
            return;
        }
        self.update.status = "checking".into();
        self.update.error.clear();
        self.update_manual_check = manual;
        self.push_state();
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let result = updater::check();
            let _ = proxy.send_event(AppEvent::UpdateChecked(result));
        });
    }

    fn handle_update_checked(&mut self, result: ReleaseCheck) {
        let manual = self.update_manual_check;
        self.update_manual_check = false;
        match result {
            ReleaseCheck::Available(info) => {
                let dll_mode = self.update.mode == "dll";
                self.update.status = "available".into();
                self.update.latest_version = info.version.clone();
                self.update.notes = info.notes.clone();
                self.update.published_at = info.published_at.clone();
                self.update.html_url = info.html_url.clone();
                self.update.error.clear();
                if dll_mode {
                    self.update.asset_name = if info.dll_url.is_some() { "vela.dll".into() } else { "Vela-windows-x64.zip".into() };
                    self.update.asset_size = if info.dll_url.is_some() { info.dll_size } else { info.zip_size };
                    self.update.can_self_update = info.dll_url.is_some();
                } else {
                    self.update.asset_name = "Vela-windows-x64.zip".into();
                    self.update.asset_size = info.zip_size;
                    self.update.can_self_update = info.zip_url.is_some();
                }
                let version = info.version.clone();
                self.update_release = Some(info);
                self.update_artifact = None;
                if manual || !self.update_auto_prompted {
                    self.update_auto_prompted = true;
                    self.toast(
                        &format!("Vela {version} está disponible. Ajustes → Actualizaciones para instalarla."),
                        "info",
                    );
                }
            }
            ReleaseCheck::UpToDate { latest } => {
                self.update.status = "uptodate".into();
                self.update.latest_version = latest;
                self.update.error.clear();
                self.update_release = None;
                self.update_artifact = None;
                if manual {
                    self.toast("Vela está actualizado. No hay versiones nuevas.", "success");
                }
            }
            ReleaseCheck::Error(err) => {
                self.update.status = "error".into();
                self.update.error = err.clone();
                if manual {
                    self.toast(&format!("No se pudo comprobar la actualización: {err}"), "error");
                }
            }
        }
        self.push_state();
    }

    fn spawn_update_download(&mut self) {
        if self.private || self.update.status == "downloading" || self.update.status == "applying" {
            return;
        }
        let Some(info) = self.update_release.clone() else {
            self.toast("Primero busca actualizaciones.", "info");
            return;
        };
        if !self.update.can_self_update {
            self.toast("Esta release no publica el archivo necesario para actualizar automáticamente.", "warn");
            return;
        }
        self.update.status = "downloading".into();
        self.update.error.clear();
        self.update_artifact = None;
        self.push_state();
        let proxy = self.proxy.clone();
        let dll_mode = self.update.mode == "dll";
        std::thread::spawn(move || {
            let result = updater::download(&info, dll_mode);
            let _ = proxy.send_event(AppEvent::UpdateDownloaded(result));
        });
    }

    fn handle_update_downloaded(&mut self, result: DownloadResult) {
        match result {
            DownloadResult::Ready(artifact) => {
                self.update.status = "ready".into();
                self.update.error.clear();
                self.update.asset_name = if artifact.kind == "dll" { "vela.dll".into() } else { "Vela-windows-x64.zip".into() };
                self.update.asset_size = artifact.size;
                self.update_artifact = Some(artifact);
                self.toast("Actualización descargada. Pulsa «Reiniciar e instalar».", "success");
            }
            DownloadResult::Error(err) => {
                self.update.status = if self.update_release.is_some() { "available".into() } else { "error".into() };
                self.update.error = err.clone();
                self.toast(&format!("No se pudo descargar la actualización: {err}"), "error");
            }
        }
        self.push_state();
    }

    fn apply_update(&mut self) {
        if self.private || self.update.status != "ready" {
            return;
        }
        let Some(artifact) = self.update_artifact.clone() else {
            self.toast("No hay ninguna actualización descargada.", "info");
            return;
        };
        self.update.status = "applying".into();
        self.update.error.clear();
        self.push_state();
        match updater::apply(&artifact) {
            Ok(_old_backup) => {
                // En .exe relanza el nuevo Vela.exe; en lanzador local relanza el host
                // con VELA_HOST_SCRIPT. Ambos conservan el perfil activo.
                let args = vec!["--profile".to_string(), self.profile_id.clone()];
                match self.spawn_vela(&args) {
                    Ok(_) => {
                        self.quitting = true;
                    }
                    Err(err) => {
                        self.update.status = "ready".into();
                        self.update.error = format!("No se pudo reiniciar automáticamente: {err}");
                        self.toast("Actualización aplicada, pero reinicia Vela manualmente.", "warn");
                        self.push_state();
                    }
                }
            }
            Err(err) => {
                self.update.status = "ready".into();
                self.update.error = err.clone();
                self.toast(&format!("No se pudo aplicar la actualización: {err}"), "error");
                self.push_state();
            }
        }
    }

    fn export_bookmarks(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("HTML", &["html", "htm"])
            .set_file_name("vela-favoritos.html")
            .set_title("Exportar favoritos de Vela")
            .save_file()
        else {
            return;
        };
        match fs::write(&path, bookmarks_to_html(&self.bookmarks)) {
            Ok(_) => self.toast("Favoritos exportados en HTML. Puedes importarlos en otro navegador.", "success"),
            Err(e) => self.toast(&format!("No se pudieron exportar los favoritos: {e}"), "error"),
        }
    }

    fn export_backup(&mut self) {
        let default_name = format!("vela-copia-{}.zip", chrono::Local::now().format("%Y%m%d"));
        let Some(path) = rfd::FileDialog::new()
            .add_filter("ZIP", &["zip"])
            .set_file_name(&default_name)
            .set_title("Exportar copia de seguridad de Vela")
            .save_file()
        else {
            return;
        };
        let registry = self.storage.global_root.join("profiles.json");
        match write_profile_backup(&registry, &self.storage.root_dir(), &path) {
            Ok(_) => self.toast("Copia de seguridad del perfil creada.", "success"),
            Err(e) => self.toast(&format!("No se pudo crear la copia: {e}"), "error"),
        }
    }

    fn bg_file_path(&self) -> PathBuf {
        self.storage.root_dir().join("newtab-bg.img")
    }

    /// Elige una imagen local como fondo de la nueva pestaña y la copia al
    /// perfil (sigue disponible aunque se mueva o borre el archivo original).
    fn choose_newtab_bg(&mut self) {
        let picked = rfd::FileDialog::new()
            .add_filter("Imágenes", &["png", "jpg", "jpeg", "webp", "gif", "bmp"])
            .set_title("Elegir fondo para la nueva pestaña")
            .pick_file();
        let Some(path) = picked else { return };
        let meta = match fs::metadata(&path) {
            Ok(m) => m,
            Err(e) => {
                self.toast(&format!("No se pudo leer la imagen: {e}"), "error");
                return;
            }
        };
        if meta.len() > 16 * 1024 * 1024 {
            self.toast("La imagen es demasiado grande (máximo 16 MB).", "warn");
            return;
        }
        let bytes = match fs::read(&path) {
            Ok(b) => b,
            Err(e) => {
                self.toast(&format!("No se pudo abrir la imagen: {e}"), "error");
                return;
            }
        };
        let target = self.bg_file_path();
        if let Some(dir) = target.parent() {
            let _ = fs::create_dir_all(dir);
        }
        if let Err(e) = fs::write(&target, &bytes) {
            self.toast(&format!("No se pudo guardar el fondo: {e}"), "error");
            return;
        }
        self.settings.newtab_bg = "image".into();
        self.storage.save_settings(&self.settings);
        self.newtab_bg_rev = self.newtab_bg_rev.wrapping_add(1);
        self.push_state();
        self.toast("Fondo de nueva pestaña actualizado.", "success");
    }

    fn remove_newtab_bg(&mut self) {
        let target = self.bg_file_path();
        let _ = fs::remove_file(&target);
        if self.settings.newtab_bg == "image" {
            self.settings.newtab_bg = "default".into();
            self.storage.save_settings(&self.settings);
        }
        self.newtab_bg_rev = self.newtab_bg_rev.wrapping_add(1);
        self.push_state();
        self.toast("Imagen de fondo eliminada.", "info");
    }

    fn open_external(&self, url: &str) {
        let trimmed = url.trim();
        if trimmed.is_empty() {
            return;
        }
        // Solo se delegan esquemas externos conocidos; nunca javascript: ni data:.
        let lower = trimmed.to_ascii_lowercase();
        let allowed = lower.starts_with("mailto:")
            || lower.starts_with("tel:")
            || lower.starts_with("magnet:")
            || lower.starts_with("ms-windows-store:")
            || lower.starts_with("ms-settings:")
            || lower.starts_with("steam:")
            || lower.starts_with("zoommtg:")
            || lower.starts_with("slack:")
            || lower.starts_with("discord:")
            || lower.starts_with("vscode:")
            || lower.starts_with("spotify:")
            || lower.starts_with("tg:")
            || lower.starts_with("whatsapp:")
            || (lower.starts_with("http://") || lower.starts_with("https://"));
        if !allowed {
            self.toast("Esquema externo no permitido.", "warn");
            return;
        }
        if let Err(err) = open::that_detached(trimmed) {
            self.toast(&format!("No se pudo abrir el enlace externo: {err}"), "error");
        }
    }

    // -----------------------------------------------------------------------
    // Ajustes
    // -----------------------------------------------------------------------

    fn update_settings(&mut self, patch: &Value, window: &Window) {
        let mut changed_theme = false;
        if let Some(obj) = patch.as_object() {
            if let Some(v) = obj.get("theme").and_then(Value::as_str) {
                if matches!(v, "dark" | "light" | "system") && self.settings.theme != v {
                    self.settings.theme = v.to_string();
                    changed_theme = true;
                }
            }
            if let Some(v) = obj.get("accent").and_then(Value::as_str) {
                if matches!(v, "amber" | "mint" | "sky" | "rose" | "violet") {
                    self.settings.accent = v.to_string();
                }
            }
            if let Some(v) = obj.get("search_engine").and_then(Value::as_str) {
                if ENGINES.iter().any(|e| e.id == v) {
                    self.settings.search_engine = v.to_string();
                }
            }
            if let Some(v) = obj.get("newtab_style").and_then(Value::as_str) {
                if matches!(v, "editorial" | "minimal") {
                    self.settings.newtab_style = v.to_string();
                }
            }
            if let Some(v) = obj.get("newtab_bg").and_then(Value::as_str) {
                if matches!(v, "default" | "aurora" | "waves" | "particles" | "stars" | "grid" | "image") {
                    self.settings.newtab_bg = v.to_string();
                }
            }
            if let Some(v) = obj.get("newtab_bg_dim").and_then(Value::as_u64) {
                self.settings.newtab_bg_dim = v.min(80) as u8;
            }
            if let Some(v) = obj.get("download_dir").and_then(Value::as_str) {
                self.settings.download_dir = v.trim().to_string();
            }
            for key in [
                "shield_enabled",
                "strict_tracking",
                "restore_session",
                "send_dnt",
                "https_only",
                "show_top_sites",
                "show_newtab_stats",
                "show_bookmarks_bar",
                "newtab_bg_animated",
                "new_tab_after_current",
                "alt_tab_tabs",
                "animations",
                "suggest_tabs",
                "suggest_bookmarks",
                "suggest_history",
                "suggest_sites",
                "auto_check_updates",
            ] {
                if let Some(v) = obj.get(key).and_then(Value::as_bool) {
                    match key {
                        "shield_enabled" => self.settings.shield_enabled = v,
                        "strict_tracking" => self.settings.strict_tracking = v,
                        "restore_session" => self.settings.restore_session = v,
                        "send_dnt" => self.settings.send_dnt = v,
                        "https_only" => self.settings.https_only = v,
                        "show_top_sites" => self.settings.show_top_sites = v,
                        "show_newtab_stats" => self.settings.show_newtab_stats = v,
                        "show_bookmarks_bar" => self.settings.show_bookmarks_bar = v,
                        "newtab_bg_animated" => self.settings.newtab_bg_animated = v,
                        "new_tab_after_current" => self.settings.new_tab_after_current = v,
                        "alt_tab_tabs" => self.settings.alt_tab_tabs = v,
                        "animations" => self.settings.animations = v,
                        "suggest_tabs" => self.settings.suggest_tabs = v,
                        "suggest_bookmarks" => self.settings.suggest_bookmarks = v,
                        "suggest_history" => self.settings.suggest_history = v,
                        "suggest_sites" => self.settings.suggest_sites = v,
                        "auto_check_updates" => self.settings.auto_check_updates = v,
                        _ => {}
                    }
                }
            }
        }

        self.storage.save_settings(&self.settings);
        self.global_privacy
            .enabled
            .store(self.settings.shield_enabled, Ordering::Relaxed);
        self.global_privacy
            .send_dnt
            .store(self.settings.send_dnt, Ordering::Relaxed);
        self.global_privacy
            .https_only
            .store(self.settings.https_only, Ordering::Relaxed);
        self.apply_download_dir();

        if changed_theme {
            let dark = resolve_dark(&self.settings.theme, window);
            window.set_theme(tao_theme(&self.settings.theme));
            let _ = self.chrome.set_theme(wry_theme(dark));
            let _ = self.chrome.set_background_color(bg_rgba(dark));
            for tab in &self.tabs {
                if let Some(wv) = &tab.webview {
                    let _ = wv.set_theme(wry_theme(dark));
                    let _ = wv.set_background_color(bg_rgba(dark));
                }
            }
            if let Some(pwv) = &self.panel_wv {
                let _ = pwv.set_theme(wry_theme(dark));
                let _ = pwv.set_background_color(bg_rgba(dark));
            }
        }
        if let Err(err) = privacy::apply_tracking_prevention(&self.chrome, self.settings.strict_tracking) {
            eprintln!("[vela] {err}");
        }
        self.sync_shield_flags();
        self.dirty_session = true;
        self.relayout(window, false);
        self.push_state();
    }

    fn reset_settings(&mut self, window: &Window) {
        self.settings = Settings::default();
        self.storage.save_settings(&self.settings);
        self.global_privacy
            .enabled
            .store(self.settings.shield_enabled, Ordering::Relaxed);
        self.global_privacy
            .send_dnt
            .store(self.settings.send_dnt, Ordering::Relaxed);
        self.global_privacy
            .https_only
            .store(self.settings.https_only, Ordering::Relaxed);
        self.apply_download_dir();
        let dark = resolve_dark(&self.settings.theme, window);
        window.set_theme(tao_theme(&self.settings.theme));
        let _ = self.chrome.set_theme(wry_theme(dark));
        let _ = self.chrome.set_background_color(bg_rgba(dark));
        for tab in &self.tabs {
            if let Some(wv) = &tab.webview {
                let _ = wv.set_theme(wry_theme(dark));
                let _ = wv.set_background_color(bg_rgba(dark));
            }
        }
        let _ = privacy::apply_tracking_prevention(&self.chrome, self.settings.strict_tracking);
        self.sync_shield_flags();
        self.dirty_session = true;
        self.relayout(window, false);
        self.push_state();
        self.toast("Ajustes restablecidos a los valores de fábrica.", "success");
    }

    fn set_find_open(&mut self, window: &Window, open: bool) {
        self.find_open = open;
        if open {
            self.overlay_open = false;
        }
        self.relayout(window, open);
        self.push_state();
        if open {
            let _ = self.chrome.focus();
            self.command("focus_find", json!({}));
        }
    }

    // -----------------------------------------------------------------------
    // Eventos
    // -----------------------------------------------------------------------

    pub fn handle_event(&mut self, event: AppEvent, window: &Window) {
        match event {
            AppEvent::ChromeIpc(raw) => self.handle_chrome_ipc(&raw, window),
            AppEvent::PanelIpc(raw) => self.handle_panel_ipc(&raw, window),
            AppEvent::ContentIpc(tab_id, raw) => self.handle_content_ipc(tab_id, &raw, window),
            AppEvent::PageLoad {
                tab_id,
                started,
                url,
            } => self.handle_page_load(tab_id, started, &url, window),
            AppEvent::TitleChanged { tab_id, title } => {
                self.handle_title(tab_id, &title);
            }
            AppEvent::NavigateRequested { tab_id, url } => {
                self.handle_navigate_requested(tab_id, &url);
            }
            AppEvent::NewTab { url } => {
                let lower = url.to_ascii_lowercase();
                if lower == "about:blank" || lower.is_empty() {
                    self.open_new_tab(None, true, window);
                } else if lower.starts_with("http://")
                    || lower.starts_with("https://")
                    || lower.starts_with("file://")
                {
                    self.open_new_tab(Some(url), true, window);
                } else {
                    self.open_external(&url);
                }
            }
            AppEvent::DownloadStarted {
                id,
                url,
                filename,
                path,
            } => {
                self.downloads.insert(
                    0,
                    DownloadItem {
                        id,
                        url,
                        filename: filename.clone(),
                        path,
                        state: "downloading".into(),
                        started_at: store::now_secs(),
                        finished_at: None,
                    },
                );
                while self.downloads.len() > 60 {
                    self.downloads.pop();
                }
                self.storage.save_downloads(&self.downloads);
                if is_dangerous_filename(&filename) {
                    self.toast(
                        &format!("Atención: {filename} es un ejecutable o script. No lo abras si no confías en el sitio."),
                        "warn",
                    );
                } else {
                    self.toast(&format!("Descargando {filename}…"), "info");
                }
                self.push_state();
            }
            AppEvent::DownloadFinished {
                url,
                path,
                success,
            } => {
                let mut name = String::new();
                if let Some(item) = self
                    .downloads
                    .iter_mut()
                    .find(|d| d.url == url && d.state == "downloading")
                {
                    item.state = if success { "done".into() } else { "failed".into() };
                    item.finished_at = Some(store::now_secs());
                    if let Some(p) = &path {
                        item.path = p.clone();
                        if let Some(fname) = PathBuf::from(p).file_name().and_then(|s| s.to_str()) {
                            item.filename = fname.to_string();
                        }
                    }
                    name = item.filename.clone();
                }
                self.storage.save_downloads(&self.downloads);
                if success {
                    self.toast(&format!("Descarga completada: {name}"), "success");
                } else {
                    self.toast("La descarga no se pudo completar.", "error");
                }
                self.push_state();
            }
            AppEvent::Blocked { tab_id } => {
                if let Some(idx) = self.tab_index(tab_id) {
                    self.sync_blocked_delta(idx);
                    self.push_state();
                }
            }
            AppEvent::PermissionDenied { kind } => {
                self.toast(
                    &format!("Permiso denegado por privacidad: {kind}."),
                    "warn",
                );
            }
            AppEvent::OpenExternal { url } => {
                self.open_external(&url);
            }
            AppEvent::HttpsUpgrade { tab_id, url } => {
                if let Some(idx) = self.tab_index(tab_id) {
                    if let Some(wv) = &self.tabs[idx].webview {
                        let _ = wv.load_url(&url);
                    }
                    self.tabs[idx].url = url;
                    self.tabs[idx].loading = true;
                    self.dirty_session = true;
                    self.push_state();
                }
            }
            AppEvent::UpdateChecked(result) => self.handle_update_checked(result),
            AppEvent::UpdateDownloaded(result) => self.handle_update_downloaded(result),
            AppEvent::FullScreenChanged { tab_id, fullscreen } => {
                let active_id = self.active_tab_id();
                if fullscreen {
                    if tab_id == active_id {
                        self.fullscreen_tab = Some(tab_id);
                        self.overlay_open = false;
                        self.switcher_open = false;
                        self.find_open = false;
                    }
                } else if self.fullscreen_tab == Some(tab_id) {
                    self.fullscreen_tab = None;
                }
                self.relayout(window, false);
                self.push_state();
            }
            AppEvent::AltTab { backwards } => {
                if self.settings.alt_tab_tabs {
                    self.cycle_tab(if backwards { -1 } else { 1 }, window);
                }
            }
        }
    }

    fn handle_page_load(&mut self, tab_id: u64, started: bool, url: &str, window: &Window) {
        let Some(idx) = self.tab_index(tab_id) else {
            return;
        };
        if started {
            let clean = clean_url(url);
            let previous_url = self.tabs[idx].url.clone();
            let changed = clean != previous_url;
            if !clean.is_empty() && clean != "about:blank" {
                self.tabs[idx].url = clean.clone();
            }
            if self.tabs[idx].title.is_empty() || self.tabs[idx].title == "Nueva pestaña" {
                self.tabs[idx].title = title_from_url(&self.tabs[idx].url);
            }
            self.tabs[idx].loading = true;
            self.tabs[idx].reader = false;
            self.tabs[idx].can_reader = false;
            if changed || self.tabs[idx].blocked > 0 || self.tabs[idx].privacy.blocked_count() > 0 {
                self.tabs[idx].privacy.reset_page();
                self.tabs[idx].blocked = 0;
            }
            self.sync_shield_flags();
            self.dirty_session = true;
            self.push_state();
            let _ = window;
        } else {
            let clean = clean_url(url);
            if !clean.is_empty() && clean != "about:blank" {
                self.tabs[idx].url = clean;
            }
            self.tabs[idx].loading = false;
            self.tabs[idx].reader = false;
            self.sync_tab_buttons(idx);
            self.sync_shield_flags();
            self.sync_blocked_delta(idx);
            if self.tabs[idx].favicon.is_none() {
                self.tabs[idx].favicon = default_favicon(&self.tabs[idx].url);
            }
            if self.tabs[idx].title.is_empty() || self.tabs[idx].title == "Nueva pestaña" {
                self.tabs[idx].title = title_from_url(&self.tabs[idx].url);
            }
            self.remember_history(idx);
            if self.overlay_open {
                self.send_history();
            }
            self.dirty_session = true;
            self.push_state();
        }
    }

    fn handle_title(&mut self, tab_id: u64, title: &str) {
        let Some(idx) = self.tab_index(tab_id) else {
            return;
        };
        let clean_title = title.trim();
        let new_title = if clean_title.is_empty() {
            title_from_url(&self.tabs[idx].url)
        } else {
            clean_title.to_string()
        };
        if self.tabs[idx].title == new_title {
            return;
        }
        self.tabs[idx].title = new_title.clone();
        if !self.private && is_web_url(&self.tabs[idx].url) {
            let url = self.tabs[idx].url.clone();
            if update_history_title(&mut self.history, &url, &new_title) {
                self.history_rev = self.history_rev.wrapping_add(1);
                self.dirty_history = true;
                if self.overlay_open {
                    self.send_history();
                }
            }
        }
        self.push_state();
    }

    fn handle_navigate_requested(&mut self, tab_id: u64, url: &str) {
        let Some(idx) = self.tab_index(tab_id) else {
            return;
        };
        let clean = clean_url(url);
        if clean.is_empty() || clean == "about:blank" {
            return;
        }
        if self.tabs[idx].url == clean && self.tabs[idx].loading {
            return;
        }
        self.tabs[idx].url = clean;
        self.tabs[idx].loading = true;
        self.tabs[idx].reader = false;
        if self.tabs[idx].title.is_empty() || self.tabs[idx].title == "Nueva pestaña" {
            self.tabs[idx].title = title_from_url(&self.tabs[idx].url);
        }
        self.sync_shield_flags();
        self.dirty_session = true;
        self.push_state();
    }

    fn handle_content_ipc(&mut self, tab_id: u64, raw: &str, window: &Window) {
        let Some(idx) = self.tab_index(tab_id) else {
            return;
        };
        let Ok(value) = serde_json::from_str::<Value>(raw) else {
            return;
        };
        let typ = value.get("type").and_then(Value::as_str).unwrap_or("");
        match typ {
            "shortcut" => {
                let action = value.get("action").and_then(Value::as_str).unwrap_or("");
                if !action.is_empty() {
                    self.dispatch_shortcut(action, window);
                }
            }
            "open_tab" => {
                let url = value.get("url").and_then(Value::as_str).unwrap_or("");
                let background = value.get("background").and_then(Value::as_bool).unwrap_or(false);
                if !url.is_empty() {
                    self.open_new_tab(Some(url.to_string()), !background, window);
                }
            }
            "meta" => {
                let mut changed = false;
                if let Some(fav) = value.get("favicon").and_then(Value::as_str) {
                    if !fav.is_empty()
                        && (fav.starts_with("http://")
                            || fav.starts_with("https://")
                            || fav.starts_with("data:image/"))
                        && self.tabs[idx].favicon.as_deref() != Some(fav)
                    {
                        self.tabs[idx].favicon = Some(fav.to_string());
                        changed = true;
                        let url = self.tabs[idx].url.clone();
                        if !self.private && is_web_url(&url) {
                            if update_history_favicon(&mut self.history, &url, fav) {
                                self.dirty_history = true;
                                self.history_rev = self.history_rev.wrapping_add(1);
                            }
                        }
                    }
                }
                if let Some(can) = value.get("canReader").and_then(Value::as_bool) {
                    if self.tabs[idx].can_reader != can {
                        self.tabs[idx].can_reader = can;
                        changed = true;
                    }
                }
                if changed {
                    self.push_state();
                }
            }
            "navigate" => {
                let url = value.get("url").and_then(Value::as_str).unwrap_or("");
                let title = value.get("title").and_then(Value::as_str).unwrap_or("");
                let clean = clean_url(url);
                if clean.is_empty() || !(clean.starts_with("http://") || clean.starts_with("https://") || clean.starts_with("file://")) {
                    return;
                }
                let before = self.tabs[idx].url.clone();
                if before != clean {
                    self.tabs[idx].url = clean.clone();
                    self.sync_tab_buttons(idx);
                    self.sync_shield_flags();
                    if !self.private && is_web_url(&clean) {
                        let prev_no_hash = strip_fragment(&self.tabs[idx].last_recorded_url);
                        let new_no_hash = strip_fragment(&clean);
                        if prev_no_hash != new_no_hash {
                            if !title.trim().is_empty() {
                                self.tabs[idx].title = title.trim().to_string();
                            }
                            self.remember_history(idx);
                            if self.overlay_open {
                                self.send_history();
                            }
                        } else if !title.trim().is_empty() {
                            self.tabs[idx].title = title.trim().to_string();
                        }
                    }
                    self.dirty_session = true;
                    self.push_state();
                } else if !title.trim().is_empty() && self.tabs[idx].title != title.trim() {
                    self.tabs[idx].title = title.trim().to_string();
                    if !self.private && is_web_url(&clean) {
                        if update_history_title(&mut self.history, &clean, title) {
                            self.history_rev = self.history_rev.wrapping_add(1);
                            self.dirty_history = true;
                            if self.overlay_open {
                                self.send_history();
                            }
                        }
                    }
                    self.push_state();
                }
            }
            "reader_state" => {
                let open = value.get("open").and_then(Value::as_bool).unwrap_or(false);
                self.apply_reader_state(idx, open);
            }
            "toast" => {
                let message = value.get("message").and_then(Value::as_str).unwrap_or("");
                let tone = value.get("tone").and_then(Value::as_str).unwrap_or("info");
                if !message.is_empty() {
                    self.toast(message, tone);
                }
            }
            "find_result" => {
                let payload = json!({
                    "count": value.get("count").and_then(Value::as_u64).unwrap_or(0),
                    "index": value.get("index").and_then(Value::as_u64).unwrap_or(0),
                    "approximate": value.get("approximate").and_then(Value::as_bool).unwrap_or(false),
                });
                let data = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".into());
                self.eval_chrome(&format!(
                    "window.__vela && window.__vela.onFindResult && window.__vela.onFindResult({data});"
                ));
            }
            _ => {}
        }
    }

    fn dispatch_shortcut(&mut self, action: &str, window: &Window) {
        match action {
            "new_tab" => self.open_new_tab(None, true, window),
            "close_tab" => {
                let id = self.active_tab_id();
                self.close_tab(Some(id), window);
            }
            "reopen_tab" => self.reopen_closed_tab(window),
            "next_tab" => self.cycle_tab(1, window),
            "prev_tab" => self.cycle_tab(-1, window),
            "back" => self.go_back(),
            "forward" => self.go_forward(),
            "reload" => self.reload_active(),
            "stop" => self.stop_active(),
            "toggle_bookmark" => self.toggle_bookmark(),
            "focus_url" => self.open_omnibox(window),
            "commands" => self.open_panel_request("commands", None, false, window),
            "history" => self.open_panel_request("history", None, false, window),
            "bookmarks" => self.open_panel_request("bookmarks", None, false, window),
            "downloads" => self.open_panel_request("downloads", None, false, window),
            "settings" => self.open_panel_request("settings", None, false, window),
            "clear_data" => self.open_panel_request("settings", Some("privacy".into()), false, window),
            "shield" => self.open_panel_request("shield", None, false, window),
            "shortcuts" => self.open_panel_request("shortcuts", None, false, window),
            "profiles" => self.open_panel_request("profiles", None, false, window),
            "import" => self.open_panel_request("import", None, false, window),
            "find" => self.open_find(window),
            "fullscreen" => self.dispatch_shortcut("toggle_fullscreen", window),
            "switcher_end" => self.dispatch_shortcut("switcher_end", window),
            "find_next" => {
                if self.find_open {
                    if let Some((query, backwards)) = self.last_find.clone() {
                        if let Some(wv) = self.active_webview() {
                            let _ = wv.evaluate_script(&scripts::find_js(&query, backwards));
                        }
                    } else {
                        self.command("focus_find", json!({}));
                    }
                } else {
                    self.open_find(window);
                }
            }
            "zoom_in" => self.adjust_zoom("in"),
            "zoom_out" => self.adjust_zoom("out"),
            "zoom_reset" => self.adjust_zoom("reset"),
            "print" => {
                if let Some(wv) = self.active_webview() {
                    let _ = wv.print();
                }
            }
            "private_window" => self.open_private_window(),
            "toggle_reader" => self.toggle_reader(window),
            "toggle_fullscreen" => {
                if self.window_fullscreen || self.fullscreen_tab.is_some() {
                    self.window_fullscreen = false;
                    if let Some(id) = self.fullscreen_tab.take() {
                        if let Some(wv) = self.find_webview(id) {
                            let _ = wv.evaluate_script(JS_EXIT_FULLSCREEN);
                        }
                    }
                } else {
                    self.window_fullscreen = true;
                }
                self.relayout(window, true);
                self.push_state();
            }
            "switcher_end" => {
                if self.switcher_open {
                    self.switcher_open = false;
                    self.relayout(window, true);
                    self.push_state();
                }
            }
            _ if action.starts_with("tab_") => {
                if let Ok(n) = action[4..].parse::<usize>() {
                    if n >= 1 && n <= self.tabs.len() {
                        let id = self.tabs[n - 1].id;
                        self.activate_tab(id, window);
                    }
                }
            }
            _ => {}
        }
    }

    fn handle_chrome_ipc(&mut self, raw: &str, window: &Window) {
        let Ok(value) = serde_json::from_str::<Value>(raw) else {
            return;
        };
        let cmd = value.get("cmd").and_then(Value::as_str).unwrap_or("");
        match cmd {
            "ready" => {
                self.chrome_ready = true;
                self.relayout(window, true);
                self.send_init();
                if !self.private && self.settings.auto_check_updates && self.update.status == "idle" {
                    self.spawn_update_check(false);
                }
            }
            "navigate" => {
                let text = value.get("text").and_then(Value::as_str).unwrap_or("");
                self.navigate_active(text, window);
            }
            "new_tab" => {
                let url = value.get("url").and_then(Value::as_str).map(|s| s.to_string());
                let activate = value.get("activate").and_then(Value::as_bool).unwrap_or(true);
                self.open_new_tab(url, activate, window);
            }
            "activate_tab" => {
                if let Some(id) = value.get("id").and_then(Value::as_u64) {
                    self.activate_tab(id, window);
                }
            }
            "close_tab" => {
                let id = value.get("id").and_then(Value::as_u64);
                self.close_tab(id, window);
            }
            "reorder_tabs" => {
                if let Some(arr) = value.get("ids").and_then(Value::as_array) {
                    let active_id = self.active_tab_id();
                    let mut ordered: Vec<Tab> = Vec::with_capacity(self.tabs.len());
                    let mut rest = std::mem::take(&mut self.tabs);
                    for id in arr.iter().filter_map(Value::as_u64) {
                        if let Some(pos) = rest.iter().position(|t| t.id == id) {
                            ordered.push(rest.remove(pos));
                        }
                    }
                    ordered.extend(rest);
                    self.tabs = ordered;
                    if let Some(pos) = self.tabs.iter().position(|t| t.id == active_id) {
                        self.active = pos;
                    }
                    self.dirty_session = true;
                    self.push_state();
                }
            }
            "back" => self.go_back(),
            "forward" => self.go_forward(),
            "reload" => self.reload_active(),
            "stop" => self.stop_active(),
            "toggle_bookmark" => self.toggle_bookmark(),
            "overlay" => {
                let open = value.get("open").and_then(Value::as_bool).unwrap_or(false);
                if open {
                    let panel = value.get("panel").and_then(Value::as_str).unwrap_or("").to_string();
                    let section = value.get("section").and_then(Value::as_str).map(|s| s.to_string());
                    let create = value.get("create").and_then(Value::as_bool).unwrap_or(false);
                    let active_is_newtab = self.active_tab().map(|t| t.is_newtab()).unwrap_or(true);
                    let use_panel = !panel.is_empty() && panel != "omnibox" && !active_is_newtab;
                    if use_panel {
                        self.overlay_open = true;
                        self.find_open = false;
                        self.switcher_open = false;
                        self.panel_name = panel;
                        self.panel_section = section;
                        self.panel_create = create;
                        self.panel_sheet = true;
                        if let Some(w) = value.get("w").and_then(Value::as_f64) {
                            self.sheet_w = w.clamp(320.0, 1400.0);
                        }
                        if let Some(h) = value.get("h").and_then(Value::as_f64) {
                            self.sheet_h = h.clamp(140.0, 1600.0);
                        }
                        self.ensure_panel_webview(window);
                        self.relayout(window, false);
                        self.push_state();
                        if self.panel_ready {
                            let data = json!({
                                "panel": self.panel_name,
                                "section": self.panel_section,
                                "create": self.panel_create,
                            });
                            self.call_panel_command("open_panel", data);
                        }
                    } else {
                        self.overlay_open = true;
                        self.find_open = false;
                        self.switcher_open = false;
                        self.panel_name = panel;
                        self.panel_section = section;
                        self.panel_create = create;
                        self.hide_panel_webview();
                        self.panel_sheet = value.get("sheet").and_then(Value::as_bool).unwrap_or(true);
                        if let Some(w) = value.get("w").and_then(Value::as_f64) {
                            self.sheet_w = w.clamp(320.0, 1400.0);
                        }
                        if let Some(h) = value.get("h").and_then(Value::as_f64) {
                            self.sheet_h = h.clamp(240.0, 1100.0);
                        }
                        self.relayout(window, false);
                        let _ = self.chrome.focus();
                        self.push_state();
                    }
                } else {
                    self.overlay_open = false;
                    self.panel_sheet = false;
                    self.hide_panel_webview();
                    self.relayout(window, true);
                    self.push_state();
                }
            }
            "switcher_hide" => {
                if self.switcher_open {
                    self.switcher_open = false;
                    self.relayout(window, true);
                    self.push_state();
                }
            }
            "focus_content" => {
                self.overlay_open = false;
                self.switcher_open = false;
                self.panel_sheet = false;
                self.hide_panel_webview();
                self.relayout(window, true);
                self.push_state();
            }
            "choose_newtab_bg" => self.choose_newtab_bg(),
            "remove_newtab_bg" => self.remove_newtab_bg(),
            "open_default_apps" => {
                let _ = open::that_detached("ms-settings:defaultapps");
            }
            "export_bookmarks" => self.export_bookmarks(),
            "export_backup" => self.export_backup(),
            "find_close" => {
                self.set_find_open(window, false);
                self.last_find = None;
                if let Some(wv) = self.active_webview() {
                    let _ = wv.evaluate_script(&scripts::find_js("", false));
                }
            }
            "find" => {
                let query = value.get("query").and_then(Value::as_str).unwrap_or("");
                let backwards = value.get("backwards").and_then(Value::as_bool).unwrap_or(false);
                if !query.is_empty() {
                    self.last_find = Some((query.to_string(), backwards));
                    if let Some(wv) = self.active_webview() {
                        let _ = wv.evaluate_script(&scripts::find_js(query, backwards));
                    }
                } else {
                    self.last_find = None;
                    if let Some(wv) = self.active_webview() {
                        let _ = wv.evaluate_script(&scripts::find_js("", false));
                    }
                }
            }
            "get_history" => self.send_history(),
            "clear_history" => {
                self.history.clear();
                self.history_rev = self.history_rev.wrapping_add(1);
                self.storage.save_history(&self.history);
                self.dirty_history = false;
                self.send_history();
                self.push_state();
                self.toast("Historial borrado.", "success");
            }
            "delete_history" => {
                if let Some(id) = value.get("id").and_then(Value::as_str) {
                    let before = self.history.len();
                    self.history.retain(|h| h.id != id);
                    if self.history.len() != before {
                        self.history_rev = self.history_rev.wrapping_add(1);
                        self.dirty_history = true;
                        self.send_history();
                        self.push_state();
                    }
                }
            }
            "add_bookmark" => {
                let url = value.get("url").and_then(Value::as_str).unwrap_or("").to_string();
                let title = value
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                if is_web_url(&url) && !self.bookmarks.iter().any(|b| b.url == url) {
                    self.bookmarks.push(Bookmark {
                        id: store::new_id("b"),
                        title: if title.trim().is_empty() {
                            title_from_url(&url)
                        } else {
                            title
                        },
                        url,
                        added_at: store::now_secs(),
                    });
                    self.storage.save_bookmarks(&self.bookmarks);
                    self.push_state();
                }
            }
            "remove_bookmark" => {
                if let Some(id) = value.get("id").and_then(Value::as_str) {
                    let before = self.bookmarks.len();
                    self.bookmarks.retain(|b| b.id != id);
                    if self.bookmarks.len() != before {
                        self.storage.save_bookmarks(&self.bookmarks);
                        self.push_state();
                    }
                }
            }
            "update_bookmark" => {
                let id = value.get("id").and_then(Value::as_str).unwrap_or("");
                let title = value.get("title").and_then(Value::as_str).unwrap_or("").trim();
                if let Some(b) = self.bookmarks.iter_mut().find(|b| b.id == id) {
                    if !title.is_empty() {
                        b.title = title.to_string();
                        self.storage.save_bookmarks(&self.bookmarks);
                        self.push_state();
                    }
                }
            }
            "clear_downloads" => {
                self.downloads.retain(|d| d.state == "downloading");
                self.storage.save_downloads(&self.downloads);
                self.push_state();
            }
            "open_downloads_folder" => {
                let dir = store::downloads_dir();
                let _ = fs::create_dir_all(&dir);
                let _ = open::that_detached(dir);
            }
            "open_download" => {
                if let Some(id) = value.get("id").and_then(Value::as_str) {
                    if let Some(item) = self.downloads.iter().find(|d| d.id == id) {
                        let p = PathBuf::from(&item.path);
                        if p.exists() {
                            let _ = open::that_detached(p);
                        } else {
                            self.toast("El archivo ya no existe en disco.", "warn");
                        }
                    }
                }
            }
            "update_settings" => {
                if let Some(patch) = value.get("patch") {
                    self.update_settings(patch, window);
                }
            }
            "reset_settings" => self.reset_settings(window),
            "check_updates" => self.spawn_update_check(true),
            "download_update" => self.spawn_update_download(),
            "apply_update" => self.apply_update(),
            "choose_download_dir" => self.choose_download_dir(),
            "reset_download_dir" => self.reset_download_dir(),
            "get_import_sources" => self.send_import_sources(),
            "import_source" => {
                if let Some(id) = value.get("id").and_then(Value::as_str) {
                    self.import_source(id);
                }
            }
            "choose_import_file" => self.choose_import_file(),
            "import_html_path" => {
                if let Some(path) = value.get("path").and_then(Value::as_str) {
                    if !path.trim().is_empty() {
                        self.import_html_file(PathBuf::from(path));
                    }
                }
            }
            "get_profiles" => self.push_state(),
            "create_profile" => {
                let name = value.get("name").and_then(Value::as_str).unwrap_or("");
                let emoji = value.get("emoji").and_then(Value::as_str).unwrap_or("✦");
                let color = value.get("color").and_then(Value::as_str).unwrap_or("amber");
                self.create_profile(name, emoji, color);
            }
            "update_profile" => {
                let id = value.get("id").and_then(Value::as_str).unwrap_or("");
                let name = value.get("name").and_then(Value::as_str).unwrap_or("");
                let emoji = value.get("emoji").and_then(Value::as_str).unwrap_or("✦");
                let color = value.get("color").and_then(Value::as_str).unwrap_or("amber");
                self.update_profile(id, name, emoji, color, window);
            }
            "delete_profile" => {
                if let Some(id) = value.get("id").and_then(Value::as_str) {
                    self.delete_profile(id);
                }
            }
            "switch_profile" => {
                if let Some(id) = value.get("id").and_then(Value::as_str) {
                    self.switch_profile(id);
                }
            }
            "open_private" => self.open_private_window(),
            "clear_browsing_data" => self.clear_browsing_data(),
            "toggle_site_shield" => {
                let host = value.get("host").and_then(Value::as_str).map(|s| s.to_string());
                self.toggle_site_shield(host);
            }
            "toggle_reader" => self.toggle_reader(window),
            "zoom_in" => self.adjust_zoom("in"),
            "zoom_out" => self.adjust_zoom("out"),
            "zoom_reset" => self.adjust_zoom("reset"),
            "open_external" => {
                if let Some(url) = value.get("url").and_then(Value::as_str) {
                    self.open_external(url);
                }
            }
            "shortcut" => {
                if let Some(action) = value.get("action").and_then(Value::as_str) {
                    self.dispatch_shortcut(action, window);
                }
            }
            "quit" => {
                self.quitting = true;
            }
            _ => {}
        }
    }

    // -----------------------------------------------------------------------
    // Persistencia
    // -----------------------------------------------------------------------

    fn save_session_now(&mut self) {
        if !self.storage.persistent {
            return;
        }
        let session = if self.settings.restore_session {
            Session {
                tabs: self.tabs.iter().map(|t| t.url.clone()).collect(),
                active: self.active,
            }
        } else {
            Session::default()
        };
        self.storage.save_session(&session);
    }

    pub fn flush_dirty(&mut self) {
        if self.dirty_history {
            self.storage.save_history(&self.history);
            self.dirty_history = false;
        }
        if self.dirty_session {
            self.save_session_now();
            self.dirty_session = false;
        }
        if self.dirty_stats && self.last_stats_save.elapsed() > Duration::from_secs(2) {
            self.storage.save_stats(&self.stats);
            self.dirty_stats = false;
            self.last_stats_save = Instant::now();
        }
    }

    pub fn prepare_exit(&mut self) {
        self.flush_all();
        if self.private {
            schedule_private_cleanup(&self.storage.root);
        }
    }

    pub fn flush_all(&mut self) {
        self.storage.save_settings(&self.settings);
        self.storage.save_bookmarks(&self.bookmarks);
        self.storage.save_history(&self.history);
        self.storage.save_downloads(&self.downloads);
        self.storage.save_stats(&self.stats);
        self.save_session_now();
        self.dirty_history = false;
        self.dirty_session = false;
        self.dirty_stats = false;
    }
}

// ---------------------------------------------------------------------------
// Funciones auxiliares
// ---------------------------------------------------------------------------

fn normalize_target(raw: &str, engine_id: &str) -> String {
    let text = raw.trim();
    if text.is_empty() {
        return String::new();
    }
    let lower = text.to_ascii_lowercase();
    if lower == "about:blank" {
        return String::new();
    }
    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("file://") {
        return clean_url(text);
    }
    if lower.starts_with("javascript:") || lower.starts_with("data:") || lower.starts_with("vbscript:") {
        return String::new();
    }
    parse_omnibox(text, engine_id)
}

fn default_favicon(url: &str) -> Option<String> {
    let parsed = url::Url::parse(url).ok()?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return None;
    }
    let host = parsed.host_str()?;
    Some(format!(
        "{}://{}/favicon.ico",
        parsed.scheme(),
        host
    ))
}

/// Programa la limpieza del perfil temporal privado para después de que el
/// proceso de WebView2 termine. El proceso principal sale con `process::exit`,
/// así que no podemos confiar en `Drop` para borrar el directorio.
fn schedule_private_cleanup(root: &std::path::Path) {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let path = root.to_string_lossy().replace('\'', "''");
    // Espera a que el proceso y sus WebView2 terminen, y reintenta el borrado.
    // (No usamos `timeout`: falla si la entrada está redirigida).
    let script = format!(
        "Start-Sleep -Seconds 2; for ($i = 0; $i -lt 10; $i++) {{ if (-not (Test-Path -LiteralPath '{path}')) {{ break }}; Remove-Item -LiteralPath '{path}' -Recurse -Force -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 400 }}"
    );
    let _ = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &script,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

fn strip_fragment(url: &str) -> String {
    match url.find('#') {
        Some(i) => url[..i].to_string(),
        None => url.to_string(),
    }
}

#[allow(dead_code)]
fn _unused_engine_helper() -> &'static str {
    engine_by_id("ddg").name
}
