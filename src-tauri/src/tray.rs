//! Ícono en la bandeja del sistema (iconos ocultos en Windows, barra de menús en macOS).
//! Es la única forma de salir de la app: el widget no se cierra ni aparece en la barra de
//! tareas.
//!
//! - Clic izquierdo: trae el widget al frente.
//! - Menú (clic derecho): Mostrar widget · Actualizar ahora · Configuración · Volver a la
//!   esquina · Salir.

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Runtime};

use crate::error::AppResult;
use crate::poller::PollerState;
use crate::window;

const SHOW: &str = "show";
const REFRESH: &str = "refresh";
const SETTINGS: &str = "settings";
const CORNER: &str = "corner";
const QUIT: &str = "quit";

/// Crea el ícono de la bandeja. La app lo guarda: vive hasta que se sale.
pub fn create<R: Runtime>(app: &AppHandle<R>) -> AppResult<()> {
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, SHOW, "Mostrar widget", true, None::<&str>)?,
            &MenuItem::with_id(app, REFRESH, "Actualizar ahora", true, None::<&str>)?,
            &MenuItem::with_id(app, SETTINGS, "Configuración", true, None::<&str>)?,
            &MenuItem::with_id(app, CORNER, "Volver a la esquina", true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, QUIT, "Salir", true, None::<&str>)?,
        ],
    )?;
    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("PR Widget")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| handle_menu(app, event.id().as_ref()))
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                report(show_widget(tray.app_handle()));
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

fn handle_menu<R: Runtime>(app: &AppHandle<R>, id: &str) {
    match id {
        SHOW => report(show_widget(app)),
        REFRESH => app.state::<PollerState>().wake(),
        // Se crea la ventana fuera del manejador del menú (en Windows, crear una ventana
        // de forma síncrona desde el hilo principal puede trabarlo).
        SETTINGS => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                report(window::open_settings_window(&app));
            });
        }
        CORNER => report(window::reset_position(app)),
        QUIT => app.exit(0),
        _ => {}
    }
}

fn show_widget<R: Runtime>(app: &AppHandle<R>) -> AppResult<()> {
    window::bring_to_front(&window::widget_window(app)?)
}

fn report(result: AppResult<()>) {
    if let Err(err) = result {
        eprintln!("[pr-widget] bandeja: {}", err.code());
    }
}
