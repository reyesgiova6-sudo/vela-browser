//! Núcleo de Vela.
//!
//! La biblioteca expone `run_gui` (usada por el ejecutable) y `vela_run`
//! (exportada como DLL para pruebas locales y entornos donde el .exe firmado
//! no está disponible). La interfaz, la privacidad y la persistencia viven
//! en los módulos `app`, `privacy`, `scripts`, `store` y `urls`.

pub mod app;
pub mod import;
pub mod privacy;
pub mod scripts;
pub mod store;
pub mod updater;
pub mod urls;

use std::ffi::CStr;
use std::os::raw::c_char;

use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::{Icon, Theme as TaoTheme, WindowBuilder};

use app::{App, AppEvent};

/// Arranca la interfaz gráfica de Vela en el hilo actual.
///
/// En Windows, tao exige que el bucle de eventos se cree en el hilo principal.
/// La función no retorna mientras la ventana esté abierta; el proceso termina
/// cuando se cierra la última pestaña o la ventana.
pub fn run_gui(
    private: bool,
    profile: Option<String>,
    initial_urls: Vec<String>,
) -> Result<(), String> {
    // Identidad propia en la barra de tareas (también cuando se hospeda la DLL
    // desde Python u otro anfitrión de pruebas).
    #[cfg(target_os = "windows")]
    unsafe {
        use windows::core::HSTRING;
        use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
        let _ = SetCurrentProcessExplicitAppUserModelID(&HSTRING::from("Nexo.Vela.Browser"));
    }

    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let icon = Icon::from_rgba(
        include_bytes!("../assets/icon_64.rgba").to_vec(),
        64,
        64,
    )
    .ok();

    let window = WindowBuilder::new()
        .with_title(if private {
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
    let mut app = App::new(&window, proxy, private, profile, initial_urls)?;
    window.set_title(&app.window_title());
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
            }
            | Event::WindowEvent {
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

fn c_string(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    match unsafe { CStr::from_ptr(ptr) }.to_str() {
        Ok(text) if !text.trim().is_empty() => Some(text.to_string()),
        _ => None,
    }
}

/// Punto de entrada C para cargar Vela como DLL desde un anfitrión de confianza.
/// `private` distinto de cero abre una ventana privada; `url` es una URL o
/// búsqueda opcional en UTF-8.
///
/// # Safety
/// `url` debe ser NULL o un puntero válido a una cadena C terminada en NUL.
#[no_mangle]
pub unsafe extern "C" fn vela_run(private: i32, url: *const c_char) -> i32 {
    let initial = c_string(url).into_iter().collect();
    if let Err(err) = run_gui(private != 0, None, initial) {
        eprintln!("[vela] error: {err}");
        return 1;
    }
    0
}

/// Variante con perfil: `profile` es el id del perfil (NULL = perfil activo).
///
/// # Safety
/// `profile` y `url` deben ser NULL o punteros válidos a cadenas C terminadas en NUL.
#[no_mangle]
pub unsafe extern "C" fn vela_run_profile(
    private: i32,
    profile: *const c_char,
    url: *const c_char,
) -> i32 {
    let initial = c_string(url).into_iter().collect();
    if let Err(err) = run_gui(private != 0, c_string(profile), initial) {
        eprintln!("[vela] error: {err}");
        return 1;
    }
    0
}
