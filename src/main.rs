#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use vela::run_gui;

struct Options {
    private: bool,
    profile: Option<String>,
    urls: Vec<String>,
    help: bool,
    version: bool,
}

fn parse_args() -> Options {
    let mut opts = Options {
        private: false,
        profile: None,
        urls: Vec::new(),
        help: false,
        version: false,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if let Some(value) = arg.strip_prefix("--profile=") {
            opts.profile = Some(value.to_string());
            continue;
        }
        match arg.as_str() {
            "--private" | "-p" | "--incognito" => opts.private = true,
            "--profile" => {
                if let Some(value) = args.next() {
                    opts.profile = Some(value);
                }
            }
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
            "Uso:\n  vela [url o búsqueda...]\n  vela --private [url...]\n  vela --profile <id> [url...]\n\nOpciones:\n  -p, --private     Abre una ventana privada aislada\n  --profile <id>    Abre un perfil concreto (ver panel Perfiles)\n  -V, --version     Muestra la versión\n  -h, --help        Muestra esta ayuda\n\nAtajos:\n  Ctrl+T nueva pestaña · Ctrl+W cerrar · Ctrl+L dirección\n  Ctrl+K comandos · Ctrl+F buscar · Ctrl+Shift+T recuperar pestaña\n  Ctrl+Tab selector de pestañas · Ctrl+D favorito\n  Ctrl+H historial · Ctrl+J descargas · Ctrl+, ajustes\n  F11 pantalla completa · Ctrl+Mayús+N ventana privada\n  Alt+Tab entre pestañas: actívalo en Ajustes → Pestañas y navegación",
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
    if let Err(err) = run_gui(opts.private, opts.profile, opts.urls) {
        eprintln!("[vela] error fatal: {err}");
        show_message("Vela no pudo iniciar", &err);
    }
}
