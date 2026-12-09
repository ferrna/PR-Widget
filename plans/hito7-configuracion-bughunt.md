# Bug hunt: Hito 7, UI de configuración

> Implementación: commit e07b78f (el proxy aplicado sin conflictos sobre `main`).
> Verificación: `cargo fmt --check`, `cargo clippy --all-targets -D warnings`, `cargo test` (205 ok), bindings al día, `pnpm check` (70 tests ok). Sin `pnpm tauri build`, a pedido del usuario.

## Archivos revisados (41)

Rust: `Cargo.toml`, `Cargo.lock` (paquetes nuevos del plugin de autostart), `build.rs`, `capabilities/settings.json`, `quota.rs`, `error.rs`, `settings.rs`, `tracker/store.rs`, `bitbucket/endpoints.rs`, `poller.rs`, `dto.rs`, `commands.rs`, `lib.rs`. Bindings: `AccountInfo`, `SettingsView`, `QuotaEstimate`, `QuotaLevel`, `SavedCredentials`. Frontend: `ipc/commands.ts`, `test/fixtures.ts`, `tokenExpiry.ts`, `WidgetApp.tsx`, `settings/{types.ts, SettingsApp, CredentialsSection, QuotaSummary, RepoSelector, GeneralSection, NotificationsSection}.tsx`, `global.css`, y los tests (`tokenExpiry`, `WidgetApp`, `AppForWindow`, `SettingsApp`, `CredentialsSection`, `RepoSelector`, `GeneralSection`, `NotificationsSection`). Docs: `arquitectura.md`, `pruebas-manuales.md`, `README.md`.

## Hallazgos

**[LOW]** `src-tauri/src/poller.rs` (`invalidate_client`) — Al cambiar de cuenta, la cuota seguía calculada con los workspaces de la cuenta anterior hasta el próximo ciclo.
- Fix (**corregido**): `invalidate_client` borra el número de workspaces; la cuota vuelve a "aprox." y el ciclo que corre enseguida la actualiza (`record_workspaces` emite al pasar de `None` a un valor). Test ampliado.

**[LOW]** `src-tauri/src/error.rs` (`Autostart`) — El mensaje decía "no se pudo cambiar" también cuando fallaba la lectura (`get_autostart`). **Corregido**: "no se pudo consultar o cambiar el inicio con el sistema".

**[LOW]** `docs/arquitectura.md` (persistencia) y `settings.rs` (`Settings.autostart`) — Decían que el autostart se guarda en `settings.json`; ahora lo informa el sistema. **Corregido** en los dos; el campo queda sin uso para no cambiar el esquema del archivo.

**[INFO]** `src-tauri/src/commands.rs` (`set_token_expiry`) — Comprueba que haya cuenta y después guarda: si en el medio se borra el token, queda una fecha sin cuenta. Inofensivo: no se muestra sin cuenta y `save_credentials` la reemplaza. Se deja.

**[INFO]** Autostart en `tauri dev` registra el ejecutable de desarrollo (`target/debug`). Documentado en `arquitectura.md` y en C8 (se prueba con la app compilada).

## Comprobaciones sin hallazgos

- **Lógica:** `quota::estimate` con bordes 600/601/1000/1001 y sin división por cero (tests). `expiryNotice` con 15/14/1/0/-3 días (tests). "Cargar más" no repite uuids y usa la última búsqueda que respondió, no el texto del campo.
- **Edge cases:** sin workspaces, el botón Buscar queda deshabilitado; si falla `list_workspaces` o una búsqueda, se ve el error y nada queda a medias. Sin fecha de vencimiento, ningún aviso. Con el estado del autostart sin leer o con error, el interruptor queda deshabilitado.
- **Seguridad:** los comandos nuevos solo están en `capabilities/settings.json` (no en `widget.json`); los plugins de notificación y autostart no dan permisos al frontend. Los scopes de escritura se muestran como texto (React escapa) y no se guardan. El token sigue sin volver al frontend (`SavedCredentials` solo trae la cuenta y los scopes). Logs sin datos nuevos.
- **Race conditions:** el selector descarta respuestas de búsquedas viejas (`request`) y también al desmontarse; `record_workspaces` toma el `Mutex` una vez. Activar el autostart desde la app también reactiva la entrada del Administrador de tareas (`auto-launch` escribe `StartupApproved`), así que el estado devuelto coincide con el pedido.
- **Queries:** una consulta por página del buscador (25) y una al elegir workspace; ninguna en cada render.
- **UI:** colores siempre con texto (cuota, vencimiento, aviso del widget); etiquetas y `aria-describedby` en los campos; "Dejar de seguir" con nombre accesible por repo; textos en español neutro.
- **Integración:** bindings regenerados; fixtures y tests usan los tipos nuevos; `AppForWindow` monta la ventana real.

## Resumen

| Severidad | Encontrados | Corregidos | Documentados |
|---|---|---|---|
| Critical | 0 | 0 | 0 |
| High | 0 | 0 | 0 |
| Medium | 0 | 0 | 0 |
| Low | 3 | 3 | 0 |
| Info | 2 | 0 | 2 |
