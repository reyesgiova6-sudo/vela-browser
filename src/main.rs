#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod privacy;
mod scripts;
mod store;
mod urls;

use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::{Icon, Theme as TaoTheme, WindowBuilder};

use app::{App, AppEvent};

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
        show_message("Vela", &format!("Vela {}\nRust + WebView2 · MIT", env!("CARGO_PKG_VERSION")));
        return;
    }
    if let Err(err) = run(opts) {
        eprintln!("[vela] error fatal: {err}");
        show_message("Vela no pudo iniciar", &err);
    }
}

fn run(opts: Options) -> Result<(), String> {
    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let icon = Icon::from_rgba(
        include_bytes!("../assets/icon_64.rgba").to_vec(),
        64,
        64,
    )
    .ok();

    let window = WindowBuilder::new()
        .with_title(if opts.private {
            "Vela · Ventana privada"
        } else {
            "Vela"
        })
        .with_inner_size(LogicalSize::new(1360.0, 880.0))
        .with_min_inner_size(LogicalSize::new(940.0, 620.0))
        .with_window_icon(icon)
        .with_theme(Some(TaoTheme::Dark))
        .build(&event_loop)
        .map_err(|e| format!("No se pudo crear la ventana: {e}"))?;

    let proxy = event_loop.create_proxy();
    let initial_urls = opts.urls;
    let mut app = App::new(&window, proxy, opts.private, initial_urls)?;
    window.set_theme(match app.settings.theme.as_str() {
        "light" => Some(TaoTheme::Light),
        "dark" => Some(TaoTheme::Dark),
        _ => None,
    });
    app.start(&window);

    event_loop.run(move |event, _elwt, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            }
            | Event::WindowEvent {
                event: WindowEvent::ScaleFactorChanged { .. },
                ..
            } => {
                app.on_resize(&window);
            }
            Event::WindowEvent {
                event: WindowEvent::ThemeChanged(_),
                ..
            } => {
                app.on_system_theme(&window);
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                app.prepare_exit();
                *control_flow = ControlFlow::Exit;
            }
            Event::WindowEvent {
                event: WindowEvent::Destroyed,
                ..
            } => {
                app.prepare_exit();
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(ev) => {
                app.handle_event(ev, &window);
                app.flush_dirty();
                if app.quitting {
                    app.prepare_exit();
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::LoopDestroyed => {
                app.flush_all();
            }
            _ => {}
        }
    });
}
