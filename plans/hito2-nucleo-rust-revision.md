# Revisión: Hito 2, núcleo Rust (error, credentials, settings, bitbucket)

## Contexto

El plan (`docs/arquitectura.md`, "Plan por hitos") define el Hito 2 como: **`error`, `credentials`, `settings`, `bitbucket/*` con tests (wiremock). Resultado verificable: `cargo test` cubre paginación segura, errores y auth.**

Son los bloques de Rust que el poller (Hito 4) y la ventana de configuración (Hito 7) van a usar:

- **Token:** guardar, leer y borrar en el llavero del sistema operativo.
- **Configuración no secreta:** persistida y validada.
- **Cliente HTTP de Bitbucket Cloud:** auth Bearer, paginación segura, ETag/304 y errores mapeados a códigos estables.
- **Endpoints y modelos:** usuario y scopes, workspaces, búsqueda de repos, mis PRs, PRs donde soy revisor, detalle de un PR y builds.

Alcance. Este hito **no** incluye:

- Comandos IPC nuevos ni eventos (Hito 4).
- El tracker o la reconciliación (Hito 3).
- La interfaz de configuración (Hito 7).

Excepción: la **capa de la ventana pasa a persistirse en la configuración**, como promete el comentario de `window.rs:28-31` ("se persiste en la configuración a partir del Hito 2").

## Archivos analizados

| Archivo | Líneas clave | Qué hace | Estado |
|---|---|---|---|
| `docs/arquitectura.md` | 6-72, 193-218, 237-321, 341-379 | API validada, flujo del poller, contrato IPC, persistencia, seguridad, decisiones, hitos | Referencia. Hay que ajustar "Persistencia" (L304) y la estructura de `bitbucket/` (L164-168). |
| `plans/estructura-arquitectura-revision.md` | 404-421 (G4, G11, G12, G16, G19) | Gaps heredados que tocan `client.rs`, `settings.rs` y `credentials.rs` | Referencia |
| `src-tauri/Cargo.toml` | 21-27 | Dependencias: `tauri`, `serde`, `thiserror`; dev: `serde_json` | Faltan `keyring`, `reqwest`, `secrecy`, `serde_json` (normal), `chrono`, `url`; dev: `tokio`, `wiremock`, `tempfile` |
| `src-tauri/src/error.rs` | 10-40 | `AppError { Window, WindowNotFound }`, `code()`, serialización `{code,message}` | Solo cubre errores de ventana |
| `src-tauri/src/window.rs` | 17-45, 96-110 | `LayerMode`, `LayerState(Mutex<LayerMode>)` en memoria, `apply_layer` | La capa no se persiste (L28-31) |
| `src-tauri/src/commands.rs` | 9-27 | `get_layer_mode` / `set_layer_mode` con `State<LayerState>` | Hay que pasarlos a la configuración persistida |
| `src-tauri/src/lib.rs` | 3-5, 13-27, 40-42 | Módulos, `.manage(LayerState)`, `setup`, eventos de ventana | Hay que agregar los módulos y cargar la configuración en `setup` |
| `src-tauri/src/main.rs` | 1-6 | Entrypoint | Sin cambios |
| `src-tauri/build.rs` | 4-7 | Manifiesto de permisos con 2 comandos | Sin cambios (no hay comandos nuevos) |
| `src-tauri/capabilities/widget.json` | 6 | Permisos de la ventana widget | Sin cambios |
| `src-tauri/tauri.conf.json` | 5, 33-57 | Identificador `io.github.ferrna.prwidget`, CSP | Sin cambios. El identificador se usa como servicio del llavero. |
| `src/ipc/types.ts` | 9-15 | `LayerMode`, `AppError {code,message}` | Sin cambios (el contrato se mantiene) |
| `src/ipc/commands.ts` | 20-46 | Wrappers de `get_layer_mode` y `set_layer_mode`, `errorMessage` | Sin cambios |
| `.gitignore`, `src-tauri/.gitignore` | 23-35 | Secretos y artefactos | Sin cambios |
| `.github/workflows/ci.yml` | 29-60 | Job Rust en Windows y macOS: fmt, clippy `-D warnings`, test | Sin cambios. Condiciona: no tocar el llavero real en CI. |
| Fuente `keyring-4.2.0/src/{lib,v1}.rs` | v1.rs 34-129 | `Entry::new(service,user)`, `set_password`, `get_password`, `delete_credential`; store por defecto según el SO | Validado en Windows (ver abajo) |
| Fuente `keyring-core-1.1.0/src/error.rs` | 25-67, 80-90 | `Error` `#[non_exhaustive]`: `NoEntry`, `NoStorageAccess`, `PlatformFailure`, `BadEncoding(Vec<u8>)`, `BadDataFormat(Vec<u8>, _)`, `TooLong`, `Invalid`, `Ambiguous` | **`Debug` expone bytes del secreto** (G6) |
| Fuente `reqwest-0.13.5` | `Cargo.toml` features; `client.rs` 1462-1475, 2262; `response.rs` 310 | `default-tls = rustls` (aws-lc-rs + platform verifier), `system-proxy`; `https_only`, `connect_timeout`, `read_timeout`, `Response::chunk` | Validado |
| Fuente `tauri-2.13.0/src/path/desktop.rs` | 239-254 | `app_config_dir()` y `app_data_dir()` | Validado |
| Fuente `http-1.6.0/src/header/value.rs` | 325 | `HeaderValue::set_sensitive` | Validado |

## Estado actual detallado

### Errores (`error.rs`)

```rust
pub enum AppError {
    #[error("error de ventana: {0}")]
    Window(#[from] tauri::Error),
    #[error("no se encontró la ventana '{0}'")]
    WindowNotFound(&'static str),
}
```

La serialización manual `{code, message}` (L30-37) es el contrato con el frontend (`isAppError` en `commands.ts:37-46`). Funciona, pero no hay códigos para autenticación, red, API, configuración ni llavero.

### Capa de la ventana (`window.rs`, `commands.rs`, `lib.rs`)

```rust
/// En el Hito 1 vive solo en memoria (arranca en `Bottom`); se persiste en la
/// configuración a partir del Hito 2.
pub struct LayerState(Mutex<LayerMode>);
```

`set_layer_mode` aplica la capa a la ventana y después hace `state.set(mode)`. `lib.rs` la lee en `setup` (L25) y en `Focused(false)` (L41). Funciona, pero al reiniciar la app vuelve siempre a `Bottom`.

### Llavero, configuración y cliente HTTP

No existen. No hay dependencias de red ni de llavero en `Cargo.toml`.

### Validaciones hechas en esta revisión (2026-12-09)

**Spike local** (crate descartable en el scratchpad; no forma parte del repo):

| Prueba | Resultado |
|---|---|
| `keyring 4.2` (feature por defecto `v1`) en Windows | `get_password` sin entrada → `NoEntry`. `set` y `get` → igual valor. `delete` → `NoEntry`. **Borrar dos veces → `Err(NoEntry)`** (hay que tratarlo como éxito). |
| `reqwest 0.13`, `default-features = false`, features `rustls, http2, system-proxy` | Compila en Windows MSVC **sin NASM ni CMake** (aws-lc-sys con NASM precompilado), 141 s en frío. TLS real contra `api.bitbucket.org` → 401 sin token. |
| `https_only(true)` + URL `http://` | Error `is_builder()`, no sale la request. |

**API real**, solo lectura y con el token del Hito 0. En este documento no hay nombres de workspace ni de repos.

| Prueba | Resultado | Consecuencia |
|---|---|---|
| `GET /user`: cabecera `x-oauth-scopes` | `read:pullrequest:bitbucket, read:repository:bitbucket, read:user:bitbucket, read:workspace:bitbucket` (separados por `", "`) | Parsear con split por `,` y trim |
| `GET /user`: campos | `uuid`, `display_name`, `nickname`, `account_id`, … | El modelo `User` usa `uuid` y `display_name` |
| `GET /user/workspaces` | `values[].workspace.{uuid, slug}`; **sin `name`, ni pidiéndolo en `fields`** | `Workspace { uuid, slug }`: el selector muestra el slug |
| `GET /repositories/{ws}?role=member&q=name ~ "a"&sort=name&pagelen=10` | 200, con `size`, `page` y `next` | La búsqueda paginada funciona |
| `next` | URL absoluta `https://api.bitbucket.org/2.0/...&page=2`, con la query en form-urlencoded (`+`) | Validar el origen y el prefijo `/2.0/` antes de seguirla |
| `page=2` explícito | 200, `page: 2` | El selector puede paginar por número |
| BBQL con `\"` escapado dentro del literal | 200 (`size: 0`) | Escapar `\` → `\\` y `"` → `\"` |
| BBQL mal formado | **400** `{"type":"error","error":{"message":"Invalid filter query expression: ..."}}` | 400 → `bad_request` con el mensaje |
| Repo inexistente | **404** con `error.message` | 404 → `not_found` |
| `pagelen=100` en `/workspaces/{ws}/pullrequests/{uuid}` | **400 "Invalid pagelen"**; con 50 → 200 | **Máximo 50 en PRs**. Repos y statuses aceptan 100. |
| Token inválido (Bearer) | **401** `"Token is invalid, expired, or not supported for this endpoint."`, `www-authenticate: OAuth realm=...` | 401 → `unauthorized` con el mensaje |
| Sin token | **401 con cuerpo vacío** | Mensaje por defecto si no hay `error.message` |
| `fields` explícitos sin `+` (`values.participants.role`, …) | ✅ devuelve `participants` | Lista de campos explícita (payload mínimo) |
| `destination.repository.full_name` | Siempre `"{workspace_slug}/{repo_slug}"` (verificado contra `slug`) | Se puede obtener `ws/slug` para detalle y statuses |
| Fechas | `2026-12-09T12:21:33.123456+00:00` | RFC 3339: `chrono::DateTime<Utc>` con serde |
| `statuses?pagelen=100` | 200 | |
| `If-None-Match` con el ETag del listado de revisor | **304** | Confirma el caché por URL |
| Path con `%2F..` en el slug | 404 (no hay path traversal del lado del servidor) | Igual se valida el formato en la app |

## Gaps identificados

| # | Gap | Archivo(s) | Severidad | Notas |
|---|---|---|---|---|
| G1 | No hay manejo del token: guardar, leer o borrar en el llavero, ni validación de formato | `credentials.rs` (nuevo) | **High** | Sin esto la app no puede autenticarse. Formato: trim, no vacío, ASCII visible sin espacios (si no, el `HeaderValue` sería inválido) y ≤ 1024 caracteres (Credential Manager limita el blob a 2560 bytes). |
| G2 | No hay cliente HTTP: Bearer, timeouts, sin redirects, solo HTTPS, user-agent, ETag/304, mapeo de errores | `bitbucket/client.rs` (nuevo) | **High** | Base de todo el polling. |
| G3 | Paginación: seguir `next` sin validarlo podría mandar el token a otro host, y un `next` circular haría un loop infinito | `bitbucket/client.rs` | **High** | Si no se corrige: con una respuesta manipulada (proxy o bug), el token se filtra. Mitigación: mismo origen (esquema, host y puerto) que la base, path con el prefijo de la base, tope de páginas y detección de URL repetida. |
| G4 | Faltan endpoints y modelos: usuario + scopes, workspaces, búsqueda de repos, mis PRs, PRs como revisor, detalle de un PR, statuses | `bitbucket/endpoints.rs`, `bitbucket/models.rs` (nuevos) | **High** | Validados arriba. |
| G5 | `AppError` no tiene códigos para auth, red, API, configuración ni llavero | `error.rs` | **High** | El frontend y el poller deciden por `code`: `unauthorized` detiene el polling, `rate_limited` hace backoff. |
| G6 | **Fuga del secreto en logs:** `keyring_core::Error::{BadEncoding, BadDataFormat}` lleva los bytes del secreto, y su `Debug` los imprime. Además, un `String` con el token en un struct con `Debug` derivado, o el header `Authorization` en el `Debug` de reqwest, también lo expondrían. | `credentials.rs`, `bitbucket/client.rs` | **Critical** | Si no se corrige, un `eprintln!("{err:?}")` escribe el token en la consola o en un log. Mitigación: mapear `keyring::Error` a un error propio **sin payload**; guardar el token como `secrecy::SecretString` (Debug redactado, se borra de memoria al liberarse); `HeaderValue::set_sensitive(true)`. |
| G7 | La capa no se persiste (promesa de `window.rs:28-31`) | `window.rs`, `commands.rs`, `lib.rs`, `settings.rs` | Medium | Pasar `LayerState` a la configuración persistida, que queda como fuente única. |
| G8 | Falta la configuración: esquema versionado, valores por defecto, validación, escritura atómica, archivo corrupto | `settings.rs` (nuevo) | **High** | Campos: `version`, `layer`, `pollIntervalMinutes` (1, 2, 5 o 10; por defecto 2), `autostart` (false, D13), `tokenExpiresOn` (opcional, G11 heredado), `account` (uuid y nombre del usuario del token), `watchedRepos`. |
| G9 | Inyección en el path o en BBQL: workspace, slug y uuid vienen de la configuración o del frontend, y el texto de búsqueda lo escribe el usuario | `bitbucket/endpoints.rs`, `settings.rs` | Medium | Validar el formato de slug (`[A-Za-z0-9._-]`, ≤ 100), de uuid (`{8-4-4-4-12}` hex) y de id (> 0). Armar los paths con `path_segments_mut` (codifica `/`). Escapar los literales BBQL y limitar la búsqueda a ≤ 100 caracteres sin caracteres de control. |
| G10 | Límites de `pagelen` distintos por endpoint (PRs 50, repos y statuses 100) | `bitbucket/endpoints.rs` | Medium | Pedir 100 en PRs devuelve 400 y rompería el ciclo entero. |
| G11 | Verificar los scopes del token al guardarlo | `bitbucket/endpoints.rs` | Medium | `x-oauth-scopes`. Si falta alguno → error `missing_scopes` con la lista. |
| G12 | Respuestas sin tope de tamaño: un cuerpo enorme podría agotar la memoria | `bitbucket/client.rs` | Medium | Leer con `chunk()` y cortar a 5 MiB (`invalid_response`). |
| G13 | Un caché de ETag sin cota crece sin límite (hay una URL de statuses por PR) | `bitbucket/client.rs` | Medium | Tope de 256 entradas (se vacía al llenarse) y no se cachean cuerpos > 1 MiB. |
| G14 | `clippy -D warnings` falla por `dead_code`: los módulos nuevos no se usan en runtime hasta el Hito 4 | `lib.rs` | Medium | `#[allow(dead_code)]` en la declaración de `mod bitbucket` y `mod credentials`, con nota "se conecta en el Hito 4". `settings` sí se usa ya (G7). |
| G15 | Los tests no pueden tocar el llavero real en CI (Keychain en el runner de macOS puede pedir permisos o fallar) | `credentials.rs` | Medium | Trait `CredentialStore` con `KeyringStore` (real) y `MemoryStore` (tests). El test contra el llavero real queda `#[ignore]` y se corre a mano. |
| G16 | Un valor nuevo de un enum de la API (por ejemplo un `state` nuevo) haría fallar toda la deserialización | `bitbucket/models.rs` | Low | `#[serde(other)] Unknown` en los enums. |
| G17 | Fechas de la API como texto | `bitbucket/models.rs` | Low | `chrono::DateTime<Utc>` (`serde`). La regla de reaparición del Hito 3 compara `participated_on` contra `hidden.at`. |
| G18 | Proxies corporativos e inspección TLS | `bitbucket/client.rs` | Low | `rustls-platform-verifier` (usa el almacén de certificados del SO) y `system-proxy` vienen con las features elegidas. Sin config extra. |
| G19 | `docs/arquitectura.md` menciona `tauri-plugin-store` y no describe los límites nuevos | `docs/arquitectura.md` | Low | Actualizar "Persistencia" y la estructura de `bitbucket/` (`client`, `endpoints`, `models`, sin `mod.rs` con lógica). |
| G20 | `Retry-After` puede venir en segundos o como fecha HTTP | `bitbucket/client.rs` | Low | Solo se parsean segundos; si no, `None` (el poller usa su backoff, G12 heredado). |
| G21 | Eventos de ventana antes de registrar la configuración: `window.state::<T>()` **entra en pánico** si el estado todavía no se registró (se registra en `setup`, que necesita el `AppHandle` para el path) | `lib.rs` | Medium | Usar `try_state` en `on_window_event` y, sin configuración, la capa por defecto. |
| G22 | Archivo de configuración corrupto o con una versión futura | `settings.rs` | Medium | No debe tumbar la app ni perder el archivo en silencio: se renombra a `settings.json.bak` (reemplazando uno anterior) y se arranca con los valores por defecto, avisando por `eprintln!`. |
| G23 | Orden entre persistir y aplicar la capa | `commands.rs` | Low | Primero se guarda (validar → disco → memoria) y después se aplica a la ventana. Si el disco falla, no cambia nada y se devuelve el error. Si falla la ventana, `Focused(false)` reaplica la capa guardada (se autocorrige). |
| G24 | Errores de red: el `Display` de reqwest incluye la URL | `bitbucket/client.rs` | Low | La URL no tiene secretos (el token va en la cabecera). El mensaje al usuario es amigable ("No se pudo conectar con Bitbucket") y se distingue el timeout. |

Total: **24 gaps**. 1 Critical (G6), 6 High (G1, G2, G3, G4, G5, G8), 10 Medium y 7 Low.

## Patrones de referencia

**Errores serializables con código estable** (`error.rs:20-37`). Se extiende el mismo enum y el mismo `code()`; los mensajes van en español y sin secretos.

```rust
impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Window(_) => "window",
            Self::WindowNotFound(_) => "window_not_found",
        }
    }
}
```

**Estado compartido con `Mutex` tolerante al envenenamiento** (`window.rs:35-45`): `lock().unwrap_or_else(PoisonError::into_inner)`. Se aplica igual a `SettingsState` y al caché de ETag.

**Lógica pura testeable separada de Tauri** (`window.rs:51-62`, `top_right_position`). Se replica en:

- `settings::Settings::validate`.
- Parseo de scopes.
- Validación de `next`.
- Escape de BBQL.
- Mapeo de status a error.

**Tests en español con nombres descriptivos y `serde_json::json!`** (`error.rs:42-57`, `window.rs:121-195`).

**Comentarios de cabecera de módulo `//!`** y doc comments `///` en cada ítem público.

## Decisiones de diseño

| # | Decisión | Alternativas y por qué no |
|---|---|---|
| H1 | **`keyring = "4.2"` con la feature por defecto `v1`**. Servicio = identificador de la app (`io.github.ferrna.prwidget`), usuario = `bitbucket-api-token`. | `keyring-core` + stores a mano: más código para el mismo resultado en Windows y macOS (las dependencias de Linux de `v1` no se compilan en los targets). |
| H2 | **`reqwest 0.13` sin features por defecto + `rustls`, `http2` y `system-proxy`.** El JSON se parsea con `serde_json::from_slice` sobre bytes ya limitados (sin la feature `json`). | `native-tls`: comportamiento distinto por SO (D18). Features por defecto: arrastran `charset`, que no hace falta. |
| H3 | **Token en memoria como `secrecy::SecretString`** (0.10). | `String`: queda en memoria después de usarlo y se puede imprimir por error. |
| H4 | **Trait `CredentialStore`** con `KeyringStore` y `MemoryStore` (solo tests). `delete` es idempotente (`NoEntry` → `Ok`). | Llamar a `keyring` directo: no se puede testear en CI (G15). |
| H5 | **Configuración con `serde_json` y escritura atómica propia** (archivo temporal en el mismo directorio → `sync_all` → `rename`; en Windows `rename` reemplaza). Ubicación: `app_config_dir()/settings.json`. | `tauri-plugin-store`: dependencia extra y otra API para algo que son 30 líneas; además no es fácil de testear sin Tauri. |
| H6 | **La configuración es la fuente única de la capa:** se borra `LayerState` y `SettingsState` expone `get()` (copia) y `update(f)` (valida → guarda → reemplaza en memoria). | Mantener `LayerState` sincronizado con la configuración: dos fuentes de verdad. |
| H7 | **Base URL fija en producción** (`BitbucketClient::new` → `https://api.bitbucket.org/2.0/` con `https_only(true)`). Solo los tests usan `with_base_url` (`#[cfg(test)]`) para apuntar a wiremock en `http://127.0.0.1`. | Base configurable en runtime: abre la puerta a mandar el token a otro host. |
| H8 | **Paginación:** `next` se sigue solo si tiene el mismo esquema, host y puerto que la base y su path empieza con el de la base; hasta 50 páginas y sin repetir URL. Si no, `invalid_response`. | Seguir `next` sin validar: G3. |
| H9 | **`fields` explícitos** (lista mínima validada) en los listados y el detalle de PRs. | `+values.participants` sobre la respuesta por defecto: más payload. |
| H10 | **Códigos de error:** `unauthorized`, `forbidden`, `not_found`, `rate_limited`, `bad_request`, `server_error`, `unexpected_status`, `network`, `timeout`, `invalid_response`, `missing_scopes`, `invalid_token`, `credentials`, `settings_io`, `invalid_settings`, `invalid_input`; se mantienen `window` y `window_not_found`. | Un único `api(String)`: el poller no podría decidir el backoff. |
| H11 | **Sin reintentos dentro del cliente.** El backoff es responsabilidad del poller (Hito 4), con `retry_after` disponible en el error. | Reintentos en el cliente: se duplicarían con el backoff del poller y gastarían cuota. |
| H12 | **Caché de ETag dentro del cliente**, por URL completa, con 256 entradas como máximo y cuerpos ≤ 1 MiB. Al cambiar el token se crea un cliente nuevo y el caché se descarta con él. | Caché global: podría servir datos de otra cuenta. |
| H13 | **Límite de cuerpo de 5 MiB, `connect_timeout` 10 s, `timeout` 30 s, sin redirects** (`Policy::none()`), user-agent `pr-widget/<versión>`. | Defaults de reqwest: sin timeout total, sigue hasta 10 redirects. |
| H14 | **`watchedRepos` con 50 entradas como máximo**, sin duplicados por `uuid`. La estimación de cuota en vivo queda para el Hito 7. | Sin tope: configuración que agota la cuota sin aviso. |
| H15 | **`account` se guarda en la configuración** (uuid y `displayName`, no secretos), para que el poller no pida `/user` en cada ciclo. Se borra junto con el token. | Pedir `/user` en cada ciclo: +30 req/h sin beneficio. |
| H16 | **Configuración ilegible o versión desconocida** → se respalda en `settings.json.bak` y se usan los valores por defecto. | Abortar el arranque: el widget no aparecería. Sobrescribir en silencio: se perdería la configuración sin rastro. |
| H17 | **`#[allow(dead_code)]` solo en `mod bitbucket` y `mod credentials`** en `lib.rs`, con un comentario que dice que se quita en el Hito 4. | `pub mod` para esquivar el lint: expone una API pública ficticia. |
| H18 | **Tests de red con `wiremock` 0.6** y `#[tokio::test]` (tokio como dev-dependency con `macros` y `rt`). Configuración con `tempfile`. Datos de prueba inventados (repo público). | Servidor HTTP a mano: más código de test que de producción. |

## Dependencias y riesgos

- **Tiempo de compilación:** aws-lc-sys suma unos 2 minutos en frío (CI Windows y macOS). `Swatinem/rust-cache` lo amortiza.
- **macOS:** la primera escritura en Keychain de un binario sin firma (o con firma ad-hoc) puede pedir "Permitir siempre" en cada rebuild (G16 heredado). No se puede validar sin Mac. El test real del llavero queda `#[ignore]`.
- **Contrato con el frontend:** `get_layer_mode` y `set_layer_mode` mantienen la misma firma IPC (`LayerMode` en minúsculas y `AppError {code,message}`), así que los tests de Vitest no cambian. `set_layer_mode` ahora puede devolver `settings_io`; la UI ya muestra `error.message`.
- **Primer arranque:** si no existe `settings.json`, se usan los valores por defecto (`bottom`) y no se escribe nada hasta el primer cambio.
- **Concurrencia:**
  - `SettingsState::update` mantiene el `Mutex` durante la escritura, así que las actualizaciones se serializan. Son comandos síncronos; no hay `await` con el lock tomado.
  - El caché de ETag se consulta antes del `await` y se actualiza después, sin tener el lock tomado durante el `await`.
  - Dos requests concurrentes a la misma URL podrían pisarse la entrada de caché. Es inofensivo: los dos valores son válidos.
- **Rate limit:** el cliente no reintenta (H11) y la cuota la cuida el poller. `pagelen` al máximo de cada endpoint (G10) minimiza las requests.
- **Datos privados:** los fixtures y los tests usan workspaces, repos, uuids y nombres inventados (`acme`, `{00000000-…}`). Antes del commit se repite el barrido con la lista local de patrones.
- **Archivos afectados:**
  - Nuevos: `credentials.rs`, `settings.rs`, `bitbucket/mod.rs`, `bitbucket/client.rs`, `bitbucket/endpoints.rs`, `bitbucket/models.rs`.
  - Modificados: `Cargo.toml`, `Cargo.lock` (generado), `error.rs`, `window.rs`, `commands.rs`, `lib.rs`, `docs/arquitectura.md`.
