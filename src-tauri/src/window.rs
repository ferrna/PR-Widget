//! Ventana del widget: posición fija en la esquina superior derecha del monitor
//! principal y capa (detrás de todas las ventanas o siempre encima).

use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalSize, Runtime, Webview, WebviewUrl,
    WebviewWindowBuilder, Window,
};
use ts_rs::TS;

use crate::error::{AppError, AppResult};

/// Label de la ventana del widget (debe coincidir con `tauri.conf.json`).
pub const WIDGET_LABEL: &str = "widget";
/// Label de la ventana de configuración (se crea bajo demanda).
pub const SETTINGS_LABEL: &str = "settings";

/// Margen entre la ventana y los bordes del área de trabajo, en píxeles lógicos.
const MARGIN_LOGICAL: f64 = 12.0;

/// Capa de la ventana. Se guarda en la configuración (`settings.rs`). El tipo de
/// TypeScript se genera en `src/ipc/bindings/LayerMode.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum LayerMode {
    /// Detrás de todas las ventanas (capa de escritorio).
    #[default]
    Bottom,
    /// Siempre encima de las demás ventanas.
    Top,
}

/// Posición (esquina superior izquierda de la ventana) para que quede pegada arriba a
/// la derecha del área de trabajo, con `margin` de separación. Todo en píxeles físicos.
///
/// Si la ventana no entra a lo ancho, se alinea con el borde izquierdo del área.
pub fn top_right_position(
    work_area_position: PhysicalPosition<i32>,
    work_area_size: PhysicalSize<u32>,
    window_size: PhysicalSize<u32>,
    margin: u32,
) -> PhysicalPosition<i32> {
    let free_width =
        i64::from(work_area_size.width) - i64::from(window_size.width) - i64::from(margin);
    let x = i64::from(work_area_position.x) + free_width.max(0);
    let y = i64::from(work_area_position.y) + i64::from(margin);
    PhysicalPosition::new(saturate_i32(x), saturate_i32(y))
}

fn saturate_i32(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(if value < 0 { i32::MIN } else { i32::MAX })
}

/// Mueve la ventana a la esquina superior derecha del monitor principal (o del monitor
/// actual si el sistema no informa uno principal). Sin información de monitores, no la mueve.
pub fn position_top_right<R: Runtime>(window: &Window<R>) -> AppResult<()> {
    let window_size = window.outer_size()?;
    position_top_right_with_size(window, window_size)
}

/// Igual que [`position_top_right`], pero con el tamaño de la ventana ya conocido: en
/// `ScaleFactorChanged`, `outer_size()` todavía puede devolver el tamaño anterior.
/// Válido porque la ventana no tiene decoraciones (tamaño exterior = interior).
pub fn position_top_right_with_size<R: Runtime>(
    window: &Window<R>,
    window_size: PhysicalSize<u32>,
) -> AppResult<()> {
    let monitor = match window.primary_monitor()? {
        Some(monitor) => monitor,
        None => match window.current_monitor()? {
            Some(monitor) => monitor,
            None => return Ok(()),
        },
    };
    let work_area = monitor.work_area();
    let margin = (MARGIN_LOGICAL * monitor.scale_factor()).round() as u32;
    let position = top_right_position(work_area.position, work_area.size, window_size, margin);
    window.set_position(position)?;
    Ok(())
}

/// Aplica la capa a la ventana. Primero se desactiva la capa contraria para que nunca
/// queden las dos activas a la vez.
pub fn apply_layer<R: Runtime>(window: &Window<R>, mode: LayerMode) -> AppResult<()> {
    match mode {
        LayerMode::Bottom => {
            window.set_always_on_top(false)?;
            window.set_always_on_bottom(true)?;
        }
        LayerMode::Top => {
            window.set_always_on_bottom(false)?;
            window.set_always_on_top(true)?;
        }
    }
    Ok(())
}

/// Ventana (nativa) del widget.
pub fn widget_window<R: Runtime, M: Manager<R>>(manager: &M) -> AppResult<Window<R>> {
    let webview_window = manager
        .get_webview_window(WIDGET_LABEL)
        .ok_or(AppError::WindowNotFound(WIDGET_LABEL))?;
    let webview: &Webview<R> = webview_window.as_ref();
    Ok(webview.window())
}

/// Abre la ventana de configuración, o la trae al frente si ya está abierta (instancia
/// única). Se llama desde un comando `async`: en Windows, crear una ventana desde un
/// comando síncrono bloquea el hilo principal.
pub fn open_settings_window<R: Runtime>(app: &AppHandle<R>) -> AppResult<()> {
    if let Some(window) = app.get_webview_window(SETTINGS_LABEL) {
        window.unminimize()?;
        window.show()?;
        window.set_focus()?;
        return Ok(());
    }
    WebviewWindowBuilder::new(app, SETTINGS_LABEL, WebviewUrl::App("index.html".into()))
        .title("PR Widget: configuración")
        .inner_size(520.0, 680.0)
        .min_inner_size(420.0, 480.0)
        .resizable(true)
        .build()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos(x: i32, y: i32) -> PhysicalPosition<i32> {
        PhysicalPosition::new(x, y)
    }

    fn size(width: u32, height: u32) -> PhysicalSize<u32> {
        PhysicalSize::new(width, height)
    }

    #[test]
    fn esquina_superior_derecha_del_monitor_principal() {
        // Área de trabajo 1920x1040 (barra de tareas abajo), ventana de 360 px, margen 12.
        let position = top_right_position(pos(0, 0), size(1920, 1040), size(360, 480), 12);

        assert_eq!(position, pos(1548, 12));
    }

    #[test]
    fn respeta_el_origen_del_area_de_trabajo() {
        // Monitor principal a la derecha de otro, con barra de tareas arriba (40 px), escala 150 %.
        let position = top_right_position(pos(1920, 40), size(2560, 1400), size(540, 720), 18);

        assert_eq!(position, pos(3922, 58));
    }

    #[test]
    fn soporta_coordenadas_negativas() {
        // Monitor principal a la izquierda del origen.
        let position = top_right_position(pos(-1280, 0), size(1280, 984), size(360, 480), 12);

        assert_eq!(position, pos(-372, 12));
    }

    #[test]
    fn ventana_mas_ancha_que_el_area_se_alinea_a_la_izquierda() {
        let position = top_right_position(pos(100, 0), size(300, 800), size(360, 480), 12);

        assert_eq!(position, pos(100, 12));
    }

    #[test]
    fn satura_en_lugar_de_desbordar() {
        let position =
            top_right_position(pos(i32::MAX, i32::MAX), size(u32::MAX, 10), size(0, 0), 10);

        assert_eq!(position, pos(i32::MAX, i32::MAX));
    }

    #[test]
    fn layer_mode_se_serializa_en_minusculas() {
        assert_eq!(
            serde_json::to_string(&LayerMode::Bottom).unwrap(),
            "\"bottom\""
        );
        assert_eq!(serde_json::to_string(&LayerMode::Top).unwrap(), "\"top\"");
        assert_eq!(
            serde_json::from_str::<LayerMode>("\"top\"").unwrap(),
            LayerMode::Top
        );
        assert!(serde_json::from_str::<LayerMode>("\"encima\"").is_err());
    }
}
