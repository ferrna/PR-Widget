//! PR Widget: widget de escritorio para seguir pull requests de Bitbucket Cloud.

mod bitbucket;
mod commands;
mod credentials;
mod dto;
mod error;
mod fs_util;
mod notify;
mod poller;
mod settings;
mod tracker;
mod window;

use tauri::{Manager, Runtime, WindowEvent};
use tauri_plugin_notification::NotificationExt;

use crate::notify::NotifyState;
use crate::poller::PollerState;
use crate::settings::{SETTINGS_FILE, SettingsState};
use crate::tracker::model::TRACKER_FILE;
use crate::tracker::store::TrackerStore;
use crate::window::{LayerMode, WIDGET_LABEL};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        // Solo se usa desde Rust: ninguna capability habilita sus comandos al frontend.
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let settings_path = app.path().app_config_dir()?.join(SETTINGS_FILE);
            let settings = SettingsState::load(settings_path);
            let layer = settings.layer();
            app.manage(settings);
            let tracker_path = app.path().app_data_dir()?.join(TRACKER_FILE);
            app.manage(TrackerStore::load(tracker_path));
            app.manage(PollerState::default());
            app.manage(NotifyState::default());
            let handle = app.handle().clone();
            app.notification().on_action(move |performed| {
                if performed.action_id() == "tap"
                    && let Some(notification) = performed.notification()
                {
                    notify::handle_click(&handle, notification.id());
                }
            })?;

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

            tauri::async_runtime::spawn(poller::run(app.handle().clone()));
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
            commands::set_layer_mode,
            commands::get_snapshot,
            commands::refresh_now,
            commands::set_collapsed,
            commands::remove_pr,
            commands::open_pr,
            commands::open_settings,
            commands::get_settings,
            commands::update_settings,
            commands::get_account,
            commands::save_credentials,
            commands::clear_credentials,
            commands::list_workspaces,
            commands::search_repositories,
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
