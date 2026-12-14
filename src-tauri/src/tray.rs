//! Ícono en la bandeja del sistema (iconos ocultos en Windows, barra de menús en macOS).
//! Es la única forma de salir de la app: el widget no se cierra ni aparece en la barra de
//! tareas.
//!
//! - Clic izquierdo: muestra u oculta el widget (igual que el check del menú).
//! - Menú (clic derecho): ☑ Mostrar widget · Actualizar ahora · Configuración · Volver a
//!   la esquina · Salir.

use std::sync::Mutex;

use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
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

/// Referencia al check "Mostrar widget" para actualizarlo desde otros módulos.
pub struct ShowCheck<R: Runtime>(Mutex<CheckMenuItem<R>>);

/// Crea el ícono de la bandeja. La app lo guarda: vive hasta que se sale.
pub fn create<R: Runtime>(app: &AppHandle<R>) -> AppResult<()> {
    let show_item = CheckMenuItem::with_id(app, SHOW, "Mostrar widget", true, true, None::<&str>)?;
    app.manage(ShowCheck(Mutex::new(show_item.clone())));
    let menu = Menu::with_items(
        app,
        &[
            &show_item,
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
                report(toggle_widget(tray.app_handle()));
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
        // `CheckMenuItem` ya invirtió el check antes de llegar acá.
        SHOW => {
            let checked = is_show_checked(app);
            report(set_widget_visible(app, checked));
        }
        REFRESH => app.state::<PollerState>().wake(),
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

/// Toggle desde clic izquierdo: invierte la visibilidad y actualiza el check.
fn toggle_widget<R: Runtime>(app: &AppHandle<R>) -> AppResult<()> {
    let widget = window::widget_window(app)?;
    let visible = widget.is_visible().unwrap_or(true);
    let next = !visible;
    set_show_check(app, next);
    set_widget_visible(app, next)
}

fn set_widget_visible<R: Runtime>(app: &AppHandle<R>, visible: bool) -> AppResult<()> {
    let widget = window::widget_window(app)?;
    if visible {
        window::bring_to_front(&widget)
    } else {
        widget.hide()?;
        Ok(())
    }
}

fn is_show_checked<R: Runtime>(app: &AppHandle<R>) -> bool {
    let Some(state) = app.try_state::<ShowCheck<R>>() else {
        return true;
    };
    state
        .0
        .lock()
        .ok()
        .and_then(|item| item.is_checked().ok())
        .unwrap_or(true)
}

/// Actualiza el check de "Mostrar widget" (desde otros módulos, p.ej. Alt+F4).
pub fn set_show_check<R: Runtime>(app: &AppHandle<R>, checked: bool) {
    if let Some(state) = app.try_state::<ShowCheck<R>>()
        && let Ok(item) = state.0.lock()
    {
        let _ = item.set_checked(checked);
    }
}

fn report(result: AppResult<()>) {
    if let Err(err) = result {
        eprintln!("[pr-widget] bandeja: {}", err.code());
    }
}
