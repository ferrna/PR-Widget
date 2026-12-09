# Revisión: sonido en las notificaciones

## Contexto

Pedido del usuario (2026-12-09): que las notificaciones suenen, con el mismo sonido que usa su directiva `!notificar` (`[System.Media.SystemSounds]::Hand.Play()`, el sonido "Detención crítica" de Windows), y que el sonido se pueda silenciar desde Configuración.

## Archivos analizados

| Archivo | Líneas clave | Qué hace | Estado |
| --- | --- | --- | --- |
| `src-tauri/src/notify.rs` | `deliver` (284-301) | Muestra cada aviso con `builder().id().title().body().show()`, sin `.sound()` | Agregar el sonido |
| `src-tauri/src/settings.rs` | `NotificationPrefs` | `enabled`, `review_requested`, `changes_requested`, `closed`; `#[serde(default)]` | Agregar `sound` |
| `src-tauri/src/poller.rs` | 427-431 | `notify::deliver(app, notify::plan(...))` con las preferencias leídas al final del ciclo | Pasar las preferencias |
| `src-tauri/src/dto.rs` | `SettingsView.notifications`, `SettingsPatch.notifications` | El parche reemplaza las preferencias enteras | Sin cambios (el tipo crece solo) |
| `src-tauri/Cargo.toml` | dependencias, `[lints.clippy]` | Sin `windows-sys` directo; sin `forbid(unsafe_code)` | Agregar `windows-sys` solo para Windows |
| `src/windows/settings/SettingsApp.tsx` | `NotificationsSection` (416-475) | Interruptor general + uno por tipo, deshabilitados mientras guarda | Agregar el interruptor de sonido |
| `src/windows/settings/SettingsApp.test.tsx` | 144 | Test de las preferencias | Ampliar |
| `src/test/fixtures.ts` | `settingsView` | `notifications` sin `sound` | Actualizar |
| `docs/arquitectura.md` | "Notificaciones (R12, Hito 4b)" | — | Documentar |
| `docs/pruebas-manuales.md` | N1–N9 | — | Agregar N10–N12 |
| `tauri-plugin-notification` 2.8.1 `src/desktop.rs` | 486-505 | `sound` → `notify_rust::Notification::sound_name` | Leído |
| `notify-rust` 4.19 `src/windows.rs` | `build_toast` (50-85) | Sin `sound_name` → `Toast::sound(None)` | Leído |
| `tauri-winrt-notification` 0.8.1 `src/lib.rs` | 461, 646-680 | `sound(None)` → `<audio silent="true"/>`; los sonidos válidos son `ms-winsoundevent:Notification.*` (Default, IM, Mail, Reminder, SMS, Looping.*) | Leído |
| `notify-rust` 4.19 `src/macos/*.rs` | `maybe_sound(sound_name)` | En macOS, `sound_name` es el nombre de un sonido del sistema | Leído |
| `windows-sys` 0.61.2 | `MessageBeep` (`Win32_System_Diagnostics_Debug`), `MB_ICONHAND` (`Win32_UI_WindowsAndMessaging`), `SHQueryUserNotificationState` / `QUNS_*` (`Win32_UI_Shell`) | Ya está en `Cargo.lock` (dependencia de Tauri) | Leído |

## Estado actual detallado

- **Hoy los avisos no suenan en Windows.** `deliver` no llama a `.sound()`, así que notify-rust arma el toast con `sound(None)`, y tauri-winrt-notification lo traduce a `<audio silent="true"/>`. En macOS tampoco suenan, porque sin `sound_name` la notificación sale muda.
- **El sonido pedido no es un sonido de toast.** `SystemSounds.Hand.Play()` llama a `MessageBeep(MB_ICONHAND)`, el evento "Detención crítica" del esquema de sonidos de Windows. Los toasts solo aceptan `ms-winsoundevent:Notification.*`, así que ese sonido no se puede pedir a través del plugin.
- **Varios avisos por ciclo.** `deliver` muestra hasta 3 avisos en un ciclo (más de 3 se agrupan en uno). Si cada uno sonara, sonarían hasta 3 veces seguidas.

## Gaps identificados

| # | Gap | Archivo(s) | Severidad | Notas |
| --- | --- | --- | --- | --- |
| A1 | No hay preferencia de sonido | `settings.rs` | **High** | `NotificationPrefs.sound: bool`, encendido por defecto. Con `#[serde(default)]`, un archivo anterior carga `true` sin migración. |
| A2 | Los avisos no suenan | `notify.rs`, `sound.rs` (nuevo) | **High** | Es el pedido. |
| A3 | Un sonido por ciclo, no por aviso | `notify.rs` | Medium | Suena una vez si se mostró al menos un aviso. |
| A4 | Sonido "Detención crítica" en Windows | `sound.rs`, `Cargo.toml` | **High** | `MessageBeep(MB_ICONHAND)`, igual que `!notificar`. El toast sigue mudo, para que no suene dos veces. |
| A5 | No sonar con "No molestar" | `sound.rs` | Medium | `MessageBeep` no respeta el modo de concentración, a diferencia del toast. Se consulta `SHQueryUserNotificationState` y solo suena con `QUNS_ACCEPTS_NOTIFICATIONS`; si la consulta falla, suena. Qué estado informa Windows 11 con "No molestar" se verifica a mano (N11). |
| A6 | macOS | `notify.rs` | Low | Se pide el sonido del sistema "Basso" en el primer aviso del ciclo. Es el equivalente más cercano a "Detención crítica", y macOS lo silencia solo con Concentración. Sin verificar en hardware (beta). |
| A7 | `deliver` no conoce las preferencias | `notify.rs`, `poller.rs` | Low | Pasarle `sound: bool`. |
| A8 | Interruptor en Configuración | `SettingsApp.tsx` | Medium | "Reproducir sonido", deshabilitado con el general apagado y mientras guarda. |
| A9 | Bindings, fixtures y tests | `bindings/NotificationPrefs.ts`, `fixtures.ts`, `SettingsApp.test.tsx`, tests de Rust | Low | Test de la decisión "suena o no" (función pura) y del valor por defecto. |
| A10 | Documentación | `arquitectura.md`, `pruebas-manuales.md` | Low | N10 (suena), N11 (No molestar), N12 (silenciar). |

## Patrones de referencia

- **Preferencias:** `NotificationPrefs` con `#[serde(default)]` y un test de archivo viejo (`un_archivo_sin_preferencias_de_notificaciones_las_enciende_todas`).
- **Lógica pura + efecto separado:** `notify::plan` (puro, con tests) y `notify::deliver` (efecto). La decisión del sonido sigue el mismo patrón: `should_play(sound, shown) -> bool`.
- **Errores que no cortan el ciclo:** `deliver` registra el error y sigue. El sonido hace lo mismo: un fallo no afecta los avisos.
- **UI:** los checkboxes de `NotificationsSection` deshabilitados con `saving || !prefs.enabled`.

## Decisiones de diseño

1. **`MessageBeep(MB_ICONHAND)` en Windows**, en lugar del sonido del toast. Es exactamente el sonido de `!notificar` y sigue el esquema de sonidos y el volumen que elija el usuario. La alternativa, `Sound::Default` del toast, suena a la notificación genérica de Windows: es otro sonido y no es lo pedido.
2. **Toast mudo + un solo sonido por ciclo:** evita sonidos dobles y ráfagas.
3. **Respetar "No molestar"** con `SHQueryUserNotificationState`: si Windows no acepta notificaciones (presentación, pantalla completa, horas silenciosas), no suena. Si la API no responde, suena: es preferible un sonido de más a perder el aviso.
4. **`unsafe` mínimo:** dos llamadas FFI aisladas en `sound.rs` con `#[cfg(windows)]` y comentarios `SAFETY`. El crate no prohíbe `unsafe`.
5. **`windows-sys` 0.61**, que ya está en `Cargo.lock` como dependencia de Tauri: no agrega una versión nueva. Solo como `[target.'cfg(windows)'.dependencies]`.
6. **Sonido encendido por defecto**, porque es lo que pide el usuario. Quien lo prefiera mudo lo apaga en Configuración.

## Dependencias y riesgos

- **Esquema de sonidos de Windows:** si el usuario tiene "Detención crítica" en "(Ninguno)", no suena nada. Se documenta en N10.
- **Qué estado informa Windows 11 con "No molestar":** sin documentar por Microsoft; se verifica en N11. Si informa `QUNS_ACCEPTS_NOTIFICATIONS`, el sonido suena aunque el toast quede oculto.
- **Bindings:** cambia `NotificationPrefs.ts`. El frontend arma el objeto completo, así que TypeScript obliga a incluir `sound`.
- **macOS:** sin verificar (beta).
