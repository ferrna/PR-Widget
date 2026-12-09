# Proxy de implementación: widget movible, bandeja y UI con estados (Hitos 5 y 6)

> Basado en: [plans/widget-ui-sistema-revision.md](./widget-ui-sistema-revision.md)
> Gaps a resolver: S1–S17 (todos).

El código se escribió y verificó en un worktree descartable: `cargo fmt`, `cargo clippy --all-targets -D warnings`, tests de los módulos tocados (`tracker::view`, `window`, `settings`, `dto`, `poller`, `notify`), `pnpm typecheck`, `pnpm lint`, `pnpm build` y `vitest` (45 tests). Los bloques ANTES salen de `git show HEAD:<archivo>` y se comprobó por script que aplicar cada reemplazo reproduce el archivo final.

## APIs verificadas en el código fuente

- **Arrastre** (`tauri` 2.13, `src/window/scripts/drag.js`): `data-tauri-drag-region="deep"` hace arrastrable todo el subárbol; los elementos clicables (botones) sin el atributo bloquean el arrastre. Llama a `plugin:window|start_dragging`.
- **Bandeja** (`tauri` 2.13, `src/tray/mod.rs`): `TrayIconBuilder::build` registra el ícono en la app (vive hasta salir); `show_menu_on_left_click(false)` deja el clic izquierdo para traer el widget.
- **Capa en Windows** (`tao` 0.38, `window_state.rs` y `event_loop.rs`): con `ALWAYS_ON_BOTTOM`, cada `WM_WINDOWPOSCHANGING` fuerza `HWND_BOTTOM` (por eso el clic no la sube); al quitar el flag se llama a `SetWindowPos(HWND_NOTOPMOST)`, que la pone sobre las ventanas normales.
- **Instancia única** (`tauri-plugin-single-instance` 2.5.5): `init(|app, args, cwd| ...)` corre en la primera instancia.

## Tabla de referencia rápida

| Paso | Archivo | Acción | Líneas | Descripción |
|---|---|---|---|---|
| 1 | `src-tauri/Cargo.toml` | Modificar | `[dependencies]` | Feature de la bandeja y plugin de instancia única |
| 2 | `src-tauri/tauri.conf.json` | Modificar | ventana `widget` | Sin botón en la barra de tareas |
| 3 | `src-tauri/build.rs` | Modificar | lista de comandos | Permisos de los comandos nuevos |
| 4 | `src-tauri/capabilities/widget.json` | Modificar | `permissions` | Capability del widget |
| 5 | `src-tauri/src/settings.rs` | Modificar | `WidgetPosition`, `Settings`, getters, tests | Posición guardada y modo compacto |
| 6 | `src-tauri/src/window.rs` | Modificar | constantes, `is_reachable`, `fit_height`, `place_widget`, `keep_reachable`, `PositionSaver`, `reset_position`, `resize_to_content`, `bring_to_front`, `raise_while_focused`, tests | Posición, alto y traer al frente |
| 7 | `src-tauri/src/tracker/view.rs` | Modificar | `CardStatus`, `SnapshotSummary`, `PrCard.status`, `cards(state, me)`, `summary`, `status`, `author_approved`, tests | Estado por rol y resumen |
| 8 | `src-tauri/src/dto.rs` | Modificar | imports, `Snapshot` | `Snapshot.summary` |
| 9 | `src-tauri/src/poller.rs` | Modificar | `snapshot`, test ignorado | El snapshot con la cuenta y el resumen |
| 10 | `src-tauri/src/commands.rs` | Modificar | antes de `get_snapshot` | Comandos `get_compact`, `set_compact` y `report_content_height` |
| 11 | `src-tauri/src/notify.rs` | Modificar | `show_widget` | El clic en una notificación trae el widget al frente |
| 12 | `src-tauri/src/tray.rs` | Crear | 1-84 (nuevo) | Bandeja del sistema |
| 13 | `src-tauri/src/lib.rs` | Modificar | módulos, builder, `setup`, `on_window_event`, comandos, `saved_position` | Bandeja, instancia única, ubicación y eventos de ventana |
| 14 | `src/ipc/bindings/*.ts` | Generar | 4 archivos (generados) | Regenerar los bindings |
| 15 | `src/assets/logo.png` | Copiar | binario (nuevo) | Logo del widget |
| 16 | `src/components/icons.tsx` | Crear | 1-99 (nuevo) | Íconos SVG |
| 17 | `src/ipc/commands.ts` | Modificar | antes de `getSnapshot` | Comandos nuevos en el frontend |
| 18 | `src/hooks/useContentHeight.ts` | Crear | 1-37 (nuevo) | Hook del alto del contenido |
| 19 | `src/windows/widget/status.ts` | Crear | 1-39 (nuevo) | Textos y colores de los estados |
| 20 | `src/windows/widget/SummaryCounts.tsx` | Crear | 1-27 (nuevo) | Contadores del modo compacto |
| 21 | `src/windows/widget/PrCardView.tsx` | Crear | 1-86 (nuevo) | Tarjeta |
| 22 | `src/windows/widget/LayerControl.tsx` | Crear | 1-131 (nuevo) | Capa colapsable |
| 23 | `src/windows/widget/WidgetApp.tsx` | Reescribir | 1-214 (reescrito; antes 90 líneas) | Widget: header arrastrable, tarjetas y modo compacto |
| 24 | `src/windows/widget/SnapshotPanel.tsx` | Borrar | archivos completos (se borran) | Quitar la vista provisoria |
| 25 | `src/styles/global.css` | Modificar | colores de estado, `.widget`, header, `.icon-button`, tarjetas, contadores, capa; se quitan los de la vista provisoria | Estilos |
| 26 | `src/test/fixtures.ts` | Modificar | `card`, `snapshot` | Fixtures |
| 27 | `src/windows/widget/WidgetApp.test.tsx` | Reescribir | 1-224 (reescrito; antes 85 líneas) | Tests del widget |
| 28 | `src/windows/widget/LayerControl.test.tsx` | Crear | 1-98 (nuevo) | Tests de la capa |
| 29 | `src/windows/widget/PrCardView.test.tsx` | Crear | 1-68 (nuevo) | Tests de la tarjeta |
| 30 | `docs/arquitectura.md` | Modificar | "Ventanas", sección nueva de estados, contrato, plan por hitos | Arquitectura |
| 31 | `docs/pruebas-manuales.md` | Modificar | tablas de Windows y macOS | Pruebas manuales W14–W24 y M10 |
| 32 | `README.md` | Modificar | estado | README |

## Pasos de implementación

### Paso 1: Feature de la bandeja y plugin de instancia única

**Archivo:** `src-tauri/Cargo.toml`
**Líneas:** `[dependencies]`
**Resuelve:** S1, S4

**Cambio 1** (líneas 20-24 del archivo actual)

**ANTES:**

```toml

[dependencies]
tauri = { version = "2.13", features = [] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
```

**DESPUÉS:**

```toml

[dependencies]
# `tray-icon`: ícono en la bandeja del sistema (iconos ocultos / barra de menús).
tauri = { version = "2.13", features = ["tray-icon"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
```

**Cambio 2** (líneas 42-45 del archivo actual)

**ANTES:**

```toml
# 2.8 reporta el clic en escritorio (`on_action`, acción `tap`).
tauri-plugin-notification = "2.8"

[dev-dependencies]
```

**DESPUÉS:**

```toml
# 2.8 reporta el clic en escritorio (`on_action`, acción `tap`).
tauri-plugin-notification = "2.8"
# Una sola instancia: abrir la app de nuevo trae el widget al frente.
tauri-plugin-single-instance = "2.5"

[dev-dependencies]
```


**Por qué:** `tray-icon` es la feature de Tauri para el ícono de la bandeja. `tauri-plugin-single-instance` 2.5.5 (MSRV 1.90). `Cargo.lock` se actualiza solo (no se muestra).

### Paso 2: Sin botón en la barra de tareas

**Archivo:** `src-tauri/tauri.conf.json`
**Líneas:** ventana `widget`
**Resuelve:** S2

**Cambio 1** (líneas 27-31 del archivo actual)

**ANTES:**

```json
        "alwaysOnBottom": true,
        "visible": false,
        "skipTaskbar": false,
        "visibleOnAllWorkspaces": true
      }
```

**DESPUÉS:**

```json
        "alwaysOnBottom": true,
        "visible": false,
        "skipTaskbar": true,
        "visibleOnAllWorkspaces": true
      }
```


**Por qué:** La app vive en la bandeja (decisión del usuario).

### Paso 3: Permisos de los comandos nuevos

**Archivo:** `src-tauri/build.rs`
**Líneas:** lista de comandos
**Resuelve:** S8, S11

**Cambio 1** (líneas 12-15 del archivo actual)

**ANTES:**

```rust
            "open_pr",
            "open_settings",
            "get_settings",
            "update_settings",
```

**DESPUÉS:**

```rust
            "open_pr",
            "open_settings",
            "get_compact",
            "set_compact",
            "report_content_height",
            "get_settings",
            "update_settings",
```


**Por qué:** Cada comando necesita su `allow-<comando>`.

### Paso 4: Capability del widget

**Archivo:** `src-tauri/capabilities/widget.json`
**Líneas:** `permissions`
**Resuelve:** S5, S8, S11

**Cambio 1** (líneas 7-10 del archivo actual)

**ANTES:**

```json
    "core:event:allow-listen",
    "core:event:allow-unlisten",
    "allow-get-layer-mode",
    "allow-set-layer-mode",
```

**DESPUÉS:**

```json
    "core:event:allow-listen",
    "core:event:allow-unlisten",
    "core:window:allow-start-dragging",
    "allow-get-layer-mode",
    "allow-set-layer-mode",
```

**Cambio 2** (líneas 14-18 del archivo actual)

**ANTES:**

```json
    "allow-remove-pr",
    "allow-open-pr",
    "allow-open-settings"
  ]
}
```

**DESPUÉS:**

```json
    "allow-remove-pr",
    "allow-open-pr",
    "allow-open-settings",
    "allow-get-compact",
    "allow-set-compact",
    "allow-report-content-height"
  ]
}
```


**Por qué:** `core:window:allow-start-dragging` lo usa `data-tauri-drag-region`. Sin `allow-internal-toggle-maximize`: el doble clic en el header no hace nada (la ventana no se maximiza).

### Paso 5: Posición guardada y modo compacto

**Archivo:** `src-tauri/src/settings.rs`
**Líneas:** `WidgetPosition`, `Settings`, getters, tests
**Resuelve:** S6, S11, S17

**Cambio 1** (líneas 85-88 del archivo actual)

**ANTES:**

```rust
}

/// Configuración de la app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
```

**DESPUÉS:**

```rust
}

/// Posición del widget elegida por el usuario al arrastrarlo: esquina superior izquierda
/// de la ventana, en píxeles físicos. No cruza el IPC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WidgetPosition {
    /// Coordenada horizontal (puede ser negativa con varios monitores).
    pub x: i32,
    /// Coordenada vertical.
    pub y: i32,
}

/// Configuración de la app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
```

**Cambio 2** (líneas 105-108 del archivo actual)

**ANTES:**

```rust
    /// Notificaciones del sistema.
    pub notifications: NotificationPrefs,
}
```

**DESPUÉS:**

```rust
    /// Notificaciones del sistema.
    pub notifications: NotificationPrefs,
    /// Posición del widget; `None`: anclado arriba a la derecha.
    pub widget_position: Option<WidgetPosition>,
    /// Widget compacto (solo el logo y los contadores).
    pub compact: bool,
}
```

**Cambio 3** (líneas 118-121 del archivo actual)

**ANTES:**

```rust
            watched_repos: Vec::new(),
            notifications: NotificationPrefs::default(),
        }
    }
```

**DESPUÉS:**

```rust
            watched_repos: Vec::new(),
            notifications: NotificationPrefs::default(),
            widget_position: None,
            compact: false,
        }
    }
```

**Cambio 4** (líneas 218-221 del archivo actual)

**ANTES:**

```rust
    }

    /// Aplica `change` sobre una copia, la valida y la guarda en disco; recién entonces
    /// reemplaza la configuración en memoria. Si algo falla, no cambia nada.
```

**DESPUÉS:**

```rust
    }

    /// Posición guardada del widget (`None`: anclado a la esquina).
    pub fn widget_position(&self) -> Option<WidgetPosition> {
        self.lock().widget_position
    }

    /// Si el widget está compacto.
    pub fn compact(&self) -> bool {
        self.lock().compact
    }

    /// Aplica `change` sobre una copia, la valida y la guarda en disco; recién entonces
    /// reemplaza la configuración en memoria. Si algo falla, no cambia nada.
```

**Cambio 5** (líneas 268-272 del archivo actual)

**ANTES:**

```rust
        assert_eq!(settings.poll_interval_minutes, 2);
        assert!(!settings.autostart);
        assert!(settings.validate().is_ok());
    }
```

**DESPUÉS:**

```rust
        assert_eq!(settings.poll_interval_minutes, 2);
        assert!(!settings.autostart);
        assert_eq!(settings.widget_position, None);
        assert!(!settings.compact);
        assert!(settings.validate().is_ok());
    }

    #[test]
    fn guarda_la_posicion_y_el_modo_compacto() {
        let (_dir, path) = settings_path();
        let state = SettingsState::load(path.clone());

        state
            .update(|settings| {
                settings.widget_position = Some(WidgetPosition { x: -1200, y: 40 });
                settings.compact = true;
            })
            .unwrap();

        let reloaded = SettingsState::load(path.clone());
        assert_eq!(
            reloaded.widget_position(),
            Some(WidgetPosition { x: -1200, y: 40 })
        );
        assert!(reloaded.compact());
        let json: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(
            json["widgetPosition"],
            serde_json::json!({"x": -1200, "y": 40})
        );
    }
```


**Por qué:** `#[serde(default)]` del struct: un archivo anterior carga `widgetPosition: null` y `compact: false` sin cambiar la versión.

### Paso 6: Posición, alto y traer al frente

**Archivo:** `src-tauri/src/window.rs`
**Líneas:** constantes, `is_reachable`, `fit_height`, `place_widget`, `keep_reachable`, `PositionSaver`, `reset_position`, `resize_to_content`, `bring_to_front`, `raise_while_focused`, tests
**Resuelve:** S3, S6, S7, S8, S17

**Cambio 1** (líneas 1-8 del archivo actual)

**ANTES:**

```rust
//! Ventana del widget: posición fija en la esquina superior derecha del monitor
//! principal y capa (detrás de todas las ventanas o siempre encima).

use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalSize, Runtime, Webview, WebviewUrl,
    WebviewWindowBuilder, Window,
};
```

**DESPUÉS:**

```rust
//! Ventana del widget: posición (la esquina superior derecha del monitor principal o la
//! que eligió el usuario al arrastrarlo), alto según el contenido y capa (detrás de todas
//! las ventanas o siempre encima).

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, LogicalSize, Manager, PhysicalPosition, PhysicalSize, Runtime, Webview, WebviewUrl,
    WebviewWindowBuilder, Window,
};
```

**Cambio 2** (líneas 10-13 del archivo actual)

**ANTES:**

```rust

use crate::error::{AppError, AppResult};

/// Label de la ventana del widget (debe coincidir con `tauri.conf.json`).
```

**DESPUÉS:**

```rust

use crate::error::{AppError, AppResult};
use crate::settings::{SettingsState, WidgetPosition};

/// Label de la ventana del widget (debe coincidir con `tauri.conf.json`).
```

**Cambio 3** (líneas 18-21 del archivo actual)

**ANTES:**

```rust
/// Margen entre la ventana y los bordes del área de trabajo, en píxeles lógicos.
const MARGIN_LOGICAL: f64 = 12.0;

/// Capa de la ventana. Se guarda en la configuración (`settings.rs`). El tipo de
```

**DESPUÉS:**

```rust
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
```

**Cambio 4** (líneas 53-56 del archivo actual)

**ANTES:**

```rust
}

/// Mueve la ventana a la esquina superior derecha del monitor principal (o del monitor
/// actual si el sistema no informa uno principal). Sin información de monitores, no la mueve.
```

**DESPUÉS:**

```rust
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
```

**Cambio 5** (líneas 67-81 del archivo actual)

**ANTES:**

```rust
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
```

**DESPUÉS:**

```rust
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
/// (un arrastre emite muchos). Los movimientos que hace la app (ubicarlo en la esquina)
/// también pasan por acá: quedan guardados como "anclado a la esquina".
#[derive(Debug, Default)]
pub struct PositionSaver {
    generation: AtomicU64,
}

impl PositionSaver {
    /// Programa el guardado; uno más nuevo cancela el anterior.
    pub fn schedule<R: Runtime>(&self, app: AppHandle<R>) {
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(SAVE_POSITION_DELAY).await;
            let current = app
                .state::<PositionSaver>()
                .generation
                .load(Ordering::SeqCst);
            if current != generation {
                return;
            }
            if let Err(err) = save_position(&app) {
                eprintln!("[pr-widget] no se pudo guardar la posición: {}", err.code());
            }
        });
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
```

**Cambio 6** (líneas 93-96 del archivo actual)

**ANTES:**

```rust
            window.set_always_on_top(true)?;
        }
    }
    Ok(())
```

**DESPUÉS:**

```rust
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
    window.set_always_on_bottom(false)?;
    window.set_focus()?;
    Ok(())
}

/// Al recibir el foco (clic en el widget) en modo Fondo, lo levanta: mientras la ventana
/// está "siempre detrás", Windows la mantiene abajo aunque tenga el foco. Al perderlo
/// vuelve a su capa.
pub fn raise_while_focused<R: Runtime>(window: &Window<R>, mode: LayerMode) -> AppResult<()> {
    if mode == LayerMode::Bottom {
        window.set_always_on_bottom(false)?;
    }
    Ok(())
```

**Cambio 7** (líneas 176-179 del archivo actual)

**ANTES:**

```rust
    }

    #[test]
    fn layer_mode_se_serializa_en_minusculas() {
```

**DESPUÉS:**

```rust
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
    fn layer_mode_se_serializa_en_minusculas() {
```


**Por qué:** Las decisiones (agarrable, anclado, alto) son funciones puras con tests. Verificado en tao 0.38: con `always_on_bottom` cada reposicionamiento fuerza `HWND_BOTTOM`; al quitarlo usa `HWND_NOTOPMOST`, que la sube.

### Paso 7: Estado por rol y resumen

**Archivo:** `src-tauri/src/tracker/view.rs`
**Líneas:** `CardStatus`, `SnapshotSummary`, `PrCard.status`, `cards(state, me)`, `summary`, `status`, `author_approved`, tests
**Resuelve:** S9, S10, S17

**Cambio 1** (líneas 17-20 del archivo actual)

**ANTES:**

```rust
    /// Revisores asignados.
    pub reviewers: u32,
}
```

**DESPUÉS:**

```rust
    /// Revisores asignados.
    pub reviewers: u32,
}

/// Estado de la tarjeta desde el punto de vista del usuario: define el color del chip y
/// en qué contador del modo compacto suma (ver [`summary`]). Si el usuario es autor y
/// revisor, cuenta como autor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CardStatus {
    /// Rechazado o reemplazado.
    Closed,
    /// Borrador.
    Draft,
    /// Autor: alguien pide cambios.
    ChangesRequested,
    /// Autor: aprobaron todos los revisores asignados (ver [`author_approved`]).
    Approved,
    /// Autor: falta aprobación.
    AwaitingApproval,
    /// Revisor: ya lo aprobé.
    ApprovedByMe,
    /// Revisor: pedí cambios.
    ChangesRequestedByMe,
    /// Revisor: me toca revisar.
    NeedsMyReview,
}

/// Contadores del modo compacto. Un PR suma al total y, según su [`CardStatus`], a uno
/// de los colores (o a ninguno: cerrado, borrador, o ya revisado por mí).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SnapshotSummary {
    /// Tarjetas visibles.
    pub total: u32,
    /// Verde: mis PRs aprobados.
    pub approved: u32,
    /// Amarillo: mis PRs esperando aprobación.
    pub awaiting_approval: u32,
    /// Naranja: PRs que me toca revisar.
    pub to_review: u32,
    /// Rojo: piden cambios en mis PRs.
    pub changes_requested: u32,
}
```

**Cambio 2** (líneas 47-50 del archivo actual)

**ANTES:**

```rust
    /// Estado.
    pub state: CardState,
    /// Aprobaciones.
    pub approvals: Approvals,
```

**DESPUÉS:**

```rust
    /// Estado.
    pub state: CardState,
    /// Estado desde el punto de vista del usuario.
    pub status: CardStatus,
    /// Aprobaciones.
    pub approvals: Approvals,
```

**Cambio 3** (líneas 64-69 del archivo actual)

**ANTES:**

```rust

/// Tarjetas visibles (sin las ocultas): abiertas por `updated_on` descendente y cerradas al
/// final, también por `updated_on` descendente; la clave desempata.
pub fn cards(state: &TrackerState) -> Vec<PrCard> {
    let mut visible: Vec<&TrackedPr> = state
        .prs
```

**DESPUÉS:**

```rust

/// Tarjetas visibles (sin las ocultas): abiertas por `updated_on` descendente y cerradas al
/// final, también por `updated_on` descendente; la clave desempata. `me` es el UUID de la
/// cuenta configurada (para saber si ya aprobé un PR que reviso).
pub fn cards(state: &TrackerState, me: Option<&str>) -> Vec<PrCard> {
    let mut visible: Vec<&TrackedPr> = state
        .prs
```

**Cambio 4** (líneas 78-85 del archivo actual)

**ANTES:**

```rust
            .then_with(|| a.key().cmp(&b.key()))
    });
    visible.into_iter().map(card).collect()
}

fn card(pr: &TrackedPr) -> PrCard {
    let reviewers = pr.participants.iter().filter(|p| p.reviewer);
    let approvals = Approvals {
```

**DESPUÉS:**

```rust
            .then_with(|| a.key().cmp(&b.key()))
    });
    visible.into_iter().map(|pr| card(pr, me)).collect()
}

/// Contadores del modo compacto para las tarjetas visibles.
pub fn summary(cards: &[PrCard]) -> SnapshotSummary {
    let mut summary = SnapshotSummary {
        total: count(cards.iter()),
        ..SnapshotSummary::default()
    };
    for card in cards {
        let counter = match card.status {
            CardStatus::Approved => &mut summary.approved,
            CardStatus::AwaitingApproval => &mut summary.awaiting_approval,
            CardStatus::NeedsMyReview => &mut summary.to_review,
            CardStatus::ChangesRequested => &mut summary.changes_requested,
            CardStatus::Closed
            | CardStatus::Draft
            | CardStatus::ApprovedByMe
            | CardStatus::ChangesRequestedByMe => continue,
        };
        *counter = counter.saturating_add(1);
    }
    summary
}

/// Estado de la tarjeta (ver [`CardStatus`]).
fn status(pr: &TrackedPr, approvals: Approvals, me: Option<&str>) -> CardStatus {
    if pr.state.is_closed() {
        return CardStatus::Closed;
    }
    if pr.draft {
        return CardStatus::Draft;
    }
    if pr.is_author {
        return if pr.participants.iter().any(|p| p.changes_requested) {
            CardStatus::ChangesRequested
        } else if author_approved(approvals) {
            CardStatus::Approved
        } else {
            CardStatus::AwaitingApproval
        };
    }
    let mine = me.and_then(|me| {
        pr.participants
            .iter()
            .find(|p| p.uuid.as_deref() == Some(me))
    });
    match mine {
        Some(p) if p.approved => CardStatus::ApprovedByMe,
        Some(p) if p.changes_requested => CardStatus::ChangesRequestedByMe,
        _ => CardStatus::NeedsMyReview,
    }
}

/// Cuándo un PR propio cuenta como aprobado: lo aprobaron **todos** los revisores
/// asignados (y hay al menos uno). Si el equipo trabaja con "una aprobación alcanza", es
/// cambiar esta condición por `approvals.approved > 0`.
fn author_approved(approvals: Approvals) -> bool {
    approvals.reviewers > 0 && approvals.approved >= approvals.reviewers
}

fn card(pr: &TrackedPr, me: Option<&str>) -> PrCard {
    let reviewers = pr.participants.iter().filter(|p| p.reviewer);
    let approvals = Approvals {
```

**Cambio 5** (líneas 107-110 del archivo actual)

**ANTES:**

```rust
        draft: pr.draft,
        state: pr.state,
        approvals,
        changes_requested_by: pr
```

**DESPUÉS:**

```rust
        draft: pr.draft,
        state: pr.state,
        status: status(pr, approvals, me),
        approvals,
        changes_requested_by: pr
```

**Cambio 6** (líneas 145-149 del archivo actual)

**ANTES:**

```rust
mod tests {
    use super::*;
    use crate::tracker::model::test_support::{CARLA, REPO_WEB, at, state_with, tracked};
    use crate::tracker::model::{HiddenInfo, ParticipantInfo, pr_key};
```

**DESPUÉS:**

```rust
mod tests {
    use super::*;
    use crate::tracker::model::test_support::{CARLA, ME, REPO_WEB, at, state_with, tracked};
    use crate::tracker::model::{HiddenInfo, ParticipantInfo, pr_key};
```

**Cambio 7** (líneas 184-188 del archivo actual)

**ANTES:**

```rust
        let state = state_with(vec![older, newer, closed, hidden]);

        let keys: Vec<PrKey> = cards(&state).into_iter().map(|card| card.key).collect();

        assert_eq!(
```

**DESPUÉS:**

```rust
        let state = state_with(vec![older, newer, closed, hidden]);

        let keys: Vec<PrKey> = cards(&state, None)
            .into_iter()
            .map(|card| card.key)
            .collect();

        assert_eq!(
```

**Cambio 8** (líneas 200-204 del archivo actual)

**ANTES:**

```rust
        let state = state_with(vec![tracked(REPO_WEB, 2, 0), tracked(REPO_WEB, 1, 0)]);

        let keys: Vec<PrKey> = cards(&state).into_iter().map(|card| card.key).collect();

        assert_eq!(keys, vec![pr_key(REPO_WEB, 1), pr_key(REPO_WEB, 2)]);
```

**DESPUÉS:**

```rust
        let state = state_with(vec![tracked(REPO_WEB, 2, 0), tracked(REPO_WEB, 1, 0)]);

        let keys: Vec<PrKey> = cards(&state, None)
            .into_iter()
            .map(|card| card.key)
            .collect();

        assert_eq!(keys, vec![pr_key(REPO_WEB, 1), pr_key(REPO_WEB, 2)]);
```

**Cambio 9** (líneas 219-223 del archivo actual)

**ANTES:**

```rust
        let state = state_with(vec![pr]);

        let card = cards(&state).remove(0);

        assert_eq!(
```

**DESPUÉS:**

```rust
        let state = state_with(vec![pr]);

        let card = cards(&state, None).remove(0);

        assert_eq!(
```

**Cambio 10** (líneas 236-239 del archivo actual)

**ANTES:**

```rust
    }

    #[test]
    fn se_serializa_segun_el_contrato() {
```

**DESPUÉS:**

```rust
    }

    fn mine(approved: bool, changes: bool) -> ParticipantInfo {
        ParticipantInfo {
            uuid: Some(ME.into()),
            ..participant("Yo", true, approved, changes)
        }
    }

    fn status_of(pr: TrackedPr) -> CardStatus {
        cards(&state_with(vec![pr]), Some(ME)).remove(0).status
    }

    #[test]
    fn estado_como_autor() {
        let author = |participants: Vec<ParticipantInfo>| {
            let mut pr = tracked(REPO_WEB, 1, 0);
            pr.is_author = true;
            pr.is_reviewer = false;
            pr.participants = participants;
            pr
        };

        assert_eq!(status_of(author(vec![])), CardStatus::AwaitingApproval);
        assert_eq!(
            status_of(author(vec![
                participant("Ana", true, true, false),
                participant("Carla", true, false, false),
            ])),
            CardStatus::AwaitingApproval
        );
        assert_eq!(
            status_of(author(vec![
                participant("Ana", true, true, false),
                participant("Carla", true, true, false),
                // No es revisor asignado: no hace falta su aprobación.
                participant("Dani", false, false, false),
            ])),
            CardStatus::Approved
        );
        // Un pedido de cambios gana aunque el resto haya aprobado.
        assert_eq!(
            status_of(author(vec![
                participant("Ana", true, true, false),
                participant("Carla", true, false, true),
            ])),
            CardStatus::ChangesRequested
        );
    }

    #[test]
    fn estado_como_revisor() {
        let reviewer = |participants: Vec<ParticipantInfo>| {
            let mut pr = tracked(REPO_WEB, 1, 0);
            pr.participants = participants;
            pr
        };

        assert_eq!(status_of(reviewer(vec![])), CardStatus::NeedsMyReview);
        assert_eq!(
            status_of(reviewer(vec![mine(false, false)])),
            CardStatus::NeedsMyReview
        );
        assert_eq!(
            status_of(reviewer(vec![mine(true, false)])),
            CardStatus::ApprovedByMe
        );
        assert_eq!(
            status_of(reviewer(vec![mine(false, true)])),
            CardStatus::ChangesRequestedByMe
        );
        // La aprobación de otro no cuenta como mía.
        assert_eq!(
            status_of(reviewer(vec![participant("Carla", true, true, false)])),
            CardStatus::NeedsMyReview
        );
        // Sin cuenta configurada no se puede saber: me toca revisar.
        let pr = reviewer(vec![mine(true, false)]);
        assert_eq!(
            cards(&state_with(vec![pr]), None).remove(0).status,
            CardStatus::NeedsMyReview
        );
    }

    #[test]
    fn cerrado_y_borrador_ganan_a_los_roles() {
        let mut closed = tracked(REPO_WEB, 1, 0);
        closed.is_author = true;
        closed.state = CardState::Superseded;
        let mut draft = tracked(REPO_WEB, 2, 0);
        draft.draft = true;
        draft.participants = vec![mine(true, false)];

        assert_eq!(status_of(closed), CardStatus::Closed);
        assert_eq!(status_of(draft), CardStatus::Draft);
    }

    #[test]
    fn autor_y_revisor_cuenta_como_autor() {
        let mut pr = tracked(REPO_WEB, 1, 0);
        pr.is_author = true;
        pr.is_reviewer = true;
        pr.participants = vec![mine(true, false)];

        assert_eq!(status_of(pr), CardStatus::Approved);
    }

    #[test]
    fn el_resumen_cuenta_cada_color_y_el_total() {
        let mut prs = Vec::new();
        // Dos para revisar, uno ya aprobado por mí.
        prs.push(tracked(REPO_WEB, 1, 0));
        prs.push(tracked(REPO_WEB, 2, 0));
        let mut approved_by_me = tracked(REPO_WEB, 3, 0);
        approved_by_me.participants = vec![mine(true, false)];
        prs.push(approved_by_me);
        // Míos: uno aprobado, uno esperando, uno con cambios, un borrador y uno cerrado.
        let mut ids = 10..;
        let mut author = |participants: Vec<ParticipantInfo>| {
            let mut pr = tracked(REPO_WEB, ids.next().unwrap(), 0);
            pr.is_author = true;
            pr.is_reviewer = false;
            pr.participants = participants;
            pr
        };
        prs.push(author(vec![participant("Ana", true, true, false)]));
        prs.push(author(vec![participant("Ana", true, false, false)]));
        prs.push(author(vec![participant("Ana", true, false, true)]));
        let mut draft = author(vec![]);
        draft.draft = true;
        prs.push(draft);
        let mut closed = author(vec![]);
        closed.state = CardState::Declined;
        prs.push(closed);

        let cards = cards(&state_with(prs), Some(ME));

        assert_eq!(
            summary(&cards),
            SnapshotSummary {
                total: 8,
                approved: 1,
                awaiting_approval: 1,
                to_review: 2,
                changes_requested: 1,
            }
        );
        assert_eq!(summary(&[]), SnapshotSummary::default());
    }

    #[test]
    fn se_serializa_segun_el_contrato() {
```

**Cambio 11** (líneas 242-246 del archivo actual)

**ANTES:**

```rust
        let state = state_with(vec![pr]);

        let json = serde_json::to_value(cards(&state)).unwrap();

        let card = &json[0];
```

**DESPUÉS:**

```rust
        let state = state_with(vec![pr]);

        let json = serde_json::to_value(cards(&state, None)).unwrap();

        let card = &json[0];
```

**Cambio 12** (líneas 251-254 del archivo actual)

**ANTES:**

```rust
        assert_eq!(card["roles"], serde_json::json!(["reviewer"]));
        assert_eq!(card["state"], "OPEN");
        assert_eq!(card["build"], "NONE");
        assert_eq!(
```

**DESPUÉS:**

```rust
        assert_eq!(card["roles"], serde_json::json!(["reviewer"]));
        assert_eq!(card["state"], "OPEN");
        assert_eq!(card["status"], "needs_my_review");
        assert_eq!(card["build"], "NONE");
        assert_eq!(
```


**Por qué:** Desvío respecto de la tabla de la revisión: **borrador** aplica también como revisor (un borrador no está listo para revisar, igual que en las notificaciones). Sin cuenta configurada, como revisor queda "Te toca revisar".

### Paso 8: `Snapshot.summary`

**Archivo:** `src-tauri/src/dto.rs`
**Líneas:** imports, `Snapshot`
**Resuelve:** S10

**Cambio 1** (líneas 14-18 del archivo actual)

**ANTES:**

```rust
    MAX_WATCHED_REPOS, NotificationPrefs, POLL_INTERVALS_MINUTES, Settings, WatchedRepo,
};
use crate::tracker::view::PrCard;
use crate::window::LayerMode;
```

**DESPUÉS:**

```rust
    MAX_WATCHED_REPOS, NotificationPrefs, POLL_INTERVALS_MINUTES, Settings, WatchedRepo,
};
use crate::tracker::view::{PrCard, SnapshotSummary};
use crate::window::LayerMode;
```

**Cambio 2** (líneas 72-75 del archivo actual)

**ANTES:**

```rust
    /// Tarjetas visibles, ya ordenadas.
    pub cards: Vec<PrCard>,
    /// Estado de la sincronización.
    pub sync: SyncStatus,
```

**DESPUÉS:**

```rust
    /// Tarjetas visibles, ya ordenadas.
    pub cards: Vec<PrCard>,
    /// Contadores del modo compacto.
    pub summary: SnapshotSummary,
    /// Estado de la sincronización.
    pub sync: SyncStatus,
```


**Por qué:** —

### Paso 9: El snapshot con la cuenta y el resumen

**Archivo:** `src-tauri/src/poller.rs`
**Líneas:** `snapshot`, test ignorado
**Resuelve:** S9, S10

**Cambio 1** (líneas 487-501 del archivo actual)

**ANTES:**

```rust
/// Snapshot actual para el frontend.
pub fn snapshot<R: Runtime>(app: &AppHandle<R>) -> Snapshot {
    let cards = app
        .try_state::<TrackerStore>()
        .map(|store| view::cards(&store.snapshot()))
        .unwrap_or_default();
    let sync = app
        .try_state::<PollerState>()
        .map_or_else(SyncStatus::initial, |poller| poller.status());
    let expires_on = app
        .try_state::<SettingsState>()
        .and_then(|settings| settings.current().token_expires_on);
    Snapshot {
        cards,
        sync,
```

**DESPUÉS:**

```rust
/// Snapshot actual para el frontend.
pub fn snapshot<R: Runtime>(app: &AppHandle<R>) -> Snapshot {
    let settings = app
        .try_state::<SettingsState>()
        .map(|settings| settings.current());
    let me = settings
        .as_ref()
        .and_then(|settings| settings.account.as_ref())
        .map(|account| account.uuid.as_str());
    let cards = app
        .try_state::<TrackerStore>()
        .map(|store| view::cards(&store.snapshot(), me))
        .unwrap_or_default();
    let sync = app
        .try_state::<PollerState>()
        .map_or_else(SyncStatus::initial, |poller| poller.status());
    let expires_on = settings
        .as_ref()
        .and_then(|settings| settings.token_expires_on);
    Snapshot {
        summary: view::summary(&cards),
        cards,
        sync,
```

**Cambio 2** (líneas 930-934 del archivo actual)

**ANTES:**

```rust
            report.sources,
            report.failed_sources,
            view::cards(&store.snapshot()).len()
        );
    }
```

**DESPUÉS:**

```rust
            report.sources,
            report.failed_sources,
            view::cards(&store.snapshot(), None).len()
        );
    }
```


**Por qué:** Se lee la configuración una sola vez para la cuenta y el vencimiento del token.

### Paso 10: Comandos `get_compact`, `set_compact` y `report_content_height`

**Archivo:** `src-tauri/src/commands.rs`
**Líneas:** antes de `get_snapshot`
**Resuelve:** S8, S11

**Cambio 1** (líneas 43-46 del archivo actual)

**ANTES:**

```rust
    let widget = window::widget_window(&app)?;
    window::apply_layer(&widget, mode)
}
```

**DESPUÉS:**

```rust
    let widget = window::widget_window(&app)?;
    window::apply_layer(&widget, mode)
}

/// Si el widget está compacto (solo el logo y los contadores).
#[tauri::command]
pub fn get_compact(settings: State<'_, SettingsState>) -> bool {
    settings.compact()
}

/// Compacta o expande el widget; se recuerda entre reinicios.
#[tauri::command]
pub fn set_compact(settings: State<'_, SettingsState>, compact: bool) -> AppResult<()> {
    settings.update(|settings| settings.compact = compact)?;
    Ok(())
}

/// El frontend informa el alto de su contenido (píxeles lógicos) y la ventana se ajusta:
/// así la parte transparente no tapa el escritorio.
#[tauri::command]
pub fn report_content_height(app: AppHandle, height: f64) -> AppResult<()> {
    let widget = window::widget_window(&app)?;
    window::resize_to_content(&widget, height)
}
```


**Por qué:** —

### Paso 11: El clic en una notificación trae el widget al frente

**Archivo:** `src-tauri/src/notify.rs`
**Líneas:** `show_widget`
**Resuelve:** S3

**Cambio 1** (líneas 321-328 del archivo actual)

**ANTES:**

```rust

fn show_widget<R: Runtime>(app: &AppHandle<R>) -> AppResult<()> {
    let widget = window::widget_window(app)?;
    widget.show()?;
    widget.set_focus()?;
    Ok(())
}
```

**DESPUÉS:**

```rust

fn show_widget<R: Runtime>(app: &AppHandle<R>) -> AppResult<()> {
    window::bring_to_front(&window::widget_window(app)?)
}
```


**Por qué:** Con `show` + `set_focus` solo, en modo Fondo quedaba abajo.

### Paso 12: Bandeja del sistema

**Archivo:** `src-tauri/src/tray.rs`
**Líneas:** 1-84 (nuevo)
**Resuelve:** S1, S7

**DESPUÉS (archivo completo):**

```rust
//! Ícono en la bandeja del sistema (iconos ocultos en Windows, barra de menús en macOS).
//! Es la única forma de salir de la app: el widget no se cierra ni aparece en la barra de
//! tareas.
//!
//! - Clic izquierdo: trae el widget al frente.
//! - Menú (clic derecho): Mostrar widget · Actualizar ahora · Configuración · Volver a la
//!   esquina · Salir.

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Runtime};

use crate::error::AppResult;
use crate::poller::PollerState;
use crate::window;

const SHOW: &str = "show";
const REFRESH: &str = "refresh";
const SETTINGS: &str = "settings";
const CORNER: &str = "corner";
const QUIT: &str = "quit";

/// Crea el ícono de la bandeja. La app lo guarda: vive hasta que se sale.
pub fn create<R: Runtime>(app: &AppHandle<R>) -> AppResult<()> {
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, SHOW, "Mostrar widget", true, None::<&str>)?,
            &MenuItem::with_id(app, REFRESH, "Actualizar ahora", true, None::<&str>)?,
            &MenuItem::with_id(app, SETTINGS, "Configuración", true, None::<&str>)?,
            &MenuItem::with_id(app, CORNER, "Volver a la esquina", true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, QUIT, "Salir", true, None::<&str>)?,
        ],
    )?;
    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("PR Widget")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| handle_menu(app, event.id().as_ref()))
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                report(show_widget(tray.app_handle()));
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

fn handle_menu<R: Runtime>(app: &AppHandle<R>, id: &str) {
    match id {
        SHOW => report(show_widget(app)),
        REFRESH => app.state::<PollerState>().wake(),
        // Se crea la ventana fuera del manejador del menú (en Windows, crear una ventana
        // de forma síncrona desde el hilo principal puede trabarlo).
        SETTINGS => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                report(window::open_settings_window(&app));
            });
        }
        CORNER => report(window::reset_position(app)),
        QUIT => app.exit(0),
        _ => {}
    }
}

fn show_widget<R: Runtime>(app: &AppHandle<R>) -> AppResult<()> {
    window::bring_to_front(&window::widget_window(app)?)
}

fn report(result: AppResult<()>) {
    if let Err(err) = result {
        eprintln!("[pr-widget] bandeja: {}", err.code());
    }
}
```

**Por qué:** Configuración se abre en una tarea aparte (crear ventanas de forma síncrona en el hilo principal puede trabar Windows). El ícono es el de la app (`default_window_icon`).

### Paso 13: Bandeja, instancia única, ubicación y eventos de ventana

**Archivo:** `src-tauri/src/lib.rs`
**Líneas:** módulos, builder, `setup`, `on_window_event`, comandos, `saved_position`
**Resuelve:** S1, S2, S3, S4, S6

**Cambio 1** (líneas 11-14 del archivo actual)

**ANTES:**

```rust
mod settings;
mod tracker;
mod window;
```

**DESPUÉS:**

```rust
mod settings;
mod tracker;
mod tray;
mod window;
```

**Cambio 2** (líneas 21-29 del archivo actual)

**ANTES:**

```rust
use crate::tracker::model::TRACKER_FILE;
use crate::tracker::store::TrackerStore;
use crate::window::{LayerMode, WIDGET_LABEL};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        // Solo se usa desde Rust: ninguna capability habilita sus comandos al frontend.
```

**DESPUÉS:**

```rust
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
```

**Cambio 3** (líneas 33-36 del archivo actual)

**ANTES:**

```rust
            let settings = SettingsState::load(settings_path);
            let layer = settings.layer();
            app.manage(settings);
            let tracker_path = app.path().app_data_dir()?.join(TRACKER_FILE);
```

**DESPUÉS:**

```rust
            let settings = SettingsState::load(settings_path);
            let layer = settings.layer();
            let saved_position = settings.widget_position();
            app.manage(settings);
            let tracker_path = app.path().app_data_dir()?.join(TRACKER_FILE);
```

**Cambio 4** (líneas 38-41 del archivo actual)

**ANTES:**

```rust
            app.manage(PollerState::default());
            app.manage(NotifyState::default());
            let handle = app.handle().clone();
            app.notification().on_action(move |performed| {
```

**DESPUÉS:**

```rust
            app.manage(PollerState::default());
            app.manage(NotifyState::default());
            app.manage(PositionSaver::default());
            let handle = app.handle().clone();
            app.notification().on_action(move |performed| {
```

**Cambio 5** (líneas 47-54 del archivo actual)

**ANTES:**

```rust
            })?;

            let widget = window::widget_window(app.handle())?;
            // Si no se puede ubicar, se muestra igual donde la deje el sistema en vez de
            // cerrar la app sin ventana.
            if let Err(err) = window::position_top_right(&widget) {
                eprintln!("[pr-widget] no se pudo ubicar la ventana: {err}");
            }
```

**DESPUÉS:**

```rust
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
```

**Cambio 6** (líneas 66-81 del archivo actual)

**ANTES:**

```rust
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
```

**DESPUÉS:**

```rust
            }
            let result = match event {
                // El widget no se cierra (Alt+F4): tiene que quedar a la vista. Solo se sale
                // con "Salir" en la bandeja.
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    Ok(())
                }
                // Al recibir el foco (clic en el widget) sube aunque esté en modo Fondo.
                WindowEvent::Focused(true) => {
                    window::raise_while_focused(window, saved_layer(window))
                }
                // Al perder el foco vuelve a su capa (y se reafirma, tauri#9597).
                WindowEvent::Focused(false) => window::apply_layer(window, saved_layer(window)),
                // Arrastre del usuario (o ubicación de la app): se guarda al terminar.
                WindowEvent::Moved(_) => {
                    if let Some(saver) = window.try_state::<PositionSaver>() {
                        saver.schedule(window.app_handle().clone());
                    }
                    Ok(())
                }
                // Cambio de resolución, de escala o de monitor, con el tamaño nuevo que trae
                // el evento (`outer_size()` puede estar desactualizado): anclado a la
                // esquina, se recalcula; con una posición elegida, se deja donde está
                // mientras se pueda agarrar.
                WindowEvent::ScaleFactorChanged { new_inner_size, .. } => {
                    if saved_position(window).is_some() {
                        window::keep_reachable(window, *new_inner_size)
                    } else {
                        window::position_top_right_with_size(window, *new_inner_size)
                    }
                }
                _ => Ok(()),
```

**Cambio 7** (líneas 94-97 del archivo actual)

**ANTES:**

```rust
            commands::open_pr,
            commands::open_settings,
            commands::get_settings,
            commands::update_settings,
```

**DESPUÉS:**

```rust
            commands::open_pr,
            commands::open_settings,
            commands::get_compact,
            commands::set_compact,
            commands::report_content_height,
            commands::get_settings,
            commands::update_settings,
```

**Cambio 8** (líneas 106-109 del archivo actual)

**ANTES:**

```rust
}

/// Capa guardada en la configuración. Los eventos de ventana pueden llegar antes de que
/// `setup` registre la configuración: en ese caso, la capa por defecto.
```

**DESPUÉS:**

```rust
}

/// Posición guardada del widget (`None` antes de que `setup` registre la configuración).
fn saved_position<R: Runtime>(manager: &impl Manager<R>) -> Option<settings::WidgetPosition> {
    manager
        .try_state::<SettingsState>()
        .and_then(|settings| settings.widget_position())
}

/// Capa guardada en la configuración. Los eventos de ventana pueden llegar antes de que
/// `setup` registre la configuración: en ese caso, la capa por defecto.
```


**Por qué:** Single-instance va primero (lo pide el plugin). Si la bandeja falla, la app no arranca: sin ella no habría forma de salir.

### Paso 14: Regenerar los bindings

**Archivo:** `src/ipc/bindings/*.ts`
**Líneas:** 4 archivos (generados)
**Resuelve:** S9, S10

Con `cargo test`:

- `src/ipc/bindings/PrCard.ts` (modificado)
- `src/ipc/bindings/Snapshot.ts` (modificado)
- `src/ipc/bindings/CardStatus.ts` (nuevo)
- `src/ipc/bindings/SnapshotSummary.ts` (nuevo)

**Por qué:** La CI comprueba que estén al día.

### Paso 15: Logo del widget

**Archivo:** `src/assets/logo.png`
**Líneas:** binario (nuevo)
**Resuelve:** S14

Copiar `src-tauri/icons/128x128.png` a `src/assets/logo.png` (se muestra a 20 px; la CSP permite `img-src 'self'`).

**Por qué:** El mismo ícono de la app y de la bandeja.

### Paso 16: Íconos SVG

**Archivo:** `src/components/icons.tsx`
**Líneas:** 1-99 (nuevo)
**Resuelve:** S12, S13

**DESPUÉS (archivo completo):**

```tsx
import type { ReactNode } from 'react';

/**
 * Íconos SVG en línea (sin dependencias ni recursos remotos). Son decorativos: el botón
 * que los contiene lleva su nombre accesible.
 */
type IconProps = { size?: number };

function Svg({ size = 16, children }: IconProps & { children: ReactNode }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.6}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
    >
      {children}
    </svg>
  );
}

export function RefreshIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M13.5 8a5.5 5.5 0 1 1-1.6-3.9" />
      <path d="M13.5 2.5v3h-3" />
    </Svg>
  );
}

export function SettingsIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <circle cx="8" cy="8" r="2.2" />
      <path d="M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4" />
    </Svg>
  );
}

/** Compactar: dos flechas que se juntan. */
export function CompactIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M4 2.5 8 6l4-3.5M4 13.5 8 10l4 3.5" />
    </Svg>
  );
}

/** Expandir: dos flechas que se separan. */
export function ExpandIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M4 6 8 2.5 12 6M4 10l4 3.5 4-3.5" />
    </Svg>
  );
}

/** Flecha hacia abajo; rotada 180° con `open`. */
export function ChevronIcon({ open = false, ...props }: IconProps & { open?: boolean }) {
  return (
    <Svg {...props}>
      <path d={open ? 'M4 10l4-4 4 4' : 'M4 6l4 4 4-4'} />
    </Svg>
  );
}

export function CloseIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M4 4l8 8M12 4l-8 8" />
    </Svg>
  );
}

/** Capa de fondo: la ventana (rellena) detrás de otra. */
export function LayerBottomIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <rect x="6" y="6" width="8" height="7" rx="1" fill="currentColor" stroke="none" />
      <rect x="2" y="3" width="8" height="7" rx="1" fill="var(--bg-panel)" />
    </Svg>
  );
}

/** Siempre encima: la ventana (rellena) delante de otra. */
export function LayerTopIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <rect x="6" y="6" width="8" height="7" rx="1" />
      <rect x="2" y="3" width="8" height="7" rx="1" fill="currentColor" stroke="none" />
    </Svg>
  );
}
```

**Por qué:** En línea y decorativos (`aria-hidden`); el nombre accesible lo lleva el botón.

### Paso 17: Comandos nuevos en el frontend

**Archivo:** `src/ipc/commands.ts`
**Líneas:** antes de `getSnapshot`
**Resuelve:** S8, S11

**Cambio 1** (líneas 16-19 del archivo actual)

**ANTES:**

```ts
export function setLayerMode(mode: LayerMode): Promise<void> {
  return invoke<void>('set_layer_mode', { mode });
}
```

**DESPUÉS:**

```ts
export function setLayerMode(mode: LayerMode): Promise<void> {
  return invoke<void>('set_layer_mode', { mode });
}

/** Si el widget está compacto (solo el logo y los contadores). */
export function getCompact(): Promise<boolean> {
  return invoke<boolean>('get_compact');
}

/** Compacta o expande el widget (se recuerda entre reinicios). */
export function setCompact(compact: boolean): Promise<void> {
  return invoke<void>('set_compact', { compact });
}

/** Informa el alto del contenido (px CSS) para ajustar la ventana. */
export function reportContentHeight(height: number): Promise<void> {
  return invoke<void>('report_content_height', { height });
}
```


**Por qué:** —

### Paso 18: Hook del alto del contenido

**Archivo:** `src/hooks/useContentHeight.ts`
**Líneas:** 1-37 (nuevo)
**Resuelve:** S8

**DESPUÉS (archivo completo):**

```ts
import { useEffect, type RefObject } from 'react';
import { reportContentHeight } from '../ipc/commands';

/**
 * Informa a Rust el alto del contenido de `ref` (más `extra`, el padding de afuera) cada
 * vez que cambia, para que la ventana tenga ese alto y su parte transparente no tape el
 * escritorio. `minHeight` reserva lugar (por ejemplo, para un diálogo abierto).
 *
 * Sin `ResizeObserver` (tests en jsdom) no hace nada.
 */
export function useContentHeight(
  ref: RefObject<HTMLElement | null>,
  extra: number,
  minHeight = 0,
): void {
  useEffect(() => {
    const element = ref.current;
    if (!element || typeof ResizeObserver === 'undefined') {
      return;
    }
    let last = -1;
    const report = () => {
      const height = Math.ceil(Math.max(element.getBoundingClientRect().height + extra, minHeight));
      if (height !== last) {
        last = height;
        reportContentHeight(height).catch(() => {
          // Sin ajuste, la ventana queda con el alto anterior: no es un error para mostrar.
          last = -1;
        });
      }
    };
    const observer = new ResizeObserver(report);
    observer.observe(element);
    report();
    return () => observer.disconnect();
  }, [ref, extra, minHeight]);
}
```

**Por qué:** Solo informa cuando cambia el alto redondeado. Sin `ResizeObserver` (jsdom) no hace nada.

### Paso 19: Textos y colores de los estados

**Archivo:** `src/windows/widget/status.ts`
**Líneas:** 1-39 (nuevo)
**Resuelve:** S9, S13, S15

**DESPUÉS (archivo completo):**

```ts
import type { BuildSummary } from '../../ipc/bindings/BuildSummary';
import type { CardStatus } from '../../ipc/bindings/CardStatus';
import type { SnapshotSummary } from '../../ipc/bindings/SnapshotSummary';

/** Color de un estado. Siempre va acompañado de texto: el color solo no alcanza. */
export type Tone = 'green' | 'yellow' | 'orange' | 'red' | 'gray';

/** Texto y color del chip de estado de cada tarjeta (el estado lo decide Rust). */
export const STATUS: Record<CardStatus, { label: string; tone: Tone }> = {
  closed: { label: 'Rechazado', tone: 'gray' },
  draft: { label: 'Borrador', tone: 'gray' },
  changes_requested: { label: 'Piden cambios', tone: 'red' },
  approved: { label: 'Aprobado', tone: 'green' },
  awaiting_approval: { label: 'Esperando aprobación', tone: 'yellow' },
  approved_by_me: { label: 'Aprobaste', tone: 'green' },
  changes_requested_by_me: { label: 'Pediste cambios', tone: 'gray' },
  needs_my_review: { label: 'Te toca revisar', tone: 'orange' },
};

/** Contadores del modo compacto, en el orden en que se muestran. */
export const SUMMARY_COUNTERS: ReadonlyArray<{
  field: Exclude<keyof SnapshotSummary, 'total'>;
  tone: Tone;
  label: string;
}> = [
  { field: 'approved', tone: 'green', label: 'aprobados' },
  { field: 'awaitingApproval', tone: 'yellow', label: 'esperando aprobación' },
  { field: 'toReview', tone: 'orange', label: 'por revisar' },
  { field: 'changesRequested', tone: 'red', label: 'con cambios pedidos' },
];

/** Texto del resumen de builds (`null`: sin builds). */
export const BUILD_LABEL: Record<BuildSummary, string | null> = {
  NONE: null,
  SUCCESSFUL: 'Build OK',
  FAILED: 'Build fallido',
  INPROGRESS: 'Build en curso',
  STOPPED: 'Build detenido',
};
```

**Por qué:** Una sola tabla para chips y contadores.

### Paso 20: Contadores del modo compacto

**Archivo:** `src/windows/widget/SummaryCounts.tsx`
**Líneas:** 1-27 (nuevo)
**Resuelve:** S11, S15

**DESPUÉS (archivo completo):**

```tsx
import type { SnapshotSummary } from '../../ipc/bindings/SnapshotSummary';
import { SUMMARY_COUNTERS } from './status';

/**
 * Contadores por color del modo compacto. Los que están en cero no se muestran. Cada uno
 * tiene su texto completo para lectores de pantalla y como tooltip.
 */
export function SummaryCounts({ summary }: { summary: SnapshotSummary }) {
  const shown = SUMMARY_COUNTERS.filter(({ field }) => summary[field] > 0);
  if (shown.length === 0) {
    return null;
  }
  return (
    <ul className="summary" aria-label="Resumen por estado">
      {shown.map(({ field, tone, label }) => {
        const text = `${summary[field]} ${label}`;
        return (
          <li key={field} className={`summary__item tone-${tone}`} title={text}>
            <span className="summary__dot" aria-hidden="true" />
            <span aria-hidden="true">{summary[field]}</span>
            <span className="visually-hidden">{text}</span>
          </li>
        );
      })}
    </ul>
  );
}
```

**Por qué:** Cada contador tiene su texto completo para lectores de pantalla y como tooltip.

### Paso 21: Tarjeta

**Archivo:** `src/windows/widget/PrCardView.tsx`
**Líneas:** 1-86 (nuevo)
**Resuelve:** S13, S15

**DESPUÉS (archivo completo):**

```tsx
import type { PrCard } from '../../ipc/bindings/PrCard';
import { ChevronIcon, CloseIcon } from '../../components/icons';
import { BUILD_LABEL, STATUS } from './status';

type PrCardViewProps = {
  card: PrCard;
  onOpen: () => void;
  onToggleCollapsed: () => void;
  onRemove: () => void;
};

function roleText(card: PrCard): string {
  return card.roles.map((role) => (role === 'author' ? 'Autor' : 'Revisor')).join(' y ');
}

/**
 * Tarjeta de un PR: chip de estado (color + texto), repo, título (abre el PR), y los
 * detalles si no está colapsada. Colapsar y quitar son botones con nombre accesible.
 */
export function PrCardView({ card, onOpen, onToggleCollapsed, onRemove }: PrCardViewProps) {
  const status = STATUS[card.status];
  const build = BUILD_LABEL[card.build];
  const detailsId = `pr-details-${card.key}`;
  return (
    <article className={`pr-card tone-${status.tone}`} aria-label={card.title}>
      <div className="pr-card__top">
        <span className="chip">
          <span className="chip__dot" aria-hidden="true" />
          {status.label}
        </span>
        <span className="pr-card__repo" title={card.repoFullName}>
          {card.repoFullName} #{card.id}
        </span>
        <button
          type="button"
          className="icon-button"
          aria-label={
            card.collapsed
              ? `Mostrar detalles de ${card.title}`
              : `Ocultar detalles de ${card.title}`
          }
          aria-expanded={!card.collapsed}
          aria-controls={detailsId}
          title={card.collapsed ? 'Mostrar detalles' : 'Ocultar detalles'}
          onClick={onToggleCollapsed}
        >
          <ChevronIcon open={!card.collapsed} />
        </button>
        <button
          type="button"
          className="icon-button"
          aria-label={`Quitar ${card.title}`}
          title="Quitar"
          onClick={onRemove}
        >
          <CloseIcon />
        </button>
      </div>
      <button type="button" className="pr-card__title" title={card.title} onClick={onOpen}>
        {card.title}
      </button>
      {!card.collapsed && (
        <div id={detailsId} className="pr-card__details">
          <span className="avatar" aria-hidden="true">
            {card.authorInitials}
          </span>
          <span className="pr-card__meta">
            {card.authorName} · {roleText(card)}
            {card.draft && ' · Borrador'}
          </span>
          <span className="pr-card__meta">
            {card.approvals.approved}/{card.approvals.reviewers} aprobaciones
            {build && ` · ${build}`}
            {card.commentCount > 0 && ` · ${card.commentCount} comentarios`}
            {card.taskCount > 0 && ` · ${card.taskCount} tareas`}
          </span>
          {card.changesRequestedBy.length > 0 && (
            <span className="pr-card__meta">
              Piden cambios: {card.changesRequestedBy.join(', ')}
            </span>
          )}
        </div>
      )}
    </article>
  );
}
```

**Por qué:** —

### Paso 22: Capa colapsable

**Archivo:** `src/windows/widget/LayerControl.tsx`
**Líneas:** 1-131 (nuevo)
**Resuelve:** S12

**DESPUÉS (archivo completo):**

```tsx
import { useEffect, useState } from 'react';
import { ChevronIcon, LayerBottomIcon, LayerTopIcon } from '../../components/icons';
import { errorMessage, getLayerMode, setLayerMode } from '../../ipc/commands';
import type { LayerMode } from '../../ipc/types';

const LAYER_OPTIONS: ReadonlyArray<{
  mode: LayerMode;
  label: string;
  hint: string;
  Icon: typeof LayerBottomIcon;
}> = [
  {
    mode: 'bottom',
    label: 'Fondo (detrás de las ventanas)',
    hint: 'Queda en el escritorio; un clic lo trae al frente hasta que uses otra ventana.',
    Icon: LayerBottomIcon,
  },
  {
    mode: 'top',
    label: 'Siempre encima',
    hint: 'Queda sobre todas las ventanas.',
    Icon: LayerTopIcon,
  },
];

/**
 * Capa de la ventana. Colapsada (por defecto): dos botones de ícono y uno para ver el
 * detalle. Expandida: las opciones con su descripción.
 */
export function LayerControl() {
  const [layer, setLayer] = useState<LayerMode | null>(null);
  const [pending, setPending] = useState(false);
  const [expanded, setExpanded] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    getLayerMode()
      .then((mode) => {
        if (!cancelled) {
          setLayer(mode);
        }
      })
      .catch((err: unknown) => {
        if (!cancelled) {
          setError(errorMessage(err, 'No se pudo leer la capa de la ventana.'));
        }
      });
    return () => {
      cancelled = true;
    };
  }, []);

  async function changeLayer(next: LayerMode) {
    if (next === layer || pending) {
      return;
    }
    setPending(true);
    setError(null);
    try {
      await setLayerMode(next);
      setLayer(next);
    } catch (err) {
      setError(errorMessage(err, 'No se pudo cambiar la capa de la ventana.'));
    } finally {
      setPending(false);
    }
  }

  const disabled = layer === null || pending;
  return (
    <section className="panel layer" aria-label="Capa de la ventana">
      <div className="layer__bar">
        <span className="layer__title">Capa</span>
        {!expanded && (
          <div className="layer__icons" role="group" aria-label="Capa de la ventana">
            {LAYER_OPTIONS.map(({ mode, label, Icon }) => (
              <button
                key={mode}
                type="button"
                className="icon-button"
                aria-label={label}
                aria-pressed={layer === mode}
                title={label}
                disabled={disabled}
                onClick={() => void changeLayer(mode)}
              >
                <Icon />
              </button>
            ))}
          </div>
        )}
        <button
          type="button"
          className="icon-button layer__toggle"
          aria-label={expanded ? 'Ocultar opciones de capa' : 'Ver opciones de capa'}
          aria-expanded={expanded}
          title={expanded ? 'Ocultar opciones' : 'Ver opciones'}
          onClick={() => setExpanded((value) => !value)}
        >
          <ChevronIcon open={expanded} />
        </button>
      </div>
      {expanded && (
        <fieldset className="segmented" disabled={disabled}>
          <legend className="visually-hidden">Capa de la ventana</legend>
          {LAYER_OPTIONS.map(({ mode, label, hint }) => (
            <label key={mode} className="segmented__option">
              <input
                type="radio"
                name="layer"
                value={mode}
                checked={layer === mode}
                onChange={() => void changeLayer(mode)}
              />
              <span>
                {label}
                <span className="segmented__hint">{hint}</span>
              </span>
            </label>
          ))}
        </fieldset>
      )}
      {error && (
        <p role="alert" className="panel__error">
          {error}
        </p>
      )}
    </section>
  );
}
```

**Por qué:** La lógica de capa se muda desde `WidgetApp`. El colapso no se guarda: arranca colapsada.

### Paso 23: Widget: header arrastrable, tarjetas y modo compacto

**Archivo:** `src/windows/widget/WidgetApp.tsx`
**Líneas:** 1-214 (reescrito; antes 90 líneas)
**Resuelve:** S5, S8, S11, S13

**ANTES (archivo completo):**

```tsx
import { useEffect, useState } from 'react';
import { errorMessage, getLayerMode, setLayerMode } from '../../ipc/commands';
import type { LayerMode } from '../../ipc/types';
import { SnapshotPanel } from './SnapshotPanel';

const LAYER_OPTIONS: ReadonlyArray<{ mode: LayerMode; label: string }> = [
  { mode: 'bottom', label: 'Fondo (detrás de las ventanas)' },
  { mode: 'top', label: 'Siempre encima' },
];

/**
 * Vista provisoria: el snapshot real (Hito 4) y el selector de capa del Hito 1. Las
 * tarjetas de PRs reemplazan este contenido en el Hito 6 y el selector de capa se muda a
 * la ventana de configuración en el Hito 7.
 */
export function WidgetApp() {
  const [layer, setLayer] = useState<LayerMode | null>(null);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    getLayerMode()
      .then((mode) => {
        if (!cancelled) {
          setLayer(mode);
        }
      })
      .catch((err: unknown) => {
        if (!cancelled) {
          setError(errorMessage(err, 'No se pudo leer la capa de la ventana.'));
        }
      });
    return () => {
      cancelled = true;
    };
  }, []);

  async function changeLayer(next: LayerMode) {
    if (next === layer || pending) {
      return;
    }
    setPending(true);
    setError(null);
    try {
      await setLayerMode(next);
      setLayer(next);
    } catch (err) {
      setError(errorMessage(err, 'No se pudo cambiar la capa de la ventana.'));
    } finally {
      setPending(false);
    }
  }

  return (
    <main className="widget">
      <header className="widget__header">
        <h1 className="widget__title">PR Widget</h1>
      </header>

      <SnapshotPanel />

      <section className="panel" aria-labelledby="layer-title">
        <h2 id="layer-title" className="panel__title">
          Capa de la ventana
        </h2>
        <fieldset className="segmented" disabled={layer === null || pending}>
          <legend className="visually-hidden">Capa de la ventana</legend>
          {LAYER_OPTIONS.map(({ mode, label }) => (
            <label key={mode} className="segmented__option">
              <input
                type="radio"
                name="layer"
                value={mode}
                checked={layer === mode}
                onChange={() => void changeLayer(mode)}
              />
              {label}
            </label>
          ))}
        </fieldset>
        {error && (
          <p role="alert" className="panel__error">
            {error}
          </p>
        )}
      </section>
    </main>
  );
}
```

**DESPUÉS (archivo completo):**

```tsx
import { useEffect, useRef, useState } from 'react';
import logo from '../../assets/logo.png';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { CompactIcon, ExpandIcon, RefreshIcon, SettingsIcon } from '../../components/icons';
import { useContentHeight } from '../../hooks/useContentHeight';
import { useSnapshot } from '../../hooks/useSnapshot';
import type { PrCard } from '../../ipc/bindings/PrCard';
import type { Snapshot } from '../../ipc/bindings/Snapshot';
import type { SyncPhase } from '../../ipc/bindings/SyncPhase';
import {
  errorMessage,
  getCompact,
  openPr,
  openSettings,
  refreshNow,
  removePr,
  setCollapsed,
  setCompact,
} from '../../ipc/commands';
import { LayerControl } from './LayerControl';
import { PrCardView } from './PrCardView';
import { SummaryCounts } from './SummaryCounts';

/** Padding de `.widget` (arriba + abajo), que queda fuera del contenido medido. */
const WIDGET_PADDING = 24;
/** Alto mínimo mientras el diálogo de confirmación está abierto, para que entre. */
const DIALOG_MIN_HEIGHT = 260;

const PHASE_LABEL: Record<SyncPhase, string> = {
  unconfigured: 'Sin configurar',
  syncing: 'Sincronizando…',
  idle: 'Al día',
  offline: 'Sin conexión',
  rate_limited: 'Límite de la API alcanzado',
  unauthorized: 'Token inválido o vencido',
  error: 'Error al sincronizar',
};

function statusText({ sync }: Snapshot): string {
  const label = PHASE_LABEL[sync.phase];
  return sync.message ? `${label}. ${sync.message}` : label;
}

/**
 * Widget: header que se arrastra para moverlo (logo, total y acciones), y debajo las
 * tarjetas y la capa de la ventana. En modo compacto queda solo el header, con los
 * contadores por color.
 */
export function WidgetApp() {
  const { snapshot, error } = useSnapshot();
  const [compact, setCompactState] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);
  const [toRemove, setToRemove] = useState<PrCard | null>(null);
  const contentRef = useRef<HTMLDivElement>(null);
  useContentHeight(contentRef, WIDGET_PADDING, toRemove ? DIALOG_MIN_HEIGHT : 0);

  useEffect(() => {
    let cancelled = false;
    getCompact()
      .then((value) => {
        if (!cancelled) {
          setCompactState(value);
        }
      })
      .catch(() => {
        // Si no se puede leer, queda expandido (el modo por defecto).
      });
    return () => {
      cancelled = true;
    };
  }, []);

  async function run(action: () => Promise<void>, fallback: string) {
    setActionError(null);
    try {
      await action();
    } catch (err) {
      setActionError(errorMessage(err, fallback));
    }
  }

  async function toggleCompact() {
    const next = !compact;
    setCompactState(next);
    setActionError(null);
    try {
      await setCompact(next);
    } catch (err) {
      setCompactState(!next);
      setActionError(errorMessage(err, 'No se pudo cambiar el modo del widget.'));
    }
  }

  const shownError = actionError ?? error;
  const total = snapshot ? snapshot.summary.total : null;
  return (
    <main className={compact ? 'widget widget--compact' : 'widget'}>
      <div ref={contentRef} className="widget__content">
        <header
          className="widget__header"
          data-tauri-drag-region="deep"
          title="Arrastrar para mover"
        >
          <img
            className="widget__logo"
            src={logo}
            alt=""
            width={20}
            height={20}
            draggable={false}
          />
          <h1 className={compact ? 'visually-hidden' : 'widget__title'}>PR Widget</h1>
          <span
            className="widget__total"
            aria-label={total === null ? 'Cargando pull requests' : `${total} pull requests`}
          >
            {total ?? '–'}
          </span>
          {compact && snapshot && <SummaryCounts summary={snapshot.summary} />}
          <span className="widget__spacer" />
          {!compact && (
            <>
              <button
                type="button"
                className="icon-button"
                aria-label="Actualizar"
                title="Actualizar"
                onClick={() => void run(refreshNow, 'No se pudo pedir la actualización.')}
              >
                <RefreshIcon />
              </button>
              <button
                type="button"
                className="icon-button"
                aria-label="Configuración"
                title="Configuración"
                onClick={() => void run(openSettings, 'No se pudo abrir la configuración.')}
              >
                <SettingsIcon />
              </button>
            </>
          )}
          <button
            type="button"
            className="icon-button"
            aria-label={compact ? 'Expandir widget' : 'Compactar widget'}
            title={compact ? 'Expandir' : 'Compactar'}
            onClick={() => void toggleCompact()}
          >
            {compact ? <ExpandIcon /> : <CompactIcon />}
          </button>
        </header>

        {shownError && (
          <p role="alert" className="panel panel__error">
            {shownError}
          </p>
        )}

        {!compact && (
          <>
            <section className="panel" aria-label="Pull requests">
              <p className="panel__status" aria-live="polite">
                {snapshot ? statusText(snapshot) : 'Cargando…'}
              </p>
              {snapshot && snapshot.cards.length === 0 && (
                <p className="panel__hint">No hay PRs para mostrar.</p>
              )}
              {snapshot && snapshot.cards.length > 0 && (
                <ul className="pr-list">
                  {snapshot.cards.map((card) => (
                    <li key={card.key}>
                      <PrCardView
                        card={card}
                        onOpen={() => void run(() => openPr(card.key), 'No se pudo abrir el PR.')}
                        onToggleCollapsed={() =>
                          void run(
                            () => setCollapsed(card.key, !card.collapsed),
                            'No se pudo colapsar la tarjeta.',
                          )
                        }
                        onRemove={() => setToRemove(card)}
                      />
                    </li>
                  ))}
                </ul>
              )}
            </section>
            <LayerControl />
          </>
        )}
      </div>

      <ConfirmDialog
        open={toRemove !== null}
        title="¿Quitar este PR del escritorio?"
        description={
          toRemove?.state === 'OPEN'
            ? 'Vuelve a aparecer si piden cambios.'
            : 'El PR ya está cerrado: no vuelve a aparecer.'
        }
        confirmLabel="Quitar"
        onConfirm={() => {
          const key = toRemove?.key;
          setToRemove(null);
          if (key) {
            void run(() => removePr(key), 'No se pudo quitar el PR.');
          }
        }}
        onCancel={() => setToRemove(null)}
      />
    </main>
  );
}
```

**Por qué:** Absorbe `SnapshotPanel` (estado, lista y diálogo de quitar). El modo compacto se aplica de forma optimista y se revierte si no se puede guardar.

### Paso 24: Quitar la vista provisoria

**Archivo:** `src/windows/widget/SnapshotPanel.tsx`, `src/windows/widget/SnapshotPanel.test.tsx`
**Líneas:** archivos completos (se borran)
**Resuelve:** S13

Borrar `src/windows/widget/SnapshotPanel.tsx` (123 líneas): `git rm src/windows/widget/SnapshotPanel.tsx`.

Borrar `src/windows/widget/SnapshotPanel.test.tsx` (131 líneas): `git rm src/windows/widget/SnapshotPanel.test.tsx`.


**Por qué:** Sus tests pasan a `WidgetApp.test.tsx` (incluido el de un snapshot inicial tardío).

### Paso 25: Estilos

**Archivo:** `src/styles/global.css`
**Líneas:** colores de estado, `.widget`, header, `.icon-button`, tarjetas, contadores, capa; se quitan los de la vista provisoria
**Resuelve:** S11, S12, S13, S15

**Cambio 1** (líneas 8-11 del archivo actual)

**ANTES:**

```css
  --danger: #c9372c;
  --danger-fg: #ffffff;
  --radius: 10px;
  --shadow: 0 4px 16px rgb(0 0 0 / 0.18);
```

**DESPUÉS:**

```css
  --danger: #c9372c;
  --danger-fg: #ffffff;
  /* Colores de estado (siempre acompañados de texto). */
  --tone-green: #1f845a;
  --tone-yellow: #b38600;
  --tone-orange: #c25100;
  --tone-red: #c9372c;
  --tone-gray: #626f86;
  --radius: 10px;
  --shadow: 0 4px 16px rgb(0 0 0 / 0.18);
```

**Cambio 2** (líneas 30-33 del archivo actual)

**ANTES:**

```css
    --danger: #f87168;
    --danger-fg: #1d2125;
  }
}
```

**DESPUÉS:**

```css
    --danger: #f87168;
    --danger-fg: #1d2125;
    --tone-green: #4bce97;
    --tone-yellow: #f5cd47;
    --tone-orange: #fea362;
    --tone-red: #f87168;
    --tone-gray: #8c9bab;
  }
}
```

**Cambio 3** (líneas 47-57 del archivo actual)

**ANTES:**

```css
}

.widget {
  display: flex;
  flex-direction: column;
  gap: 8px;
  height: 100vh;
  padding: 12px;
  overflow-y: auto;
}
```

**DESPUÉS:**

```css
}

/* El alto de la ventana sigue al de `.widget__content` (useContentHeight); si no entra
   en la pantalla, `.widget` hace scroll. */
.widget {
  height: 100vh;
  padding: 12px;
  overflow-y: auto;
}

.widget__content {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
```

**Cambio 4** (líneas 65-72 del archivo actual)

**ANTES:**

```css
}

.widget__title {
  margin: 0;
  font-size: 14px;
  font-weight: 600;
}
```

**DESPUÉS:**

```css
}

/* Se arrastra para mover la ventana (data-tauri-drag-region="deep"). */
.widget__header {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 8px 6px 10px;
  cursor: grab;
  user-select: none;
}

.widget__logo {
  flex: none;
  border-radius: 4px;
}

.widget__title {
  margin: 0;
  font-size: 14px;
  font-weight: 600;
}

.widget__total {
  min-width: 22px;
  padding: 0 6px;
  font-weight: 600;
  text-align: center;
  background: var(--border);
  border-radius: 999px;
}

.widget__spacer {
  flex: 1;
}

.icon-button {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 26px;
  height: 26px;
  padding: 0;
  color: var(--fg-muted);
  background: transparent;
  border: 1px solid transparent;
  border-radius: 6px;
  cursor: pointer;
}

.icon-button:hover {
  color: var(--fg);
  border-color: var(--border);
}

.icon-button[aria-pressed='true'] {
  color: var(--accent);
  border-color: var(--accent);
}

.icon-button:disabled {
  cursor: progress;
  opacity: 0.6;
}

.icon-button:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 1px;
}
```

**Cambio 5** (líneas 104-107 del archivo actual)

**ANTES:**

```css
  gap: 8px;
  cursor: pointer;
}
```

**DESPUÉS:**

```css
  gap: 8px;
  cursor: pointer;
}

.segmented__hint {
  display: block;
  color: var(--fg-muted);
  font-size: 12px;
}
```

**Cambio 6** (líneas 179-198 del archivo actual)

**ANTES:**

```css
}

/* Vista provisoria del snapshot (Hito 4); la reemplazan las tarjetas del Hito 6. */
.panel__status {
  margin: 0;
}

.panel__actions {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 8px;
}

.pr-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
  margin: 8px 0 0;
  padding: 0;
```

**DESPUÉS:**

```css
}

.panel__status {
  margin: 0;
  color: var(--fg-muted);
}

.tone-green {
  --tone: var(--tone-green);
}
.tone-yellow {
  --tone: var(--tone-yellow);
}
.tone-orange {
  --tone: var(--tone-orange);
}
.tone-red {
  --tone: var(--tone-red);
}
.tone-gray {
  --tone: var(--tone-gray);
}

/* Contadores del modo compacto. */
.summary {
  display: flex;
  gap: 8px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.summary__item {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-weight: 600;
}

.summary__dot,
.chip__dot {
  width: 9px;
  height: 9px;
  background: var(--tone);
  border-radius: 50%;
}

/* Tarjetas. */
.pr-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin: 8px 0 0;
  padding: 0;
```

**Cambio 7** (líneas 200-210 del archivo actual)

**ANTES:**

```css
}

.pr-list__item {
  display: flex;
  flex-direction: column;
  min-width: 0;
}

.pr-list__link {
  overflow: hidden;
  padding: 0;
```

**DESPUÉS:**

```css
}

.pr-card {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
  padding: 8px 8px 8px 10px;
  border: 1px solid var(--border);
  border-left: 3px solid var(--tone);
  border-radius: 8px;
}

.pr-card__top {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.chip {
  display: inline-flex;
  flex: none;
  align-items: center;
  gap: 5px;
  padding: 1px 8px;
  font-size: 12px;
  font-weight: 600;
  background: color-mix(in srgb, var(--tone) 16%, transparent);
  border-radius: 999px;
}

.pr-card__repo {
  flex: 1;
  overflow: hidden;
  color: var(--fg-muted);
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.pr-card__title {
  display: -webkit-box;
  overflow: hidden;
  padding: 0;
```

**Cambio 8** (líneas 213-250 del archivo actual)

**ANTES:**

```css
  color: var(--accent);
  text-align: left;
  text-overflow: ellipsis;
  white-space: nowrap;
  background: none;
  border: 0;
  cursor: pointer;
}

.pr-list__link:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}

.pr-list__remove {
  align-self: flex-start;
  padding: 0;
  font: inherit;
  font-size: 12px;
  color: var(--fg-muted);
  background: none;
  border: 0;
  text-decoration: underline;
  cursor: pointer;
}

.pr-list__remove:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}

.pr-list__meta {
  overflow: hidden;
  color: var(--fg-muted);
  text-overflow: ellipsis;
  white-space: nowrap;
}
```

**DESPUÉS:**

```css
  color: var(--accent);
  text-align: left;
  background: none;
  border: 0;
  cursor: pointer;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  line-clamp: 2;
}

.pr-card__title:hover {
  text-decoration: underline;
}

.pr-card__title:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}

.pr-card__details {
  display: grid;
  grid-template-columns: auto 1fr;
  column-gap: 8px;
  align-items: center;
}

.pr-card__details .avatar {
  grid-row: span 3;
  align-self: start;
}

.pr-card__meta {
  grid-column: 2;
  overflow: hidden;
  color: var(--fg-muted);
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.avatar {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  font-size: 10px;
  font-weight: 700;
  background: var(--border);
  border-radius: 50%;
}

/* Capa de la ventana. */
.layer {
  padding: 6px 8px 6px 12px;
}

.layer__bar {
  display: flex;
  align-items: center;
  gap: 4px;
}

.layer__title {
  flex: 1;
  color: var(--fg-muted);
  font-size: 12px;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.04em;
}

.layer__icons {
  display: flex;
  gap: 4px;
}

.layer .segmented {
  margin: 6px 0 4px;
}
```

**Cambio 9** (líneas 262-265 del archivo actual)

**ANTES:**

```css
.settings .panel {
  box-shadow: none;
}
```

**DESPUÉS:**

```css
.settings .panel {
  box-shadow: none;
}

.panel__actions {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 8px;
}
```


**Por qué:** `.panel__actions` se mantiene: lo usa la configuración.

### Paso 26: Fixtures

**Archivo:** `src/test/fixtures.ts`
**Líneas:** `card`, `snapshot`
**Resuelve:** S17

**Cambio 1** (líneas 17-20 del archivo actual)

**ANTES:**

```ts
    draft: false,
    state: 'OPEN',
    approvals: { approved: 0, reviewers: 1 },
    changesRequestedBy: [],
```

**DESPUÉS:**

```ts
    draft: false,
    state: 'OPEN',
    status: 'needs_my_review',
    approvals: { approved: 0, reviewers: 1 },
    changesRequestedBy: [],
```

**Cambio 2** (líneas 31-34 del archivo actual)

**ANTES:**

```ts
  return {
    cards: [card()],
    sync: { phase: 'idle', lastSyncAt: null, nextSyncAt: null, message: null },
    tokenExpiresInDays: null,
```

**DESPUÉS:**

```ts
  return {
    cards: [card()],
    summary: { total: 1, approved: 0, awaitingApproval: 0, toReview: 1, changesRequested: 0 },
    sync: { phase: 'idle', lastSyncAt: null, nextSyncAt: null, message: null },
    tokenExpiresInDays: null,
```


**Por qué:** `PrCard` exige `status` y `Snapshot` exige `summary`.

### Paso 27: Tests del widget

**Archivo:** `src/windows/widget/WidgetApp.test.tsx`
**Líneas:** 1-224 (reescrito; antes 85 líneas)
**Resuelve:** S17

**ANTES (archivo completo):**

```tsx
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { cleanup, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { snapshot } from '../../test/fixtures';
import { WidgetApp } from './WidgetApp';

// Desmontar antes de limpiar los mocks: al desmontar se deja de escuchar eventos, y eso
// usa el mock que `clearMocks` borra.
afterEach(() => {
  cleanup();
  clearMocks();
});

/** Mock base: snapshot vacío y eventos simulados; `handler` responde el resto. */
function mockBackend(handler: (cmd: string, args: unknown) => unknown) {
  mockIPC((cmd, args) => (cmd === 'get_snapshot' ? snapshot({ cards: [] }) : handler(cmd, args)), {
    shouldMockEvents: true,
  });
}

describe('WidgetApp (vista provisoria)', () => {
  it('muestra la capa actual que informa Rust', async () => {
    mockBackend((cmd) => (cmd === 'get_layer_mode' ? 'top' : null));

    render(<WidgetApp />);

    await waitFor(() => {
      expect(screen.getByRole('radio', { name: 'Siempre encima' })).toBeChecked();
    });
  });

  it('muestra el estado de la sincronización', async () => {
    mockBackend(() => 'bottom');

    render(<WidgetApp />);

    expect(await screen.findByText('Al día')).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Pull requests (0)' })).toBeInTheDocument();
  });

  it('cambia la capa invocando set_layer_mode', async () => {
    const user = userEvent.setup();
    const setCalls: unknown[] = [];
    mockBackend((cmd, args) => {
      if (cmd === 'get_layer_mode') {
        return 'bottom';
      }
      if (cmd === 'set_layer_mode') {
        setCalls.push(args);
      }
      return null;
    });
    render(<WidgetApp />);
    await waitFor(() => {
      expect(screen.getByRole('radio', { name: 'Fondo (detrás de las ventanas)' })).toBeChecked();
    });

    await user.click(screen.getByRole('radio', { name: 'Siempre encima' }));

    await waitFor(() => {
      expect(screen.getByRole('radio', { name: 'Siempre encima' })).toBeChecked();
    });
    expect(setCalls).toEqual([{ mode: 'top' }]);
  });

  it('si Rust falla, muestra el error y mantiene la capa', async () => {
    const user = userEvent.setup();
    mockBackend((cmd) => {
      if (cmd === 'set_layer_mode') {
        throw { code: 'window', message: 'No se pudo aplicar la capa.' };
      }
      return cmd === 'get_layer_mode' ? 'bottom' : null;
    });
    render(<WidgetApp />);
    await waitFor(() => {
      expect(screen.getByRole('radio', { name: 'Fondo (detrás de las ventanas)' })).toBeChecked();
    });

    await user.click(screen.getByRole('radio', { name: 'Siempre encima' }));

    expect(await screen.findByRole('alert')).toHaveTextContent('No se pudo aplicar la capa.');
    expect(screen.getByRole('radio', { name: 'Fondo (detrás de las ventanas)' })).toBeChecked();
  });
});
```

**DESPUÉS (archivo completo):**

```tsx
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { emit } from '@tauri-apps/api/event';
import { cleanup, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { SNAPSHOT_EVENT } from '../../ipc/events';
import { card, snapshot } from '../../test/fixtures';
import { WidgetApp } from './WidgetApp';

// Desmontar antes de limpiar los mocks: al desmontar se deja de escuchar eventos, y eso
// usa el mock que `clearMocks` borra.
afterEach(() => {
  cleanup();
  clearMocks();
});

type Call = { cmd: string; args: unknown };

/** Mock base: snapshot de una tarjeta, capa de fondo, expandido; `handler` puede pisarlo. */
function mockBackend(
  handler: (cmd: string, args: unknown) => unknown = () => undefined,
  calls: Call[] = [],
) {
  mockIPC(
    (cmd, args) => {
      calls.push({ cmd, args });
      const answer = handler(cmd, args);
      if (answer !== undefined) return answer;
      if (cmd === 'get_snapshot') return snapshot();
      if (cmd === 'get_layer_mode') return 'bottom';
      if (cmd === 'get_compact') return false;
      return null;
    },
    { shouldMockEvents: true },
  );
  return calls;
}

describe('WidgetApp', () => {
  it('muestra el total, el estado de la sincronización y las tarjetas', async () => {
    mockBackend();

    render(<WidgetApp />);

    expect(await screen.findByRole('button', { name: 'Agrega login' })).toBeInTheDocument();
    expect(screen.getByLabelText('1 pull requests')).toHaveTextContent('1');
    expect(screen.getByText('Al día')).toBeInTheDocument();
    expect(screen.getByText('Te toca revisar')).toBeInTheDocument();
  });

  it('el header se puede arrastrar y sus botones no', async () => {
    mockBackend();

    render(<WidgetApp />);

    const header = await screen.findByRole('banner');
    expect(header).toHaveAttribute('data-tauri-drag-region', 'deep');
    // Los botones bloquean el arrastre (son clicables), sin atributo propio.
    expect(within(header).getByRole('button', { name: 'Actualizar' })).not.toHaveAttribute(
      'data-tauri-drag-region',
    );
  });

  it('se actualiza con el evento y un snapshot inicial tardío no lo pisa', async () => {
    let resolveInitial: (value: unknown) => void = () => {};
    let requested = false;
    mockBackend((cmd) => {
      if (cmd !== 'get_snapshot') return undefined;
      requested = true;
      return new Promise((resolve) => {
        resolveInitial = resolve;
      });
    });
    render(<WidgetApp />);
    await waitFor(() => expect(requested).toBe(true));

    await emit(
      SNAPSHOT_EVENT,
      snapshot({
        cards: [card({ title: 'Nuevo', status: 'approved', roles: ['author'] })],
        sync: { phase: 'offline', lastSyncAt: null, nextSyncAt: null, message: 'sin red' },
      }),
    );
    expect(await screen.findByRole('button', { name: 'Nuevo' })).toBeInTheDocument();
    resolveInitial(snapshot({ cards: [card({ title: 'Viejo' })] }));

    await waitFor(() => {
      expect(screen.queryByRole('button', { name: 'Viejo' })).not.toBeInTheDocument();
    });
    expect(screen.getByText('Aprobado')).toBeInTheDocument();
    expect(screen.getByText('Sin conexión. sin red')).toBeInTheDocument();
  });

  it('abre el PR, colapsa la tarjeta y pide actualizar', async () => {
    const user = userEvent.setup();
    const calls = mockBackend();
    render(<WidgetApp />);

    await user.click(await screen.findByRole('button', { name: 'Agrega login' }));
    await user.click(screen.getByRole('button', { name: 'Ocultar detalles de Agrega login' }));
    await user.click(screen.getByRole('button', { name: 'Actualizar' }));

    const key = '{00000000-0000-4000-8000-0000000000a1}#1';
    expect(calls).toContainEqual({ cmd: 'open_pr', args: { key } });
    expect(calls).toContainEqual({ cmd: 'set_collapsed', args: { key, collapsed: true } });
    expect(calls.map((call) => call.cmd)).toContain('refresh_now');
  });

  it('quita un PR solo después de confirmar', async () => {
    const user = userEvent.setup();
    const calls = mockBackend();
    const removed = () => calls.filter((call) => call.cmd === 'remove_pr');
    render(<WidgetApp />);

    await user.click(await screen.findByRole('button', { name: 'Quitar Agrega login' }));
    expect(screen.getByText('Vuelve a aparecer si piden cambios.')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Cancelar' }));
    expect(removed()).toEqual([]);

    await user.click(screen.getByRole('button', { name: 'Quitar Agrega login' }));
    await user.click(screen.getByRole('button', { name: 'Quitar' }));

    await waitFor(() => {
      expect(removed()).toEqual([
        { cmd: 'remove_pr', args: { key: '{00000000-0000-4000-8000-0000000000a1}#1' } },
      ]);
    });
  });

  it('un PR cerrado avisa que no vuelve a aparecer', async () => {
    const user = userEvent.setup();
    mockBackend((cmd) =>
      cmd === 'get_snapshot'
        ? snapshot({ cards: [card({ state: 'DECLINED', status: 'closed' })] })
        : undefined,
    );
    render(<WidgetApp />);

    await user.click(await screen.findByRole('button', { name: 'Quitar Agrega login' }));

    expect(screen.getByText('El PR ya está cerrado: no vuelve a aparecer.')).toBeInTheDocument();
  });

  it('sin tarjetas muestra el estado vacío', async () => {
    mockBackend((cmd) => (cmd === 'get_snapshot' ? snapshot({ cards: [] }) : undefined));

    render(<WidgetApp />);

    expect(await screen.findByText('No hay PRs para mostrar.')).toBeInTheDocument();
  });

  it('compacta el widget: queda el total con los contadores y se guarda', async () => {
    const user = userEvent.setup();
    const calls = mockBackend((cmd) =>
      cmd === 'get_snapshot'
        ? snapshot({
            summary: {
              total: 9,
              approved: 2,
              awaitingApproval: 3,
              toReview: 3,
              changesRequested: 0,
            },
          })
        : undefined,
    );
    render(<WidgetApp />);
    await screen.findByRole('button', { name: 'Agrega login' });

    await user.click(screen.getByRole('button', { name: 'Compactar widget' }));

    expect(screen.queryByRole('button', { name: 'Agrega login' })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Actualizar' })).not.toBeInTheDocument();
    expect(screen.getByLabelText('9 pull requests')).toBeInTheDocument();
    expect(screen.getByText('2 aprobados')).toBeInTheDocument();
    expect(screen.getByText('3 esperando aprobación')).toBeInTheDocument();
    expect(screen.getByText('3 por revisar')).toBeInTheDocument();
    expect(screen.queryByText(/cambios pedidos/)).not.toBeInTheDocument();
    expect(calls).toContainEqual({ cmd: 'set_compact', args: { compact: true } });
    expect(screen.getByRole('button', { name: 'Expandir widget' })).toBeInTheDocument();
  });

  it('arranca compacto si así quedó guardado', async () => {
    mockBackend((cmd) => (cmd === 'get_compact' ? true : undefined));

    render(<WidgetApp />);

    expect(await screen.findByRole('button', { name: 'Expandir widget' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Agrega login' })).not.toBeInTheDocument();
  });

  it('si no se puede guardar el modo compacto, vuelve atrás y muestra el error', async () => {
    const user = userEvent.setup();
    mockBackend((cmd) => {
      if (cmd === 'set_compact') {
        throw { code: 'settings_io', message: 'disco lleno' };
      }
      return undefined;
    });
    render(<WidgetApp />);
    await screen.findByRole('button', { name: 'Agrega login' });

    await user.click(screen.getByRole('button', { name: 'Compactar widget' }));

    expect(await screen.findByRole('alert')).toHaveTextContent('disco lleno');
    expect(screen.getByRole('button', { name: 'Compactar widget' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Agrega login' })).toBeInTheDocument();
  });

  it('muestra el error de un comando', async () => {
    const user = userEvent.setup();
    mockBackend((cmd) => {
      if (cmd === 'open_settings') {
        throw { code: 'window', message: 'no se pudo crear la ventana' };
      }
      return undefined;
    });
    render(<WidgetApp />);

    await user.click(await screen.findByRole('button', { name: 'Configuración' }));

    expect(await screen.findByRole('alert')).toHaveTextContent('no se pudo crear la ventana');
  });
});
```

**Por qué:** —

### Paso 28: Tests de la capa

**Archivo:** `src/windows/widget/LayerControl.test.tsx`
**Líneas:** 1-98 (nuevo)
**Resuelve:** S17

**DESPUÉS (archivo completo):**

```tsx
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { cleanup, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { LayerControl } from './LayerControl';

afterEach(() => {
  cleanup();
  clearMocks();
});

describe('LayerControl', () => {
  it('colapsado por defecto: dos íconos con la capa actual marcada', async () => {
    mockIPC((cmd) => (cmd === 'get_layer_mode' ? 'top' : null));

    render(<LayerControl />);

    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Siempre encima' })).toHaveAttribute(
        'aria-pressed',
        'true',
      );
    });
    expect(screen.getByRole('button', { name: 'Fondo (detrás de las ventanas)' })).toHaveAttribute(
      'aria-pressed',
      'false',
    );
    expect(screen.queryByRole('radio')).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Ver opciones de capa' })).toHaveAttribute(
      'aria-expanded',
      'false',
    );
  });

  it('cambia la capa desde los íconos', async () => {
    const user = userEvent.setup();
    const calls: unknown[] = [];
    mockIPC((cmd, args) => {
      if (cmd === 'set_layer_mode') calls.push(args);
      return cmd === 'get_layer_mode' ? 'bottom' : null;
    });
    render(<LayerControl />);
    const top = screen.getByRole('button', { name: 'Siempre encima' });
    await waitFor(() => expect(top).toBeEnabled());

    await user.click(top);

    await waitFor(() => expect(top).toHaveAttribute('aria-pressed', 'true'));
    expect(calls).toEqual([{ mode: 'top' }]);
  });

  it('expandido muestra las opciones con su descripción', async () => {
    const user = userEvent.setup();
    const calls: unknown[] = [];
    mockIPC((cmd, args) => {
      if (cmd === 'set_layer_mode') calls.push(args);
      return cmd === 'get_layer_mode' ? 'bottom' : null;
    });
    render(<LayerControl />);

    await user.click(screen.getByRole('button', { name: 'Ver opciones de capa' }));

    await waitFor(() => {
      expect(screen.getByRole('radio', { name: /Fondo \(detrás de las ventanas\)/ })).toBeChecked();
    });
    expect(screen.getByText('Queda sobre todas las ventanas.')).toBeInTheDocument();
    await user.click(screen.getByRole('radio', { name: /Siempre encima/ }));
    await waitFor(() => {
      expect(screen.getByRole('radio', { name: /Siempre encima/ })).toBeChecked();
    });
    expect(calls).toEqual([{ mode: 'top' }]);
    expect(screen.getByRole('button', { name: 'Ocultar opciones de capa' })).toHaveAttribute(
      'aria-expanded',
      'true',
    );
  });

  it('si Rust falla, muestra el error y mantiene la capa', async () => {
    const user = userEvent.setup();
    mockIPC((cmd) => {
      if (cmd === 'set_layer_mode') {
        throw { code: 'window', message: 'No se pudo aplicar la capa.' };
      }
      return cmd === 'get_layer_mode' ? 'bottom' : null;
    });
    render(<LayerControl />);
    const top = screen.getByRole('button', { name: 'Siempre encima' });
    await waitFor(() => expect(top).toBeEnabled());

    await user.click(top);

    expect(await screen.findByRole('alert')).toHaveTextContent('No se pudo aplicar la capa.');
    expect(screen.getByRole('button', { name: 'Fondo (detrás de las ventanas)' })).toHaveAttribute(
      'aria-pressed',
      'true',
    );
  });
});
```

**Por qué:** —

### Paso 29: Tests de la tarjeta

**Archivo:** `src/windows/widget/PrCardView.test.tsx`
**Líneas:** 1-68 (nuevo)
**Resuelve:** S17

**DESPUÉS (archivo completo):**

```tsx
import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { CardStatus } from '../../ipc/bindings/CardStatus';
import { card } from '../../test/fixtures';
import { PrCardView } from './PrCardView';

afterEach(cleanup);

function renderCard(overrides: Parameters<typeof card>[0] = {}) {
  const handlers = { onOpen: vi.fn(), onToggleCollapsed: vi.fn(), onRemove: vi.fn() };
  render(<PrCardView card={card(overrides)} {...handlers} />);
  return handlers;
}

describe('PrCardView', () => {
  it.each<[CardStatus, string, string]>([
    ['needs_my_review', 'Te toca revisar', 'tone-orange'],
    ['approved_by_me', 'Aprobaste', 'tone-green'],
    ['changes_requested_by_me', 'Pediste cambios', 'tone-gray'],
    ['approved', 'Aprobado', 'tone-green'],
    ['awaiting_approval', 'Esperando aprobación', 'tone-yellow'],
    ['changes_requested', 'Piden cambios', 'tone-red'],
    ['draft', 'Borrador', 'tone-gray'],
    ['closed', 'Rechazado', 'tone-gray'],
  ])('estado %s: texto "%s" y color %s', (status, label, tone) => {
    renderCard({ status });

    expect(screen.getByText(label)).toBeInTheDocument();
    expect(screen.getByRole('article', { name: 'Agrega login' })).toHaveClass(tone);
  });

  it('muestra los detalles: autor, rol, aprobaciones, build y pedidos de cambios', () => {
    renderCard({
      roles: ['author', 'reviewer'],
      approvals: { approved: 1, reviewers: 2 },
      build: 'FAILED',
      commentCount: 3,
      changesRequestedBy: ['Carla Ruiz'],
    });

    expect(screen.getByText('acme/web #1')).toBeInTheDocument();
    expect(screen.getByText('Ana Pérez · Autor y Revisor')).toBeInTheDocument();
    expect(
      screen.getByText('1/2 aprobaciones · Build fallido · 3 comentarios'),
    ).toBeInTheDocument();
    expect(screen.getByText('Piden cambios: Carla Ruiz')).toBeInTheDocument();
  });

  it('colapsada oculta los detalles y ofrece mostrarlos', () => {
    const handlers = renderCard({ collapsed: true });

    expect(screen.queryByText(/aprobaciones/)).not.toBeInTheDocument();
    const toggle = screen.getByRole('button', { name: 'Mostrar detalles de Agrega login' });
    expect(toggle).toHaveAttribute('aria-expanded', 'false');
    toggle.click();
    expect(handlers.onToggleCollapsed).toHaveBeenCalledOnce();
  });

  it('el título abre el PR y la cruz pide quitarlo', () => {
    const handlers = renderCard();

    screen.getByRole('button', { name: 'Agrega login' }).click();
    screen.getByRole('button', { name: 'Quitar Agrega login' }).click();

    expect(handlers.onOpen).toHaveBeenCalledOnce();
    expect(handlers.onRemove).toHaveBeenCalledOnce();
  });
});
```

**Por qué:** —

### Paso 30: Arquitectura

**Archivo:** `docs/arquitectura.md`
**Líneas:** "Ventanas", sección nueva de estados, contrato, plan por hitos
**Resuelve:** S16

**Cambio 1** (líneas 192-200 del archivo actual)

**ANTES:**

```markdown
| `settings` | Ventana normal con decoraciones, creada bajo demanda desde el engranaje o el tray; instancia única                                                                  | Formulario de token, selector de repos, preferencias.                                                                                         |

- **Posición**: `x = wa.x + wa.width − ancho − margen`, `y = wa.y + margen` usando `primary_monitor().work_area()` en píxeles físicos. Se recalcula en `ScaleFactorChanged`, cuando cambia el alto del contenido y con un chequeo periódico liviano (cada 30 s) para cambios de monitor/resolución.
- **Capa**: modo `Fondo` → `set_always_on_top(false)` + `set_always_on_bottom(true)` y se re-aplica al perder el foco (workaround #9597). Modo `Encima` → `set_always_on_bottom(false)` + `set_always_on_top(true)`.
- **macOS**: sin ícono en el Dock (activation policy `Accessory`, a verificar en el Hito 0), `visibleOnAllWorkspaces:true` para que aparezca en todos los Spaces; el acceso a la app es por el ícono de la barra de menús.
- **Siempre presente**: el widget no se puede cerrar ni ocultar (se ignora `CloseRequested`: Alt+F4, "Cerrar ventana" de la barra de tareas). La idea es que los PRs pendientes de revisión estén siempre a la vista. La única salida es "Salir" en el tray.
- **Tray / barra de menús**: Actualizar ahora · Configuración · Salir (sin opción de ocultar el widget).

### Flujo de sincronización (poller)
```

**DESPUÉS:**

```markdown
| `settings` | Ventana normal con decoraciones, creada bajo demanda desde el engranaje o el tray; instancia única                                                                  | Formulario de token, selector de repos, preferencias.                                                                                         |

- **Posición**: por defecto, anclado a la esquina: `x = wa.x + wa.width − ancho − margen`, `y = wa.y + margen` usando `primary_monitor().work_area()` en píxeles físicos, recalculado en `ScaleFactorChanged`.
- **Mover con el mouse** (Hitos 5 y 6): el header lleva `data-tauri-drag-region="deep"` (sus botones siguen siendo clicables) y la capability del widget tiene `core:window:allow-start-dragging`. Cada `Moved` programa el guardado 500 ms después del último movimiento (`window::PositionSaver`): si quedó en la esquina se guarda "anclado" (`widgetPosition: null`), si no, la posición en píxeles físicos; si quedó donde no se puede agarrar (minimizado, fuera de los monitores) no se guarda. Al iniciar se usa la posición guardada solo si el header se puede agarrar en algún monitor (`window::is_reachable`); si no, la esquina. En `ScaleFactorChanged` con una posición elegida, se deja donde está mientras se pueda agarrar. "Volver a la esquina" (bandeja) borra la posición.
- **Alto**: el frontend mide su contenido (`useContentHeight`, `ResizeObserver`) y llama a `report_content_height`; Rust ajusta el alto (ancho fijo de 360 px lógicos) sin pasarse del borde inferior del área de trabajo (`window::fit_height`); si no entra, scroll interno. Así la parte transparente no tapa el escritorio. Con el diálogo de quitar abierto se reserva un mínimo de 260 px.
- **Capa**: modo `Fondo` → `set_always_on_top(false)` + `set_always_on_bottom(true)` y se re-aplica al perder el foco (workaround #9597). Modo `Encima` → `set_always_on_bottom(false)` + `set_always_on_top(true)`.
- **Traer al frente en modo Fondo**: mientras la ventana tiene `always_on_bottom`, Windows la mantiene abajo aunque reciba el foco (tao fuerza `HWND_BOTTOM` en cada `WM_WINDOWPOSCHANGING`). Al recibir el foco (`Focused(true)`) se quita el flag (tao usa `HWND_NOTOPMOST`, que la sube); al perderlo, vuelve a su capa. El clic en la bandeja, una segunda instancia y el clic en una notificación usan `window::bring_to_front` (mostrar, quitar el flag, enfocar).
- **Sin barra de tareas**: `skipTaskbar: true`; la app vive en la bandeja. **macOS**: sin ícono en el Dock (activation policy `Accessory`, sin verificar en hardware), `visibleOnAllWorkspaces:true` para que aparezca en todos los Spaces.
- **Instancia única** (`tauri-plugin-single-instance`, el primer plugin): abrir la app de nuevo trae el widget al frente en vez de crear otro widget y otro poller.
- **Siempre presente**: el widget no se puede cerrar ni ocultar (se ignora `CloseRequested`: Alt+F4). La idea es que los PRs pendientes de revisión estén siempre a la vista. La única salida es "Salir" en la bandeja.
- **Bandeja / barra de menús** (`tray.rs`): clic izquierdo → trae el widget al frente. Menú: Mostrar widget · Actualizar ahora · Configuración · Volver a la esquina · Salir (sin opción de ocultar el widget). Si no se puede crear la bandeja, la app no arranca (sin ella no habría forma de salir).

### Flujo de sincronización (poller)
```

**Cambio 2** (líneas 233-236 del archivo actual)

**ANTES:**

```markdown
- La espera se hace en tramos de 30 s contra la hora del sistema: después de una suspensión, el ciclo atrasado corre apenas la PC despierta.
- Los logs solo muestran conteos y códigos de error: nunca títulos, nombres de repos ni el token.

### Notificaciones (R12, Hito 4b)
```

**DESPUÉS:**

```markdown
- La espera se hace en tramos de 30 s contra la hora del sistema: después de una suspensión, el ciclo atrasado corre apenas la PC despierta.
- Los logs solo muestran conteos y códigos de error: nunca títulos, nombres de repos ni el token.

### Estado de las tarjetas y modo compacto (Hito 6)

`view::cards(state, me)` calcula `PrCard.status` (`CardStatus`) con el UUID de la cuenta; `view::summary` arma `Snapshot.summary` para el modo compacto. El frontend solo elige texto y color. Si el usuario es autor y revisor, cuenta como autor.

| Rol     | Condición                                                  | `status`                  | Color    | Contador del modo compacto |
| ------- | ---------------------------------------------------------- | ------------------------- | -------- | -------------------------- |
| —       | Rechazado o reemplazado                                    | `closed`                  | gris     | solo total                 |
| —       | Borrador                                                   | `draft`                   | gris     | solo total                 |
| Autor   | Alguien pide cambios                                       | `changes_requested`       | rojo     | rojo                       |
| Autor   | Aprobaron **todos** los revisores asignados (al menos uno) | `approved`                | verde    | verde                      |
| Autor   | Si no                                                      | `awaiting_approval`       | amarillo | amarillo                   |
| Revisor | Aprobé                                                     | `approved_by_me`          | verde    | solo total                 |
| Revisor | Pedí cambios                                               | `changes_requested_by_me` | gris     | solo total                 |
| Revisor | Si no (o sin cuenta configurada)                           | `needs_my_review`         | naranja  | naranja                    |

"Aprobado" con todos los revisores es la lectura más estricta de "listo para mergear"; si el equipo usa "una aprobación alcanza", se cambia en `view::author_approved`. Los colores siempre van con texto (chip) o con su descripción accesible (contadores).

### Notificaciones (R12, Hito 4b)
```

**Cambio 3** (líneas 290-294 del archivo actual)

**ANTES:**

```markdown
| `remove_pr(key)`                          | widget           | Oculta/elimina (la confirmación es UI)                                                                                                                                 |
| `open_pr(key)`                            | widget           | Abre en el navegador la URL **guardada en Rust** (nunca una URL enviada por el frontend); se valida el host parseado (`https`, `bitbucket.org`, sin usuario ni puerto) |
| `report_content_height(px)` _(Hito 6)_    | widget           | Rust ajusta y recorta el alto de la ventana                                                                                                                            |
| `open_settings`                           | widget           | Crea/enfoca la ventana settings                                                                                                                                        |
| `get_settings` / `update_settings(patch)` | settings         | Config no secreta                                                                                                                                                      |
```

**DESPUÉS:**

```markdown
| `remove_pr(key)`                          | widget           | Oculta/elimina (la confirmación es UI)                                                                                                                                 |
| `open_pr(key)`                            | widget           | Abre en el navegador la URL **guardada en Rust** (nunca una URL enviada por el frontend); se valida el host parseado (`https`, `bitbucket.org`, sin usuario ni puerto) |
| `report_content_height(px)`               | widget           | Rust ajusta y recorta el alto de la ventana                                                                                                                            |
| `get_compact` / `set_compact(compact)`    | widget           | Modo compacto del widget (se guarda en la configuración)                                                                                                               |
| `open_settings`                           | widget           | Crea/enfoca la ventana settings                                                                                                                                        |
| `get_settings` / `update_settings(patch)` | settings         | Config no secreta                                                                                                                                                      |
```

**Cambio 4** (líneas 390-395 del archivo actual)

**ANTES:**

```markdown
| **4. Poller + IPC**                  | `poller`, `commands`, eventos, `ts-rs`                                                                                                                                                                                                                                             | Snapshot real llega al frontend                                                      |
| **4b. Notificaciones**               | Eventos con rol, `notify` (plan puro + entrega con `tauri-plugin-notification`), preferencias, clic que abre el PR                                                                                                                                                                 | Tests del plan de avisos + pruebas manuales N1–N9                                    |
| **5. Ventanas y sistema**            | `window` (capa, alto, reposicionamiento), tray, single-instance, autostart, Dock en macOS                                                                                                                                                                                          | Checklist manual Windows/macOS                                                       |
| **6. UI widget**                     | Header, tarjetas, colapsar, modal de quitar, banners, estados vacíos                                                                                                                                                                                                               | Tests Vitest + revisión visual                                                       |
| **7. UI configuración**              | Credenciales, selector de repos con estimación de cuota, preferencias                                                                                                                                                                                                              | Tests Vitest + flujo completo manual                                                 |
| **8. Endurecimiento**                | Manifiesto de permisos por comando, CSP final, revisión de seguridad, `cargo audit` / `pnpm audit`                                                                                                                                                                                 | `/security-review` sin hallazgos altos                                               |
```

**DESPUÉS:**

```markdown
| **4. Poller + IPC**                  | `poller`, `commands`, eventos, `ts-rs`                                                                                                                                                                                                                                             | Snapshot real llega al frontend                                                      |
| **4b. Notificaciones**               | Eventos con rol, `notify` (plan puro + entrega con `tauri-plugin-notification`), preferencias, clic que abre el PR                                                                                                                                                                 | Tests del plan de avisos + pruebas manuales N1–N9                                    |
| **5. Ventanas y sistema**            | `window` (capa, alto, mover con el mouse y recordar la posición, traer al frente), tray, single-instance, Dock en macOS. Pendiente: autostart                                                                                                                                      | Checklist manual Windows/macOS                                                       |
| **6. UI widget**                     | Header arrastrable, tarjetas con estado por rol, colapsar, modal de quitar, modo compacto con contadores, capa colapsable, estados vacíos. Pendiente: banners (token por vencer)                                                                                                   | Tests Vitest + revisión visual                                                       |
| **7. UI configuración**              | Credenciales, selector de repos con estimación de cuota, preferencias                                                                                                                                                                                                              | Tests Vitest + flujo completo manual                                                 |
| **8. Endurecimiento**                | Manifiesto de permisos por comando, CSP final, revisión de seguridad, `cargo audit` / `pnpm audit`                                                                                                                                                                                 | `/security-review` sin hallazgos altos                                               |
```


**Por qué:** —

### Paso 31: Pruebas manuales W14–W24 y M10

**Archivo:** `docs/pruebas-manuales.md`
**Líneas:** tablas de Windows y macOS
**Resuelve:** S16

**Cambio 1** (líneas 10-28 del archivo actual)

**ANTES:**

```markdown
## Windows

| #   | Prueba                                                                                                                | Esperado                                                                                                                                    |
| --- | --------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| W1  | Iniciar la app                                                                                                        | El widget aparece arriba a la derecha del monitor principal, con margen, sin tapar la barra de tareas. No roba el foco a la ventana activa. |
| W2  | Modo **Fondo**: abrir otra ventana (p. ej. el Explorador) y moverla encima del widget                                 | La otra ventana tapa al widget.                                                                                                             |
| W3  | Modo **Fondo**: hacer clic en una parte visible del widget y después en otra ventana                                  | El widget no queda por encima de las demás ventanas tras perder el foco.                                                                    |
| W4  | Modo **Fondo**: Win+D ("Mostrar escritorio")                                                                          | Anotar si el widget queda visible o se oculta (comportamiento a documentar, no bloqueante).                                                 |
| W5  | Cambiar a **Siempre encima**                                                                                          | El widget queda sobre todas las ventanas, aun al hacer clic en otra.                                                                        |
| W6  | Volver a **Fondo**                                                                                                    | Vuelve a quedar detrás (repetir W2).                                                                                                        |
| W7  | **Quitar** en un PR (en ambos modos)                                                                                  | Recibe foco ("Cancelar" enfocado); Tab alterna entre botones; Esc cancela; "Quitar" saca el PR de la lista.                                 |
| W8  | Escala 125 % y 150 % (Configuración → Pantalla), con la app abierta                                                   | El widget sigue pegado a la esquina superior derecha.                                                                                       |
| W9  | Dos monitores: cambiar cuál es el principal con la app abierta                                                        | Anotar si se reubica. El reposicionamiento periódico llega en el Hito 5; hoy solo reacciona a cambios de escala.                            |
| W10 | Barra de tareas arriba o a la derecha                                                                                 | El widget respeta el área de trabajo.                                                                                                       |
| W11 | Smart App Control (Seguridad de Windows → Control de aplicaciones y navegador)                                        | Anotar si está activado y si el instalador compilado localmente se ejecuta.                                                                 |
| W12 | Con el widget enfocado, Alt+F4; y clic derecho en la barra de tareas → "Cerrar ventana"                               | El widget no se cierra.                                                                                                                     |
| W13 | Cambiar a **Siempre encima**, cerrar la app (Administrador de tareas o Ctrl+C en `pnpm tauri dev`) y volver a abrirla | Arranca en **Siempre encima** (la capa se guarda en `%APPDATA%\io.github.ferrna.prwidget\settings.json`).                                   |

## Sincronización con Bitbucket (Hito 4)
```

**DESPUÉS:**

```markdown
## Windows

| #   | Prueba                                                                                                                               | Esperado                                                                                                                                                                                               |
| --- | ------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| W1  | Iniciar la app                                                                                                                       | El widget aparece arriba a la derecha del monitor principal, con margen, sin tapar la barra de tareas. No roba el foco a la ventana activa. No aparece en la barra de tareas; sí en iconos ocultos.    |
| W2  | Modo **Fondo**: abrir otra ventana (p. ej. el Explorador) y moverla encima del widget                                                | La otra ventana tapa al widget.                                                                                                                                                                        |
| W3  | Modo **Fondo**: con otra ventana tapando parte del widget, hacer clic en una parte visible del widget y después en otra ventana      | Al hacer clic, el widget pasa al frente; al hacer clic en la otra ventana, vuelve a quedar detrás.                                                                                                     |
| W4  | Modo **Fondo**: Win+D ("Mostrar escritorio")                                                                                         | Anotar si el widget queda visible o se oculta (comportamiento a documentar, no bloqueante).                                                                                                            |
| W5  | Cambiar a **Siempre encima**                                                                                                         | El widget queda sobre todas las ventanas, aun al hacer clic en otra.                                                                                                                                   |
| W6  | Volver a **Fondo**                                                                                                                   | Vuelve a quedar detrás (repetir W2).                                                                                                                                                                   |
| W7  | **Quitar** en un PR (en ambos modos)                                                                                                 | Recibe foco ("Cancelar" enfocado); Tab alterna entre botones; Esc cancela; "Quitar" saca el PR de la lista.                                                                                            |
| W8  | Escala 125 % y 150 % (Configuración → Pantalla), con la app abierta                                                                  | El widget sigue pegado a la esquina superior derecha.                                                                                                                                                  |
| W9  | Dos monitores: cambiar cuál es el principal con la app abierta                                                                       | Anotar si se reubica (anclado a la esquina, solo reacciona a cambios de escala).                                                                                                                       |
| W10 | Barra de tareas arriba o a la derecha                                                                                                | El widget respeta el área de trabajo.                                                                                                                                                                  |
| W11 | Smart App Control (Seguridad de Windows → Control de aplicaciones y navegador)                                                       | Anotar si está activado y si el instalador compilado localmente se ejecuta.                                                                                                                            |
| W12 | Con el widget enfocado, Alt+F4                                                                                                       | El widget no se cierra.                                                                                                                                                                                |
| W13 | Cambiar a **Siempre encima**, salir (bandeja → Salir) y volver a abrir la app                                                        | Arranca en **Siempre encima** (la capa se guarda en `%APPDATA%\io.github.ferrna.prwidget\settings.json`).                                                                                              |
| W14 | Arrastrar el widget desde el header (logo, título o espacio libre), en ambos modos                                                   | Se mueve con el mouse. Los botones del header siguen funcionando con un clic.                                                                                                                          |
| W15 | Moverlo, salir y volver a abrir                                                                                                      | Arranca donde quedó.                                                                                                                                                                                   |
| W16 | Moverlo a un segundo monitor, salir, desconectar ese monitor y volver a abrir                                                        | Arranca en la esquina del monitor principal.                                                                                                                                                           |
| W17 | Bandeja → "Volver a la esquina"; salir y volver a abrir                                                                              | Vuelve a la esquina y queda anclado ahí al reiniciar.                                                                                                                                                  |
| W18 | Modo **Fondo**, con ventanas encima: clic en el ícono de la bandeja; y bandeja → "Mostrar widget"                                    | El widget pasa al frente; al hacer clic en otra ventana, vuelve a quedar detrás.                                                                                                                       |
| W19 | Bandeja: clic derecho → "Actualizar ahora", "Configuración" y "Salir"                                                                | Sincroniza; abre (o trae al frente) la configuración; la app se cierra del todo (desaparecen el widget y el ícono).                                                                                    |
| W20 | Con la app abierta, volver a abrirla (acceso directo o `pnpm tauri dev` en otra terminal)                                            | No aparece un segundo widget ni un segundo ícono: el que estaba pasa al frente.                                                                                                                        |
| W21 | Botón **Compactar** del header; salir y volver a abrir; **Expandir**                                                                 | Queda una barra con el logo, el total y los contadores de color (sin los que están en 0); la ventana se achica. Se recuerda al reiniciar.                                                              |
| W22 | Con varios PRs, y después con uno solo                                                                                               | La ventana mide lo que su contenido: debajo del último panel no queda un área invisible que bloquee clics en el escritorio.                                                                            |
| W23 | **Capa**: los dos íconos cambian la capa; la flecha muestra las opciones con su descripción                                          | Igual que W5 y W6. Colapsada por defecto al abrir la app.                                                                                                                                              |
| W24 | Tarjetas: un PR propio aprobado por todos, uno sin aprobar, uno con cambios pedidos; uno que te toca revisar y otro que ya aprobaste | Chips: "Aprobado" (verde), "Esperando aprobación" (amarillo), "Piden cambios" (rojo), "Te toca revisar" (naranja), "Aprobaste" (verde). Anotar si "Aprobado" debería alcanzar con una sola aprobación. |

## Sincronización con Bitbucket (Hito 4)
```

**Cambio 2** (líneas 74-76 del archivo actual)

**ANTES:**

```markdown
| M7  | **Quitar** en un PR                                               | Igual que W7.                                                                                                                      |
| M8  | Pantalla externa con distinta escala                              | El widget queda en la esquina del monitor principal.                                                                               |
| M9  | Ícono en el Dock                                                  | En el Hito 1 **sí** aparece (se oculta en el Hito 5, junto con el ícono en la barra de menús).                                     |
```

**DESPUÉS:**

```markdown
| M7  | **Quitar** en un PR                                               | Igual que W7.                                                                                                                      |
| M8  | Pantalla externa con distinta escala                              | El widget queda en la esquina del monitor principal.                                                                               |
| M9  | Ícono en el Dock                                                  | No aparece; la app está en la barra de menús (clic → trae el widget; menú con Salir).                                              |
| M10 | Arrastrar el widget, salir y volver a abrir                       | Igual que W14 y W15.                                                                                                               |
```


**Por qué:** W1, W3, W9, W12, W13 y M9 cambian con la bandeja y el traer al frente.

### Paso 32: README

**Archivo:** `README.md`
**Líneas:** estado
**Resuelve:** S16

**Cambio 1** (líneas 3-7 del archivo actual)

**ANTES:**

```markdown
Widget de escritorio para **Windows** y **macOS** que mantiene a la vista, en la esquina superior derecha de la pantalla, los pull requests de **Bitbucket Cloud** que creaste o en los que sos revisor, hasta que se mergean.

> **Estado:** en desarrollo, Hito 4b de 9 (sincronización con Bitbucket, notificaciones y ventana de configuración provisoria). El widget ya muestra la lista de PRs reales; las tarjetas definitivas llegan en el Hito 6. macOS está en **beta** hasta validarlo en hardware real (ver `docs/pruebas-manuales.md`).

## Qué hará
```

**DESPUÉS:**

```markdown
Widget de escritorio para **Windows** y **macOS** que mantiene a la vista, en la esquina superior derecha de la pantalla, los pull requests de **Bitbucket Cloud** que creaste o en los que sos revisor, hasta que se mergean.

> **Estado:** en desarrollo, Hitos 5 y 6 de 9 (widget movible con tarjetas y modo compacto, ícono en la bandeja, notificaciones y ventana de configuración provisoria). Pendientes: inicio con el sistema y la ventana de configuración definitiva. macOS está en **beta** hasta validarlo en hardware real (ver `docs/pruebas-manuales.md`).

## Qué hará
```


**Por qué:** —

### Paso 33: Verificación

**Archivo:** ninguno (comandos)
**Resuelve:** todos (comprobación)

```powershell
Set-Location src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test        # regenera los bindings
git status --porcelain -- ../src/ipc/bindings   # sin cambios después de commitear
```

```bash
pnpm check
pnpm build
git grep --untracked -n -i -I -E -f <patrones privados fuera del repo> -- .
```

## Orden de ejecución

1. Pasos 1–4 (dependencias, configuración y permisos).
2. Paso 5 (`settings`): lo usan `window` y `commands`.
3. Paso 6 (`window`): lo usan `notify`, `tray`, `commands` y `lib`.
4. Pasos 7–9 (`view`, `dto`, `poller`): el estado y el resumen.
5. Pasos 10–13 (`commands`, `notify`, `tray`, `lib`).
6. Paso 14 (bindings con `cargo test`): el frontend los importa.
7. Pasos 15–23 (logo, íconos, IPC, hook, componentes, `WidgetApp`).
8. Paso 24 (borrar la vista provisoria) y 25 (estilos).
9. Pasos 26–29 (fixtures y tests).
10. Pasos 30–32 (docs).
11. Paso 33 (verificación).

## Cobertura de gaps

| Gap | Descripción | Paso(s) | Estado |
|---|---|---|---|
| S1 | Bandeja y forma de salir | 1, 12, 13 | Cubierto |
| S2 | Sin barra de tareas (y sin Dock en macOS) | 2, 13 | Cubierto (macOS sin verificar en hardware) |
| S3 | Traer al frente en modo Fondo | 6, 11, 13 | Cubierto |
| S4 | Instancia única | 1, 13 | Cubierto |
| S5 | Mover con el mouse | 4, 23 | Cubierto |
| S6 | Recordar la posición | 5, 6, 13 | Cubierto |
| S7 | Volver a la esquina | 6, 12 | Cubierto |
| S8 | Alto según el contenido | 3, 4, 6, 10, 17, 18, 23 | Cubierto |
| S9 | Estado por rol en la tarjeta | 7, 9, 14, 19 | Cubierto (borrador también como revisor, ver paso 7) |
| S10 | Resumen para el modo compacto | 7, 8, 9, 14 | Cubierto |
| S11 | Modo compacto | 3, 4, 5, 10, 17, 20, 23, 25 | Cubierto |
| S12 | Capa colapsable | 16, 22, 25 | Cubierto |
| S13 | Tarjetas | 16, 19, 21, 23, 24, 25 | Cubierto |
| S14 | Logo | 15 | Cubierto |
| S15 | Color + texto | 19, 20, 21, 25 | Cubierto |
| S16 | Documentación y pruebas manuales | 30, 31, 32 | Cubierto |
| S17 | Tests | 5, 6, 7, 26, 27, 28, 29 | Cubierto (los contadores se prueban desde `WidgetApp`) |

## Checklist de verificación post-implementación

- [ ] fmt, clippy y `cargo test` sin errores; bindings al día.
- [ ] `pnpm check` y `pnpm build` pasan.
- [ ] La capability del widget solo suma `start-dragging` y los tres comandos nuevos.
- [ ] Ningún log imprime títulos de PR ni posiciones con datos del usuario.
- [ ] Ningún texto de la interfaz usa voseo.
- [ ] Barrido de datos privados limpio.
- [ ] Pruebas manuales W1–W24 (en especial W3, W14–W22).
