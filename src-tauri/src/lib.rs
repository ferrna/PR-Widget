//! PR Widget: widget de escritorio para seguir pull requests de Bitbucket Cloud.

mod commands;
mod error;
mod window;

use tauri::{Manager, WindowEvent};

use crate::window::{LayerState, WIDGET_LABEL};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(LayerState::default())
        .setup(|app| {
            let widget = window::widget_window(app.handle())?;
            // Si no se puede ubicar, se muestra igual donde la deje el sistema en vez de
            // cerrar la app sin ventana.
            if let Err(err) = window::position_top_right(&widget) {
                eprintln!("[pr-widget] no se pudo ubicar la ventana: {err}");
            }
            widget.show()?;
            // Se aplica después de mostrarla: en Windows, una ventana recién mostrada
            // puede quedar arriba aunque tenga `alwaysOnBottom` (tauri#9597).
            window::apply_layer(&widget, app.state::<LayerState>().get())?;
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
                WindowEvent::Focused(false) => {
                    window::apply_layer(window, window.state::<LayerState>().get())
                }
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
