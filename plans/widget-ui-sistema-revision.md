# Revisión: widget movible, bandeja del sistema y UI con estados (Hitos 5 y 6)

## Contexto

Pedido del usuario (2026-12-09), sobre el widget:

1. Moverlo con el mouse.
2. "Capa de la ventana" colapsada por defecto: dos íconos (Fondo / Encima) y un ícono para expandirla y ver lo de hoy.
3. Colapsar el widget entero a una barra compacta: logo, cantidad de PRs y contadores por color.
4. En la vista normal (por defecto), el estado de cada PR: si sos revisor, verde cuando ya lo aprobaste; si sos autor, verde cuando te lo aprobaron.
5. En modo Fondo, un clic en la app no lo trae al frente: tiene que poder traerse como cualquier ventana.
6. Al "cerrar", el widget queda en el escritorio; la app vive en iconos ocultos (bandeja) y se sale con clic derecho → Salir.

Decisiones del usuario:

| Tema | Decisión |
| --- | --- |
| "Revisado y probado" | Es **aprobado** en Bitbucket. |
| Dónde vive la app | **Solo en iconos ocultos**: sin botón en la barra de tareas. Clic en el ícono → trae el widget al frente; clic derecho → menú con Salir. |
| Colores del modo compacto | 🟢 tus PRs aprobados · 🟡 tus PRs esperando aprobación · 🟠 PRs donde sos revisor y no aprobaste · 🔴 piden cambios en tus PRs. Los PRs que ya aprobaste como revisor suman al total pero a ningún color. Un color en 0 no se muestra. |
| Posición | Se recuerda entre reinicios; si esa pantalla ya no está, vuelve a la esquina. Menú "Volver a la esquina". |

Abarca el Hito 5 (ventanas y sistema), salvo el inicio con el sistema, y el Hito 6 (UI del widget).

## Archivos analizados

| Archivo | Líneas clave | Qué hace | Estado |
| --- | --- | --- | --- |
| `src-tauri/tauri.conf.json` | ventana `widget` | 360×480 fijo, `skipTaskbar: false`, `alwaysOnBottom`, transparente | Cambiar `skipTaskbar` |
| `src-tauri/src/window.rs` | `top_right_position`, `position_top_right*`, `apply_layer`, `widget_window`, `open_settings_window` | Posición fija en la esquina y capa | Agregar posición guardada, traer al frente, alto |
| `src-tauri/src/lib.rs` | `setup`, `on_window_event` | Bloquea el cierre; reaplica la capa al perder el foco; re-esquina en `ScaleFactorChanged` | Bandeja, instancia única, `Moved` |
| `src-tauri/Cargo.toml` | `tauri` sin features | — | Feature `tray-icon`; plugin single-instance |
| `src-tauri/src/settings.rs` | `Settings` | Sin posición ni modo compacto | Agregar campos |
| `src-tauri/src/tracker/view.rs` | `PrCard`, `card`, `cards` | Tarjeta sin estado por rol; `cards` no conoce al usuario | Estado y resumen |
| `src-tauri/src/tracker/model.rs` | `ParticipantInfo { uuid, reviewer, approved, changes_requested }` | Alcanza para calcular "aprobé yo" | Sin cambios |
| `src-tauri/src/poller.rs` | `snapshot` (491) | Arma el `Snapshot` | Pasar el uuid de la cuenta; resumen |
| `src-tauri/src/dto.rs` | `Snapshot`, `SettingsView` | — | Resumen y `compact` |
| `src-tauri/src/commands.rs` | comandos | — | `set_compact`, `report_content_height` |
| `src-tauri/capabilities/widget.json` | permisos | Sin `start-dragging` | Agregar |
| `src-tauri/icons/` | `32x32.png`, `128x128.png` | Ícono de la app | Logo del widget e ícono de la bandeja |
| `src/windows/widget/WidgetApp.tsx` | header, `SnapshotPanel`, sección de capa | Vista provisoria | Reemplazar |
| `src/windows/widget/SnapshotPanel.tsx` | lista simple | Provisoria | Reemplazar por tarjetas |
| `src/styles/global.css` | variables, paneles | — | Estilos de tarjetas, chips y modo compacto |
| `docs/arquitectura.md` | "Ventanas" | Ya prevé la bandeja (Actualizar / Configuración / Salir), `skipTaskbar: true` y el alto según el contenido | Actualizar |
| `docs/pruebas-manuales.md` | W1–W13 | W1 y W12 suponen el botón en la barra de tareas | Actualizar y sumar pruebas |

## Estado actual detallado

- **Capa:** `apply_layer` alterna `always_on_bottom` / `always_on_top`. En modo Fondo, `set_always_on_bottom(true)` mantiene la ventana debajo aunque se enfoque, así que un clic en la barra de tareas no la sube. Eso es el problema 5.
- **Cierre:** `CloseRequested` hace `prevent_close` (`lib.rs`). No hay bandeja, así que **hoy no hay forma de salir** salvo el Administrador de tareas.
- **Posición:** siempre la esquina superior derecha; `ScaleFactorChanged` re-esquina. No hay región para arrastrar ni permiso `core:window:allow-start-dragging`.
- **Alto:** fijo en 480 px. La parte transparente de la ventana también recibe los clics, así que tapa el escritorio aunque se vea vacía. Con el modo compacto empeora.
- **Tarjetas:** `PrCard` tiene `roles`, `approvals { approved, reviewers }`, `changesRequestedBy`, `draft` y `state`, pero no el estado del usuario: `view::cards(state)` no recibe el uuid de la cuenta. `ParticipantInfo` sí guarda `uuid`, `approved` y `changes_requested`, así que se puede calcular.

## Gaps identificados

| # | Gap | Archivo(s) | Severidad | Notas |
| --- | --- | --- | --- | --- |
| S1 | No hay ícono en la bandeja ni forma de salir | `lib.rs`, `tray.rs` (nuevo), `Cargo.toml` (`tray-icon`) | **High** | Clic izquierdo → trae el widget al frente. Menú: Mostrar widget · Actualizar ahora · Configuración · Volver a la esquina · Salir. Sin esto, con el widget sin botón en la barra de tareas la app no se podría cerrar. |
| S2 | La app aparece en la barra de tareas | `tauri.conf.json`, `lib.rs` | Medium | `skipTaskbar: true`. En macOS: `ActivationPolicy::Accessory` (sin Dock; beta, sin verificar en hardware). |
| S3 | En modo Fondo no se puede traer al frente | `window.rs` | **High** | `bring_to_front`: desactiva `always_on_bottom`, muestra y enfoca. Al perder el foco, el manejador existente reaplica la capa guardada. |
| S4 | Dos instancias = dos widgets, dos bandejas y dos pollers escribiendo los mismos archivos | `lib.rs`, `Cargo.toml` | **High** | `tauri-plugin-single-instance`: la segunda instancia sale y la primera trae el widget al frente. Más necesario ahora: sin botón en la barra de tareas, es fácil volver a abrir la app sin saber que ya corre. |
| S5 | No se puede mover con el mouse | `WidgetApp.tsx`, `capabilities/widget.json` | **High** | `data-tauri-drag-region` en el header (los botones siguen siendo clicables) + `core:window:allow-start-dragging`. |
| S6 | La posición no se recuerda | `settings.rs`, `window.rs`, `lib.rs` | Medium | `Settings.widget_position: Option<{ x, y }>` en píxeles físicos. Se guarda con debounce (500 ms) en `Moved`, ignorando los movimientos que hace la app misma. Al iniciar y en `ScaleFactorChanged`: si la ventana cae entera dentro del área de trabajo de algún monitor, se usa; si no, la esquina. Función pura con tests. |
| S7 | "Volver a la esquina" | `tray.rs`, `window.rs` | Low | Borra la posición guardada y re-esquina. |
| S8 | Alto fijo: la parte transparente tapa el escritorio | `commands.rs` (`report_content_height`), `window.rs`, frontend | Medium | El frontend mide el contenido (`ResizeObserver`) y Rust ajusta el alto, recortado al área de trabajo; si no entra, scroll interno. Ya estaba en el contrato del Hito 6. |
| S9 | La tarjeta no tiene estado por rol | `tracker/view.rs`, `poller.rs` | **High** | `PrCard.status` (ver la tabla de "Decisiones de diseño"). `view::cards(state, me)`. |
| S10 | No hay resumen para el modo compacto | `tracker/view.rs`, `dto.rs` | Medium | `Snapshot.summary { total, approved, awaitingApproval, toReview, changesRequested }`, calculado en Rust con la misma lógica que S9. |
| S11 | No hay modo compacto | `settings.rs` (`compact`), `commands.rs` (`set_compact`), frontend | Medium | Botón en el header. Compacto: logo + total + contadores de color con número (sin los que están en 0). Se recuerda entre reinicios. |
| S12 | La sección de capa ocupa lugar siempre | `WidgetApp.tsx` → `LayerControl.tsx` | Medium | Colapsada por defecto: dos botones de ícono (Fondo / Encima, `aria-pressed`) + un botón para expandir, que muestra el detalle actual (radios con texto). El estado colapsado no se guarda. |
| S13 | Lista provisoria en lugar de tarjetas | `WidgetApp.tsx`, `PrCardView.tsx` (nuevo), `SnapshotPanel.tsx` (se reemplaza) | Medium | Header: logo, total, Actualizar, Configuración, compactar. Tarjeta: chip de estado con color y texto, título (abre el PR), repo, autor, aprobaciones x/y, build; colapsar (`set_collapsed`) y Quitar con modal. Línea de estado de sincronización y estado vacío. |
| S14 | No hay logo en el frontend | `src/assets/logo.png` | Low | Copia de `icons/128x128.png`. La CSP permite `img-src 'self'`. |
| S15 | Color como única señal | CSS, componentes | Low | Cada estado lleva texto o ícono además del color (accesibilidad y daltonismo), y contraste suficiente en modo claro y oscuro. |
| S16 | Documentación y pruebas manuales | `arquitectura.md`, `pruebas-manuales.md`, `README.md` | Low | W1/W12 cambian (sin barra de tareas); nuevas W14–W21: arrastrar, recordar posición, bandeja, Salir, instancia única, traer al frente en Fondo, compacto, alto. |
| S17 | Tests | `view.rs`, `window.rs`, frontend | Low | Estados por rol (tabla completa), resumen, validación de posición, compacto, capa colapsada, tarjetas. |

## Patrones de referencia

- **Lógica pura en Rust con tests de tabla:** `window::top_right_position`, `notify::plan`, `tracker::reconcile`.
- **Preferencias persistidas:** `Settings` + `#[serde(default)]` (como `notifications`) + `SettingsPatch` o un comando propio (como `set_layer_mode`).
- **Eventos de ventana en `lib.rs::on_window_event`**, filtrados por label.
- **Estado de la app con `app.manage`** y locks cortos (`PollerState`, `NotifyState`).
- **Frontend:** `ConfirmDialog` (modal accesible), `useSnapshot`, `errorMessage`, tests con `mockIPC` + `shouldMockEvents` y `cleanup` antes de `clearMocks`.

## Decisiones de diseño

1. **Estado de la tarjeta** (`CardStatus`). Si sos autor y revisor, cuenta como autor:

   | Rol | Condición | Estado | Color | Cuenta en |
   | --- | --- | --- | --- | --- |
   | — | Rechazado / reemplazado | `Closed` | gris | total |
   | Autor | Borrador | `Draft` | gris | total |
   | Autor | Alguien pide cambios | `ChangesRequested` | 🔴 | rojo |
   | Autor | **Todos** los revisores asignados aprobaron (y hay al menos uno) | `Approved` | 🟢 | verde |
   | Autor | Si no | `AwaitingApproval` | 🟡 | amarillo |
   | Revisor | Aprobé | `ApprovedByMe` | 🟢 (chip) | solo total |
   | Revisor | Pedí cambios | `ChangesRequestedByMe` | gris | solo total |
   | Revisor | Si no | `NeedsMyReview` | 🟠 | naranja |

   "Aprobado = todos los revisores asignados" es la lectura más estricta de "listo para mergear". **Si el equipo trabaja con "1 aprobación alcanza", es un cambio de una línea**; se deja anotado para confirmarlo en la prueba manual.
2. **El resumen se calcula en Rust**, junto con el estado: una sola fuente de verdad, con tests de tabla.
3. **Arrastre con `data-tauri-drag-region`** en el header, en lugar de `startDragging()` a mano: es el mecanismo de Tauri, respeta los botones hijos y necesita un solo permiso.
4. **Posición en píxeles físicos + validación contra los monitores**, en lugar de guardar el monitor por nombre: los nombres cambian entre drivers, y validar que la ventana entre en algún área de trabajo cubre los casos de monitor desconectado o resolución cambiada.
5. **Traer al frente sin cambiar la capa guardada:** se levanta mientras tiene el foco y, al perderlo, vuelve a su capa (mismo manejador que ya existe).
6. **Ancho fijo de 360 px también en modo compacto**, con el alto según el contenido: cambiar el ancho movería el borde derecho anclado a la esquina.
7. **Fuera de alcance:** inicio con el sistema (resto del Hito 5) y la ventana de configuración definitiva (Hito 7).

## Dependencias y riesgos

- **Windows:** `skipTaskbar` con una ventana `alwaysOnBottom` y transparente. Hay que verificar a mano que el ícono de la bandeja aparezca, que el clic la traiga al frente y que, al perder el foco, vuelva al fondo.
- **`data-tauri-drag-region` en una ventana `alwaysOnBottom`:** el arrastre funciona en ventanas sin foco previo (verificar en W14).
- **macOS:** `ActivationPolicy::Accessory` y la bandeja en la barra de menús, sin verificar (beta, como hasta ahora).
- **Archivos de configuración existentes:** los campos nuevos llevan `#[serde(default)]`, así que no hay migración.
- **Bindings:** cambian `PrCard`, `Snapshot` y `SettingsView`, y se agregan `CardStatus`, `SnapshotSummary` y `WidgetPosition`.
- **Tests del frontend:** `SnapshotPanel` y sus tests se reemplazan; los de `WidgetApp` se reescriben.
