use std::borrow::Cow;

use wry::http::{Response, StatusCode};

pub fn content_init_script(token: &str) -> String {
    include_str!("../scripts/content_init.js").replace("__VELA_TOKEN__", token)
}

pub fn reader_script(token: &str) -> String {
    include_str!("../scripts/reader.js").replace("__VELA_TOKEN__", token)
}

pub fn find_js(query: &str, backwards: bool) -> String {
    let q = serde_json::to_string(query).unwrap_or_else(|_| "\"\"".into());
    format!(
        "try {{ window.__velaFind && window.__velaFind({q}, {}); }} catch (e) {{}}",
        if backwards { "true" } else { "false" }
    )
}

pub fn cosmetic_js(enabled: bool) -> String {
    format!(
        "try {{ window.__velaSetCosmetic && window.__velaSetCosmetic({}); }} catch (e) {{}}",
        if enabled { "true" } else { "false" }
    )
}

fn resp(
    status: u16,
    content_type: &'static str,
    cache: &'static str,
    body: &'static [u8],
) -> Response<Cow<'static, [u8]>> {
    let mut builder = Response::builder()
        .status(StatusCode::from_u16(status).unwrap_or(StatusCode::OK))
        .header("Content-Type", content_type)
        .header("Cache-Control", cache)
        .header("X-Content-Type-Options", "nosniff")
        .header("Referrer-Policy", "no-referrer");
    if content_type.starts_with("text/html") {
        builder = builder
            .header(
                "Content-Security-Policy",
                "default-src 'self'; img-src 'self' data: https: http:; style-src 'self' 'unsafe-inline'; script-src 'self'; font-src 'self'; connect-src 'none'; frame-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'",
            )
            .header("X-Frame-Options", "DENY");
    }
    builder
        .body(Cow::Borrowed(body))
        .unwrap_or_else(|_| Response::new(Cow::Borrowed(&[])))
}

/// Sirve la interfaz embebida en el ejecutable a través del protocolo `vela://`.
pub fn serve_asset(raw_path: &str) -> Response<Cow<'static, [u8]>> {
    let path = raw_path
        .trim_start_matches('/')
        .split(['?', '#'])
        .next()
        .unwrap_or("");
    let path = if path.is_empty() { "index.html" } else { path };

    if path.contains("..") {
        return resp(400, "text/plain; charset=utf-8", "no-store", b"Bad request");
    }

    match path {
        "index.html" => resp(
            200,
            "text/html; charset=utf-8",
            "no-store",
            include_bytes!("../ui/index.html"),
        ),
        "styles.css" => resp(
            200,
            "text/css; charset=utf-8",
            "no-store",
            include_bytes!("../ui/styles.css"),
        ),
        "app.js" => resp(
            200,
            "text/javascript; charset=utf-8",
            "no-store",
            include_bytes!("../ui/app.js"),
        ),
        "favicon.svg" => resp(
            200,
            "image/svg+xml",
            "public, max-age=86400",
            include_bytes!("../ui/favicon.svg"),
        ),
        "fonts/inter-var.woff2" => resp(
            200,
            "font/woff2",
            "public, max-age=31536000, immutable",
            include_bytes!("../ui/fonts/inter-var.woff2"),
        ),
        "fonts/instrument-serif.woff2" => resp(
            200,
            "font/woff2",
            "public, max-age=31536000, immutable",
            include_bytes!("../ui/fonts/instrument-serif.woff2"),
        ),
        "fonts/instrument-serif-italic.woff2" => resp(
            200,
            "font/woff2",
            "public, max-age=31536000, immutable",
            include_bytes!("../ui/fonts/instrument-serif-italic.woff2"),
        ),
        "fonts/jetbrains-mono-var.woff2" => resp(
            200,
            "font/woff2",
            "public, max-age=31536000, immutable",
            include_bytes!("../ui/fonts/jetbrains-mono-var.woff2"),
        ),
        _ => resp(404, "text/plain; charset=utf-8", "no-store", b"Not found"),
    }
}
