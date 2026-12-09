# Bug hunt: estructura y arquitectura (Hito 0 + Hito 1)

Archivos revisados: los 43 de `archivos_modificados` en `plans/.quality-gate.json`. Categorías: lógica, edge cases, seguridad, race conditions, queries (no aplica: todavía no hay llamadas a la API), UI e integración.

| # | Severidad | Archivo:línea | Problema | Decisión |
|---|---|---|---|---|
| B1 | **Medium** | `src-tauri/src/lib.rs:34`, `src-tauri/src/window.rs:83` | En `ScaleFactorChanged` se reposiciona con `outer_size()`, que todavía puede devolver el tamaño anterior al cambio de escala (el evento llega antes del redimensionado). Al pasar de 100 % a 150 %, la ventana crece de 360 a 540 px y quedaría 180 px fuera del borde derecho. | **Corregido**: se usa el `new_inner_size` del evento. Como la ventana no tiene decoraciones, el tamaño exterior es igual al interior. |
| B2 | **Medium** | `src-tauri/tauri.conf.json` (`height: 480`) | El alto es fijo y la zona transparente debajo de los paneles igual recibe los clics. En modo "Siempre encima" bloquea los clics a las apps de abajo; en modo "Fondo", a los íconos del escritorio. | **Documentado, no corregido**: la solución (ajustar el alto al contenido con `ResizeObserver` + un comando `report_content_height`) supera las 20 líneas y ya está planificada para el Hito 5. |
| B3 | Low | `src-tauri/src/lib.rs:17` | Si falla el posicionamiento al iniciar, `setup` devuelve error y la app se cierra sin mostrar la ventana. | **Corregido**: el error se registra y la ventana se muestra igual. |
| B4 | Low | `src/windows/widget/WidgetApp.tsx:107` | La región `aria-live` se monta junto con su primer texto, y algunos lectores de pantalla no anuncian regiones vivas recién insertadas. | **Corregido**: el `<p aria-live>` se renderiza siempre y solo cambia su texto. |
| B5 | Low | `src/components/ConfirmDialog.tsx` (`onCancel` + `onClose`) | Si Chromium cierra el diálogo con un Esc no cancelable, `onCancel` se llama dos veces. | No se corrige: es idempotente (pone `open` en `false`) y está documentado en el código. |
| B6 | Low | `src/windows/widget/WidgetApp.tsx` (`changeLayer`) | La guarda `pending` usa el valor del render; dos clics en el mismo tick podrían invocar dos veces. | No se corrige: los comandos síncronos se ejecutan en orden en el hilo principal y las respuestas llegan en el mismo orden, así que el estado final es consistente. El `fieldset` se deshabilita en el siguiente render. |
| B7 | Info | `src-tauri/src/lib.rs:30` | `Focused(false)` reaplica también el modo "Siempre encima". | Inocuo: reafirma el `topmost`. |
| B8 | Info | `scripts/spike/bb-get.ps1` | Depende de que .NET quite la cabecera `Authorization` en redirecciones. | Script solo de desarrollo; la app real valida hosts en Rust (Hito 2). |
| B9 | Info | `src-tauri/tauri.conf.json` (`devCsp`) | `'unsafe-inline'` en desarrollo. | Intencional (preámbulo de React Refresh y estilos de Vite). La CSP de producción no lo permite. |

Sin hallazgos de seguridad críticos:
- La capability del widget solo concede `allow-get-layer-mode` y `allow-set-layer-mode`.
- `withGlobalTauri` está en `false`, sin opener ni `core:default`.
- Los errores serializados no incluyen secretos.
- No hay datos privados en el repo (barrido con la lista local).
