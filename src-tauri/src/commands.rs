//! Comandos IPC. Cada uno necesita su permiso `allow-<comando>` en la capability de
//! la ventana que lo usa (ver `build.rs` y `capabilities/`).

use tauri::{AppHandle, State};

use crate::error::AppResult;
use crate::settings::SettingsState;
use crate::window::{self, LayerMode};

/// Devuelve la capa guardada de la ventana del widget.
#[tauri::command]
pub fn get_layer_mode(settings: State<'_, SettingsState>) -> LayerMode {
    settings.layer()
}

/// Cambia la capa de la ventana del widget. Primero se guarda en la configuración y
/// después se aplica: si guardar falla, no cambia nada; si falla la ventana, la capa
/// guardada se vuelve a aplicar cuando el widget pierde el foco.
#[tauri::command]
pub fn set_layer_mode(
    app: AppHandle,
    settings: State<'_, SettingsState>,
    mode: LayerMode,
) -> AppResult<()> {
    settings.update(|settings| settings.layer = mode)?;
    let widget = window::widget_window(&app)?;
    window::apply_layer(&widget, mode)
}
