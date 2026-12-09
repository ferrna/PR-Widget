# Revisión: notificaciones del sistema (Hito 4b)

## Contexto

Las notificaciones estaban planeadas para la v2 (R12), con los eventos del tracker como punto de extensión. Se adelantan ahora, después del Hito 4 (poller + IPC), como **Hito 4b**. Así no hay que renumerar los hitos 5–9, que ya se citan en el código y en los docs.

Decisiones del usuario (2026-12-09):

| Tema | Decisión |
| --- | --- |
| Qué notifica | (1) **Te piden revisar**: PR nuevo donde soy revisor, o uno quitado que reaparece. (2) **Piden cambios en tu PR**: soy autor. (3) **Tu PR se mergeó o se rechazó**: soy autor. |
| Qué no notifica | Aprobaciones, builds, cambios genéricos (`Updated`), `Removed`. |
| Control | Un interruptor general y uno por tipo en Configuración, todos encendidos por defecto. |
| Ráfagas | Hasta 3 avisos en un ciclo: uno por evento. Más de 3: un solo resumen. |
| Primer ciclo | Nunca notifica (evita la ráfaga con todo lo existente al abrir la app). |

## Archivos analizados

| Archivo | Líneas clave | Qué hace | Estado |
| --- | --- | --- | --- |
| `src-tauri/src/tracker/model.rs` | 179-233 `TrackerEvent`; 237-253 `TrackerState.synced_once` | Eventos de dominio sin rol del usuario | Hay que ampliar |
| `src-tauri/src/tracker/reconcile.rs` | 212-275 `reconcile`; 278-340 `upsert_open`; 343-390 `apply_closed` | Genera los eventos | Hay que pasar roles y filtrar |
| `src-tauri/src/tracker/store.rs` | `reconcile_if` | Devuelve los eventos del ciclo | Sin cambios de API |
| `src-tauri/src/poller.rs` | 234-333 `run_cycle`; 366-423 `sync_once` | Descarta los eventos (solo los cuenta) | Hay que despachar las notificaciones |
| `src-tauri/src/settings.rs` | `Settings` (`#[serde(default)]`), `validate` | Configuración persistida | Agregar preferencias |
| `src-tauri/src/dto.rs` | `SettingsView`, `SettingsPatch` | IPC de configuración | Agregar preferencias |
| `src-tauri/src/lib.rs` | `setup`, plugins | Registra el plugin opener | Agregar el plugin de notificaciones |
| `src-tauri/Cargo.toml`, `tauri.conf.json` | dependencias; `identifier` = `io.github.ferrna.prwidget` | — | Dependencia nueva |
| `src/windows/settings/SettingsApp.tsx` + test | secciones | Configuración provisoria | Sección "Notificaciones" |
| `docs/arquitectura.md` | 213 (R12 "v2"), D7, plan por hitos | — | Actualizar |
| `docs/pruebas-manuales.md`, `SECURITY.md` | — | — | Pruebas N1–N9; títulos en el centro de notificaciones |

## Estado actual detallado

- **Eventos sin rol.** `Added { key, title, repo_full_name }`, `ChangesRequested { key, title, by }`, `Reappeared { key, title, by }`, `Merged { key, title }` y `Declined { key, title }` no dicen si el usuario es autor o revisor:
  - `ChangesRequested` sale para cualquier tarjeta visible, también cuando soy revisor y otro revisor pidió cambios (`reconcile.rs` 322-339).
  - `Merged` saca el PR del estado (`next.prs.remove`), así que después de reconciliar ya no se pueden consultar sus roles.
- **El poller descarta los eventos:** `run_cycle` solo devuelve `events.len()` en `CycleReport`.
- **Primer ciclo:** `TrackerState.synced_once` existe, pero se persiste. Al abrir la app ya vale `true`, así que no alcanza para "el primer ciclo de esta ejecución".
- **No hay dependencia de notificaciones.** Según la documentación del plugin oficial `tauri-plugin-notification`:
  - en Windows funciona bien solo con la app **instalada**; en desarrollo aparece con el nombre y el ícono de PowerShell;
  - las versiones recientes reportan el clic en escritorio con `Notification::on_action`.
  - Hay que validarlo antes de implementar el clic (V1).

## Gaps identificados

| # | Gap | Archivo(s) | Severidad | Notas |
| --- | --- | --- | --- | --- |
| N1 | Los eventos no llevan el rol (autor/revisor) | `tracker/model.rs`, `reconcile.rs` | **High** | Sin rol, "piden cambios en **tu** PR" y "tu PR se mergeó" notificarían también PRs ajenos. Se agrega `role: NotifyRole` (`Author`, `Reviewer`, `Both`) a `Added`, `ChangesRequested`, `Reappeared`, `Merged` y `Declined`, calculado con `is_author`/`is_reviewer` **antes** de quitar el PR del estado. |
| N2 | Ráfagas por PRs que ya existían y aparecen como `Added` sin ser nuevos | `poller.rs`, `notify.rs` | **High** | Pasa con: (a) el primer ciclo de la ejecución; (b) un repo recién seguido; (c) una fuente que falló desde el arranque y se recupera; (d) un cambio de cuenta. Regla única: `Added`/`ReadyForReview` notifican solo si el `updated_on` del PR es posterior al inicio del **ciclo exitoso anterior** de esta ejecución, menos un margen de 5 min por desfase de relojes. Sin ciclo anterior (primer ciclo, cuenta nueva), no se notifica nada. Asignar un revisor actualiza `updated_on`, así que una asignación nueva sí pasa. |
| N3 | No hay planificador de notificaciones | `notify.rs` (nuevo) | **High** | Función pura `plan(events, prefs, since) -> Vec<Notice>`: filtra por tipo, rol y preferencias, y agrupa si hay más de 3. Se prueba sin el sistema operativo. |
| N4 | No hay entrega | `notify.rs`, `lib.rs`, `Cargo.toml` | **High** | El plugin oficial se usa solo desde Rust (sin permisos para el frontend). Un error al notificar solo se registra con su código: nunca corta el ciclo. |
| N5 | Preferencias | `settings.rs`, `dto.rs` | Medium | `notifications: NotificationPrefs { enabled, review_requested, changes_requested, closed }`, todo en `true` por defecto. Con `#[serde(default)]` los `settings.json` existentes cargan sin cambiar `SETTINGS_VERSION`. `SettingsPatch.notifications?` reemplaza el objeto entero. |
| N6 | UI de preferencias | `SettingsApp.tsx` + test | Medium | Sección "Notificaciones": el interruptor general y tres por tipo (deshabilitados si el general está apagado). Mismo patrón de guardado que el intervalo, con `saving` (B2 del Hito 4). |
| N7 | Borradores | `reconcile.rs` | Medium | Un PR en borrador no pide revisión todavía: `Added` de un borrador no notifica. Se agrega `ReadyForReview { key, title, role }` cuando un PR seguido pasa de borrador a listo y soy revisor. |
| N8 | Clic en la notificación | `notify.rs` | Medium | Si V1 confirma `on_action` en Windows y macOS: abrir el PR con la URL guardada en Rust y validada con `validate_pr_url`; en un resumen, traer el widget al frente. Si no funciona: sin acción y se documenta. **No se agrega nada al aviso para "hacerlo clicable"** (nada de URLs en el texto). |
| N9 | Permiso en macOS | `notify.rs` | Medium | Se pide el permiso al primer aviso, no al arrancar. Si se deniega, se registra y no se reintenta en esa ejecución. Windows no pide permiso. |
| N10 | Textos | `notify.rs` | Low | En español neutro, sin datos de más: "Nuevo PR para revisar" + "acme/web: título"; "Piden cambios en tu PR" + "título (por Ana)"; "Tu PR se mergeó" / "Tu PR se rechazó" + título; resumen: "5 novedades en tus PRs". Títulos truncados a 120 caracteres. |
| N11 | Privacidad | `SECURITY.md`, `notify.rs` | Low | Los títulos quedan en el centro de notificaciones del sistema (los mismos datos que ya muestra el widget). Los logs no incluyen títulos, solo conteos. |
| N12 | Tests de eventos existentes | `reconcile.rs` (tests), `poller.rs` (tests) | Low | Los `assert_eq!` sobre eventos suman el campo `role`. |
| N13 | Documentación | `arquitectura.md`, `README.md`, `pruebas-manuales.md` | Low | R12 pasa a la v1; sección "Notificaciones"; Hito 4b en el plan; pruebas N1–N9 (incluido el clic, instalada y en desarrollo). |

## Patrones de referencia

- **Lógica pura + borde fino:** `tracker::reconcile` (función pura con un test por regla) y `poller::run_cycle` (orquestación probada con wiremock). `notify::plan` sigue el mismo patrón y `notify::deliver` es el borde con el sistema.
- **Preferencias:** `Settings` + `validate` + `SettingsPatch::apply` (`dto.rs` 133-157).
- **Abrir una URL guardada en Rust:** `commands::open_pr` + `validate_pr_url`.
- **Logs sin datos de la empresa:** `poller::log_source_error` (solo `err.code()`).
- **UI con guardado y bloqueo:** `ReposSection` (`saving`), `IntervalSection`.

## Decisiones de diseño

1. **Rol en el evento, no consulta posterior:** `Merged` quita el PR del estado, así que después no hay de dónde sacar el rol. Alternativa descartada: que el poller compare el estado anterior con el nuevo (duplica la lógica del tracker).
2. **Filtro por `updated_on` en lugar de "silenciar el primer ciclo":** una sola regla cubre el arranque, los repos recién seguidos, las fuentes que se recuperan y el cambio de cuenta. La referencia de tiempo vive en memoria del poller (por ejecución), no en `tracker.json`. Así, al abrir la app nunca hay ráfaga, como se pidió.
3. **`ChangesRequested` y `Reappeared` como autor** son "piden cambios en tu PR". **`Reappeared` como revisor** es "te piden revisar": vuelve a mí porque el autor actualizó o alguien pidió cambios. **`Merged`/`Declined` solo como autor.**
4. **Agrupado:** se cuentan los avisos ya filtrados. Con más de 3, uno solo con el total y el desglose ("2 para revisar, 1 con cambios pedidos, 2 cerrados").
5. **Plugin oficial antes que crates de terceros** (`user-notify`, `notify-rust`): mantiene la misma superficie que el resto de Tauri. Si V1 muestra que el clic no llega en Windows, se evalúa `user-notify` en ese momento, sin bloquear el hito: los avisos sin clic igual cumplen el objetivo.
6. **Sin notificaciones desde el frontend:** el plugin no se habilita en ninguna capability.

## Dependencias y riesgos

- **V1 (validar antes de implementar el clic):** versión estable 2.x del plugin, `on_action` en Windows (instalada y en `pnpm tauri dev`) y en macOS (con el compañero). Resultado en `plans/hito0-resultados.md`.
- **Windows en desarrollo:** los avisos salen con el nombre "Windows PowerShell". Es esperado y se documenta en las pruebas manuales.
- **Asistente de concentración / Concentración:** el sistema puede silenciar los avisos. La app no lo puede impedir.
- **Cambio de esquema de eventos:** los eventos no se persisten (solo `TrackerState`), así que no hay migración.
- **Cuota:** no agrega requests a la API.
- **Se afectan:** los tests de `reconcile.rs` (eventos con `role`), los de `poller.rs` y los de `SettingsApp`; los bindings (`SettingsView`, `SettingsPatch` y el nuevo `NotificationPrefs`).
