use serde::Serialize;
use url::Url;

#[derive(Clone, Debug, Serialize)]
pub struct SearchEngine {
    pub id: &'static str,
    pub name: &'static str,
    pub search_url: &'static str,
    pub home_url: &'static str,
}

pub const ENGINES: &[SearchEngine] = &[
    SearchEngine {
        id: "ddg",
        name: "DuckDuckGo",
        search_url: "https://duckduckgo.com/?q={q}",
        home_url: "https://duckduckgo.com/",
    },
    SearchEngine {
        id: "brave",
        name: "Brave Search",
        search_url: "https://search.brave.com/search?q={q}",
        home_url: "https://search.brave.com/",
    },
    SearchEngine {
        id: "startpage",
        name: "Startpage",
        search_url: "https://www.startpage.com/sp/search?query={q}",
        home_url: "https://www.startpage.com/",
    },
    SearchEngine {
        id: "google",
        name: "Google",
        search_url: "https://www.google.com/search?q={q}",
        home_url: "https://www.google.com/",
    },
    SearchEngine {
        id: "bing",
        name: "Bing",
        search_url: "https://www.bing.com/search?q={q}",
        home_url: "https://www.bing.com/",
    },
    SearchEngine {
        id: "youtube",
        name: "YouTube",
        search_url: "https://www.youtube.com/results?search_query={q}",
        home_url: "https://www.youtube.com/",
    },
    SearchEngine {
        id: "wikipedia",
        name: "Wikipedia (es)",
        search_url: "https://es.wikipedia.org/w/index.php?search={q}",
        home_url: "https://es.wikipedia.org/",
    },
    SearchEngine {
        id: "github",
        name: "GitHub",
        search_url: "https://github.com/search?q={q}",
        home_url: "https://github.com/",
    },
];

pub fn engine_by_id(id: &str) -> &'static SearchEngine {
    ENGINES
        .iter()
        .find(|e| e.id == id)
        .unwrap_or(&ENGINES[0])
}

fn bang_engine(bang: &str) -> Option<&'static str> {
    match bang.to_ascii_lowercase().as_str() {
        "g" | "google" => Some("google"),
        "ddg" | "d" | "duck" => Some("ddg"),
        "b" | "brave" => Some("brave"),
        "sp" | "startpage" => Some("startpage"),
        "w" | "wiki" | "wikipedia" => Some("wikipedia"),
        "yt" | "youtube" => Some("youtube"),
        "gh" | "github" => Some("github"),
        "bing" => Some("bing"),
        _ => None,
    }
}

pub fn search_url(engine_id: &str, query: &str) -> String {
    let engine = engine_by_id(engine_id);
    let encoded: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
    engine.search_url.replace("{q}", &encoded)
}

fn is_tracking_param(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    k.starts_with("utm_")
        || matches!(
            k.as_str(),
            "fbclid"
                | "gclid"
                | "gbraid"
                | "wbraid"
                | "dclid"
                | "msclkid"
                | "twclid"
                | "ttclid"
                | "li_fat_id"
                | "igshid"
                | "mc_cid"
                | "mc_eid"
                | "yclid"
                | "_hsenc"
                | "_hsmi"
                | "mkt_tok"
                | "vero_id"
                | "oly_anon_id"
                | "oly_enc_id"
                | "rb_clickid"
                | "s_cid"
                | "wickedid"
                | "epik"
                | "irclickid"
                | "scid"
                | "trk"
                | "trkCampaign"
                | "spm"
                | "scm"
        )
}

/// Limpia parámetros de seguimiento conocidos de una URL http(s).
pub fn clean_url(raw: &str) -> String {
    let Ok(mut url) = Url::parse(raw) else {
        return raw.to_string();
    };
    if !matches!(url.scheme(), "http" | "https") {
        return raw.to_string();
    }
    let original_count = url.query_pairs().count();
    if original_count == 0 {
        return raw.to_string();
    }
    let kept: Vec<(String, String)> = url
        .query_pairs()
        .filter(|(k, _)| !is_tracking_param(k))
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    if kept.len() == original_count {
        return raw.to_string();
    }
    if kept.is_empty() {
        url.set_query(None);
    } else {
        let mut pairs = url.query_pairs_mut();
        pairs.clear();
        for (k, v) in &kept {
            pairs.append_pair(k, v);
        }
    }
    url.to_string()
}

pub fn host_of(raw: &str) -> String {
    Url::parse(raw)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_string()))
        .map(|h| {
            let h = h.trim_end_matches('.').to_ascii_lowercase();
            h.strip_prefix("www.").unwrap_or(&h).to_string()
        })
        .unwrap_or_default()
}

/// Dominio "registrable" aproximado para agrupar estadísticas.
pub fn base_domain(host: &str) -> String {
    let labels: Vec<&str> = host.trim_end_matches('.').split('.').filter(|s| !s.is_empty()).collect();
    if labels.len() <= 2 {
        return labels.join(".");
    }
    let second_level = ["co", "com", "net", "org", "gob", "gov", "ac", "edu", "mil"];
    let n = labels.len();
    if n >= 3 && second_level.contains(&labels[n - 2]) && labels[n - 1].len() == 2 {
        labels[n - 3..].join(".")
    } else {
        labels[n - 2..].join(".")
    }
}

pub fn is_site_exception(host: &str, exceptions: &[String]) -> bool {
    if host.is_empty() {
        return false;
    }
    exceptions.iter().any(|ex| {
        let ex = ex.trim().trim_start_matches("www.").to_ascii_lowercase();
        !ex.is_empty() && (host == ex || host.ends_with(&format!(".{ex}")))
    })
}

pub fn is_web_url(raw: &str) -> bool {
    Url::parse(raw)
        .map(|u| matches!(u.scheme(), "http" | "https"))
        .unwrap_or(false)
}

fn is_local_host(host: &str) -> bool {
    host == "localhost"
        || host.ends_with(".localhost")
        || host.parse::<std::net::IpAddr>().is_ok()
        || (host.starts_with('[') && host.ends_with(']'))
}

/// Decide si el texto parece una URL escribible (sin esquema).
fn looks_like_host(input: &str) -> bool {
    if input.is_empty() || input.chars().any(|c| c.is_whitespace()) {
        return false;
    }
    if input.contains("://") {
        return false;
    }
    let without_suffix = input
        .split(['/', '?', '#'])
        .next()
        .unwrap_or(input);
    let host_port = without_suffix;
    let (host, port) = if let Some(rest) = host_port.strip_prefix('[') {
        // IPv6 literal: [::1]:8080
        match rest.split_once(']') {
            Some((h, tail)) => {
                let port = tail.strip_prefix(':');
                (format!("[{h}]"), port)
            }
            None => return false,
        }
    } else {
        match host_port.rsplit_once(':') {
            Some((h, p)) if !h.contains(':') && p.chars().all(|c| c.is_ascii_digit()) => {
                (h.to_string(), Some(p))
            }
            Some((_, _)) if host_port.matches(':').count() > 1 => (host_port.to_string(), None),
            _ => (host_port.to_string(), None),
        }
    };
    if let Some(p) = port {
        if !p.is_empty() && p.parse::<u16>().is_err() {
            return false;
        }
    }
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() {
        return false;
    }
    if is_local_host(&host) {
        return true;
    }
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() < 2 {
        return false;
    }
    if labels.iter().any(|l| l.is_empty() || l.len() > 63) {
        return false;
    }
    let tld = labels.last().copied().unwrap_or("");
    let valid_label = |l: &str| {
        l.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            && !l.starts_with('-')
            && !l.ends_with('-')
    };
    if !labels.iter().all(|l| valid_label(l)) {
        return false;
    }
    tld.len() >= 2 && (tld.chars().all(|c| c.is_ascii_alphabetic()) || tld.starts_with("xn--"))
}

/// Convierte lo escrito en la barra de direcciones en una URL navegable.
pub fn parse_omnibox(input: &str, default_engine: &str) -> String {
    let text = input.trim();
    if text.is_empty() {
        return String::new();
    }

    // Bangs: "!w rust", "!gh wry"
    if let Some(rest) = text.strip_prefix('!') {
        let mut parts = rest.splitn(2, char::is_whitespace);
        let bang = parts.next().unwrap_or("");
        let query = parts.next().unwrap_or("").trim();
        if let Some(engine_id) = bang_engine(bang) {
            if !query.is_empty() {
                return search_url(engine_id, query);
            }
            return engine_by_id(engine_id).home_url.to_string();
        }
    }

    if let Ok(url) = Url::parse(text) {
        match url.scheme() {
            "http" | "https" => return clean_url(text),
            "file" | "about" => return text.to_string(),
            _ => {}
        }
    }

    // URLs locales sin esquema: localhost:3000, 127.0.0.1:8080, [::1]:3000
    let host_part = text.split(['/', '?', '#']).next().unwrap_or(text);
    if looks_like_host(text) {
        let host_no_port = if host_part.starts_with('[') {
            host_part.split(']').next().map(|s| format!("{s}]")).unwrap_or_default()
        } else {
            host_part.rsplit_once(':').map(|(h, _)| h.to_string()).unwrap_or_else(|| host_part.to_string())
        };
        let scheme = if is_local_host(&host_no_port.to_ascii_lowercase()) {
            "http://"
        } else {
            "https://"
        };
        let candidate = format!("{scheme}{text}");
        if Url::parse(&candidate).is_ok() {
            return candidate;
        }
    }

    search_url(default_engine, text)
}

pub fn extract_filename(raw: &str) -> String {
    if let Ok(url) = Url::parse(raw) {
        if let Some(segments) = url.path_segments() {
            if let Some(last) = segments.filter(|s| !s.is_empty()).last() {
                let decoded: String = percent_encoding::percent_decode_str(last)
                    .decode_utf8_lossy()
                    .to_string();
                if !decoded.trim().is_empty() {
                    return crate::store::sanitize_filename(&decoded);
                }
            }
        }
        if let Some(host) = url.host_str() {
            return crate::store::sanitize_filename(&format!("{host}.html"));
        }
    }
    "descarga".into()
}

/// Título provisional a partir de una URL.
pub fn title_from_url(raw: &str) -> String {
    let host = host_of(raw);
    if host.is_empty() {
        if raw.is_empty() {
            "Nueva pestaña".into()
        } else {
            raw.to_string()
        }
    } else {
        host
    }
}

/// Para mostrar en la barra: recorta URLs muy largas solo en el backend;
/// la interfaz usa el valor completo.
#[allow(dead_code)]
pub fn short_url(raw: &str, max: usize) -> String {
    if raw.chars().count() <= max {
        raw.to_string()
    } else {
        let mut s: String = raw.chars().take(max.saturating_sub(1)).collect();
        s.push('…');
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_simple_se_convierte_en_https() {
        assert_eq!(parse_omnibox("github.com", "ddg"), "https://github.com");
        assert_eq!(parse_omnibox("example.com/a?b=1", "ddg"), "https://example.com/a?b=1");
    }

    #[test]
    fn localhost_usa_http() {
        assert_eq!(parse_omnibox("localhost:3000", "ddg"), "http://localhost:3000");
        assert_eq!(parse_omnibox("127.0.0.1:8080/x", "ddg"), "http://127.0.0.1:8080/x");
    }

    #[test]
    fn texto_es_busqueda() {
        let u = parse_omnibox("como hacer una vela", "ddg");
        assert!(u.starts_with("https://duckduckgo.com/?q=como"));
    }

    #[test]
    fn bangs_funcionan() {
        assert!(parse_omnibox("!w wry", "ddg").starts_with("https://es.wikipedia.org/"));
        assert!(parse_omnibox("!gh wry", "ddg").starts_with("https://github.com/search?q=wry"));
        assert!(parse_omnibox("!yt lofi", "ddg").starts_with("https://www.youtube.com/results?search_query=lofi"));
    }

    #[test]
    fn limpia_parametros_de_seguimiento() {
        let cleaned = clean_url("https://example.com/a?utm_source=x&id=7&fbclid=abc");
        assert_eq!(cleaned, "https://example.com/a?id=7");
        assert_eq!(clean_url("https://example.com/a?utm_source=x"), "https://example.com/a");
    }

    #[test]
    fn dominio_base() {
        assert_eq!(base_domain("ad.doubleclick.net"), "doubleclick.net");
        assert_eq!(base_domain("www.example.com.mx"), "example.com.mx");
        assert_eq!(base_domain("localhost"), "localhost");
    }

    #[test]
    fn javascript_no_se_navega() {
        let u = parse_omnibox("javascript:alert(1)", "ddg");
        assert!(u.starts_with("https://duckduckgo.com/?q=javascript"));
    }
}
