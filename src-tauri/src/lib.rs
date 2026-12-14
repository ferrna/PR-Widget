//! PR Widget: widget de escritorio para seguir pull requests de Bitbucket Cloud.

mod bitbucket;
mod commands;
mod credentials;
mod desktop;
mod dto;
mod error;
mod fs_util;
mod notify;
mod poller;
mod quota;
mod settings;
mod sound;
mod tracker;
mod tray;
mod window;

use tauri::{Manager, Runtime, WindowEvent};
use tauri_plugin_notification::NotificationExt;

use crate::notify::NotifyState;
use crate::poller::PollerState;
use crate::settings::{SETTINGS_FILE, SettingsState};
use crate::tracker::model::TRACKER_FILE;
use crate::tracker::store::TrackerStore;
use crate::window::{LayerMode, PositionSaver, WIDGET_LABEL};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Primero: si la app ya está abierta, esta instancia sale y la otra trae el widget
        // al frente (sin botón en la barra de tareas, es fácil abrirla dos veces).
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let result =
                window::widget_window(app).and_then(|widget| window::bring_to_front(&widget));
            if let Err(err) = result {
                eprintln!("[pr-widget] segunda instancia: {}", err.code());
            }
        }))
        .plugin(tauri_plugin_opener::init())
        // Solo se usa desde Rust: ninguna capability habilita sus comandos al frontend.
        .plugin(tauri_plugin_notification::init())
        // Ídem: solo `commands::get_autostart` / `set_autostart`. Sin argumentos extra.
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        // Actualización automática: busca `latest.json` en GitHub Releases y lo verifica
        // con la clave pública de `tauri.conf.json`. Sin la clave, el plugin no arranca
        // (un build sin firma funciona igual, solo no se actualiza).
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let settings_path = app.path().app_config_dir()?.join(SETTINGS_FILE);
            let settings = SettingsState::load(settings_path);
            let layer = settings.layer();
            let saved_position = settings.widget_position();
            app.manage(settings);
            let tracker_path = app.path().app_data_dir()?.join(TRACKER_FILE);
            app.manage(TrackerStore::load(tracker_path));
            app.manage(PollerState::default());
            app.manage(NotifyState::default());
            app.manage(PositionSaver::default());
            let handle = app.handle().clone();
            app.notification().on_action(move |performed| {
                if performed.action_id() == "tap"
                    && let Some(notification) = performed.notification()
                {
                    notify::handle_click(&handle, notification.id());
                }
            })?;

            // Sin ícono en el Dock: la app vive en la barra de menús (sin verificar en
            // hardware, como el resto de macOS).
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            // Sin bandeja no hay forma de salir: si no se puede crear, la app no arranca.
            tray::create(app.handle())?;

            let widget = window::widget_window(app.handle())?;
            // Si no se puede ubicar, se muestra igual donde la deje el sistema en vez de
            // cerrar la app sin ventana.
            if let Err(err) = window::place_widget(&widget, saved_position) {
                eprintln!("[pr-widget] no se pudo ubicar la ventana: {err}");
            }
            widget.show()?;
            // Se aplica después de mostrarla: en Windows, una ventana recién mostrada
            // puede quedar arriba aunque tenga `alwaysOnBottom` (tauri#9597).
            window::apply_layer(&widget, layer)?;

            desktop::watch(app.handle().clone());
            tauri::async_runtime::spawn(poller::run(app.handle().clone()));
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != WIDGET_LABEL {
                return;
            }
            let result = match event {
                // Alt+F4 oculta el widget en vez de cerrarlo (igual que desmarcar
                // "Mostrar widget" en la bandeja). Solo se sale con "Salir".
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    let _ = window.hide();
                    tray::set_show_check(window.app_handle(), false);
                    Ok(())
                }
                // Al recibir el foco (clic en el widget) sube aunque esté en modo Fondo.
                WindowEvent::Focused(true) => {
                    window::raise_while_focused(window, saved_layer(window))
                }
                // Al perder el foco vuelve a su capa (y se reafirma, tauri#9597).
                // Si está oculto no hace falta (y evita mostrarlo por accidente).
                WindowEvent::Focused(false) => {
                    if window.is_visible().unwrap_or(true) {
                        window::apply_layer(window, saved_layer(window))
                    } else {
                        Ok(())
                    }
                }
                // Arrastre del usuario (o ubicación de la app): se guarda al terminar.
                WindowEvent::Moved(_) => {
                    if let Some(saver) = window.try_state::<PositionSaver>() {
                        saver.schedule(window.app_handle().clone());
                    }
                    Ok(())
                }
                // Cambio de resolución, de escala o de monitor, con el tamaño nuevo que trae
                // el evento (`outer_size()` puede estar desactualizado): anclado a la
                // esquina, se recalcula; con una posición elegida o durante un arrastre (el
                // primero desde la esquina todavía no guardó nada), se deja donde está
                // mientras se pueda agarrar.
                WindowEvent::ScaleFactorChanged { new_inner_size, .. } => {
                    let moving = window
                        .try_state::<PositionSaver>()
                        .is_some_and(|saver| saver.moving());
                    if moving || saved_position(window).is_some() {
                        window::keep_reachable(window, *new_inner_size)
                    } else {
                        window::position_top_right_with_size(window, *new_inner_size)
                    }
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
            commands::get_compact,
            commands::set_compact,
            commands::report_content_height,
            commands::get_settings,
            commands::update_settings,
            commands::get_account,
            commands::set_token_expiry,
            commands::save_credentials,
            commands::clear_credentials,
            commands::list_workspaces,
            commands::search_repositories,
            commands::get_autostart,
            commands::set_autostart,
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar PR Widget");
}

/// Posición guardada del widget (`None` antes de que `setup` registre la configuración).
fn saved_position<R: Runtime>(manager: &impl Manager<R>) -> Option<settings::WidgetPosition> {
    manager
        .try_state::<SettingsState>()
        .and_then(|settings| settings.widget_position())
}

/// Capa guardada en la configuración. Los eventos de ventana pueden llegar antes de que
/// `setup` registre la configuración: en ese caso, la capa por defecto.
fn saved_layer<R: Runtime>(manager: &impl Manager<R>) -> LayerMode {
    manager
        .try_state::<SettingsState>()
        .map(|settings| settings.layer())
        .unwrap_or_default()
}
