//! "Mostrar escritorio" (Win+D) en modo Fondo, solo en Windows.
//!
//! Win+D no minimiza ni oculta el widget: sube la ventana del escritorio (`Progman`) por
//! encima de él (verificado con un registro en Windows 11). Como el widget tiene que
//! verse sobre el escritorio, cada [`TICK`] se revisa el orden de las ventanas:
//!
//! - si el escritorio quedó **por encima** del widget y está en primer plano, se sube el
//!   widget sobre él, sin robar el foco (un clic normal en el escritorio no lo sube por
//!   encima del widget, así que no dispara nada);
//! - cuando pasa a primer plano una ventana de otra app (se salió de "Mostrar
//!   escritorio"), vuelve al fondo.
//!
//! Las ventanas de la propia app (el menú de la bandeja, Configuración) y los menús
//! emergentes no cambian nada: si no, abrir el menú de la bandeja hacía parpadear el
//! widget.
//!
//! Solo se leen nombres de clase de ventanas, nunca títulos.

// Fuera de Windows solo se usa `watch` (vacío); la lógica queda compilada por los tests.
#![cfg_attr(not(windows), allow(dead_code))]

use std::time::{Duration, Instant};

/// Cada cuánto se revisa el orden de las ventanas.
const TICK: Duration = Duration::from_millis(250);
/// Tras volver al fondo, no se vuelve a subir antes de este tiempo (evita un vaivén si el
/// escritorio sigue arriba con otra app en primer plano).
const COOLDOWN: Duration = Duration::from_secs(1);

/// Qué ventana está en primer plano.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Foreground {
    /// Una ventana de la propia app (el widget, Configuración, el menú de la bandeja).
    Own,
    /// El escritorio o la shell (barra de tareas, vista de tareas, bandeja, un menú
    /// emergente): no saca al widget de "Mostrar escritorio".
    Shell,
    /// Una ventana de otra app.
    App,
}

/// Estado del vigilante.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// En su capa.
    Normal {
        /// Cuándo volvió al fondo por última vez.
        lowered_at: Option<Instant>,
    },
    /// Subido sobre el escritorio por "Mostrar escritorio".
    Raised,
}

/// Qué hacer en este tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Nada.
    None,
    /// Subir el widget sobre el escritorio.
    Raise,
    /// Devolverlo a su capa (el fondo).
    Lower,
}

/// Decide el próximo estado (función pura, con tests). `bottom`: el widget está en modo
/// Fondo; en modo Encima no hace falta nada.
pub fn step(
    mode: Mode,
    bottom: bool,
    desktop_above: bool,
    foreground: Foreground,
    now: Instant,
) -> (Mode, Action) {
    match mode {
        Mode::Raised if !bottom => (Mode::Normal { lowered_at: None }, Action::None),
        Mode::Raised if foreground == Foreground::App => (
            Mode::Normal {
                lowered_at: Some(now),
            },
            Action::Lower,
        ),
        // Volvió a su capa al perder el foco (clic en el widget y después en el escritorio)
        // y el escritorio lo tapa otra vez: se vuelve a subir.
        Mode::Raised if desktop_above && foreground == Foreground::Shell => {
            (Mode::Raised, Action::Raise)
        }
        Mode::Raised => (Mode::Raised, Action::None),
        Mode::Normal { lowered_at } => {
            let cooling = lowered_at.is_some_and(|at| now.duration_since(at) < COOLDOWN);
            if bottom && desktop_above && foreground == Foreground::Shell && !cooling {
                (Mode::Raised, Action::Raise)
            } else {
                (mode, Action::None)
            }
        }
    }
}

/// Clases de ventana del escritorio.
fn is_desktop_class(class: &str) -> bool {
    matches!(class, "Progman" | "WorkerW")
}

/// Clases de la shell que pueden quedar en primer plano durante "Mostrar escritorio"
/// sin que el usuario haya vuelto a una app.
fn is_shell_class(class: &str) -> bool {
    is_desktop_class(class)
        || matches!(
            class,
            "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "NotifyIconOverflowWindow"
                | "TopLevelWindowForOverflowXamlIsland"
                | "XamlExplorerHostIslandWindow"
                | "MultitaskingViewFrame"
                | "ForegroundStaging"
                | "#32768"
        )
}

/// Arranca el vigilante en un hilo propio (solo Windows).
#[cfg(windows)]
pub fn watch<R: tauri::Runtime>(app: tauri::AppHandle<R>) {
    use tauri::Manager;

    use crate::settings::SettingsState;
    use crate::window::{self, LayerMode};

    let spawned = std::thread::Builder::new()
        .name("desktop-watch".into())
        .spawn(move || {
            let mut mode = Mode::Normal { lowered_at: None };
            loop {
                std::thread::sleep(TICK);
                let Ok(widget) = window::widget_window(&app) else {
                    continue;
                };
                let Ok(hwnd) = widget.hwnd() else {
                    continue;
                };
                let hwnd = hwnd.0 as win32::Hwnd;
                let settings = app.try_state::<SettingsState>();
                let bottom = settings
                    .as_ref()
                    .is_some_and(|s| s.layer() == LayerMode::Bottom);
                let show_on_desktop = settings
                    .as_ref()
                    .is_some_and(|s| s.show_on_desktop());
                // Solo actúa si está en modo Fondo Y con "mostrar siempre en el
                // escritorio" encendido; si no, el widget es una ventana normal.
                let active = bottom && show_on_desktop;
                let (next, action) = step(
                    mode,
                    active,
                    win32::desktop_above(hwnd),
                    win32::foreground(hwnd),
                    Instant::now(),
                );
                mode = next;
                let result = match action {
                    Action::None => Ok(()),
                    Action::Raise => window::raise_above_normal(&widget),
                    Action::Lower => window::apply_layer(&widget, LayerMode::Bottom),
                };
                if let Err(err) = result {
                    eprintln!("[pr-widget] mostrar escritorio: {}", err.code());
                }
            }
        });
    if let Err(err) = spawned {
        eprintln!("[pr-widget] no se pudo vigilar el escritorio: {err}");
    }
}

/// En macOS, "Mostrar escritorio" funciona distinto (sin verificar): no se vigila.
#[cfg(not(windows))]
pub fn watch<R: tauri::Runtime>(_app: tauri::AppHandle<R>) {}

/// Lecturas del orden de las ventanas con la API de Windows.
#[cfg(windows)]
mod win32 {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GW_HWNDPREV, GetClassNameW, GetForegroundWindow, GetWindow, GetWindowThreadProcessId,
        IsWindowVisible,
    };

    use super::{Foreground, is_desktop_class, is_shell_class};

    pub type Hwnd = windows_sys::Win32::Foundation::HWND;

    /// Tope de ventanas a recorrer (por si el orden cambia mientras se recorre).
    const MAX_WINDOWS: usize = 4096;

    fn class_name(hwnd: Hwnd) -> String {
        let mut buffer = [0u16; 256];
        // SAFETY: `buffer` es válido para 256 `u16` durante toda la llamada y se le pasa
        // ese largo; un `hwnd` inválido solo hace que devuelva 0.
        let len = unsafe { GetClassNameW(hwnd, buffer.as_mut_ptr(), 256) };
        let len = usize::try_from(len).unwrap_or(0).min(buffer.len());
        String::from_utf16_lossy(&buffer[..len])
    }

    /// Si una ventana visible del escritorio está por encima del widget.
    pub fn desktop_above(widget: Hwnd) -> bool {
        // SAFETY: `GetWindow` e `IsWindowVisible` solo leen el estado de ventanas; con un
        // handle inválido devuelven nulo o falso.
        let mut current = unsafe { GetWindow(widget, GW_HWNDPREV) };
        for _ in 0..MAX_WINDOWS {
            if current.is_null() {
                return false;
            }
            // SAFETY: ídem.
            let visible = unsafe { IsWindowVisible(current) } != 0;
            if visible && is_desktop_class(&class_name(current)) {
                return true;
            }
            // SAFETY: ídem.
            current = unsafe { GetWindow(current, GW_HWNDPREV) };
        }
        false
    }

    /// Qué ventana está en primer plano.
    pub fn foreground(widget: Hwnd) -> Foreground {
        // SAFETY: sin argumentos; devuelve nulo si no hay ventana en primer plano.
        let current = unsafe { GetForegroundWindow() };
        let mut process = 0u32;
        if !current.is_null() {
            // SAFETY: `process` es un `u32` válido durante toda la llamada.
            unsafe { GetWindowThreadProcessId(current, &mut process) };
        }
        if current == widget || (process != 0 && process == std::process::id()) {
            Foreground::Own
        } else if current.is_null() || is_shell_class(&class_name(current)) {
            Foreground::Shell
        } else {
            Foreground::App
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn normal() -> Mode {
        Mode::Normal { lowered_at: None }
    }

    #[test]
    fn sube_cuando_el_escritorio_tapa_al_widget_en_modo_fondo() {
        let now = Instant::now();

        assert_eq!(
            step(normal(), true, true, Foreground::Shell, now),
            (Mode::Raised, Action::Raise)
        );
        // Sin el escritorio encima (un clic normal en el escritorio), nada.
        assert_eq!(
            step(normal(), true, false, Foreground::Shell, now),
            (normal(), Action::None)
        );
        // En modo Encima no hace falta.
        assert_eq!(
            step(normal(), false, true, Foreground::Shell, now),
            (normal(), Action::None)
        );
    }

    #[test]
    fn vuelve_al_fondo_cuando_pasa_al_frente_otra_app() {
        let now = Instant::now();

        // Escritorio, shell o una ventana de la propia app (menú de la bandeja): sigue
        // arriba.
        for foreground in [Foreground::Shell, Foreground::Own] {
            assert_eq!(
                step(Mode::Raised, true, false, foreground, now),
                (Mode::Raised, Action::None)
            );
        }
        assert_eq!(
            step(Mode::Raised, true, false, Foreground::App, now),
            (
                Mode::Normal {
                    lowered_at: Some(now)
                },
                Action::Lower
            )
        );
        // Perdió el foco y volvió a su capa con el escritorio a la vista: se vuelve a subir.
        assert_eq!(
            step(Mode::Raised, true, true, Foreground::Shell, now),
            (Mode::Raised, Action::Raise)
        );
        assert_eq!(
            step(Mode::Raised, true, true, Foreground::Own, now),
            (Mode::Raised, Action::None)
        );
        // Si cambiaron a modo Encima, no se toca la capa.
        assert_eq!(
            step(Mode::Raised, false, false, Foreground::App, now),
            (normal(), Action::None)
        );
    }

    #[test]
    fn solo_sube_con_el_escritorio_en_primer_plano() {
        let now = Instant::now();

        // El menú de la bandeja (ventana propia) u otra app en primer plano: nada, aunque
        // el escritorio siga encima.
        for foreground in [Foreground::Own, Foreground::App] {
            assert_eq!(
                step(normal(), true, true, foreground, now),
                (normal(), Action::None)
            );
        }
    }

    #[test]
    fn no_vuelve_a_subir_enseguida_despues_de_bajar() {
        let lowered = Instant::now();
        let mode = Mode::Normal {
            lowered_at: Some(lowered),
        };

        assert_eq!(
            step(mode, true, true, Foreground::Shell, lowered + COOLDOWN / 2),
            (mode, Action::None)
        );
        assert_eq!(
            step(mode, true, true, Foreground::Shell, lowered + COOLDOWN),
            (Mode::Raised, Action::Raise)
        );
    }

    #[test]
    fn clases_del_escritorio_y_de_la_shell() {
        assert!(is_desktop_class("Progman"));
        assert!(is_desktop_class("WorkerW"));
        assert!(is_shell_class("Shell_TrayWnd"));
        assert!(is_shell_class("Progman"));
        assert!(is_shell_class("#32768"));
        assert!(!is_shell_class("Chrome_WidgetWin_1"));
        assert!(!is_shell_class("Tauri Window"));
    }
}
