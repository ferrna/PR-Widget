# Bug hunt: sonido en las notificaciones

> Implementación: commit 65ffcba (proxy aplicado con `git apply --3way` sobre `main`; conflictos en `Cargo.toml`, que ya tenía el bloque de `windows-sys` de `desktop.rs`, y en `SettingsApp.test.tsx`, que ya tenía el test de los permisos del token: se conservaron ambos lados).
> Verificación: `cargo fmt --check`, `cargo clippy --all-targets -D warnings`, `cargo test` (193 ok), bindings al día, `pnpm check` (49 tests ok).

## Archivos revisados (12)

`src-tauri/Cargo.toml`, `src-tauri/src/sound.rs`, `src-tauri/src/notify.rs`, `src-tauri/src/settings.rs`, `src-tauri/src/poller.rs`, `src-tauri/src/lib.rs`, `src/ipc/bindings/NotificationPrefs.ts`, `src/windows/settings/SettingsApp.tsx`, `src/windows/settings/SettingsApp.test.tsx`, `src/test/fixtures.ts`, `docs/arquitectura.md`, `docs/pruebas-manuales.md`. (`Cargo.lock` no cambió: la referencia a `windows-sys` ya la había sumado `desktop.rs`.)

## Hallazgos

**[MEDIUM]** `src-tauri/src/sound.rs` (`play`) — Suena aunque Windows no muestre el aviso por configuración de la app.
- Qué pasa: si el usuario apagó las notificaciones de la app (Configuración de Windows → Notificaciones), `show()` devuelve `Ok` igual y `MessageBeep` suena sin aviso visible.
- Por qué es problema: un sonido "de error" sin nada en pantalla confunde.
- Fix propuesto: consultar `ToastNotifier::Setting()` con el mismo AppUserModelID que usa el plugin (distinto en `tauri dev` y en la app instalada) y no sonar si no es `Enabled`.
- **No se corrige ahora:** son más de 20 líneas, suma el crate `windows` con WinRT y replica una regla interna del plugin (el AUMID) que puede cambiar entre versiones. Se cubre con la preferencia: quien apague los avisos en Windows puede apagar también "Reproducir sonido". Queda como prueba manual N11/N12.

**[LOW]** `src/windows/settings/SettingsApp.tsx` (texto de ayuda) — Decía que suena "Detención crítica" de Windows sin distinguir el sistema; en macOS suena "Basso". **Corregido**: "en Windows, el de 'Detención crítica'".

**[INFO]** `src-tauri/src/notify.rs` (`deliver`) — En macOS, si falla el primer aviso, el sonido va en el siguiente (`shown == 0`). Es el comportamiento buscado: un sonido por ciclo si se mostró algo.

## Categorías sin hallazgos

- **Lógica:** `should_play` exige preferencia encendida y al menos un aviso mostrado; con el general apagado `plan` no devuelve avisos, así que no suena.
- **Edge cases:** archivo de configuración anterior sin `sound` → `true` por `#[serde(default)]` (test). `SHQueryUserNotificationState` con error → suena (test).
- **Seguridad:** sin datos del PR en los logs (solo un texto fijo). Los dos bloques `unsafe` tienen su `SAFETY` y no reciben datos externos.
- **Race conditions:** `MessageBeep` es asíncrono y no comparte estado; el poller entrega un ciclo por vez.
- **Queries:** no aplica.
- **UI:** el interruptor sigue el patrón de los tipos (deshabilitado mientras guarda y con el general apagado), con etiqueta accesible (test).
- **Integración:** `NotificationPrefs.sound` regenerado en los bindings; el fixture y los parches esperados de los tests lo incluyen.

## Resumen

| Severidad | Encontrados | Corregidos | Documentados |
|---|---|---|---|
| Critical | 0 | 0 | 0 |
| High | 0 | 0 | 0 |
| Medium | 1 | 0 | 1 |
| Low | 1 | 1 | 0 |
| Info | 1 | 0 | 0 |
