# Revisión: Hito 4, poller + IPC (comandos, eventos, ts-rs)

## Contexto

El plan define el Hito 4 como **`poller`, `commands`, eventos, `ts-rs`**, y su resultado verificable es que **un snapshot real llegue al frontend**.

Hasta ahora, cliente de Bitbucket, llavero, configuración y tracker solo los usan sus tests (`#[allow(dead_code)]` en `lib.rs`). Este hito los conecta:

1. **Poller:** un único loop que cada N minutos consulta Bitbucket, reconcilia el tracker, persiste y emite `snapshot://updated`. Maneja backoff, 401, offline y suspensión.
2. **Comandos IPC del contrato**, cada uno con su permiso en la capability de la ventana que lo usa.
3. **Tipos compartidos** generados desde Rust con `ts-rs`.
4. **Frontend mínimo para verificarlo:**
   - wrappers tipados, listener de eventos y `useSnapshot`;
   - una vista provisoria del snapshot en el widget;
   - una **ventana de configuración provisoria** para cargar el token y elegir repos.

   Sin esa ventana no hay forma de que llegue un snapshot real antes del Hito 7 (decisión P1).

**Fuera de alcance:**

- **Hito 5:**
  - `report_content_height` y alto dinámico;
  - tray con "Salir" y "Actualizar ahora";
  - single-instance (resuelve B5 del Hito 2);
  - autostart.
- **Hito 6:** las tarjetas definitivas.
- **Hito 7:** la UI definitiva de configuración, con estimación de cuota y vencimiento del token.
- **Hito 8:** CSP final y revisión de seguridad.

## Archivos analizados

| Archivo | Líneas clave | Qué hace | Estado |
|---|---|---|---|
| `docs/arquitectura.md` | 199-224 (flujo del poller, errores y backoff), 252-309 (comandos, eventos, `Snapshot`/`PrCard`), 311-319 (persistencia), 321-336 (seguridad), plan por hitos | Especificación | Referencia; hay que precisar backoff, suspensión, cobertura y la configuración provisoria |
| `src-tauri/src/lib.rs` | 9-16 (`allow(dead_code)`), 23-43 (`setup`), 68-71 (`generate_handler!`) | Builder | Faltan: estado del tracker y del poller, arranque del loop, comandos nuevos, plugin opener; hay que quitar los `allow` |
| `src-tauri/src/commands.rs` | 1-28 | `get_layer_mode`, `set_layer_mode` | Faltan 13 comandos del contrato (G5-G9) |
| `src-tauri/build.rs` | 4-6 | Manifiesto de permisos por comando (`app_manifest`) | Hay que agregar cada comando nuevo; si no, no se puede conceder (G10) |
| `src-tauri/capabilities/widget.json` | 1-7 | Permisos del widget | Faltan los comandos del widget y escuchar eventos (`core:event`) |
| `src-tauri/tauri.conf.json` | 12-57 (ventanas, capabilities, CSP) | Solo la ventana `widget` | La ventana `settings` se crea en tiempo de ejecución; hace falta registrar la capability `settings` |
| `src-tauri/Cargo.toml` | dependencias | `tokio` solo en dev | Faltan `tokio` (sync, time), `ts-rs`, `tauri-plugin-opener` y la feature `serde` de `secrecy` |
| `src-tauri/src/error.rs` | 10-98 | `AppError` + `code()` | Falta un código para "sin configurar" (G15) |
| `src-tauri/src/settings.rs` | 37-90 (`Account`, `WatchedRepo`, `Settings`), 160-205 (`SettingsState`) | Configuración | Falta leerla entera sin clonar a mano (`current()`). No tiene `TS`. |
| `src-tauri/src/credentials.rs` | 21-28 (trait), 32-47 (`parse_token`), 79-104 (`KeyringStore`) | Llavero | Listo; el poller lo usa a través del trait (testeable con `MemoryStore`) |
| `src-tauri/src/bitbucket/client.rs` | 57-61, 71-120 | Cliente con caché ETag | Listo. Hay que **reutilizar** la instancia entre ciclos para que sirva el caché (G3). |
| `src-tauri/src/bitbucket/endpoints.rs` | 63-195 | `verify_token`, `workspaces`, `search_repositories`, `my_pull_requests`, `review_requests`, `pull_request`, `pull_request_statuses` | Listo |
| `src-tauri/src/bitbucket/models.rs` | 46-86 (`Workspace`, `Repository`, `RepositoryPage`) | Solo `Deserialize`, snake_case | No se exponen directo al frontend; hacen falta DTOs en camelCase (G12) |
| `src-tauri/src/tracker/store.rs` | `load`, `snapshot`, `update`, `reconcile` | Persistencia del tracker | Listo; `reconcile` es la forma de usarlo (fix B1 del Hito 3) |
| `src-tauri/src/tracker/reconcile.rs` | `Observation`, `pending_lookups`, `needs_build_refresh`, `summarize_builds` | Dominio | Listo; el poller arma la `Observation` |
| `src-tauri/src/tracker/view.rs` | `PrCard`, `Approvals`, `cards` | DTO | Falta `TS`; `id: u64` ts-rs lo genera como `bigint` (G13) |
| `src-tauri/src/tracker/model.rs` | `CardState`, `BuildSummary`, `Role`, `TrackerEvent` | Tipos del dominio | Falta `TS` en los que cruzan al frontend |
| `src-tauri/src/window.rs` | 10-25 (`LayerMode`), 93-100 (`widget_window`) | Ventana | `LayerMode` necesita `TS`; falta crear y enfocar la ventana `settings` (G9) |
| `src/main.tsx` | 1-15 | Monta siempre `WidgetApp` | Falta enrutar por label de ventana (G11) |
| `src/ipc/commands.ts`, `commands.test.ts` | 1-31, 1-52 | Wrappers de la capa | Faltan los wrappers nuevos y sus tests |
| `src/ipc/types.ts` | 1-15 | `LayerMode` y `AppError` a mano | `LayerMode` pasa a venir de bindings; `AppError` queda manual (su `Serialize` es propio) |
| `src/windows/widget/WidgetApp.tsx`, `.test.tsx` | 11-15, 56-110 | Vista provisoria del Hito 1 | Hay que sumar el snapshot (estado de sync, lista, Actualizar, Configuración) sin romper lo existente |
| `src/test/setup.ts` | 1-31 | Polyfills de `dialog` y `crypto` | Sin cambios |
| `package.json` | scripts | `check` = typecheck + lint + formato + tests | Sin dependencias nuevas de JS: `@tauri-apps/api` ya trae `event`, `window` y `mocks` |
| `eslint.config.js`, `.prettierignore` | 9, 1-7 | Ignores | ESLint ya ignora `src/ipc/bindings`; Prettier no (G14) |
| `.github/workflows/ci.yml` | 37-64 | Rust: build → fmt → clippy → test | Falta verificar que los bindings commiteados estén al día (G14) |
| `plans/hito2-nucleo-rust-bughunt.md` | B3, B6 | Pendientes para el poller | B6 (acotar `Retry-After`) se resuelve acá; B3 (tolerar un PR malformado) se evalúa en G21 |
| `plans/hito3-tracker-bughunt.md` | B1, B5 | `TrackerStore::reconcile`; validar `participated_on` al comentar | B1 se aplica (G2); B5 se valida en la prueba manual de punta a punta (G24) |

## Estado actual detallado

- **`lib.rs`:** solo registra `SettingsState`. No hay runtime async propio: Tauri 2 trae tokio (`tauri::async_runtime`), pero `tokio::sync::Notify` y `tokio::time` no se re-exportan, así que hace falta `tokio` como dependencia normal (ya está en el lockfile, 1.54.1).
- **Comandos:** existen 2 de los 15 del contrato. Los nuevos que llamen a la red deben ser `async`. Tauri los corre en su runtime, fuera del hilo principal, y tienen que devolver `Result` cuando reciben `State`.
- **Permisos:** `build.rs` ya usa `AppManifest::commands`, así que cada comando necesita figurar ahí y en la capability de la ventana que lo invoca. Es el diseño del Hito 1: el widget no podrá llamar `save_credentials`.
- **`ts-rs`:** no está. ESLint ya ignora `src/ipc/bindings`, previsto desde el Hito 1.
- **Frontend:** una sola ventana y una vista provisoria. Escuchar eventos requiere el permiso `core:event:allow-listen` (y `allow-unlisten`) en la capability.

## Gaps identificados

| # | Gap | Archivo(s) | Severidad | Notas |
|---|---|---|---|---|
| G1 | No hay poller: el loop, el ciclo (workspaces → mis PRs → revisor → consultas → builds → reconciliar → emitir) y el estado de sync | `poller.rs` (nuevo), `lib.rs` | **Critical** | Sin esto no hay snapshot real, que es el objetivo del hito. |
| G2 | **Cobertura y errores dentro del ciclo.** Por fuente, hay que distinguir qué hacer según el error:<br>• **401**: corta el ciclo, estado `unauthorized` y no reconcilia.<br>• **429**: corta el ciclo, estado `rate_limited`, y no reconcilia con datos parciales.<br>• **Red o 5xx en una fuente**: esa fuente va a `failed_*` y se reconcilia lo demás.<br>• **Falla la lista de workspaces**: no se reconcilia (contrato del tracker).<br>Si no, se rompe G3 del Hito 3 (PRs que desaparecen por un error) o se gasta cuota. | `poller.rs` | **High** | La reconciliación va por `TrackerStore::reconcile` (fix B1 del Hito 3). |
| G3 | **Caché ETag inútil si se crea un cliente por ciclo**, porque el caché vive en la instancia. Pero si el token cambia, el cliente viejo no puede seguir en uso. | `poller.rs` | **High** | El cliente se guarda en el estado del poller (`Arc`) y se invalida en `save_credentials` y `clear_credentials`. Si se reutilizara uno con el token anterior, se mezclarían cuentas. |
| G4 | **Backoff, suspensión y despertar manual:**<br>• **429**: 2×, máximo 30 min, respetando `Retry-After` acotado (B6 del Hito 2).<br>• **Red o 5xx**: backoff desde 30 s hasta el intervalo.<br>• **401 y sin configurar**: no se reintenta solo; espera `refresh_now` o credenciales nuevas.<br>• **Suspensión**: en Windows, `tokio::time::sleep` usa un reloj que **no avanza durante la suspensión**, así que al despertar la PC el ciclo podría tardar el intervalo completo. | `poller.rs` | **High** | Espera en tramos de ≤ 30 s contra una **hora objetivo de reloj de pared**: al despertar, el siguiente tramo ve que ya pasó y corre el ciclo. El cálculo del retardo es una función pura con tests. |
| G5 | Comandos del widget: `get_snapshot`, `refresh_now`, `set_collapsed`, `remove_pr`, `open_pr`, `open_settings` | `commands.rs` | **High** | `set_collapsed` y `remove_pr` emiten el snapshot actualizado. `open_pr` abre la URL **guardada en Rust** con `tauri-plugin-opener` desde Rust, después de validar que el esquema sea `https` y el host `bitbucket.org` con `Url`, no solo el prefijo (G18). |
| G6 | Comandos de configuración: `get_settings`, `update_settings(patch)`, `get_account`, `save_credentials(token, expiresOn?)`, `clear_credentials`, `list_workspaces`, `search_repositories(ws, query, page)` | `commands.rs` | **High** | Detalles:<br>• `save_credentials` valida el token con `verify_token` **antes** de guardarlo y registra la cuenta.<br>• Si la cuenta cambia de uuid, el tracker se vacía: sus PRs son de otra persona.<br>• `update_settings` acepta solo `pollIntervalMinutes` y `watchedRepos`. La capa tiene su comando y el autostart es del Hito 5.<br>• Después de cada cambio se despierta el poller. |
| G7 | **El token cruza el IPC como `String`** y quedaría en memoria sin borrar | `commands.rs`, `Cargo.toml` | **High** | Se recibe directamente como `SecretString` (feature `serde` de `secrecy`): se deserializa en un tipo que se borra al liberarse y cuyo `Debug` no lo muestra. Nunca se devuelve ni se emite. |
| G8 | Eventos `snapshot://updated` y `settings://updated` | `poller.rs`, `commands.rs` | Medium | Se emiten a todas las ventanas: el widget se actualiza también cuando cambia algo desde la configuración. |
| G9 | Ventana `settings` creada bajo demanda e instancia única (`open_settings` la enfoca si existe) | `window.rs`, `commands.rs` | Medium | Ventana normal con decoraciones. Comparte `index.html` y se enruta por label. |
| G10 | Permisos: cada comando nuevo en `build.rs`. La capability `widget` suma sus comandos y `core:event`. Una capability nueva `settings` lleva sus comandos, `get_layer_mode`/`set_layer_mode` y `core:event`. | `build.rs`, `capabilities/*.json`, `tauri.conf.json` | Medium | Así el widget no puede invocar `save_credentials`, `list_workspaces`, `search_repositories` ni `update_settings` (modelo de amenazas). |
| G11 | `main.tsx` monta siempre `WidgetApp` | `src/main.tsx` | Medium | Enrutar por `getCurrentWindow().label`: `settings` → `SettingsApp` y cualquier otra → `WidgetApp`. |
| G12 | DTOs del IPC en camelCase y con `TS`:<br>• `Snapshot`, `SyncStatus`, `SyncPhase`;<br>• `SettingsView`, `SettingsPatch`, `AccountInfo`;<br>• `WorkspaceOption`, `RepoOption`, `RepoSearchPage`;<br>• `WatchedRepo`, `LayerMode`, `PrCard` y sus enums. | `commands.rs`/`dto.rs` (nuevo), `poller.rs`, `settings.rs`, `window.rs`, `tracker/*` | Medium | Los modelos de la API (snake_case, solo `Deserialize`) no cruzan tal cual. |
| G13 | `ts-rs` genera `u64`/`u32` grandes como `bigint`, pero en el JSON llegan como `number` | DTOs | Medium | `#[ts(type = "number")]` en `id`. Los `u32` ya se generan como `number`. Las fechas de `chrono` salen como `string` con la feature `chrono-impl`. |
| G14 | Bindings: dónde se generan, que estén siempre al día y que no los toque Prettier | `src-tauri/.cargo/config.toml` (nuevo), `.prettierignore`, `ci.yml`, `src/ipc/bindings/` | Medium | `TS_RS_EXPORT_DIR` relativo. Se generan con `cargo test` y se commitean. La CI corre `git diff --exit-code src/ipc/bindings` después de `cargo test` en Windows. |
| G15 | El estado "sin configurar" (sin token o sin cuenta) no tiene código de error para los comandos que lo necesitan (`list_workspaces` sin token) | `error.rs` | Medium | `AppError::NotConfigured` → `not_configured`. |
| G16 | `useSnapshot`: carga inicial con `get_snapshot`, después escucha `snapshot://updated` y se desuscribe al desmontar (StrictMode monta dos veces) | `src/hooks/useSnapshot.ts`, `src/ipc/events.ts` (nuevos) | Medium | Sin carrera: si llega un evento antes de la respuesta inicial, no hay que pisarlo con el snapshot viejo. |
| G17 | Vista provisoria del snapshot en el widget y ventana de configuración provisoria:<br>• **widget:** estado de sync, cantidad, lista de títulos con repo y rol, "Actualizar" y "Configuración";<br>• **configuración:** token y vencimiento, cuenta, borrar token, workspace + búsqueda + checkboxes de repos, intervalo. | `WidgetApp.tsx`, `windows/settings/SettingsApp.tsx` (nuevo) y tests | Medium | Se reemplazan en los Hitos 6 y 7. Con lo justo para verificar de punta a punta, sin estilos nuevos. |
| G18 | `open_pr` con un prefijo de texto admitiría `https://bitbucket.org.evil.com/...` | `commands.rs` | Medium | Parsear con `Url` y exigir `scheme == "https"`, `host == "bitbucket.org"`, sin credenciales ni puerto. |
| G19 | `token_expires_in_days` del snapshot | `poller.rs` | Low | Días entre hoy (local) y `token_expires_on`. Puede ser negativo si ya venció. |
| G20 | `#[allow(dead_code)]` en `lib.rs` | `lib.rs` | Low | Se quitan. Lo que quede sin uso se borra o se justifica. |
| G21 | B3 del Hito 2: un PR con una forma inesperada hace fallar todo el listado de esa fuente | `poller.rs` | Low | Con G2, esa fuente queda en `failed_*` y sus PRs no se tocan. Degrada a "no se actualiza esa fuente" en lugar de perder tarjetas. Se acepta así: es lo que ya garantiza el tracker. |
| G22 | Mensajes de estado para el usuario según el error (sin token, token inválido, sin red, límite, fuentes parciales) | `poller.rs` | Low | Se usan los `Display` de `AppError`, que no contienen secretos. Con fuentes que fallaron: "No se pudieron actualizar N de M fuentes". |
| G23 | Logs: no imprimir títulos ni nombres de PRs (datos de la empresa) | `poller.rs` | Low | Solo conteos y códigos de error. |
| G24 | Documentación: `README` (estado), `docs/arquitectura.md` (poller, permisos, bindings, configuración provisoria) y `docs/pruebas-manuales.md` (pruebas de punta a punta, incluida la de reaparición, G4 del Hito 3 y B5) | docs | Low | — |

Total: **24 gaps**: 1 Critical, 6 High (G2–G7), 11 Medium (G8–G18), 6 Low (G19–G24).

## Patrones de referencia

- **Comando con estado** (`commands.rs:19-28`): primero se guarda y después se aplica. Errores con `AppResult`.
- **Persistir y después reemplazar en memoria** (`SettingsState::update`, `TrackerStore::update`/`reconcile`).
- **Tests de red con `wiremock` y `BitbucketClient::for_tests`** (`client.rs`, `endpoints.rs`). El ciclo del poller se escribe como una función que recibe el cliente, el llavero (trait), la configuración y el store, sin `AppHandle`, para poder testearla igual.
- **Funciones puras para lo calculable** (`window::top_right_position`): el retardo del próximo ciclo y los días al vencimiento.
- **Frontend:** wrappers tipados + `mockIPC` en los tests (`commands.test.ts`), `cancelled` en `useEffect` (`WidgetApp.tsx:23-39`) y `ConfirmDialog` para confirmar.

## Decisiones de diseño

| # | Decisión | Alternativas y por qué no |
|---|---|---|
| P1 | **Ventana de configuración provisoria en este hito**, con los comandos definitivos y la capability `settings` correcta. El Hito 7 rehace solo la UI. | Panel dentro del widget: habría que darle al widget permiso para `save_credentials` (lo prohíbe el modelo de amenazas). Leer el token de una variable de entorno en debug: un camino de entrada del secreto que después hay que quitar. |
| P2 | **Ciclo secuencial**, una request a la vez | Paralelo: con 2 workspaces y 10 repos son unas 12 requests (pocos segundos), y en serie se cuida la cuota y no se dispara el 429. |
| P3 | **Estado del poller** (`PollerState`) con: `Notify` para despertar, el estado de sync (`Mutex<SyncStatus>`) y el cliente actual (`Mutex<Option<Arc<BitbucketClient>>>`). Lo registra `app.manage`. | Canal mpsc: `Notify` alcanza y no acumula pedidos. |
| P4 | **Fases:**<br>• `unconfigured`: sin token o sin cuenta;<br>• `syncing`: durante el ciclo;<br>• `idle`: ok, aunque hayan fallado algunas fuentes, con `message`;<br>• `offline`: red o timeout en la lista de workspaces;<br>• `rate_limited`: 429;<br>• `unauthorized`: 401, o un token que ya no cumple `parse_token`;<br>• `error`: 5xx, respuesta inválida, llavero o disco. | — |
| P5 | **Retardos:**<br>• **ok**: intervalo;<br>• **red, 5xx o error**: 30 s × 2^(n−1), con tope en el intervalo;<br>• **429**: `max(Retry-After acotado a 30 min, 60 s × 2^(n−1))`, con tope de 30 min;<br>• **401 o sin configurar**: sin reintento automático (espera `Notify`). | — |
| P6 | **`save_credentials`:**<br>1. `parse_token`;<br>2. cliente temporal + `verify_token` (scopes);<br>3. llavero;<br>4. `settings.account` + `token_expires_on`;<br>5. si cambió la cuenta, vaciar el tracker;<br>6. invalidar el cliente;<br>7. despertar el poller. | Guardar sin verificar: un token sin scopes quedaría en el llavero. |
| P7 | **DTOs del IPC en `dto.rs`** (camelCase + `TS`). Los tipos del dominio que ya están en camelCase (`PrCard`, `WatchedRepo`) suman `TS` donde están. | Exponer los modelos de la API: snake_case y campos que el frontend no necesita. |
| P8 | **`ts-rs` con export en tests**: los archivos se generan al correr `cargo test` y la CI exige que estén commiteados. | Generarlos en `build.rs`: ts-rs no lo soporta de forma estable. |
| P9 | `open_pr` y la ventana de configuración: **`tauri-plugin-opener` usado solo desde Rust**, sin permisos para el frontend. | `opener` en el frontend: permitiría abrir cualquier URL. |
| P10 | **El primer ciclo no se trata distinto**: los eventos `Added` se registran solo como conteo. Silenciar el primero es decisión de las notificaciones de la v2 (`synced_once` ya existe). | — |

## Dependencias y riesgos

- **Dependencias nuevas:**
  - `tokio` (features `sync`, `time`, `macros`), ya en el árbol por Tauri;
  - `ts-rs` (con `chrono-impl`);
  - `tauri-plugin-opener` (v2);
  - feature `serde` de `secrecy`.

  Las versiones exactas se confirman en el proxy con `cargo add`.
- **CI:** si los bindings no se regeneran, falla el paso nuevo. Es intencional.
- **El frontend del Hito 1 tiene que seguir funcionando:** selector de capa y modal de prueba, con sus tests.
- **Verificación de punta a punta:** necesita que el usuario pegue su token en la ventana de configuración provisoria (Claude no lo toca). Además, un test `#[ignore]` (`poller_real`) corre un ciclo contra la API real con el token de la variable de entorno `BITBUCKET_API_TOKEN` e imprime **solo conteos**. Se corre a mano.
- **Datos privados:** los tests usan `acme` y uuids inventados, y los logs del poller no imprimen títulos.
- **Archivos afectados:**
  - Nuevos:
    - `src-tauri/src/poller.rs` y `src-tauri/src/dto.rs`
    - `src-tauri/.cargo/config.toml` y `src-tauri/capabilities/settings.json`
    - `src/ipc/events.ts`, `src/ipc/bindings/*.ts` (generados) y `src/hooks/useSnapshot.ts`
    - `src/windows/settings/SettingsApp.tsx` y los tests nuevos
  - Modificados:
    - `src-tauri/Cargo.toml` y `Cargo.lock`, `src-tauri/build.rs`
    - `src-tauri/capabilities/widget.json`, `src-tauri/tauri.conf.json`
    - `src-tauri/src/`: `lib.rs`, `commands.rs`, `error.rs`, `settings.rs`, `window.rs`, `tracker/model.rs`, `tracker/view.rs`
    - `src/main.tsx`, `src/ipc/commands.ts`, `src/ipc/commands.test.ts`, `src/ipc/types.ts`
    - `src/windows/widget/WidgetApp.tsx` y su test
    - `.prettierignore`, `.github/workflows/ci.yml`
    - `README.md`, `docs/arquitectura.md`, `docs/pruebas-manuales.md`
