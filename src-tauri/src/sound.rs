//! Sonido de los avisos: uno por ciclo, aunque se muestren varios.
//!
//! - **Windows:** el sonido "Detención crítica" del esquema de sonidos del sistema
//!   (`MessageBeep(MB_ICONHAND)`, el mismo que `SystemSounds.Hand`). Los toasts solo
//!   admiten sonidos `ms-winsoundevent:Notification.*`, así que el aviso queda mudo (el
//!   plugin lo arma con `<audio silent="true"/>` si no se le pide un sonido) y suena acá.
//!   No suena si Windows no está aceptando notificaciones (presentación, pantalla
//!   completa, horas silenciosas).
//! - **macOS:** suena el aviso mismo con [`MACOS_SOUND`] (ver `notify::deliver`).

/// Sonido del sistema de macOS para el primer aviso del ciclo (el más parecido a
/// "Detención crítica").
#[cfg(target_os = "macos")]
pub const MACOS_SOUND: &str = "Basso";

/// Si corresponde sonar: con el sonido encendido y al menos un aviso mostrado.
pub fn should_play(enabled: bool, shown: usize) -> bool {
    enabled && shown > 0
}

/// Si Windows acepta notificaciones según `SHQueryUserNotificationState`. Si la consulta
/// falla (`hresult` negativo), se asume que sí: es preferible un sonido de más a perder
/// el aviso.
#[cfg_attr(not(windows), allow(dead_code))]
fn accepts_notifications(hresult: i32, state: i32) -> bool {
    /// `QUNS_ACCEPTS_NOTIFICATIONS`.
    const ACCEPTS: i32 = 5;
    hresult < 0 || state == ACCEPTS
}

/// Reproduce el sonido de los avisos (ver el módulo). Nunca falla: un error solo se
/// registra.
#[cfg(windows)]
pub fn play() {
    use windows_sys::Win32::System::Diagnostics::Debug::MessageBeep;
    use windows_sys::Win32::UI::Shell::SHQueryUserNotificationState;
    use windows_sys::Win32::UI::WindowsAndMessaging::MB_ICONHAND;

    let mut state = 0;
    // SAFETY: `state` es un `i32` válido que vive durante toda la llamada.
    let hresult = unsafe { SHQueryUserNotificationState(&mut state) };
    if !accepts_notifications(hresult, state) {
        return;
    }
    // SAFETY: no recibe punteros; solo pide reproducir un sonido del sistema (asíncrono).
    if unsafe { MessageBeep(MB_ICONHAND) } == 0 {
        eprintln!("[pr-widget] no se pudo reproducir el sonido del aviso");
    }
}

/// En macOS suena el aviso mismo; en otros sistemas no hay sonido.
#[cfg(not(windows))]
pub fn play() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suena_una_vez_si_se_mostro_algun_aviso_y_el_sonido_esta_encendido() {
        assert!(should_play(true, 1));
        assert!(should_play(true, 3));
        assert!(!should_play(true, 0));
        assert!(!should_play(false, 2));
    }

    #[test]
    fn respeta_el_estado_de_notificaciones_de_windows() {
        // QUNS_ACCEPTS_NOTIFICATIONS.
        assert!(accepts_notifications(0, 5));
        // Presentación, pantalla completa, horas silenciosas, ocupado, sin usuario.
        for state in [1, 2, 3, 4, 6, 7] {
            assert!(!accepts_notifications(0, state), "estado {state}");
        }
        // La consulta falló: suena igual.
        assert!(accepts_notifications(-2_147_467_259, 0));
    }

    #[cfg(windows)]
    #[test]
    fn la_constante_coincide_con_windows() {
        use windows_sys::Win32::UI::Shell::QUNS_ACCEPTS_NOTIFICATIONS;
        assert_eq!(QUNS_ACCEPTS_NOTIFICATIONS, 5);
    }
}
