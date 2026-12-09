//! Comandos IPC. Cada uno necesita su permiso `allow-<comando>` en la capability de
//! la ventana que lo usa (ver `build.rs` y `capabilities/`).

use tauri::{AppHandle, State};

use crate::error::AppResult;
use crate::window::{self, LayerMode, LayerState};

/// Devuelve la capa actual de la ventana del widget.
#[tauri::command]
pub fn get_layer_mode(state: State<'_, LayerState>) -> LayerMode {
    state.get()
}

/// Cambia la capa de la ventana del widget. El estado solo se actualiza si la
/// ventana aceptó el cambio.
#[tauri::command]
pub fn set_layer_mode(
    app: AppHandle,
    state: State<'_, LayerState>,
    mode: LayerMode,
) -> AppResult<()> {
    let widget = window::widget_window(&app)?;
    window::apply_layer(&widget, mode)?;
    state.set(mode);
    Ok(())
}
