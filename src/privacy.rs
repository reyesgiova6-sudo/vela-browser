use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use tao::event_loop::EventLoopProxy;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    take_pwstr, ClearBrowsingDataCompletedHandler, ContainsFullScreenElementChangedEventHandler,
    WebResourceRequestedEventHandler,
};
use windows::core::{BOOL, Interface, HSTRING, PCWSTR, PWSTR};
use windows::Win32::System::Com::IStream;
use wry::{WebView, WebViewExtWindows};

use crate::app::AppEvent;
use crate::urls::{base_domain, host_of};

static BLOCKLIST: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    include_str!("../data/blocklist.txt")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect()
});

pub fn blocklist_len() -> usize {
    BLOCKLIST.len()
}

/// Comprueba el dominio y todos sus dominios padre contra la lista local.
pub fn is_tracker_host(host: &str) -> bool {
    let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() || !host.contains('.') {
        return false;
    }
    let mut candidate = host.as_str();
    loop {
        if BLOCKLIST.contains(candidate) {
            return true;
        }
        match candidate.find('.') {
            Some(idx) => {
                candidate = &candidate[idx + 1..];
                if !candidate.contains('.') {
                    break;
                }
            }
            None => break,
        }
    }
    false
}

/// Estado global compartido con los handlers de red.
pub struct GlobalPrivacy {
    pub enabled: AtomicBool,
    /// Enviar cabeceras DNT / Sec-GPC.
    pub send_dnt: AtomicBool,
    /// Modo solo HTTPS: los handlers de navegación suben http:// a https://.
    pub https_only: AtomicBool,
}

impl GlobalPrivacy {
    pub fn new(enabled: bool, send_dnt: bool, https_only: bool) -> Self {
        Self {
            enabled: AtomicBool::new(enabled),
            send_dnt: AtomicBool::new(send_dnt),
            https_only: AtomicBool::new(https_only),
        }
    }
}

/// ¿Se puede subir esta URL http:// a https://? (no para localhost ni IPs locales)
pub fn is_upgradable_http(raw: &str) -> Option<String> {
    let url = url::Url::parse(raw).ok()?;
    if url.scheme() != "http" {
        return None;
    }
    let host = url.host_str()?.to_ascii_lowercase();
    if host == "localhost"
        || host.ends_with(".localhost")
        || host.parse::<std::net::IpAddr>().is_ok()
        || host.starts_with('[')
    {
        return None;
    }
    let mut upgraded = raw.to_string();
    upgraded.replace_range(..7, "https://");
    Some(upgraded)
}

/// Estado de privacidad de una pestaña, compartido con su handler de red.
pub struct TabPrivacy {
    /// El usuario desactivó el escudo para el sitio actual de esta pestaña.
    pub shield_off: AtomicBool,
    pub blocked: AtomicU32,
    pub domains: Mutex<HashMap<String, u32>>,
    pub last_notify: Mutex<Instant>,
}

impl TabPrivacy {
    pub fn new() -> Self {
        Self {
            shield_off: AtomicBool::new(false),
            blocked: AtomicU32::new(0),
            domains: Mutex::new(HashMap::new()),
            last_notify: Mutex::new(Instant::now() - Duration::from_secs(10)),
        }
    }

    pub fn reset_page(&self) {
        self.blocked.store(0, Ordering::Relaxed);
        if let Ok(mut map) = self.domains.lock() {
            map.clear();
        }
    }

    pub fn blocked_count(&self) -> u32 {
        self.blocked.load(Ordering::Relaxed)
    }

    pub fn top_domains(&self, limit: usize) -> Vec<(String, u32)> {
        let mut v: Vec<(String, u32)> = self
            .domains
            .lock()
            .map(|m| m.iter().map(|(k, v)| (k.clone(), *v)).collect())
            .unwrap_or_default();
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        v.truncate(limit);
        v
    }
}

/// Registra el filtro de red de WebView2 y bloquea anuncios/rastreadores.
///
/// Se ejecuta en el hilo de UI de WebView2. Las peticiones bloqueadas reciben
/// una respuesta 403 vacía; las permitidas continúan normalmente.
pub fn attach_blocker(
    webview: &WebView,
    tab_id: u64,
    proxy: EventLoopProxy<AppEvent>,
    global: Arc<GlobalPrivacy>,
    tab: Arc<TabPrivacy>,
) -> Result<(), String> {
    let core = webview.webview();
    let env = webview.environment();

    unsafe {
        let filter = HSTRING::from("*");
        match core.cast::<ICoreWebView2_22>() {
            Ok(webview_22) => {
                webview_22
                    .AddWebResourceRequestedFilterWithRequestSourceKinds(
                        &filter,
                        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                        COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
                    )
                    .map_err(|e| format!("filtro de red: {e}"))?;
            }
            Err(_) => {
                core.AddWebResourceRequestedFilter(
                    &filter,
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                )
                .map_err(|e| format!("filtro de red: {e}"))?;
            }
        }

        let env_for_handler = env.clone();
        let mut token = 0i64;
        let handler = WebResourceRequestedEventHandler::create(Box::new(
            move |_sender, args| {
                let Some(args) = args else {
                    return Ok(());
                };
                let request = args.Request()?;

                let mut raw_uri = PWSTR::null();
                request.Uri(&mut raw_uri)?;
                let uri = take_pwstr(raw_uri);

                // Solo nos interesan recursos web; el protocolo interno de la
                // interfaz (vela.localhost) nunca se toca.
                if !(uri.starts_with("http://") || uri.starts_with("https://")) {
                    return Ok(());
                }
                if uri.starts_with("http://vela.localhost")
                    || uri.starts_with("https://vela.localhost")
                {
                    return Ok(());
                }

                // Señales de privacidad estándar (DNT / Global Privacy Control).
                if global.send_dnt.load(Ordering::Relaxed) {
                    if let Ok(headers) = request.Headers() {
                        let _ = headers.SetHeader(
                            PCWSTR(HSTRING::from("DNT").as_ptr()),
                            PCWSTR(HSTRING::from("1").as_ptr()),
                        );
                        let _ = headers.SetHeader(
                            PCWSTR(HSTRING::from("Sec-GPC").as_ptr()),
                            PCWSTR(HSTRING::from("1").as_ptr()),
                        );
                    }
                }

                if !global.enabled.load(Ordering::Relaxed)
                    || tab.shield_off.load(Ordering::Relaxed)
                {
                    return Ok(());
                }

                let host = host_of(&uri);
                if host.is_empty() || !is_tracker_host(&host) {
                    return Ok(());
                }

                tab.blocked.fetch_add(1, Ordering::Relaxed);
                if let Ok(mut map) = tab.domains.lock() {
                    *map.entry(base_domain(&host)).or_insert(0) += 1;
                }

                let headers = HSTRING::from("Content-Type: text/plain\r\nContent-Length: 0\r\n");
                let reason = HSTRING::from("Forbidden");
                let response = env_for_handler.CreateWebResourceResponse(
                    None::<&IStream>,
                    403,
                    &reason,
                    &headers,
                )?;
                args.SetResponse(&response)?;

                let now = Instant::now();
                let should_notify = match tab.last_notify.lock() {
                    Ok(mut last) => {
                        if now.duration_since(*last) > Duration::from_millis(160) {
                            *last = now;
                            true
                        } else {
                            false
                        }
                    }
                    Err(_) => true,
                };
                if should_notify {
                    let _ = proxy.send_event(AppEvent::Blocked { tab_id });
                }
                Ok(())
            },
        ));

        core.add_WebResourceRequested(&handler, &mut token)
            .map_err(|e| format!("handler de red: {e}"))?;
    }
    Ok(())
}

/// Activa la prevención de rastreo nativa de WebView2 (Edge) en modo estricto
/// o equilibrado. Es una capa adicional a la lista local de dominios.
pub fn apply_tracking_prevention(webview: &WebView, strict: bool) -> Result<(), String> {
    unsafe {
        let core = webview.webview();
        let w13 = core
            .cast::<ICoreWebView2_13>()
            .map_err(|e| format!("perfil WebView2: {e}"))?;
        let profile = w13.Profile().map_err(|e| format!("perfil WebView2: {e}"))?;
        let p3 = profile
            .cast::<ICoreWebView2Profile3>()
            .map_err(|e| format!("perfil WebView2: {e}"))?;
        let level = if strict {
            COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_STRICT
        } else {
            COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_BALANCED
        };
        p3.SetPreferredTrackingPreventionLevel(level)
            .map_err(|e| format!("prevención de rastreo: {e}"))?;
    }
    Ok(())
}

/// Avisa cuando una página entra o sale de pantalla completa (vídeo, juegos,
/// presentaciones…). El anfitrión usa el aviso para poner la ventana en
/// pantalla completa real y ocultar la interfaz de Vela.
pub fn watch_fullscreen(
    webview: &WebView,
    tab_id: u64,
    proxy: EventLoopProxy<AppEvent>,
) -> Result<(), String> {
    unsafe {
        let core = webview.webview();
        let mut token = 0i64;
        core.add_ContainsFullScreenElementChanged(
            &ContainsFullScreenElementChangedEventHandler::create(Box::new(move |sender, _| {
                let Some(sender) = sender else {
                    return Ok(());
                };
                let mut full = BOOL(0);
                let _ = sender.ContainsFullScreenElement(&mut full);
                let _ = proxy.send_event(AppEvent::FullScreenChanged {
                    tab_id,
                    fullscreen: full.as_bool(),
                });
                Ok(())
            })),
            &mut token,
        )
        .map_err(|e| format!("pantalla completa: {e}"))?;
    }
    Ok(())
}

/// Borra cookies, caché, almacenamiento local y demás datos de navegación del perfil.
pub fn clear_browsing_data(webview: &WebView) -> Result<(), String> {
    unsafe {
        let core = webview.webview();
        let w13 = core
            .cast::<ICoreWebView2_13>()
            .map_err(|e| format!("perfil WebView2: {e}"))?;
        let profile = w13.Profile().map_err(|e| format!("perfil WebView2: {e}"))?;
        let p2 = profile
            .cast::<ICoreWebView2Profile2>()
            .map_err(|e| format!("perfil WebView2: {e}"))?;
        p2.ClearBrowsingDataAll(&ClearBrowsingDataCompletedHandler::create(Box::new(|_| Ok(()))))
            .map_err(|e| format!("borrar datos: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bloquea_dominios_conocidos_y_subdominios() {
        assert!(is_tracker_host("google-analytics.com"));
        assert!(is_tracker_host("www.google-analytics.com"));
        assert!(is_tracker_host("region1.google-analytics.com"));
        assert!(is_tracker_host("securepubads.g.doubleclick.net"));
        assert!(!is_tracker_host("example.com"));
        assert!(!is_tracker_host("github.com"));
        assert!(!is_tracker_host("localhost"));
    }

    #[test]
    fn lista_embebida_tiene_tamano_razonable() {
        assert!(blocklist_len() > 50_000);
    }
}
