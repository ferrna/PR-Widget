//! Ventana del widget: posición (la esquina superior derecha del monitor principal o la
//! que eligió el usuario al arrastrarlo), alto según el contenido y capa (detrás de todas
//! las ventanas o siempre encima).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, LogicalSize, Manager, PhysicalPosition, PhysicalSize, Runtime, Webview, WebviewUrl,
    WebviewWindowBuilder, Window,
};
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use crate::settings::{SettingsState, WidgetPosition};

/// Label de la ventana del widget (debe coincidir con `tauri.conf.json`).
pub const WIDGET_LABEL: &str = "widget";
/// Label de la ventana de configuración (se crea bajo demanda).
pub const SETTINGS_LABEL: &str = "settings";

/// Margen entre la ventana y los bordes del área de trabajo, en píxeles lógicos.
const MARGIN_LOGICAL: f64 = 12.0;
/// Ancho del widget en píxeles lógicos (el mismo de `tauri.conf.json`).
const WIDGET_WIDTH_LOGICAL: f64 = 360.0;
/// Alto mínimo del widget en píxeles lógicos.
const MIN_HEIGHT_LOGICAL: f64 = 48.0;
/// Parte del widget que tiene que quedar dentro de un monitor para poder agarrarlo, en
/// píxeles lógicos: el alto del header y un tramo de su ancho.
const GRAB_LOGICAL: f64 = 40.0;
/// Espera desde el último movimiento hasta guardar la posición.
const SAVE_POSITION_DELAY: Duration = Duration::from_millis(500);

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

/// Área de trabajo de un monitor, en píxeles físicos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkArea {
    /// Esquina superior izquierda.
    pub position: PhysicalPosition<i32>,
    /// Tamaño.
    pub size: PhysicalSize<u32>,
}

/// Si una ventana de ancho `width` con su esquina superior izquierda en `position` se
/// puede agarrar en alguna de las `areas`: su borde superior queda dentro del área con
/// `grab` píxeles de alto por debajo, y al menos `grab` píxeles de su ancho (o todo, si es
/// más angosta) se superponen con el área.
pub fn is_reachable(
    position: PhysicalPosition<i32>,
    width: u32,
    areas: &[WorkArea],
    grab: u32,
) -> bool {
    let (x, y) = (i64::from(position.x), i64::from(position.y));
    let (width, grab) = (i64::from(width), i64::from(grab));
    areas.iter().any(|area| {
        let left = i64::from(area.position.x);
        let top = i64::from(area.position.y);
        let right = left + i64::from(area.size.width);
        let bottom = top + i64::from(area.size.height);
        let overlap = (x + width).min(right) - x.max(left);
        y >= top && y + grab <= bottom && overlap >= grab.min(width)
    })
}

/// Alto de la ventana, en píxeles lógicos, para mostrar `content` píxeles de contenido sin
/// pasarse de `available`; nunca menos de [`MIN_HEIGHT_LOGICAL`]. Un valor no finito
/// (que no debería llegar del frontend) se trata como el mínimo.
pub fn fit_height(content: f64, available: f64) -> f64 {
    let content = if content.is_finite() {
        content
    } else {
        MIN_HEIGHT_LOGICAL
    };
    content.min(available).max(MIN_HEIGHT_LOGICAL).ceil()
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
    if let Some(position) = corner_position(window, window_size)? {
        window.set_position(position)?;
    }
    Ok(())
}

/// Posición de la esquina superior derecha para una ventana de `window_size` (ver
/// [`position_top_right`]); `None` sin información de monitores.
fn corner_position<R: Runtime>(
    window: &Window<R>,
    window_size: PhysicalSize<u32>,
) -> AppResult<Option<PhysicalPosition<i32>>> {
    let monitor = match window.primary_monitor()? {
        Some(monitor) => monitor,
        None => match window.current_monitor()? {
            Some(monitor) => monitor,
            None => return Ok(None),
        },
    };
    let work_area = monitor.work_area();
    let margin = (MARGIN_LOGICAL * monitor.scale_factor()).round() as u32;
    Ok(Some(top_right_position(
        work_area.position,
        work_area.size,
        window_size,
        margin,
    )))
}

/// Ubica el widget al iniciar: en la posición guardada si todavía se puede agarrar en
/// algún monitor (ver [`is_reachable`]); si no (monitor desconectado, otra resolución),
/// en la esquina superior derecha.
pub fn place_widget<R: Runtime>(
    window: &Window<R>,
    saved: Option<WidgetPosition>,
) -> AppResult<()> {
    if let Some(saved) = saved {
        let position = PhysicalPosition::new(saved.x, saved.y);
        if reachable_on_monitors(window, position)? {
            window.set_position(position)?;
            return Ok(());
        }
    }
    position_top_right(window)
}

/// Tras un cambio de escala o de monitor con una posición elegida por el usuario: la deja
/// donde está mientras se pueda agarrar; si no, la lleva a la esquina.
pub fn keep_reachable<R: Runtime>(
    window: &Window<R>,
    window_size: PhysicalSize<u32>,
) -> AppResult<()> {
    if reachable_on_monitors(window, window.outer_position()?)? {
        Ok(())
    } else {
        position_top_right_with_size(window, window_size)
    }
}

fn reachable_on_monitors<R: Runtime>(
    window: &Window<R>,
    position: PhysicalPosition<i32>,
) -> AppResult<bool> {
    let areas: Vec<WorkArea> = window
        .available_monitors()?
        .iter()
        .map(|monitor| {
            let area = monitor.work_area();
            WorkArea {
                position: area.position,
                size: area.size,
            }
        })
        .collect();
    let grab = (GRAB_LOGICAL * window.scale_factor()?).round() as u32;
    Ok(is_reachable(
        position,
        window.outer_size()?.width,
        &areas,
        grab,
    ))
}

/// Qué guardar tras un movimiento: "anclado a la esquina" si quedó en la esquina, la
/// posición si quedó en otro lado, y nada si quedó donde no se puede agarrar (por
/// ejemplo, minimizado por "Mostrar escritorio").
fn position_to_save<R: Runtime>(window: &Window<R>) -> AppResult<SaveDecision> {
    let current = window.outer_position()?;
    if window.is_minimized()? || !reachable_on_monitors(window, current)? {
        return Ok(SaveDecision::Keep);
    }
    if corner_position(window, window.outer_size()?)? == Some(current) {
        return Ok(SaveDecision::Save(None));
    }
    Ok(SaveDecision::Save(Some(WidgetPosition {
        x: current.x,
        y: current.y,
    })))
}

/// Qué hacer con la posición guardada tras un movimiento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SaveDecision {
    /// No tocarla.
    Keep,
    /// Guardar esta (`None`: anclado a la esquina).
    Save(Option<WidgetPosition>),
}

/// Guarda la posición del widget [`SAVE_POSITION_DELAY`] después del último movimiento
/// (un arrastre emite muchos) y reajusta el alto a la posición nueva. Los movimientos que
/// hace la app (ubicarlo en la esquina) también pasan por acá: quedan guardados como
/// "anclado a la esquina".
#[derive(Debug, Default)]
pub struct PositionSaver {
    /// Último movimiento recibido.
    generation: AtomicU64,
    /// Último movimiento ya procesado: si es menor que `generation`, hay un movimiento sin
    /// guardar (por ejemplo, un arrastre en curso).
    settled: AtomicU64,
    /// Último alto de contenido que informó el frontend (píxeles lógicos).
    content_height: Mutex<Option<f64>>,
}

impl PositionSaver {
    /// Programa el guardado; uno más nuevo cancela el anterior.
    pub fn schedule<R: Runtime>(&self, app: AppHandle<R>) {
        let generation = self.begin_move();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(SAVE_POSITION_DELAY).await;
            let saver = app.state::<PositionSaver>();
            if !saver.settle(generation) {
                return;
            }
            if let Err(err) = save_position(&app) {
                eprintln!("[pr-widget] no se pudo guardar la posición: {}", err.code());
            }
            // En la posición nueva puede entrar más (o menos) contenido.
            if let Some(height) = saver.content_height()
                && let Err(err) = widget_window(&app).and_then(|w| resize_to_content(&w, height))
            {
                eprintln!("[pr-widget] no se pudo ajustar el alto: {}", err.code());
            }
        });
    }

    /// Si hay un movimiento sin guardar todavía (arrastre en curso o recién terminado).
    pub fn moving(&self) -> bool {
        self.generation.load(Ordering::SeqCst) != self.settled.load(Ordering::SeqCst)
    }

    /// Recuerda el último alto de contenido informado.
    pub fn set_content_height(&self, height: f64) {
        *self.lock_height() = Some(height);
    }

    fn content_height(&self) -> Option<f64> {
        *self.lock_height()
    }

    fn lock_height(&self) -> std::sync::MutexGuard<'_, Option<f64>> {
        self.content_height
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Registra un movimiento y devuelve su número.
    fn begin_move(&self) -> u64 {
        self.generation.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// Marca procesado el movimiento `generation` si sigue siendo el último; `false` si
    /// llegó otro después (ese se encarga).
    fn settle(&self, generation: u64) -> bool {
        if self.generation.load(Ordering::SeqCst) != generation {
            return false;
        }
        self.settled.store(generation, Ordering::SeqCst);
        true
    }
}

fn save_position<R: Runtime>(app: &AppHandle<R>) -> AppResult<()> {
    let widget = widget_window(app)?;
    let SaveDecision::Save(position) = position_to_save(&widget)? else {
        return Ok(());
    };
    let settings = app.state::<SettingsState>();
    if settings.widget_position() != position {
        settings.update(|settings| settings.widget_position = position)?;
    }
    Ok(())
}

/// Vuelve a anclar el widget a la esquina superior derecha (menú de la bandeja).
pub fn reset_position<R: Runtime>(app: &AppHandle<R>) -> AppResult<()> {
    app.state::<SettingsState>()
        .update(|settings| settings.widget_position = None)?;
    let widget = widget_window(app)?;
    position_top_right(&widget)?;
    bring_to_front(&widget)
}

/// Ajusta el alto del widget a `content` píxeles lógicos de contenido, sin pasarse del
/// borde inferior del área de trabajo (si no entra, el contenido tiene scroll).
pub fn resize_to_content<R: Runtime>(window: &Window<R>, content: f64) -> AppResult<()> {
    let scale = window.scale_factor()?;
    let top = f64::from(window.outer_position()?.y);
    let monitor = match window.current_monitor()? {
        Some(monitor) => Some(monitor),
        None => window.primary_monitor()?,
    };
    let available = monitor.map_or(f64::INFINITY, |monitor| {
        let area = monitor.work_area();
        let bottom = f64::from(area.position.y) + f64::from(area.size.height);
        (bottom - top) / scale - MARGIN_LOGICAL
    });
    let height = fit_height(content, available);
    window.set_size(LogicalSize::new(WIDGET_WIDTH_LOGICAL, height))?;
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

/// Trae el widget al frente aunque esté en modo Fondo (clic en la bandeja, segunda
/// instancia, clic en una notificación). Queda arriba mientras tiene el foco; al perderlo
/// vuelve a su capa (`Focused(false)` en `lib.rs`).
pub fn bring_to_front<R: Runtime>(window: &Window<R>) -> AppResult<()> {
    window.show()?;
    let layer = window
        .try_state::<SettingsState>()
        .map(|settings| settings.layer())
        .unwrap_or_default();
    raise_while_focused(window, layer)?;
    window.set_focus()?;
    Ok(())
}

/// Al recibir el foco (clic en el widget) en modo Fondo, lo sube: mientras la ventana
/// está "siempre detrás", Windows la mantiene abajo aunque tenga el foco. Al perderlo
/// vuelve a su capa. En modo Encima ya está arriba.
pub fn raise_while_focused<R: Runtime>(window: &Window<R>, mode: LayerMode) -> AppResult<()> {
    if mode == LayerMode::Bottom {
        raise_above_normal(window)?;
    }
    Ok(())
}

/// Pone el widget arriba de las ventanas normales sin robar el foco. Solo para el modo
/// Fondo: deja "siempre encima" apagado.
///
/// Quitar "siempre detrás" no alcanza: en Windows, tao llama a
/// `SetWindowPos(HWND_NOTOPMOST)`, que no mueve una ventana que ya no está "siempre
/// encima". Activar "siempre encima" la sube arriba de todo, y desactivarlo
/// (`HWND_NOTOPMOST`) la deja arriba de las ventanas normales.
pub fn raise_above_normal<R: Runtime>(window: &Window<R>) -> AppResult<()> {
    window.set_always_on_bottom(false)?;
    window.set_always_on_top(true)?;
    window.set_always_on_top(false)?;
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

    fn area(x: i32, y: i32, width: u32, height: u32) -> WorkArea {
        WorkArea {
            position: pos(x, y),
            size: size(width, height),
        }
    }

    #[test]
    fn una_posicion_dentro_de_un_monitor_se_puede_agarrar() {
        let areas = [area(0, 0, 1920, 1040)];

        assert!(is_reachable(pos(800, 300), 360, &areas, 40));
        // Pegada al borde inferior con lugar justo para el header.
        assert!(is_reachable(pos(800, 1000), 360, &areas, 40));
        // Medio afuera a la derecha, pero con más de 40 px adentro.
        assert!(is_reachable(pos(1800, 10), 360, &areas, 40));
    }

    #[test]
    fn una_posicion_fuera_de_los_monitores_no_se_puede_agarrar() {
        let areas = [area(0, 0, 1920, 1040)];

        // Monitor desconectado a la derecha.
        assert!(!is_reachable(pos(2200, 100), 360, &areas, 40));
        // El header quedaría arriba del área.
        assert!(!is_reachable(pos(800, -5), 360, &areas, 40));
        // El header quedaría debajo del área.
        assert!(!is_reachable(pos(800, 1010), 360, &areas, 40));
        // Solo 20 px adentro.
        assert!(!is_reachable(pos(1900, 100), 360, &areas, 40));
        // Minimizada por Windows.
        assert!(!is_reachable(pos(-32000, -32000), 360, &areas, 40));
        assert!(!is_reachable(pos(800, 300), 360, &[], 40));
    }

    #[test]
    fn con_dos_monitores_alcanza_con_estar_en_uno() {
        let areas = [area(0, 0, 1920, 1040), area(-1280, 200, 1280, 984)];

        assert!(is_reachable(pos(-1000, 300), 360, &areas, 40));
        // Entre los dos: arriba del segundo y a la izquierda del primero.
        assert!(!is_reachable(pos(-1000, 100), 360, &areas, 40));
    }

    #[test]
    fn el_alto_se_ajusta_al_contenido_sin_pasarse_del_area() {
        assert_eq!(fit_height(212.4, 900.0), 213.0);
        assert_eq!(fit_height(1500.0, 900.0), 900.0);
        assert_eq!(fit_height(10.0, 900.0), MIN_HEIGHT_LOGICAL);
        assert_eq!(fit_height(500.0, 20.0), MIN_HEIGHT_LOGICAL);
        assert_eq!(fit_height(f64::NAN, 900.0), MIN_HEIGHT_LOGICAL);
        assert_eq!(fit_height(f64::INFINITY, 900.0), MIN_HEIGHT_LOGICAL);
        assert_eq!(fit_height(300.0, f64::INFINITY), 300.0);
    }

    #[test]
    fn el_guardado_espera_al_ultimo_movimiento() {
        let saver = PositionSaver::default();
        assert!(!saver.moving());

        let first = saver.begin_move();
        let second = saver.begin_move();
        assert!(saver.moving());

        // El primero llega tarde: no guarda, y el arrastre sigue "en curso".
        assert!(!saver.settle(first));
        assert!(saver.moving());
        assert!(saver.settle(second));
        assert!(!saver.moving());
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
