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
            window::position_top_right(&widget)?;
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
                // Al perder el foco se reafirma la capa (tauri#9597).
                WindowEvent::Focused(false) => {
                    window::apply_layer(window, window.state::<LayerState>().get())
                }
                // Cambio de resolución, de escala o de monitor: se recalcula la esquina.
                WindowEvent::ScaleFactorChanged { .. } => window::position_top_right(window),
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
