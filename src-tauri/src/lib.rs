//! PR Widget: widget de escritorio para seguir pull requests de Bitbucket Cloud.

mod commands;
mod error;
mod fs_util;
mod settings;
mod window;

// El cliente de Bitbucket, el llavero y el tracker se conectan a comandos y al poller en
// el Hito 4; hasta entonces solo los usan sus tests. Quitar estos `allow` en ese hito.
#[allow(dead_code)]
mod bitbucket;
#[allow(dead_code)]
mod credentials;
#[allow(dead_code)]
mod tracker;

use tauri::{Manager, Runtime, WindowEvent};

use crate::settings::{SETTINGS_FILE, SettingsState};
use crate::window::{LayerMode, WIDGET_LABEL};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let settings_path = app.path().app_config_dir()?.join(SETTINGS_FILE);
            let settings = SettingsState::load(settings_path);
            let layer = settings.layer();
            app.manage(settings);

            let widget = window::widget_window(app.handle())?;
            // Si no se puede ubicar, se muestra igual donde la deje el sistema en vez de
            // cerrar la app sin ventana.
            if let Err(err) = window::position_top_right(&widget) {
                eprintln!("[pr-widget] no se pudo ubicar la ventana: {err}");
            }
            widget.show()?;
            // Se aplica después de mostrarla: en Windows, una ventana recién mostrada
            // puede quedar arriba aunque tenga `alwaysOnBottom` (tauri#9597).
            window::apply_layer(&widget, layer)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != WIDGET_LABEL {
                return;
            }
            let result = match event {
                // El widget no se cierra (Alt+F4, "Cerrar ventana" en la barra de tareas):
                // tiene que quedar a la vista. Solo se sale desde el tray (Hito 5).
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    Ok(())
                }
                // Al perder el foco se reafirma la capa (tauri#9597).
                WindowEvent::Focused(false) => window::apply_layer(window, saved_layer(window)),
                // Cambio de resolución, de escala o de monitor: se recalcula la esquina con
                // el tamaño nuevo que trae el evento (`outer_size()` puede estar desactualizado).
                WindowEvent::ScaleFactorChanged { new_inner_size, .. } => {
                    window::position_top_right_with_size(window, *new_inner_size)
                }
                _ => Ok(()),
            };
            if let Err(err) = result {
                eprintln!("[pr-widget] ventana: {err}");
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_layer_mode,
            commands::set_layer_mode
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar PR Widget");
}

/// Capa guardada en la configuración. Los eventos de ventana pueden llegar antes de que
/// `setup` registre la configuración: en ese caso, la capa por defecto.
fn saved_layer<R: Runtime>(manager: &impl Manager<R>) -> LayerMode {
    manager
        .try_state::<SettingsState>()
        .map(|settings| settings.layer())
        .unwrap_or_default()
}
