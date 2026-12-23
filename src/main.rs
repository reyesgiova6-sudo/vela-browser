#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use vela::run_gui;

struct Options {
    private: bool,
    urls: Vec<String>,
    help: bool,
    version: bool,
}

fn parse_args() -> Options {
    let mut opts = Options {
        private: false,
        urls: Vec::new(),
        help: false,
        version: false,
    };
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--private" | "-p" | "--incognito" => opts.private = true,
            "--help" | "-h" | "/?" => opts.help = true,
            "--version" | "-V" => opts.version = true,
            other if other.starts_with("--") => {}
            other => opts.urls.push(other.to_string()),
        }
    }
    opts
}

#[cfg(target_os = "windows")]
fn show_message(title: &str, text: &str) {
    use windows::core::HSTRING;
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_OK};
    unsafe {
        let _ = MessageBoxW(
            None,
            &HSTRING::from(text),
            &HSTRING::from(title),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

fn main() {
    let opts = parse_args();
    if opts.help {
        show_message(
            "Vela — navegador minimalista y privado",
            "Uso:\n  vela [url o búsqueda...]\n  vela --private [url...]\n\nOpciones:\n  -p, --private     Abre una ventana privada aislada\n  -V, --version     Muestra la versión\n  -h, --help        Muestra esta ayuda\n\nAtajos:\n  Ctrl+T nueva pestaña · Ctrl+W cerrar · Ctrl+L dirección\n  Ctrl+K comandos · Ctrl+F buscar · Ctrl+Shift+T recuperar pestaña\n  Ctrl+D favorito · Ctrl+H historial · Ctrl+J descargas\n  Ctrl+, ajustes · Ctrl+Mayús+N ventana privada",
        );
        return;
    }
    if opts.version {
        show_message(
            "Vela",
            &format!(
                "Vela {}\nRust + WebView2 · MIT",
                env!("CARGO_PKG_VERSION")
            ),
        );
        return;
    }
    if let Err(err) = run_gui(opts.private, opts.urls) {
        eprintln!("[vela] error fatal: {err}");
        show_message("Vela no pudo iniciar", &err);
    }
}
