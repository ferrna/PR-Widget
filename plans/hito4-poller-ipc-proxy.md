# Proxy de implementación: Hito 4, poller + IPC

> Basado en: [plans/hito4-poller-ipc-revision.md](./hito4-poller-ipc-revision.md)
> Gaps a resolver: G1–G24 (todos).

El código de este documento se escribió y verificó en un worktree descartable:

- Rust: `cargo fmt --check`, `cargo clippy --all-targets -D warnings` y `cargo test` (151 ok + 2 ignorados).
- Frontend: `pnpm check` (tipos, lint, formato y 27 tests).
- API real: `poller_real_trae_mis_prs` hizo un ciclo completo sin errores (solo se registraron conteos).

Los bloques ANTES se generaron con `git show HEAD:<archivo>` y se comprobó por script que aplicar cada reemplazo reproduce exactamente el archivo final.

## Cambios respecto de la revisión

1. **G7:** `SecretBox<String>` en lugar de `SecretString` (paso 11).
2. **G2/G3:** `TrackerStore::reconcile_if` reemplaza a `reconcile` (paso 8).
3. **G17:** botón **Quitar** con confirmación en el panel provisorio (paso 26).
4. **G17:** unas pocas clases CSS provisorias (paso 28).

## Tabla de referencia rápida

| Paso | Archivo | Acción | Líneas | Descripción |
|---|---|---|---|---|
| 1 | `src-tauri/Cargo.toml` | Modificar | `[dependencies]` | Dependencias: `tokio`, `ts-rs`, `tauri-plugin-opener`, `secrecy` con `serde` |
| 2 | `src-tauri/.cargo/config.toml` | Crear | 1-3 (nuevo) | Directorio de los bindings |
| 3 | `src-tauri/src/error.rs` | Modificar | variantes y `code()` | Errores `not_configured` y `opener` |
| 4 | `src-tauri/src/window.rs` | Modificar | imports, `LayerMode`, nueva `open_settings_window` | Ventana de configuración y `LayerMode` con `TS` |
| 5 | `src-tauri/src/settings.rs` | Modificar | `WatchedRepo`, `impl SettingsState` | `WatchedRepo` con `TS` y `SettingsState::current` |
| 6 | `src-tauri/src/tracker/model.rs` | Modificar | `CardState`, `BuildSummary`, `Role` | Enums del tracker con `TS` |
| 7 | `src-tauri/src/tracker/view.rs` | Modificar | `Approvals`, `PrCard` | `PrCard` y `Approvals` con `TS` |
| 8 | `src-tauri/src/tracker/store.rs` | Modificar | `reconcile` → `reconcile_if` y su test | `TrackerStore::reconcile_if` (reemplaza a `reconcile`) |
| 9 | `src-tauri/src/dto.rs` | Crear | 1-311 (nuevo) | DTOs del IPC |
| 10 | `src-tauri/src/poller.rs` | Crear | 1-898 (nuevo) | Poller |
| 11 | `src-tauri/src/commands.rs` | Reescribir | 1-270 (reescrito; antes 28 líneas) | Comandos IPC |
| 12 | `src-tauri/src/lib.rs` | Modificar | módulos, `setup`, `invoke_handler` | Registro de estado, plugin, poller y comandos |
| 13 | `src-tauri/build.rs` | Modificar | `AppManifest::commands` | Permisos de los comandos nuevos |
| 14 | `src-tauri/capabilities/widget.json` | Reescribir | 1-18 (reescrito; antes 7 líneas) | Capability del widget |
| 15 | `src-tauri/capabilities/settings.json` | Crear | 1-21 (nuevo) | Capability de configuración |
| 16 | `src-tauri/tauri.conf.json` | Modificar | `app.security.capabilities` | Habilitar la capability `settings` |
| 17 | `.prettierignore` | Modificar | final | Prettier no formatea los bindings |
| 18 | `.github/workflows/ci.yml` | Modificar | después de `cargo test` | CI: bindings al día |
| 19 | `src/ipc/types.ts` | Modificar | todo | `LayerMode` desde los bindings |
| 20 | `src/ipc/commands.ts` | Modificar | imports y funciones nuevas | Wrappers de los comandos nuevos |
| 21 | `src/ipc/commands.test.ts` | Modificar | imports y nuevo `describe` | Test de los nombres de argumentos |
| 22 | `src/ipc/events.ts` | Crear | 1-18 (nuevo) | Eventos |
| 23 | `src/hooks/useSnapshot.ts` | Crear | 1-52 (nuevo) | Hook `useSnapshot` |
| 24 | `src/windows/AppForWindow.tsx` | Crear | 1-10 (nuevo) | Enrutado por ventana |
| 25 | `src/main.tsx` | Modificar | render | `main.tsx` usa `AppForWindow` |
| 26 | `src/windows/widget/SnapshotPanel.tsx` | Crear | 1-119 (nuevo) | Panel provisorio del snapshot |
| 27 | `src/windows/widget/WidgetApp.tsx` | Modificar | import, doc, JSX | Montar el panel en el widget |
| 28 | `src/styles/global.css` | Modificar | final | Estilos provisorios |
| 29 | `src/windows/settings/SettingsApp.tsx` | Crear | 1-381 (nuevo) | Configuración provisoria |
| 30 | `src/test/fixtures.ts` | Crear | 1-48 (nuevo) | Datos de prueba |
| 31 | `src/windows/widget/SnapshotPanel.test.tsx` | Crear | 1-130 (nuevo) | Tests del panel |
| 32 | `src/windows/widget/WidgetApp.test.tsx` | Reescribir | 1-97 (reescrito; antes 77 líneas) | Tests del widget con eventos simulados |
| 33 | `src/windows/settings/SettingsApp.test.tsx` | Crear | 1-109 (nuevo) | Tests de la configuración |
| 34 | `src/windows/AppForWindow.test.tsx` | Crear | 1-40 (nuevo) | Tests del enrutado |
| 35 | `README.md` | Modificar | línea de estado | README: estado |
| 36 | `docs/arquitectura.md` | Modificar | poller, contrato | Arquitectura: espera y errores, permisos, bindings |
| 37 | `docs/pruebas-manuales.md` | Modificar | nueva sección | Pruebas manuales S1–S13 |
| 38 | `src/ipc/bindings/*.ts` | Generar | 16 archivos (generados) | Generar los bindings |

## Pasos de implementación

### Paso 1: Dependencias: `tokio`, `ts-rs`, `tauri-plugin-opener`, `secrecy` con `serde`

**Archivo:** `src-tauri/Cargo.toml`
**Líneas:** `[dependencies]`
**Resuelve:** G1, G5, G7, G14

**Cambio 1** (líneas 28-35 del archivo actual)

**ANTES:**

```toml
# Cliente HTTP con rustls (certificados del sistema) y el proxy del sistema.
reqwest = { version = "0.13", default-features = false, features = ["rustls", "http2", "system-proxy"] }
# El token en memoria: no se imprime y se borra al liberarse.
secrecy = "0.10"
chrono = { version = "0.4", default-features = false, features = ["std", "clock", "serde"] }
url = "2"

[dev-dependencies]
```

**DESPUÉS:**

```toml
# Cliente HTTP con rustls (certificados del sistema) y el proxy del sistema.
reqwest = { version = "0.13", default-features = false, features = ["rustls", "http2", "system-proxy"] }
# El token en memoria: no se imprime y se borra al liberarse. `serde` permite recibirlo
# del IPC directamente como secreto.
secrecy = { version = "0.10", features = ["serde"] }
chrono = { version = "0.4", default-features = false, features = ["std", "clock", "serde"] }
url = "2"
# Runtime async del poller (`Notify`, `sleep`); Tauri ya lo trae.
tokio = { version = "1", features = ["sync", "time", "macros"] }
# Tipos de TypeScript generados desde Rust en `src/ipc/bindings/` (al correr `cargo test`).
ts-rs = { version = "12", features = ["chrono-impl"] }
# Abre los PRs en el navegador. Se usa solo desde Rust: el frontend no tiene el permiso.
tauri-plugin-opener = "2.7"

[dev-dependencies]
```


**Por qué:** `tokio` (sync/time/macros) para el loop, `Notify` y `select!`; `ts-rs` 12 con `chrono-impl` para los bindings; el plugin opener para abrir el PR desde Rust; `serde` de `secrecy` para recibir el token como secreto. `Cargo.lock` se actualiza solo con `cargo build` (no se muestra).

### Paso 2: Directorio de los bindings

**Archivo:** `src-tauri/.cargo/config.toml`
**Líneas:** 1-3 (nuevo)
**Resuelve:** G14

**DESPUÉS (archivo completo):**

```toml
# Los tipos de TypeScript que genera ts-rs (`cargo test`) van al frontend.
[env]
TS_RS_EXPORT_DIR = { value = "../src/ipc/bindings", relative = true }
```

**Por qué:** `TS_RS_EXPORT_DIR` relativo a `src-tauri/`: `cargo test` escribe en `src/ipc/bindings/` sin rutas absolutas.

### Paso 3: Errores `not_configured` y `opener`

**Archivo:** `src-tauri/src/error.rs`
**Líneas:** variantes y `code()`
**Resuelve:** G15, G5

**Cambio 1** (líneas 27-30 del archivo actual)

**ANTES:**

```rust
    #[error("no se pudo guardar la configuración: {0}")]
    SettingsIo(String),
    /// No se pudo guardar `tracker.json` (estado de las tarjetas).
    #[error("no se pudo guardar el estado de las tarjetas: {0}")]
```

**DESPUÉS:**

```rust
    #[error("no se pudo guardar la configuración: {0}")]
    SettingsIo(String),
    /// No hay token o cuenta configurados.
    #[error("falta configurar el token de Bitbucket")]
    NotConfigured,
    /// No se pudo abrir el navegador.
    #[error("no se pudo abrir el navegador: {0}")]
    Opener(String),

    /// No se pudo guardar `tracker.json` (estado de las tarjetas).
    #[error("no se pudo guardar el estado de las tarjetas: {0}")]
```

**Cambio 2** (líneas 80-83 del archivo actual)

**ANTES:**

```rust
        match self {
            Self::Window(_) => "window",
            Self::WindowNotFound(_) => "window_not_found",
            Self::InvalidToken(_) => "invalid_token",
```

**DESPUÉS:**

```rust
        match self {
            Self::Window(_) => "window",
            Self::NotConfigured => "not_configured",
            Self::Opener(_) => "opener",
            Self::WindowNotFound(_) => "window_not_found",
            Self::InvalidToken(_) => "invalid_token",
```


**Por qué:** `list_workspaces` sin token necesita un código propio, y un fallo al abrir el navegador no es un error de ventana.

### Paso 4: Ventana de configuración y `LayerMode` con `TS`

**Archivo:** `src-tauri/src/window.rs`
**Líneas:** imports, `LayerMode`, nueva `open_settings_window`
**Resuelve:** G9, G12

**Cambio 1** (líneas 3-7 del archivo actual)

**ANTES:**

```rust

use serde::{Deserialize, Serialize};
use tauri::{Manager, PhysicalPosition, PhysicalSize, Runtime, Webview, Window};

use crate::error::{AppError, AppResult};
```

**DESPUÉS:**

```rust

use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalSize, Runtime, Webview, WebviewUrl,
    WebviewWindowBuilder, Window,
};
use ts_rs::TS;

use crate::error::{AppError, AppResult};
```

**Cambio 2** (líneas 9-20 del archivo actual)

**ANTES:**

```rust
/// Label de la ventana del widget (debe coincidir con `tauri.conf.json`).
pub const WIDGET_LABEL: &str = "widget";

/// Margen entre la ventana y los bordes del área de trabajo, en píxeles lógicos.
const MARGIN_LOGICAL: f64 = 12.0;

/// Capa de la ventana. Se guarda en la configuración (`settings.rs`). Debe coincidir con
/// `LayerMode` en `src/ipc/types.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LayerMode {
    /// Detrás de todas las ventanas (capa de escritorio).
```

**DESPUÉS:**

```rust
/// Label de la ventana del widget (debe coincidir con `tauri.conf.json`).
pub const WIDGET_LABEL: &str = "widget";
/// Label de la ventana de configuración (se crea bajo demanda).
pub const SETTINGS_LABEL: &str = "settings";

/// Margen entre la ventana y los bordes del área de trabajo, en píxeles lógicos.
const MARGIN_LOGICAL: f64 = 12.0;

/// Capa de la ventana. Se guarda en la configuración (`settings.rs`). El tipo de
/// TypeScript se genera en `src/ipc/bindings/LayerMode.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum LayerMode {
    /// Detrás de todas las ventanas (capa de escritorio).
```

**Cambio 3** (líneas 99-102 del archivo actual)

**ANTES:**

```rust
}

#[cfg(test)]
mod tests {
```

**DESPUÉS:**

```rust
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
```


**Por qué:** Instancia única: si existe se restaura y enfoca; si no, se crea con decoraciones y comparte `index.html`. `open_settings` es `async` porque crear una ventana desde un comando síncrono bloquea en Windows.

### Paso 5: `WatchedRepo` con `TS` y `SettingsState::current`

**Archivo:** `src-tauri/src/settings.rs`
**Líneas:** `WatchedRepo`, `impl SettingsState`
**Resuelve:** G12

**Cambio 1** (líneas 13-16 del archivo actual)

**ANTES:**

```rust
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::bitbucket::{validate_slug, validate_uuid};
```

**DESPUÉS:**

```rust
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::bitbucket::{validate_slug, validate_uuid};
```

**Cambio 2** (líneas 43-48 del archivo actual)

**ANTES:**

```rust

/// Repositorio en el que se buscan PRs donde el usuario es revisor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchedRepo {
    /// Slug del workspace.
```

**DESPUÉS:**

```rust

/// Repositorio en el que se buscan PRs donde el usuario es revisor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WatchedRepo {
    /// Slug del workspace.
```

**Cambio 3** (líneas 174-177 del archivo actual)

**ANTES:**

```rust
            unreadable,
        }
    }
```

**DESPUÉS:**

```rust
            unreadable,
        }
    }

    /// Copia de la configuración actual.
    pub fn current(&self) -> Settings {
        self.lock().clone()
    }
```


**Por qué:** Los comandos necesitan una copia de la configuración completa (cuenta, repos, intervalo).

### Paso 6: Enums del tracker con `TS`

**Archivo:** `src-tauri/src/tracker/model.rs`
**Líneas:** `CardState`, `BuildSummary`, `Role`
**Resuelve:** G12

**Cambio 1** (líneas 8-11 del archivo actual)

**ANTES:**

```rust
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::bitbucket::validate_uuid;
```

**DESPUÉS:**

```rust
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::bitbucket::validate_uuid;
```

**Cambio 2** (líneas 30-35 del archivo actual)

**ANTES:**

```rust

/// Estado de una tarjeta. Los mergeados no tienen tarjeta: se eliminan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CardState {
    /// Abierto.
```

**DESPUÉS:**

```rust

/// Estado de una tarjeta. Los mergeados no tienen tarjeta: se eliminan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[ts(export)]
pub enum CardState {
    /// Abierto.
```

**Cambio 3** (líneas 49-54 del archivo actual)

**ANTES:**

```rust

/// Resumen de los builds del último commit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BuildSummary {
    /// Sin builds.
```

**DESPUÉS:**

```rust

/// Resumen de los builds del último commit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[ts(export)]
pub enum BuildSummary {
    /// Sin builds.
```

**Cambio 4** (líneas 67-72 del archivo actual)

**ANTES:**

```rust

/// Rol del usuario en un PR.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// Lo creó.
```

**DESPUÉS:**

```rust

/// Rol del usuario en un PR.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Role {
    /// Lo creó.
```


**Por qué:** Forman parte de `PrCard`.

### Paso 7: `PrCard` y `Approvals` con `TS`

**Archivo:** `src-tauri/src/tracker/view.rs`
**Líneas:** `Approvals`, `PrCard`
**Resuelve:** G12, G13

**Cambio 1** (líneas 4-7 del archivo actual)

**ANTES:**

```rust
use chrono::{DateTime, Utc};
use serde::Serialize;

use super::model::{BuildSummary, CardState, PrKey, Role, TrackedPr, TrackerState};
```

**DESPUÉS:**

```rust
use chrono::{DateTime, Utc};
use serde::Serialize;
use ts_rs::TS;

use super::model::{BuildSummary, CardState, PrKey, Role, TrackedPr, TrackerState};
```

**Cambio 2** (líneas 9-13 del archivo actual)

**ANTES:**

```rust

/// Aprobaciones de una tarjeta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Approvals {
    /// Revisores que aprobaron.
```

**DESPUÉS:**

```rust

/// Aprobaciones de una tarjeta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Approvals {
    /// Revisores que aprobaron.
```

**Cambio 3** (líneas 18-27 del archivo actual)

**ANTES:**

```rust

/// Una tarjeta del widget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrCard {
    /// Clave estable (la que reciben `set_collapsed`, `remove_pr` y `open_pr`).
    pub key: PrKey,
    /// Número del PR.
    pub id: u64,
    /// `"{workspace}/{slug}"`.
```

**DESPUÉS:**

```rust

/// Una tarjeta del widget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PrCard {
    /// Clave estable (la que reciben `set_collapsed`, `remove_pr` y `open_pr`).
    pub key: PrKey,
    /// Número del PR. En JSON es un `number` (los ids de PR son chicos).
    #[ts(type = "number")]
    pub id: u64,
    /// `"{workspace}/{slug}"`.
```


**Por qué:** `id` es `u64` en Rust: sin `#[ts(type = "number")]` saldría `bigint`, que no es lo que llega por JSON.

### Paso 8: `TrackerStore::reconcile_if` (reemplaza a `reconcile`)

**Archivo:** `src-tauri/src/tracker/store.rs`
**Líneas:** `reconcile` → `reconcile_if` y su test
**Resuelve:** G2, G3

**Cambio 1** (líneas 67-84 del archivo actual)

**ANTES:**

```rust

    /// Aplica un ciclo del poller ([`reconcile::reconcile`]) **sobre el estado actual**,
    /// dentro del lock, y lo guarda. Es la forma de usarlo desde el poller: reconciliar sobre
    /// una copia tomada antes de las requests y después reemplazar el estado pisaría lo que
    /// el usuario colapsó o quitó mientras tanto. Si el guardado falla no cambia nada y el
    /// ciclo siguiente vuelve a producir los mismos eventos.
    pub fn reconcile(
        &self,
        obs: &Observation,
        lookups: &HashMap<PrKey, LookupResult>,
        builds: &HashMap<PrKey, BuildSummary>,
    ) -> AppResult<Vec<TrackerEvent>> {
        self.update(|state| {
            let reconciled = reconcile::reconcile(state, obs, lookups, builds);
            *state = reconciled.state;
            Ok(reconciled.events)
        })
    }
```

**DESPUÉS:**

```rust

    /// Aplica un ciclo del poller ([`reconcile::reconcile`]) **sobre el estado actual**,
    /// dentro del lock, y lo guarda; solo si `still_valid()` es verdadero **con el lock
    /// tomado** (si no, devuelve `None` sin tocar nada).
    ///
    /// - Reconciliar sobre una copia tomada antes de las requests y después reemplazar el
    ///   estado pisaría lo que el usuario colapsó o quitó mientras tanto.
    /// - El poller usa `still_valid` para descartar un ciclo cuyas credenciales cambiaron
    ///   mientras corría: el chequeo y la escritura no se pueden intercalar con el vaciado
    ///   del tracker que hace `save_credentials`.
    /// - Si el guardado falla no cambia nada y el ciclo siguiente vuelve a producir los
    ///   mismos eventos.
    pub fn reconcile_if(
        &self,
        still_valid: impl FnOnce() -> bool,
        obs: &Observation,
        lookups: &HashMap<PrKey, LookupResult>,
        builds: &HashMap<PrKey, BuildSummary>,
    ) -> AppResult<Option<Vec<TrackerEvent>>> {
        self.update(|state| {
            if !still_valid() {
                return Ok(None);
            }
            let reconciled = reconcile::reconcile(state, obs, lookups, builds);
            *state = reconciled.state;
            Ok(Some(reconciled.events))
        })
    }
```

**Cambio 2** (líneas 157-164 del archivo actual)

**ANTES:**

```rust

        let events = store
            .reconcile(&obs, &HashMap::new(), &HashMap::new())
            .unwrap();

        assert!(events.is_empty());
        assert!(before_requests.prs[&key].hidden.is_none());
        let reloaded = TrackerStore::load(path).snapshot();
```

**DESPUÉS:**

```rust

        let events = store
            .reconcile_if(|| true, &obs, &HashMap::new(), &HashMap::new())
            .unwrap();

        assert_eq!(events, Some(Vec::new()));
        assert!(before_requests.prs[&key].hidden.is_none());
        let reloaded = TrackerStore::load(path).snapshot();
```

**Cambio 3** (líneas 168-171 del archivo actual)

**ANTES:**

```rust
        );
        assert!(reloaded.synced_once);
    }
```

**DESPUÉS:**

```rust
        );
        assert!(reloaded.synced_once);
    }

    #[test]
    fn reconcile_if_no_toca_nada_si_ya_no_es_valido() {
        let (_dir, path) = tracker_path();
        let store = TrackerStore::load(path.clone());

        let result = store
            .reconcile_if(
                || false,
                &Observation::default(),
                &HashMap::new(),
                &HashMap::new(),
            )
            .unwrap();

        assert_eq!(result, None);
        assert!(!store.snapshot().synced_once);
        assert!(!path.exists());
    }
```


**Por qué:** **Cambio respecto de la revisión:** la revisión decía usar `TrackerStore::reconcile`. Hace falta además comprobar, **con el lock tomado**, que las credenciales no cambiaron mientras corría el ciclo: si no, un ciclo con el token viejo podría escribir después de que `save_credentials` vació el tracker. `reconcile` quedó sin uso (clippy `dead_code`) y se quitó; su test pasa a `reconcile_if`.

### Paso 9: DTOs del IPC

**Archivo:** `src-tauri/src/dto.rs`
**Líneas:** 1-311 (nuevo)
**Resuelve:** G6, G12, G19

**DESPUÉS (archivo completo):**

```rust
//! Tipos que cruzan el IPC. Se serializan en camelCase y sus tipos de TypeScript se
//! generan en `src/ipc/bindings/` al correr `cargo test` (no editarlos a mano).
//!
//! Los modelos de la API de Bitbucket (`bitbucket::models`) no cruzan tal cual: están en
//! snake_case y traen campos que el frontend no necesita.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::bitbucket::models::{Repository, RepositoryPage, Workspace};
use crate::bitbucket::split_full_name;
use crate::settings::{MAX_WATCHED_REPOS, POLL_INTERVALS_MINUTES, Settings, WatchedRepo};
use crate::tracker::view::PrCard;
use crate::window::LayerMode;

/// Fase de la sincronización.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SyncPhase {
    /// Falta el token o la cuenta.
    Unconfigured,
    /// Hay un ciclo en curso.
    Syncing,
    /// El último ciclo terminó bien (puede haber fuentes con error, ver `message`).
    Idle,
    /// Sin conexión con Bitbucket.
    Offline,
    /// Se agotó la cuota de la API.
    RateLimited,
    /// Bitbucket rechazó el token: no se reintenta hasta guardar uno nuevo.
    Unauthorized,
    /// Otro error (Bitbucket no disponible, llavero, disco).
    Error,
}

/// Estado de la sincronización.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SyncStatus {
    /// Fase actual.
    pub phase: SyncPhase,
    /// Último ciclo que terminó bien.
    pub last_sync_at: Option<DateTime<Utc>>,
    /// Próximo ciclo programado (`None`: espera una acción del usuario).
    pub next_sync_at: Option<DateTime<Utc>>,
    /// Mensaje para el usuario (nunca incluye secretos).
    pub message: Option<String>,
}

impl SyncStatus {
    /// Estado inicial, antes del primer ciclo.
    pub fn initial() -> Self {
        Self {
            phase: SyncPhase::Syncing,
            last_sync_at: None,
            next_sync_at: None,
            message: None,
        }
    }
}

/// Todo lo que muestra el widget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Snapshot {
    /// Tarjetas visibles, ya ordenadas.
    pub cards: Vec<PrCard>,
    /// Estado de la sincronización.
    pub sync: SyncStatus,
    /// Días hasta el vencimiento del token que indicó el usuario (negativo si ya venció).
    pub token_expires_in_days: Option<i32>,
}

/// Cuenta configurada (nunca el token).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AccountInfo {
    /// Si hay una cuenta configurada.
    pub configured: bool,
    /// Nombre visible de la cuenta.
    pub display_name: Option<String>,
    /// Vencimiento del token que indicó el usuario.
    pub token_expires_on: Option<NaiveDate>,
}

impl From<&Settings> for AccountInfo {
    fn from(settings: &Settings) -> Self {
        Self {
            configured: settings.account.is_some(),
            display_name: settings
                .account
                .as_ref()
                .map(|account| account.display_name.clone()),
            token_expires_on: settings.token_expires_on,
        }
    }
}

/// Configuración no secreta que ve la ventana de configuración.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SettingsView {
    /// Capa del widget.
    pub layer: LayerMode,
    /// Minutos entre sincronizaciones.
    pub poll_interval_minutes: u32,
    /// Intervalos permitidos.
    pub poll_intervals: Vec<u32>,
    /// Repositorios seguidos como revisor.
    pub watched_repos: Vec<WatchedRepo>,
    /// Máximo de repositorios seguidos.
    pub max_watched_repos: u32,
}

impl From<&Settings> for SettingsView {
    fn from(settings: &Settings) -> Self {
        Self {
            layer: settings.layer,
            poll_interval_minutes: settings.poll_interval_minutes,
            poll_intervals: POLL_INTERVALS_MINUTES.to_vec(),
            watched_repos: settings.watched_repos.clone(),
            max_watched_repos: u32::try_from(MAX_WATCHED_REPOS).unwrap_or(u32::MAX),
        }
    }
}

/// Cambios de configuración desde la ventana de configuración. Solo lo que se envía
/// cambia; se valida entero antes de guardar.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct SettingsPatch {
    /// Minutos entre sincronizaciones.
    #[ts(optional)]
    pub poll_interval_minutes: Option<u32>,
    /// Repositorios seguidos (reemplaza la lista).
    #[ts(optional)]
    pub watched_repos: Option<Vec<WatchedRepo>>,
}

impl SettingsPatch {
    /// Aplica el parche sobre `settings`.
    pub fn apply(self, settings: &mut Settings) {
        if let Some(minutes) = self.poll_interval_minutes {
            settings.poll_interval_minutes = minutes;
        }
        if let Some(repos) = self.watched_repos {
            settings.watched_repos = repos;
        }
    }
}

/// Workspace para el selector.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WorkspaceOption {
    /// UUID con llaves.
    pub uuid: String,
    /// Slug.
    pub slug: String,
}

impl From<Workspace> for WorkspaceOption {
    fn from(workspace: Workspace) -> Self {
        Self {
            uuid: workspace.uuid,
            slug: workspace.slug,
        }
    }
}

/// Repositorio del buscador, listo para guardarse como [`WatchedRepo`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RepoOption {
    /// UUID con llaves.
    pub uuid: String,
    /// Slug del workspace.
    pub workspace: String,
    /// Slug del repositorio.
    pub slug: String,
    /// Nombre visible.
    pub name: String,
    /// `"{workspace}/{slug}"`.
    pub full_name: String,
}

impl RepoOption {
    /// Convierte un repositorio de la API. El workspace sale de `full_name`; si no se
    /// puede validar, se usa el workspace de la búsqueda.
    pub fn from_api(repo: Repository, searched_workspace: &str) -> Self {
        let workspace = split_full_name(&repo.full_name)
            .map_or(searched_workspace, |(workspace, _)| workspace)
            .to_owned();
        Self {
            uuid: repo.uuid,
            workspace,
            slug: repo.slug,
            name: repo.name,
            full_name: repo.full_name,
        }
    }
}

/// Una página del buscador de repositorios.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RepoSearchPage {
    /// Resultados.
    pub values: Vec<RepoOption>,
    /// Número de página (desde 1).
    pub page: u32,
    /// Si hay una página siguiente.
    pub has_next: bool,
    /// Total de resultados, si la API lo informa.
    pub size: Option<u32>,
}

impl RepoSearchPage {
    /// Convierte una página de la API.
    pub fn from_api(page: RepositoryPage, searched_workspace: &str) -> Self {
        Self {
            values: page
                .values
                .into_iter()
                .map(|repo| RepoOption::from_api(repo, searched_workspace))
                .collect(),
            page: page.page,
            has_next: page.has_next,
            size: page.size,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Account;

    #[test]
    fn el_parche_solo_cambia_lo_enviado() {
        let mut settings = Settings::default();
        let patch: SettingsPatch =
            serde_json::from_value(serde_json::json!({"pollIntervalMinutes": 5})).unwrap();

        patch.apply(&mut settings);

        assert_eq!(settings.poll_interval_minutes, 5);
        assert!(settings.watched_repos.is_empty());
    }

    #[test]
    fn el_parche_rechaza_campos_desconocidos() {
        let result = serde_json::from_value::<SettingsPatch>(serde_json::json!({"layer": "top"}));

        assert!(result.is_err());
    }

    #[test]
    fn account_info_nunca_incluye_el_token() {
        let settings = Settings {
            account: Some(Account {
                uuid: "{00000000-0000-4000-8000-000000000001}".into(),
                display_name: "Ana Pérez".into(),
            }),
            ..Settings::default()
        };

        let json = serde_json::to_value(AccountInfo::from(&settings)).unwrap();

        assert_eq!(
            json,
            serde_json::json!({"configured": true, "displayName": "Ana Pérez", "tokenExpiresOn": null})
        );
    }

    #[test]
    fn repo_option_toma_el_workspace_de_full_name() {
        let repo = Repository {
            uuid: "{00000000-0000-4000-8000-0000000000a1}".into(),
            slug: "web".into(),
            name: "Web".into(),
            full_name: "acme/web".into(),
        };

        let option = RepoOption::from_api(repo, "otro");

        assert_eq!(option.workspace, "acme");
        assert_eq!(
            serde_json::to_value(&option).unwrap()["fullName"],
            "acme/web"
        );
    }

    #[test]
    fn sync_phase_en_snake_case() {
        assert_eq!(
            serde_json::to_value(SyncPhase::RateLimited).unwrap(),
            "rate_limited"
        );
    }
}
```

**Por qué:** Tipos camelCase que cruzan el IPC, separados de los modelos de la API. `SettingsPatch` usa `deny_unknown_fields` y solo acepta intervalo y repos; `apply` valida con `Settings::validate` antes de guardar.

### Paso 10: Poller

**Archivo:** `src-tauri/src/poller.rs`
**Líneas:** 1-898 (nuevo)
**Resuelve:** G1, G2, G3, G4, G8, G19, G21, G22, G23

**DESPUÉS (archivo completo):**

```rust
//! Sincronización con Bitbucket. Un único loop, así que nunca corren dos ciclos a la vez.
//! Cada `poll_interval_minutes` trae los PRs, reconcilia el tracker, lo guarda y emite
//! `snapshot://updated`. `refresh_now` y los cambios de configuración lo despiertan.
//!
//! Errores:
//! - 401 o token inválido: se detiene hasta que se guarde un token nuevo o se pida
//!   actualizar.
//! - 429: backoff 2× (desde 1 min, máximo 30 min), respetando `Retry-After`.
//! - Red, 5xx u otros: backoff 2× desde 30 s, con tope en el intervalo.
//!
//! Un error en una sola fuente (un workspace o un repo) no corta el ciclo: esa fuente
//! queda como "no cubierta" y el tracker no toca sus PRs.
//!
//! La espera se hace en tramos de 30 s contra una hora de reloj de pared: así, al salir
//! de una suspensión, el ciclo corre enseguida en lugar de esperar el intervalo completo.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use chrono::{DateTime, Local, NaiveDate, Utc};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tokio::sync::Notify;

use crate::bitbucket::client::BitbucketClient;
use crate::bitbucket::models::PullRequestState;
use crate::credentials::{CredentialStore, KeyringStore};
use crate::dto::{Snapshot, SyncPhase, SyncStatus};
use crate::error::{AppError, AppResult};
use crate::settings::{SettingsState, WatchedRepo};
use crate::tracker::model::pr_key;
use crate::tracker::reconcile::{
    LookupResult, Observation, needs_build_refresh, pending_lookups, summarize_builds,
};
use crate::tracker::store::TrackerStore;
use crate::tracker::view;

/// Evento con el snapshot nuevo (payload: [`Snapshot`]).
pub const SNAPSHOT_EVENT: &str = "snapshot://updated";
/// Evento con la configuración nueva (payload: `SettingsView`).
pub const SETTINGS_EVENT: &str = "settings://updated";

/// Tramo máximo de espera (ver el comentario del módulo sobre la suspensión).
const WAIT_STEP: Duration = Duration::from_secs(30);
/// Primer reintento ante un error de red o de Bitbucket.
const RETRY_BASE: Duration = Duration::from_secs(30);
/// Primer reintento ante un 429.
const RATE_LIMIT_BASE: Duration = Duration::from_secs(60);
/// Espera máxima ante un 429 (también acota `Retry-After`).
const MAX_RATE_LIMIT_WAIT: Duration = Duration::from_secs(30 * 60);
/// Tope del exponente del backoff (evita desbordes).
const MAX_BACKOFF_EXPONENT: u32 = 10;
/// Mensaje cuando falta configurar el token.
const NOT_CONFIGURED_MESSAGE: &str =
    "Falta configurar el token de Bitbucket (botón Configuración).";

/// Cliente actual y su generación: cada cambio de credenciales la incrementa.
#[derive(Debug, Default)]
struct ClientSlot {
    generation: u64,
    client: Option<Arc<BitbucketClient>>,
}

/// Estado del poller compartido con los comandos.
#[derive(Debug)]
pub struct PollerState {
    wake: Notify,
    status: Mutex<SyncStatus>,
    client: Mutex<ClientSlot>,
}

impl Default for PollerState {
    fn default() -> Self {
        Self {
            wake: Notify::new(),
            status: Mutex::new(SyncStatus::initial()),
            client: Mutex::new(ClientSlot::default()),
        }
    }
}

impl PollerState {
    /// Despierta el loop: corre un ciclo ya, o apenas termine el que está en curso.
    pub fn wake(&self) {
        self.wake.notify_one();
    }

    /// Estado de la sincronización.
    pub fn status(&self) -> SyncStatus {
        lock(&self.status).clone()
    }

    fn update_status(&self, change: impl FnOnce(&mut SyncStatus)) {
        change(&mut lock(&self.status));
    }

    /// Descarta el cliente actual: el próximo uso crea otro con el token guardado. Se
    /// llama al guardar o borrar credenciales; un ciclo en curso con el cliente anterior
    /// se descarta al final (ver [`TrackerStore::reconcile_if`]).
    pub fn invalidate_client(&self) {
        let mut slot = lock(&self.client);
        slot.generation = slot.generation.wrapping_add(1);
        slot.client = None;
    }

    /// Cliente del token guardado y su generación. Se reutiliza entre ciclos para que
    /// sirva el caché ETag.
    pub fn client(
        &self,
        credentials: &dyn CredentialStore,
    ) -> AppResult<(Arc<BitbucketClient>, u64)> {
        let mut slot = lock(&self.client);
        if let Some(client) = &slot.client {
            return Ok((Arc::clone(client), slot.generation));
        }
        let token = credentials.load()?.ok_or(AppError::NotConfigured)?;
        let client = Arc::new(BitbucketClient::new(&token)?);
        slot.client = Some(Arc::clone(&client));
        Ok((client, slot.generation))
    }

    fn is_current(&self, generation: u64) -> bool {
        lock(&self.client).generation == generation
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Resultado de un ciclo, para decidir cuándo corre el siguiente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// Terminó (aunque haya fuentes con error).
    Synced,
    /// Falta el token o la cuenta.
    Unconfigured,
    /// Token rechazado.
    Unauthorized,
    /// 429.
    RateLimited { retry_after_secs: Option<u64> },
    /// Red, 5xx u otro error.
    Failed,
    /// Las credenciales cambiaron durante el ciclo: se repite enseguida.
    Superseded,
}

/// Cuánto esperar hasta el próximo ciclo. `failures` es la cantidad de fallos seguidos
/// (incluido este). `None`: no se reintenta solo (espera una acción del usuario).
pub(crate) fn next_delay(outcome: Outcome, interval: Duration, failures: u32) -> Option<Duration> {
    let factor = 1_u32 << failures.saturating_sub(1).min(MAX_BACKOFF_EXPONENT);
    match outcome {
        Outcome::Synced => Some(interval),
        Outcome::Superseded => Some(Duration::ZERO),
        Outcome::Unconfigured | Outcome::Unauthorized => None,
        Outcome::Failed => Some((RETRY_BASE * factor).min(interval.max(RETRY_BASE))),
        Outcome::RateLimited { retry_after_secs } => {
            let requested = Duration::from_secs(retry_after_secs.unwrap_or(0));
            Some(
                (RATE_LIMIT_BASE * factor)
                    .max(requested)
                    .min(MAX_RATE_LIMIT_WAIT),
            )
        }
    }
}

/// Clasifica un error que cortó el ciclo.
fn classify(err: &AppError) -> (Outcome, SyncPhase) {
    match err {
        AppError::NotConfigured => (Outcome::Unconfigured, SyncPhase::Unconfigured),
        AppError::Unauthorized(_) | AppError::InvalidToken(_) | AppError::MissingScopes(_) => {
            (Outcome::Unauthorized, SyncPhase::Unauthorized)
        }
        AppError::RateLimited { retry_after_secs } => (
            Outcome::RateLimited {
                retry_after_secs: *retry_after_secs,
            },
            SyncPhase::RateLimited,
        ),
        AppError::Network(_) | AppError::Timeout => (Outcome::Failed, SyncPhase::Offline),
        _ => (Outcome::Failed, SyncPhase::Error),
    }
}

/// Errores que cortan el ciclo entero: con ellos los datos parciales no sirven (o
/// gastarían cuota).
fn aborts_cycle(err: &AppError) -> bool {
    matches!(
        err,
        AppError::Unauthorized(_)
            | AppError::MissingScopes(_)
            | AppError::RateLimited { .. }
            | AppError::Network(_)
            | AppError::Timeout
    )
}

/// 403/404 en un listado: ya no hay acceso o no existe. La fuente cuenta como respondida
/// (sin PRs): sus PRs se consultan y, si tampoco hay acceso, se eliminan.
fn means_no_access(err: &AppError) -> bool {
    matches!(err, AppError::NotFound(_) | AppError::Forbidden(_))
}

/// Solo el código: el mensaje de la API puede nombrar repos de la empresa.
fn log_source_error(kind: &str, err: &AppError) {
    eprintln!(
        "[pr-widget] no se pudo actualizar un {kind}: {}",
        err.code()
    );
}

/// Resumen de un ciclo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CycleReport {
    /// Fuentes consultadas (workspaces + repos seguidos).
    pub sources: usize,
    /// Fuentes con error (incluidas las que respondieron 403/404).
    pub failed_sources: usize,
    /// Eventos de dominio producidos.
    pub events: usize,
}

/// Un ciclo completo:
/// 1. lista de workspaces;
/// 2. mis PRs por workspace;
/// 3. PRs donde soy revisor, por repo seguido;
/// 4. detalle de los que dejaron de aparecer;
/// 5. builds de los nuevos o cambiados;
/// 6. reconciliar y guardar.
///
/// Devuelve `Ok(None)` si `still_valid` dice que las credenciales cambiaron mientras
/// tanto: en ese caso no toca el tracker.
pub(crate) async fn run_cycle(
    client: &BitbucketClient,
    store: &TrackerStore,
    me: &str,
    watched: &[WatchedRepo],
    still_valid: impl FnOnce() -> bool,
) -> AppResult<Option<CycleReport>> {
    // Sin la lista de workspaces no se sabe qué fuentes respondieron: no se reconcilia.
    let workspaces = client.workspaces().await?;
    let mut obs = Observation {
        me: me.to_owned(),
        watched_repos: watched.iter().map(|repo| repo.uuid.clone()).collect(),
        ..Observation::default()
    };
    let mut failed_sources = 0;

    for workspace in &workspaces {
        match client.my_pull_requests(&workspace.slug, me).await {
            Ok(prs) => obs.authored.extend(prs),
            Err(err) if aborts_cycle(&err) => return Err(err),
            Err(err) => {
                failed_sources += 1;
                log_source_error("workspace", &err);
                if !means_no_access(&err) {
                    obs.failed_workspaces.insert(workspace.slug.clone());
                }
            }
        }
    }
    for repo in watched {
        match client
            .review_requests(&repo.workspace, &repo.slug, me)
            .await
        {
            Ok(prs) => obs.reviewing.extend(prs),
            Err(err) if aborts_cycle(&err) => return Err(err),
            Err(err) => {
                failed_sources += 1;
                log_source_error("repositorio", &err);
                if !means_no_access(&err) {
                    obs.failed_repos.insert(repo.uuid.clone());
                }
            }
        }
    }

    let state = store.snapshot();
    let mut lookups = HashMap::new();
    for lookup in pending_lookups(&state, &obs) {
        match client
            .pull_request(&lookup.workspace, &lookup.repo_slug, lookup.id)
            .await
        {
            Ok(pr) => {
                lookups.insert(lookup.key, LookupResult::Found(Box::new(pr)));
            }
            Err(err) if means_no_access(&err) => {
                lookups.insert(lookup.key, LookupResult::Gone);
            }
            Err(err) if aborts_cycle(&err) => return Err(err),
            // Sin resultado: el PR queda como estaba y se reintenta en el ciclo siguiente.
            Err(err) => log_source_error("PR", &err),
        }
    }

    let mut builds = HashMap::new();
    let mut seen = HashSet::new();
    for pr in obs.authored.iter().chain(&obs.reviewing) {
        let key = pr_key(&pr.destination.repository.uuid, pr.id);
        if pr.state != PullRequestState::Open
            || !seen.insert(key.clone())
            || !needs_build_refresh(&state, pr)
        {
            continue;
        }
        let Some((workspace, repo_slug)) = pr.destination.repository.workspace_and_slug() else {
            continue;
        };
        match client
            .pull_request_statuses(workspace, repo_slug, pr.id)
            .await
        {
            Ok(statuses) => {
                builds.insert(key, summarize_builds(&statuses));
            }
            Err(err) if aborts_cycle(&err) => return Err(err),
            // Se conserva el build anterior.
            Err(err) => log_source_error("build", &err),
        }
    }

    let Some(events) = store.reconcile_if(still_valid, &obs, &lookups, &builds)? else {
        return Ok(None);
    };
    Ok(Some(CycleReport {
        sources: workspaces.len() + watched.len(),
        failed_sources,
        events: events.len(),
    }))
}

/// Loop de sincronización. Se lanza una vez en `setup` y no termina.
pub async fn run<R: Runtime>(app: AppHandle<R>) {
    let mut failures = 0_u32;
    loop {
        let (outcome, phase, message) = sync_once(&app).await;
        failures = match outcome {
            Outcome::Failed | Outcome::RateLimited { .. } => failures.saturating_add(1),
            _ => 0,
        };
        let minutes = app.state::<SettingsState>().current().poll_interval_minutes;
        let interval = Duration::from_secs(u64::from(minutes) * 60);
        let next_at = next_delay(outcome, interval, failures).map(|delay| {
            Utc::now() + chrono::Duration::from_std(delay).unwrap_or(chrono::Duration::zero())
        });

        let poller = app.state::<PollerState>();
        poller.update_status(|status| {
            status.phase = phase;
            status.message = message;
            status.next_sync_at = next_at;
            if outcome == Outcome::Synced {
                status.last_sync_at = Some(Utc::now());
            }
        });
        emit_snapshot(&app);
        wait(&poller.wake, next_at).await;
    }
}

/// Un ciclo con el estado de la app: arma lo necesario, corre [`run_cycle`] y traduce
/// el resultado en fase y mensaje.
async fn sync_once<R: Runtime>(app: &AppHandle<R>) -> (Outcome, SyncPhase, Option<String>) {
    let poller = app.state::<PollerState>();
    let settings = app.state::<SettingsState>().current();
    let Some(account) = settings.account else {
        return (
            Outcome::Unconfigured,
            SyncPhase::Unconfigured,
            Some(NOT_CONFIGURED_MESSAGE.to_owned()),
        );
    };

    poller.update_status(|status| {
        status.phase = SyncPhase::Syncing;
        status.message = None;
    });
    emit_snapshot(app);

    let result = async {
        let (client, generation) = poller.client(&KeyringStore::new())?;
        let store = app.state::<TrackerStore>();
        run_cycle(
            &client,
            &store,
            &account.uuid,
            &settings.watched_repos,
            || poller.is_current(generation),
        )
        .await
    }
    .await;

    match result {
        Ok(Some(report)) => {
            eprintln!(
                "[pr-widget] sincronización: {} eventos, {} de {} fuentes con error",
                report.events, report.failed_sources, report.sources
            );
            let message = (report.failed_sources > 0).then(|| {
                format!(
                    "No se pudieron actualizar {} de {} fuentes; se reintenta en el próximo ciclo.",
                    report.failed_sources, report.sources
                )
            });
            (Outcome::Synced, SyncPhase::Idle, message)
        }
        Ok(None) => (Outcome::Superseded, SyncPhase::Syncing, None),
        Err(err) => {
            eprintln!("[pr-widget] sincronización fallida: {}", err.code());
            let (outcome, phase) = classify(&err);
            let message = if outcome == Outcome::Unconfigured {
                NOT_CONFIGURED_MESSAGE.to_owned()
            } else {
                err.to_string()
            };
            (outcome, phase, Some(message))
        }
    }
}

/// Espera hasta `until` (o hasta que despierten el loop), en tramos de [`WAIT_STEP`]
/// medidos contra el reloj de pared. `None`: espera solo a que lo despierten.
async fn wait(wake: &Notify, until: Option<DateTime<Utc>>) {
    let Some(until) = until else {
        wake.notified().await;
        return;
    };
    loop {
        // Si ya pasó (por ejemplo, al salir de una suspensión), `to_std` falla: cero.
        let remaining = (until - Utc::now()).to_std().unwrap_or(Duration::ZERO);
        if remaining.is_zero() {
            return;
        }
        tokio::select! {
            () = wake.notified() => return,
            () = tokio::time::sleep(remaining.min(WAIT_STEP)) => {}
        }
    }
}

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
        token_expires_in_days: token_expires_in_days(expires_on, Local::now().date_naive()),
    }
}

/// Emite el snapshot actual a todas las ventanas.
pub fn emit_snapshot<R: Runtime>(app: &AppHandle<R>) {
    if let Err(err) = app.emit(SNAPSHOT_EVENT, snapshot(app)) {
        eprintln!("[pr-widget] no se pudo emitir el snapshot: {err}");
    }
}

/// Días desde `today` hasta el vencimiento (negativo si ya venció).
pub fn token_expires_in_days(expires_on: Option<NaiveDate>, today: NaiveDate) -> Option<i32> {
    expires_on.map(|date| {
        let days = (date - today)
            .num_days()
            .clamp(i64::from(i32::MIN), i64::from(i32::MAX));
        i32::try_from(days).unwrap_or_default()
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use secrecy::SecretString;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::credentials::MemoryStore;
    use crate::tracker::model::test_support::{REPO_WEB, state_with, tracked};
    use crate::tracker::model::{BuildSummary, TRACKER_FILE, TrackerState};

    const ME: &str = "{00000000-0000-4000-8000-000000000001}";
    const ME_PATH: &str = "%7B00000000-0000-4000-8000-000000000001%7D";

    fn client(server: &MockServer) -> BitbucketClient {
        BitbucketClient::for_tests(
            &SecretString::from("token-de-prueba"),
            &format!("{}/2.0/", server.uri()),
            Duration::from_secs(5),
        )
    }

    fn store() -> (tempfile::TempDir, PathBuf, TrackerStore) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(TRACKER_FILE);
        let store = TrackerStore::load(path.clone());
        (dir, path, store)
    }

    fn set_state(store: &TrackerStore, state: TrackerState) {
        store
            .update(|current| {
                *current = state;
                Ok(())
            })
            .unwrap();
    }

    fn watched_web() -> Vec<WatchedRepo> {
        vec![WatchedRepo {
            workspace: "acme".into(),
            slug: "web".into(),
            uuid: REPO_WEB.into(),
            full_name: "acme/web".into(),
        }]
    }

    fn pr_json(id: u64, author: &str, updated: &str) -> serde_json::Value {
        serde_json::json!({
            "id": id,
            "title": format!("PR {id}"),
            "state": "OPEN",
            "author": {"uuid": author, "display_name": "Ana Pérez"},
            "source": {"branch": {"name": "feature/x"}},
            "destination": {
                "branch": {"name": "main"},
                "repository": {"uuid": REPO_WEB, "full_name": "acme/web", "name": "Web"}
            },
            "created_on": "2026-12-01T10:00:00+00:00",
            "updated_on": updated,
            "links": {"html": {"href": format!("https://bitbucket.org/acme/web/pull-requests/{id}")}},
            "participants": []
        })
    }

    fn page(values: Vec<serde_json::Value>) -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_json(serde_json::json!({ "values": values }))
    }

    async fn mount_workspaces(server: &MockServer) {
        Mock::given(path("/2.0/user/workspaces"))
            .respond_with(page(vec![serde_json::json!({
                "workspace": {"uuid": "{00000000-0000-4000-8000-0000000000f1}", "slug": "acme"}
            })]))
            .mount(server)
            .await;
    }

    async fn mount_mine(server: &MockServer, response: ResponseTemplate) {
        Mock::given(path(format!("/2.0/workspaces/acme/pullrequests/{ME_PATH}")))
            .respond_with(response)
            .mount(server)
            .await;
    }

    async fn mount_reviewing(server: &MockServer, response: ResponseTemplate) {
        Mock::given(path("/2.0/repositories/acme/web/pullrequests"))
            .respond_with(response)
            .mount(server)
            .await;
    }

    #[tokio::test]
    async fn ciclo_completo_trae_mis_prs_los_de_revisor_y_sus_builds() {
        let server = MockServer::start().await;
        mount_workspaces(&server).await;
        mount_mine(
            &server,
            page(vec![pr_json(7, ME, "2026-12-09T12:00:00+00:00")]),
        )
        .await;
        mount_reviewing(
            &server,
            page(vec![pr_json(
                8,
                "{00000000-0000-4000-8000-000000000002}",
                "2026-12-09T12:00:00+00:00",
            )]),
        )
        .await;
        for id in [7, 8] {
            Mock::given(path(format!(
                "/2.0/repositories/acme/web/pullrequests/{id}/statuses"
            )))
            .respond_with(page(vec![
                serde_json::json!({"state": "SUCCESSFUL", "key": "ci"}),
            ]))
            .expect(1)
            .mount(&server)
            .await;
        }
        let (_dir, _path, store) = store();

        let report = run_cycle(&client(&server), &store, ME, &watched_web(), || true)
            .await
            .unwrap()
            .unwrap();

        assert_eq!(
            report,
            CycleReport {
                sources: 2,
                failed_sources: 0,
                events: 2
            }
        );
        let state = store.snapshot();
        let mine = &state.prs[&pr_key(REPO_WEB, 7)];
        assert!(mine.is_author);
        assert_eq!(mine.build, BuildSummary::Successful);
        assert!(state.prs[&pr_key(REPO_WEB, 8)].is_reviewer);
        assert!(state.synced_once);
    }

    #[tokio::test]
    async fn sin_cambios_no_vuelve_a_pedir_builds() {
        let server = MockServer::start().await;
        mount_workspaces(&server).await;
        mount_mine(&server, page(vec![])).await;
        mount_reviewing(
            &server,
            page(vec![pr_json(
                1,
                "{00000000-0000-4000-8000-000000000002}",
                "2026-12-09T12:00:00+00:00",
            )]),
        )
        .await;
        Mock::given(path("/2.0/repositories/acme/web/pullrequests/1/statuses"))
            .respond_with(page(vec![]))
            .expect(0)
            .mount(&server)
            .await;
        let (_dir, _path, store) = store();
        // `tracked` usa el mismo updated_on (2026-12-09T12:00:00Z) y un build ya resuelto.
        let mut pr = tracked(REPO_WEB, 1, 0);
        pr.build = BuildSummary::Successful;
        set_state(&store, state_with(vec![pr]));

        run_cycle(&client(&server), &store, ME, &watched_web(), || true)
            .await
            .unwrap()
            .unwrap();

        assert_eq!(
            store.snapshot().prs[&pr_key(REPO_WEB, 1)].build,
            BuildSummary::Successful
        );
    }

    #[tokio::test]
    async fn si_falla_un_repo_sus_prs_no_se_tocan_ni_se_consultan() {
        let server = MockServer::start().await;
        mount_workspaces(&server).await;
        mount_mine(&server, page(vec![])).await;
        mount_reviewing(&server, ResponseTemplate::new(500)).await;
        Mock::given(path("/2.0/repositories/acme/web/pullrequests/1"))
            .respond_with(ResponseTemplate::new(200))
            .expect(0)
            .mount(&server)
            .await;
        let (_dir, _path, store) = store();
        let before = state_with(vec![tracked(REPO_WEB, 1, 0)]);
        set_state(&store, before.clone());

        let report = run_cycle(&client(&server), &store, ME, &watched_web(), || true)
            .await
            .unwrap()
            .unwrap();

        assert_eq!(report.failed_sources, 1);
        assert_eq!(store.snapshot().prs, before.prs);
    }

    #[tokio::test]
    async fn un_pr_sin_acceso_se_elimina() {
        let server = MockServer::start().await;
        mount_workspaces(&server).await;
        mount_mine(&server, page(vec![])).await;
        mount_reviewing(&server, page(vec![])).await;
        Mock::given(path("/2.0/repositories/acme/web/pullrequests/1"))
            .respond_with(ResponseTemplate::new(404))
            .expect(1)
            .mount(&server)
            .await;
        let (_dir, _path, store) = store();
        set_state(&store, state_with(vec![tracked(REPO_WEB, 1, 0)]));

        let report = run_cycle(&client(&server), &store, ME, &watched_web(), || true)
            .await
            .unwrap()
            .unwrap();

        assert_eq!(report.events, 1);
        assert!(store.snapshot().prs.is_empty());
    }

    #[tokio::test]
    async fn un_401_corta_el_ciclo_sin_tocar_el_tracker() {
        let server = MockServer::start().await;
        mount_workspaces(&server).await;
        mount_mine(&server, ResponseTemplate::new(401)).await;
        let (_dir, path, store) = store();

        let err = run_cycle(&client(&server), &store, ME, &watched_web(), || true)
            .await
            .unwrap_err();

        assert_eq!(err.code(), "unauthorized");
        assert!(!store.snapshot().synced_once);
        assert!(!path.exists());
    }

    #[tokio::test]
    async fn si_falla_la_lista_de_workspaces_no_se_reconcilia() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(503))
            .mount(&server)
            .await;
        let (_dir, _path, store) = store();

        let err = run_cycle(&client(&server), &store, ME, &[], || true)
            .await
            .unwrap_err();

        assert_eq!(err.code(), "server_error");
        assert!(!store.snapshot().synced_once);
    }

    #[tokio::test]
    async fn si_cambiaron_las_credenciales_se_descarta_el_ciclo() {
        let server = MockServer::start().await;
        mount_workspaces(&server).await;
        mount_mine(
            &server,
            page(vec![pr_json(7, ME, "2026-12-09T12:00:00+00:00")]),
        )
        .await;
        Mock::given(path("/2.0/repositories/acme/web/pullrequests/7/statuses"))
            .respond_with(page(vec![]))
            .mount(&server)
            .await;
        let (_dir, _path, store) = store();

        let result = run_cycle(&client(&server), &store, ME, &[], || false)
            .await
            .unwrap();

        assert_eq!(result, None);
        assert!(store.snapshot().prs.is_empty());
    }

    #[test]
    fn retardos_por_resultado() {
        let interval = Duration::from_secs(120);
        let secs = |s: u64| Some(Duration::from_secs(s));

        assert_eq!(next_delay(Outcome::Synced, interval, 0), Some(interval));
        assert_eq!(next_delay(Outcome::Superseded, interval, 0), secs(0));
        assert_eq!(next_delay(Outcome::Unauthorized, interval, 0), None);
        assert_eq!(next_delay(Outcome::Unconfigured, interval, 0), None);
        // Red/5xx: 30 s, 60 s y tope en el intervalo.
        assert_eq!(next_delay(Outcome::Failed, interval, 1), secs(30));
        assert_eq!(next_delay(Outcome::Failed, interval, 2), secs(60));
        assert_eq!(next_delay(Outcome::Failed, interval, 9), secs(120));
        // 429: 1 min, 2 min..., `Retry-After` si es mayor, tope de 30 min.
        let limited = |retry_after_secs| Outcome::RateLimited { retry_after_secs };
        assert_eq!(next_delay(limited(None), interval, 1), secs(60));
        assert_eq!(next_delay(limited(None), interval, 2), secs(120));
        assert_eq!(next_delay(limited(Some(300)), interval, 1), secs(300));
        assert_eq!(
            next_delay(limited(Some(999_999_999)), interval, 1),
            secs(1800)
        );
        assert_eq!(next_delay(limited(None), interval, 50), secs(1800));
    }

    #[test]
    fn clasificacion_de_errores() {
        assert_eq!(
            classify(&AppError::Unauthorized(String::new())),
            (Outcome::Unauthorized, SyncPhase::Unauthorized)
        );
        assert_eq!(
            classify(&AppError::InvalidToken("x")),
            (Outcome::Unauthorized, SyncPhase::Unauthorized)
        );
        assert_eq!(
            classify(&AppError::Timeout),
            (Outcome::Failed, SyncPhase::Offline)
        );
        assert_eq!(
            classify(&AppError::Server(502)),
            (Outcome::Failed, SyncPhase::Error)
        );
        assert_eq!(
            classify(&AppError::NotConfigured),
            (Outcome::Unconfigured, SyncPhase::Unconfigured)
        );
    }

    #[test]
    fn dias_hasta_el_vencimiento() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();

        assert_eq!(token_expires_in_days(None, today), None);
        assert_eq!(
            token_expires_in_days(NaiveDate::from_ymd_opt(2026, 12, 23), today),
            Some(14)
        );
        assert_eq!(
            token_expires_in_days(NaiveDate::from_ymd_opt(2026, 12, 8), today),
            Some(-1)
        );
    }

    #[test]
    fn el_cliente_se_reutiliza_hasta_invalidarlo() {
        let poller = PollerState::default();
        let credentials = MemoryStore::default();

        assert_eq!(
            poller.client(&credentials).unwrap_err().code(),
            "not_configured"
        );
        credentials
            .save(&SecretString::from("token-de-prueba"))
            .unwrap();
        let (first, generation) = poller.client(&credentials).unwrap();
        let (second, same_generation) = poller.client(&credentials).unwrap();
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(generation, same_generation);
        assert!(poller.is_current(generation));

        poller.invalidate_client();

        assert!(!poller.is_current(generation));
        let (third, _) = poller.client(&credentials).unwrap();
        assert!(!Arc::ptr_eq(&first, &third));
    }

    /// Un ciclo contra la API real con el token de la variable de entorno
    /// `BITBUCKET_API_TOKEN` (nunca se imprime). Muestra solo conteos. Se corre a mano:
    /// `cargo test -- --ignored poller_real --nocapture`.
    #[tokio::test]
    #[ignore = "usa la API real y un token personal"]
    async fn poller_real_trae_mis_prs() {
        let token = std::env::var("BITBUCKET_API_TOKEN")
            .ok()
            .and_then(|raw| crate::credentials::parse_token(&raw).ok())
            .expect("falta BITBUCKET_API_TOKEN o no es válido");
        let client = BitbucketClient::new(&token).unwrap();
        let me = client.verify_token().await.unwrap();
        let (_dir, _path, store) = store();

        let report = run_cycle(&client, &store, &me.uuid, &[], || true)
            .await
            .unwrap()
            .unwrap();

        println!(
            "fuentes: {}, con error: {}, tarjetas: {}",
            report.sources,
            report.failed_sources,
            view::cards(&store.snapshot()).len()
        );
    }

    #[tokio::test]
    async fn wait_vuelve_enseguida_si_la_hora_ya_paso_o_si_lo_despiertan() {
        let notify = Notify::new();

        tokio::time::timeout(
            Duration::from_secs(1),
            wait(&notify, Some(Utc::now() - chrono::Duration::minutes(5))),
        )
        .await
        .expect("la hora ya pasó: no espera");

        notify.notify_one();
        tokio::time::timeout(Duration::from_secs(1), wait(&notify, None))
            .await
            .expect("despertado: no espera");
    }
}
```

**Por qué:** Un solo loop: `sync_once` → retardo puro (`next_delay`) → estado → emitir → `wait` en tramos de 30 s contra la hora de pared (suspensión). Cliente reutilizado por generación (ETag). `run_cycle` es independiente de Tauri y se prueba con wiremock; los logs solo muestran códigos. Incluye el test `#[ignore] poller_real_trae_mis_prs` contra la API real (imprime solo conteos).

### Paso 11: Comandos IPC

**Archivo:** `src-tauri/src/commands.rs`
**Líneas:** 1-270 (reescrito; antes 28 líneas)
**Resuelve:** G5, G6, G7, G8, G9, G18

**ANTES (archivo completo):**

```rust
//! Comandos IPC. Cada uno necesita su permiso `allow-<comando>` en la capability de
//! la ventana que lo usa (ver `build.rs` y `capabilities/`).

use tauri::{AppHandle, State};

use crate::error::AppResult;
use crate::settings::SettingsState;
use crate::window::{self, LayerMode};

/// Devuelve la capa guardada de la ventana del widget.
#[tauri::command]
pub fn get_layer_mode(settings: State<'_, SettingsState>) -> LayerMode {
    settings.layer()
}

/// Cambia la capa de la ventana del widget. Primero se guarda en la configuración y
/// después se aplica: si guardar falla, no cambia nada; si falla la ventana, la capa
/// guardada se vuelve a aplicar cuando el widget pierde el foco.
#[tauri::command]
pub fn set_layer_mode(
    app: AppHandle,
    settings: State<'_, SettingsState>,
    mode: LayerMode,
) -> AppResult<()> {
    settings.update(|settings| settings.layer = mode)?;
    let widget = window::widget_window(&app)?;
    window::apply_layer(&widget, mode)
}
```

**DESPUÉS (archivo completo):**

```rust
//! Comandos IPC. Cada uno necesita su permiso `allow-<comando>` en la capability de
//! la ventana que lo usa (ver `build.rs` y `capabilities/`): el widget no puede invocar
//! los de credenciales ni los de configuración.
//!
//! Los que llaman a la red o crean ventanas son `async`: Tauri los corre fuera del hilo
//! principal.

use chrono::{NaiveDate, Utc};
use secrecy::{ExposeSecret, SecretBox};
use tauri::{AppHandle, Emitter, Manager, Runtime, State};
use tauri_plugin_opener::OpenerExt;
use url::Url;

use crate::bitbucket::client::BitbucketClient;
use crate::credentials::{self, CredentialStore, KeyringStore};
use crate::dto::{
    AccountInfo, RepoSearchPage, SettingsPatch, SettingsView, Snapshot, WorkspaceOption,
};
use crate::error::{AppError, AppResult};
use crate::poller::{self, PollerState, SETTINGS_EVENT};
use crate::settings::{Account, Settings, SettingsState};
use crate::tracker::model::TrackerState;
use crate::tracker::store::TrackerStore;
use crate::window::{self, LayerMode};

/// Devuelve la capa guardada de la ventana del widget.
#[tauri::command]
pub fn get_layer_mode(settings: State<'_, SettingsState>) -> LayerMode {
    settings.layer()
}

/// Cambia la capa de la ventana del widget. Primero se guarda en la configuración y
/// después se aplica: si guardar falla, no cambia nada; si falla la ventana, la capa
/// guardada se vuelve a aplicar cuando el widget pierde el foco.
#[tauri::command]
pub fn set_layer_mode(
    app: AppHandle,
    settings: State<'_, SettingsState>,
    mode: LayerMode,
) -> AppResult<()> {
    let updated = settings.update(|settings| settings.layer = mode)?;
    emit_settings(&app, &updated);
    let widget = window::widget_window(&app)?;
    window::apply_layer(&widget, mode)
}

/// Snapshot actual (tarjetas + estado de la sincronización).
#[tauri::command]
pub fn get_snapshot(app: AppHandle) -> Snapshot {
    poller::snapshot(&app)
}

/// Pide un ciclo de sincronización ya (o apenas termine el que está en curso).
#[tauri::command]
pub fn refresh_now(poller: State<'_, PollerState>) {
    poller.wake();
}

/// Colapsa o expande una tarjeta.
#[tauri::command]
pub fn set_collapsed(
    app: AppHandle,
    store: State<'_, TrackerStore>,
    key: String,
    collapsed: bool,
) -> AppResult<()> {
    store.update(|state| state.set_collapsed(&key, collapsed))?;
    poller::emit_snapshot(&app);
    Ok(())
}

/// Quita una tarjeta (la confirmación es de la interfaz): una abierta se oculta hasta que
/// pidan cambios; una cerrada se elimina.
#[tauri::command]
pub fn remove_pr(app: AppHandle, store: State<'_, TrackerStore>, key: String) -> AppResult<()> {
    store.update(|state| state.remove(&key, Utc::now()))?;
    poller::emit_snapshot(&app);
    Ok(())
}

/// Abre el PR en el navegador. La URL es la **guardada en Rust** para esa clave (nunca
/// una que mande el frontend) y se valida antes de abrirla.
#[tauri::command]
pub fn open_pr(app: AppHandle, store: State<'_, TrackerStore>, key: String) -> AppResult<()> {
    let raw = store
        .snapshot()
        .prs
        .get(&key)
        .map(|pr| pr.url.clone())
        .ok_or_else(|| AppError::InvalidInput("la tarjeta no existe".to_owned()))?;
    let url = validate_pr_url(&raw)?;
    app.opener()
        .open_url(url.as_str(), None::<&str>)
        .map_err(|err| AppError::Opener(err.to_string()))
}

/// Solo `https://bitbucket.org/...`, sin usuario, contraseña ni puerto. Se compara el host
/// parseado: un prefijo de texto aceptaría `https://bitbucket.org.otro.com/`.
pub fn validate_pr_url(raw: &str) -> AppResult<Url> {
    let invalid =
        || AppError::InvalidInput("la dirección del PR no es de bitbucket.org".to_owned());
    let url = Url::parse(raw).map_err(|_| invalid())?;
    let valid = url.scheme() == "https"
        && url.host_str() == Some("bitbucket.org")
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none();
    if valid { Ok(url) } else { Err(invalid()) }
}

/// Abre la ventana de configuración (o la trae al frente).
#[tauri::command]
pub async fn open_settings(app: AppHandle) -> AppResult<()> {
    window::open_settings_window(&app)
}

/// Configuración no secreta.
#[tauri::command]
pub fn get_settings(settings: State<'_, SettingsState>) -> SettingsView {
    SettingsView::from(&settings.current())
}

/// Cambia el intervalo o los repositorios seguidos. Se valida todo antes de guardar y
/// después se pide un ciclo con la configuración nueva.
#[tauri::command]
pub fn update_settings(
    app: AppHandle,
    settings: State<'_, SettingsState>,
    poller: State<'_, PollerState>,
    patch: SettingsPatch,
) -> AppResult<SettingsView> {
    let updated = settings.update(|settings| patch.apply(settings))?;
    emit_settings(&app, &updated);
    poller.wake();
    Ok(SettingsView::from(&updated))
}

/// Cuenta configurada (nunca el token).
#[tauri::command]
pub fn get_account(settings: State<'_, SettingsState>) -> AccountInfo {
    AccountInfo::from(&settings.current())
}

/// Guarda el token: lo valida contra Bitbucket (usuario y scopes) **antes** de guardarlo
/// en el llavero. Si es de otra cuenta, vacía las tarjetas de la anterior. El token llega
/// como secreto: se borra de memoria al liberarse y no se devuelve nunca.
#[tauri::command]
pub async fn save_credentials(
    app: AppHandle,
    token: SecretBox<String>,
    expires_on: Option<NaiveDate>,
) -> AppResult<AccountInfo> {
    let token = credentials::parse_token(token.expose_secret())?;
    let user = BitbucketClient::new(&token)?.verify_token().await?;

    let settings = app.state::<SettingsState>();
    let previous = settings.current();
    let account = Account {
        uuid: user.uuid,
        display_name: user.display_name,
    };
    // Se valida antes de tocar el llavero: así un dato inválido no deja el token nuevo
    // guardado con la cuenta anterior.
    let mut candidate = previous.clone();
    candidate.account = Some(account.clone());
    candidate.token_expires_on = expires_on;
    candidate.validate()?;

    KeyringStore::new().save(&token)?;
    let poller = app.state::<PollerState>();
    // Primero se invalida el cliente: un ciclo en curso con el token anterior se descarta
    // antes de que se vacíe el tracker (ver `TrackerStore::reconcile_if`).
    poller.invalidate_client();
    let account_changed =
        previous.account.as_ref().map(|old| old.uuid.as_str()) != Some(account.uuid.as_str());
    if account_changed {
        clear_tracker(&app)?;
    }
    let updated = settings.update(|settings| {
        settings.account = Some(account);
        settings.token_expires_on = expires_on;
    })?;

    emit_settings(&app, &updated);
    poller::emit_snapshot(&app);
    poller.wake();
    Ok(AccountInfo::from(&updated))
}

/// Borra el token del llavero, la cuenta y las tarjetas.
#[tauri::command]
pub fn clear_credentials(app: AppHandle) -> AppResult<()> {
    KeyringStore::new().delete()?;
    let poller = app.state::<PollerState>();
    poller.invalidate_client();
    clear_tracker(&app)?;
    let updated = app.state::<SettingsState>().update(|settings| {
        settings.account = None;
        settings.token_expires_on = None;
    })?;

    emit_settings(&app, &updated);
    poller::emit_snapshot(&app);
    poller.wake();
    Ok(())
}

/// Workspaces del usuario, para el selector de repositorios.
#[tauri::command]
pub async fn list_workspaces(app: AppHandle) -> AppResult<Vec<WorkspaceOption>> {
    let (client, _) = app.state::<PollerState>().client(&KeyringStore::new())?;
    let workspaces = client.workspaces().await?;
    Ok(workspaces.into_iter().map(WorkspaceOption::from).collect())
}

/// Busca repositorios de un workspace por nombre.
#[tauri::command]
pub async fn search_repositories(
    app: AppHandle,
    workspace: String,
    query: String,
    page: u32,
) -> AppResult<RepoSearchPage> {
    let (client, _) = app.state::<PollerState>().client(&KeyringStore::new())?;
    let result = client.search_repositories(&workspace, &query, page).await?;
    Ok(RepoSearchPage::from_api(result, &workspace))
}

fn clear_tracker<R: Runtime>(app: &AppHandle<R>) -> AppResult<()> {
    app.state::<TrackerStore>().update(|state| {
        *state = TrackerState::default();
        Ok(())
    })
}

fn emit_settings<R: Runtime>(app: &AppHandle<R>, settings: &Settings) {
    if let Err(err) = app.emit(SETTINGS_EVENT, SettingsView::from(settings)) {
        eprintln!("[pr-widget] no se pudo emitir la configuración: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acepta_urls_de_bitbucket() {
        assert!(validate_pr_url("https://bitbucket.org/acme/web/pull-requests/7").is_ok());
    }

    #[test]
    fn rechaza_urls_que_no_son_de_bitbucket() {
        for raw in [
            "http://bitbucket.org/acme/web/pull-requests/7",
            "https://bitbucket.org.otro.com/acme",
            "https://otro.com/https://bitbucket.org/",
            "https://usuario@bitbucket.org/acme",
            "https://bitbucket.org:8443/acme",
            "javascript:alert(1)",
            "file:///C:/Windows/System32/calc.exe",
            "no es una url",
        ] {
            assert_eq!(
                validate_pr_url(raw).unwrap_err().code(),
                "invalid_input",
                "{raw}"
            );
        }
    }
}
```

**Por qué:** **Cambio respecto de la revisión (G7):** el token llega como `SecretBox<String>` y no como `SecretString`: en `secrecy` 0.10 solo `SecretBox<T: Sized>` implementa `Deserialize` (`str` no es `Sized`). Mismo efecto: se borra de memoria al liberarse y su `Debug` no lo muestra. `save_credentials` valida contra Bitbucket y valida la configuración **antes** de tocar el llavero, e invalida el cliente **antes** de vaciar el tracker.

### Paso 12: Registro de estado, plugin, poller y comandos

**Archivo:** `src-tauri/src/lib.rs`
**Líneas:** módulos, `setup`, `invoke_handler`
**Resuelve:** G1, G20

**Cambio 1** (líneas 1-22 del archivo actual)

**ANTES:**

```rust
//! PR Widget: widget de escritorio para seguir pull requests de Bitbucket Cloud.

mod commands;
mod error;
mod fs_util;
mod settings;
mod window;

// El cliente de Bitbucket, el llavero y el tracker se conectan a comandos y al poller en
// el Hito 4; hasta entonces solo los usan sus tests. Quitar estos `allow` en ese hito.
#[allow(dead_code)]
mod bitbucket;
#[allow(dead_code)]
mod credentials;
#[allow(dead_code)]
mod tracker;

use tauri::{Manager, Runtime, WindowEvent};

use crate::settings::{SETTINGS_FILE, SettingsState};
use crate::window::{LayerMode, WIDGET_LABEL};
```

**DESPUÉS:**

```rust
//! PR Widget: widget de escritorio para seguir pull requests de Bitbucket Cloud.

mod bitbucket;
mod commands;
mod credentials;
mod dto;
mod error;
mod fs_util;
mod poller;
mod settings;
mod tracker;
mod window;

use tauri::{Manager, Runtime, WindowEvent};

use crate::poller::PollerState;
use crate::settings::{SETTINGS_FILE, SettingsState};
use crate::tracker::model::TRACKER_FILE;
use crate::tracker::store::TrackerStore;
use crate::window::{LayerMode, WIDGET_LABEL};
```

**Cambio 2** (líneas 24-27 del archivo actual)

**ANTES:**

```rust
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let settings_path = app.path().app_config_dir()?.join(SETTINGS_FILE);
```

**DESPUÉS:**

```rust
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let settings_path = app.path().app_config_dir()?.join(SETTINGS_FILE);
```

**Cambio 3** (líneas 29-32 del archivo actual)

**ANTES:**

```rust
            let layer = settings.layer();
            app.manage(settings);

            let widget = window::widget_window(app.handle())?;
```

**DESPUÉS:**

```rust
            let layer = settings.layer();
            app.manage(settings);
            let tracker_path = app.path().app_data_dir()?.join(TRACKER_FILE);
            app.manage(TrackerStore::load(tracker_path));
            app.manage(PollerState::default());

            let widget = window::widget_window(app.handle())?;
```

**Cambio 4** (líneas 40-43 del archivo actual)

**ANTES:**

```rust
            // puede quedar arriba aunque tenga `alwaysOnBottom` (tauri#9597).
            window::apply_layer(&widget, layer)?;
            Ok(())
        })
```

**DESPUÉS:**

```rust
            // puede quedar arriba aunque tenga `alwaysOnBottom` (tauri#9597).
            window::apply_layer(&widget, layer)?;

            tauri::async_runtime::spawn(poller::run(app.handle().clone()));
            Ok(())
        })
```

**Cambio 5** (líneas 68-72 del archivo actual)

**ANTES:**

```rust
        .invoke_handler(tauri::generate_handler![
            commands::get_layer_mode,
            commands::set_layer_mode
        ])
        .run(tauri::generate_context!())
```

**DESPUÉS:**

```rust
        .invoke_handler(tauri::generate_handler![
            commands::get_layer_mode,
            commands::set_layer_mode,
            commands::get_snapshot,
            commands::refresh_now,
            commands::set_collapsed,
            commands::remove_pr,
            commands::open_pr,
            commands::open_settings,
            commands::get_settings,
            commands::update_settings,
            commands::get_account,
            commands::save_credentials,
            commands::clear_credentials,
            commands::list_workspaces,
            commands::search_repositories,
        ])
        .run(tauri::generate_context!())
```


**Por qué:** Se quitan los tres `#[allow(dead_code)]`: todo queda en uso (clippy lo confirma).

### Paso 13: Permisos de los comandos nuevos

**Archivo:** `src-tauri/build.rs`
**Líneas:** `AppManifest::commands`
**Resuelve:** G10

**Cambio 1** (líneas 3-7 del archivo actual)

**ANTES:**

```rust
    // capability: así cada ventana solo puede invocar lo que se le concede.
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&["get_layer_mode", "set_layer_mode"]),
    ))
    .expect("falló tauri_build");
```

**DESPUÉS:**

```rust
    // capability: así cada ventana solo puede invocar lo que se le concede.
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "get_layer_mode",
            "set_layer_mode",
            "get_snapshot",
            "refresh_now",
            "set_collapsed",
            "remove_pr",
            "open_pr",
            "open_settings",
            "get_settings",
            "update_settings",
            "get_account",
            "save_credentials",
            "clear_credentials",
            "list_workspaces",
            "search_repositories",
        ]),
    ))
    .expect("falló tauri_build");
```


**Por qué:** Sin esto no se generan los `allow-<comando>`.

### Paso 14: Capability del widget

**Archivo:** `src-tauri/capabilities/widget.json`
**Líneas:** 1-18 (reescrito; antes 7 líneas)
**Resuelve:** G10

**ANTES (archivo completo):**

```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "widget",
  "description": "Permisos de la ventana del widget: solo los comandos que usa.",
  "windows": ["widget"],
  "permissions": ["allow-get-layer-mode", "allow-set-layer-mode"]
}
```

**DESPUÉS (archivo completo):**

```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "widget",
  "description": "Permisos de la ventana del widget: solo los comandos que usa. No puede tocar credenciales ni la configuración de repos.",
  "windows": ["widget"],
  "permissions": [
    "core:event:allow-listen",
    "core:event:allow-unlisten",
    "allow-get-layer-mode",
    "allow-set-layer-mode",
    "allow-get-snapshot",
    "allow-refresh-now",
    "allow-set-collapsed",
    "allow-remove-pr",
    "allow-open-pr",
    "allow-open-settings"
  ]
}
```

**Por qué:** Solo los comandos del widget, más `core:event` para escuchar `snapshot://updated`.

### Paso 15: Capability de configuración

**Archivo:** `src-tauri/capabilities/settings.json`
**Líneas:** 1-21 (nuevo)
**Resuelve:** G10

**DESPUÉS (archivo completo):**

```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "settings",
  "description": "Permisos de la ventana de configuración: credenciales, repositorios y preferencias.",
  "windows": ["settings"],
  "permissions": [
    "core:event:allow-listen",
    "core:event:allow-unlisten",
    "allow-get-layer-mode",
    "allow-set-layer-mode",
    "allow-get-snapshot",
    "allow-refresh-now",
    "allow-get-settings",
    "allow-update-settings",
    "allow-get-account",
    "allow-save-credentials",
    "allow-clear-credentials",
    "allow-list-workspaces",
    "allow-search-repositories"
  ]
}
```

**Por qué:** Credenciales y repos solo desde la ventana `settings` (también se aplica a ventanas creadas en tiempo de ejecución).

### Paso 16: Habilitar la capability `settings`

**Archivo:** `src-tauri/tauri.conf.json`
**Líneas:** `app.security.capabilities`
**Resuelve:** G10

**Cambio 1** (líneas 32-36 del archivo actual)

**ANTES:**

```json
    ],
    "security": {
      "capabilities": ["widget"],
      "csp": {
        "default-src": "'self'",
```

**DESPUÉS:**

```json
    ],
    "security": {
      "capabilities": ["widget", "settings"],
      "csp": {
        "default-src": "'self'",
```


**Por qué:** —

### Paso 17: Prettier no formatea los bindings

**Archivo:** `.prettierignore`
**Líneas:** final
**Resuelve:** G14

**Cambio 1** (líneas 6-7 del archivo actual)

**ANTES:**

```text
src-tauri/permissions
plans
```

**DESPUÉS:**

```text
src-tauri/permissions
plans
src/ipc/bindings
```


**Por qué:** Son generados: si Prettier los reformateara, la comprobación de la CI fallaría siempre.

### Paso 18: CI: bindings al día

**Archivo:** `.github/workflows/ci.yml`
**Líneas:** después de `cargo test`
**Resuelve:** G14

**Cambio 1** (líneas 59-60 del archivo actual)

**ANTES:**

```yaml
        run: cargo test
        working-directory: src-tauri
```

**DESPUÉS:**

```yaml
        run: cargo test
        working-directory: src-tauri
      # `cargo test` regenera los tipos de TypeScript (ts-rs): tienen que estar commiteados.
      - name: bindings de TypeScript al día
        shell: bash
        run: |
          if [ -n "$(git status --porcelain -- src/ipc/bindings)" ]; then
            git status --porcelain -- src/ipc/bindings
            echo "::error::Los bindings de src/ipc/bindings no están al día: correr cargo test y commitearlos."
            exit 1
          fi
```


**Por qué:** `git status --porcelain` también detecta bindings **nuevos** sin commitear (un `git diff` no los ve).

### Paso 19: `LayerMode` desde los bindings

**Archivo:** `src/ipc/types.ts`
**Líneas:** todo
**Resuelve:** G12

**Cambio 1** (líneas 1-11 del archivo actual)

**ANTES:**

```ts
/**
 * Capa de la ventana del widget.
 * - `bottom`: detrás de todas las ventanas (capa de escritorio).
 * - `top`: siempre encima.
 *
 * Debe coincidir con `LayerMode` en `src-tauri/src/window.rs` (serde `rename_all = "lowercase"`).
 * Desde el Hito 4 estos tipos se generan con ts-rs en `src/ipc/bindings/`.
 */
export type LayerMode = 'bottom' | 'top';

/** Error que devuelven los comandos de Rust (`AppError` en `src-tauri/src/error.rs`). */
```

**DESPUÉS:**

```ts
/**
 * Tipos del IPC que no genera ts-rs. Los demás están en `./bindings/` (generados desde
 * Rust al correr `cargo test`; no editarlos a mano).
 */
export type { LayerMode } from './bindings/LayerMode';

/** Error que devuelven los comandos de Rust (`AppError` en `src-tauri/src/error.rs`). */
```


**Por qué:** `AppError` sigue a mano: lo serializa `impl Serialize for AppError`, no un derive.

### Paso 20: Wrappers de los comandos nuevos

**Archivo:** `src/ipc/commands.ts`
**Líneas:** imports y funciones nuevas
**Resuelve:** G5, G6

**Cambio 1** (líneas 1-3 del archivo actual)

**ANTES:**

```ts
import { invoke } from '@tauri-apps/api/core';
import type { AppError, LayerMode } from './types';
```

**DESPUÉS:**

```ts
import { invoke } from '@tauri-apps/api/core';
import type { AccountInfo } from './bindings/AccountInfo';
import type { RepoSearchPage } from './bindings/RepoSearchPage';
import type { SettingsPatch } from './bindings/SettingsPatch';
import type { SettingsView } from './bindings/SettingsView';
import type { Snapshot } from './bindings/Snapshot';
import type { WorkspaceOption } from './bindings/WorkspaceOption';
import type { AppError, LayerMode } from './types';
```

**Cambio 2** (líneas 10-13 del archivo actual)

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

/** Snapshot actual: tarjetas y estado de la sincronización. */
export function getSnapshot(): Promise<Snapshot> {
  return invoke<Snapshot>('get_snapshot');
}

/** Pide sincronizar ya. */
export function refreshNow(): Promise<void> {
  return invoke<void>('refresh_now');
}

/** Colapsa o expande una tarjeta. */
export function setCollapsed(key: string, collapsed: boolean): Promise<void> {
  return invoke<void>('set_collapsed', { key, collapsed });
}

/** Quita una tarjeta (la confirmación es de la interfaz). */
export function removePr(key: string): Promise<void> {
  return invoke<void>('remove_pr', { key });
}

/** Abre el PR en el navegador (Rust usa la URL que tiene guardada). */
export function openPr(key: string): Promise<void> {
  return invoke<void>('open_pr', { key });
}

/** Abre la ventana de configuración. */
export function openSettings(): Promise<void> {
  return invoke<void>('open_settings');
}

/** Configuración no secreta. */
export function getSettings(): Promise<SettingsView> {
  return invoke<SettingsView>('get_settings');
}

/** Cambia el intervalo o los repositorios seguidos. */
export function updateSettings(patch: SettingsPatch): Promise<SettingsView> {
  return invoke<SettingsView>('update_settings', { patch });
}

/** Cuenta configurada (nunca el token). */
export function getAccount(): Promise<AccountInfo> {
  return invoke<AccountInfo>('get_account');
}

/**
 * Valida el token contra Bitbucket y lo guarda en el llavero del sistema.
 * `expiresOn` es una fecha `YYYY-MM-DD` o `null`.
 */
export function saveCredentials(token: string, expiresOn: string | null): Promise<AccountInfo> {
  return invoke<AccountInfo>('save_credentials', { token, expiresOn });
}

/** Borra el token, la cuenta y las tarjetas. */
export function clearCredentials(): Promise<void> {
  return invoke<void>('clear_credentials');
}

/** Workspaces del usuario. */
export function listWorkspaces(): Promise<WorkspaceOption[]> {
  return invoke<WorkspaceOption[]>('list_workspaces');
}

/** Busca repositorios de un workspace por nombre (`page` desde 1). */
export function searchRepositories(
  workspace: string,
  query: string,
  page: number,
): Promise<RepoSearchPage> {
  return invoke<RepoSearchPage>('search_repositories', { workspace, query, page });
}
```


**Por qué:** Un wrapper tipado por comando, con los nombres de argumentos en camelCase que espera Tauri.

### Paso 21: Test de los nombres de argumentos

**Archivo:** `src/ipc/commands.test.ts`
**Líneas:** imports y nuevo `describe`
**Resuelve:** G5, G6

**Cambio 1** (líneas 1-5 del archivo actual)

**ANTES:**

```ts
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, describe, expect, it } from 'vitest';
import { errorMessage, getLayerMode, setLayerMode } from './commands';

afterEach(() => {
```

**DESPUÉS:**

```ts
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, describe, expect, it } from 'vitest';
import {
  errorMessage,
  getLayerMode,
  saveCredentials,
  searchRepositories,
  setCollapsed,
  setLayerMode,
  updateSettings,
} from './commands';

afterEach(() => {
```

**Cambio 2** (líneas 40-43 del archivo actual)

**ANTES:**

```ts
});

describe('errorMessage', () => {
  it('usa el message de un AppError', () => {
```

**DESPUÉS:**

```ts
});

describe('comandos con argumentos', () => {
  it('envían los nombres de argumentos que espera Rust (camelCase)', async () => {
    const calls: Array<{ cmd: string; args: unknown }> = [];
    mockIPC((cmd, args) => {
      calls.push({ cmd, args });
      return null;
    });

    await setCollapsed('k#1', true);
    await updateSettings({ pollIntervalMinutes: 5 });
    await saveCredentials('token-de-prueba', null);
    await searchRepositories('acme', 'web', 1);

    expect(calls).toEqual([
      { cmd: 'set_collapsed', args: { key: 'k#1', collapsed: true } },
      { cmd: 'update_settings', args: { patch: { pollIntervalMinutes: 5 } } },
      { cmd: 'save_credentials', args: { token: 'token-de-prueba', expiresOn: null } },
      { cmd: 'search_repositories', args: { workspace: 'acme', query: 'web', page: 1 } },
    ]);
  });
});

describe('errorMessage', () => {
  it('usa el message de un AppError', () => {
```


**Por qué:** —

### Paso 22: Eventos

**Archivo:** `src/ipc/events.ts`
**Líneas:** 1-18 (nuevo)
**Resuelve:** G8

**DESPUÉS (archivo completo):**

```ts
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { SettingsView } from './bindings/SettingsView';
import type { Snapshot } from './bindings/Snapshot';

/** Debe coincidir con `SNAPSHOT_EVENT` en `src-tauri/src/poller.rs`. */
export const SNAPSHOT_EVENT = 'snapshot://updated';
/** Debe coincidir con `SETTINGS_EVENT` en `src-tauri/src/poller.rs`. */
export const SETTINGS_EVENT = 'settings://updated';

/** Escucha los snapshots nuevos. Devuelve la función para dejar de escuchar. */
export function onSnapshotUpdated(handler: (snapshot: Snapshot) => void): Promise<UnlistenFn> {
  return listen<Snapshot>(SNAPSHOT_EVENT, (event) => handler(event.payload));
}

/** Escucha los cambios de configuración. Devuelve la función para dejar de escuchar. */
export function onSettingsUpdated(handler: (settings: SettingsView) => void): Promise<UnlistenFn> {
  return listen<SettingsView>(SETTINGS_EVENT, (event) => handler(event.payload));
}
```

**Por qué:** Constantes iguales a las de `poller.rs`.

### Paso 23: Hook `useSnapshot`

**Archivo:** `src/hooks/useSnapshot.ts`
**Líneas:** 1-52 (nuevo)
**Resuelve:** G16

**DESPUÉS (archivo completo):**

```ts
import { useEffect, useState } from 'react';
import type { Snapshot } from '../ipc/bindings/Snapshot';
import { errorMessage, getSnapshot } from '../ipc/commands';
import { onSnapshotUpdated } from '../ipc/events';

/**
 * Snapshot actual y sus actualizaciones. Primero se suscribe al evento y recién después
 * pide el snapshot inicial: así no se pierde ninguno. Si llega un evento antes que la
 * respuesta inicial, la respuesta (más vieja) se descarta.
 */
export function useSnapshot(): { snapshot: Snapshot | null; error: string | null } {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    let receivedEvent = false;
    let unlisten: (() => void) | undefined;

    async function subscribe() {
      try {
        const stop = await onSnapshotUpdated((next) => {
          if (!cancelled) {
            receivedEvent = true;
            setSnapshot(next);
          }
        });
        if (cancelled) {
          stop();
          return;
        }
        unlisten = stop;
        const initial = await getSnapshot();
        if (!cancelled && !receivedEvent) {
          setSnapshot(initial);
        }
      } catch (err) {
        if (!cancelled) {
          setError(errorMessage(err, 'No se pudo obtener el estado de los PRs.'));
        }
      }
    }

    void subscribe();
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  return { snapshot, error };
}
```

**Por qué:** Primero se suscribe y después pide el inicial; si llegó un evento antes, la respuesta inicial (más vieja) se descarta. Limpia bien con el doble montaje de StrictMode.

### Paso 24: Enrutado por ventana

**Archivo:** `src/windows/AppForWindow.tsx`
**Líneas:** 1-10 (nuevo)
**Resuelve:** G11

**DESPUÉS (archivo completo):**

```tsx
import { SettingsApp } from './settings/SettingsApp';
import { WidgetApp } from './widget/WidgetApp';

/** Label de la ventana de configuración (`SETTINGS_LABEL` en `src-tauri/src/window.rs`). */
export const SETTINGS_LABEL = 'settings';

/** Elige la app según la ventana: las dos comparten `index.html`. */
export function AppForWindow({ label }: { label: string }) {
  return label === SETTINGS_LABEL ? <SettingsApp /> : <WidgetApp />;
}
```

**Por qué:** Separado de `main.tsx` para poder testearlo.

### Paso 25: `main.tsx` usa `AppForWindow`

**Archivo:** `src/main.tsx`
**Líneas:** render
**Resuelve:** G11

**Cambio 1** (líneas 1-5 del archivo actual)

**ANTES:**

```tsx
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { WidgetApp } from './windows/widget/WidgetApp';
import './styles/global.css';
```

**DESPUÉS:**

```tsx
import { getCurrentWindow } from '@tauri-apps/api/window';
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { AppForWindow } from './windows/AppForWindow';
import './styles/global.css';
```

**Cambio 2** (líneas 11-15 del archivo actual)

**ANTES:**

```tsx
createRoot(root).render(
  <StrictMode>
    <WidgetApp />
  </StrictMode>,
);
```

**DESPUÉS:**

```tsx
createRoot(root).render(
  <StrictMode>
    <AppForWindow label={getCurrentWindow().label} />
  </StrictMode>,
);
```


**Por qué:** —

### Paso 26: Panel provisorio del snapshot

**Archivo:** `src/windows/widget/SnapshotPanel.tsx`
**Líneas:** 1-119 (nuevo)
**Resuelve:** G17

**DESPUÉS (archivo completo):**

```tsx
import { useState } from 'react';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { useSnapshot } from '../../hooks/useSnapshot';
import type { PrCard } from '../../ipc/bindings/PrCard';
import type { Snapshot } from '../../ipc/bindings/Snapshot';
import type { SyncPhase } from '../../ipc/bindings/SyncPhase';
import { errorMessage, openPr, openSettings, refreshNow, removePr } from '../../ipc/commands';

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

function cardMeta(card: PrCard): string {
  const roles = card.roles.map((role) => (role === 'author' ? 'Autor' : 'Revisor')).join(' y ');
  const closed = card.state === 'OPEN' ? '' : ' · Rechazado';
  return `${card.repoFullName} · ${roles}${closed}`;
}

/**
 * Vista provisoria del Hito 4: muestra el snapshot real que llega de Rust para
 * verificar el poller de punta a punta. Las tarjetas definitivas llegan en el Hito 6.
 */
export function SnapshotPanel() {
  const { snapshot, error } = useSnapshot();
  const [actionError, setActionError] = useState<string | null>(null);
  const [toRemove, setToRemove] = useState<PrCard | null>(null);

  async function run(action: () => Promise<void>, fallback: string) {
    setActionError(null);
    try {
      await action();
    } catch (err) {
      setActionError(errorMessage(err, fallback));
    }
  }

  const shownError = actionError ?? error;
  return (
    <section className="panel" aria-labelledby="prs-title">
      <h2 id="prs-title" className="panel__title">
        Pull requests{snapshot ? ` (${snapshot.cards.length})` : ''}
      </h2>
      <p className="panel__status" aria-live="polite">
        {snapshot ? statusText(snapshot) : 'Cargando…'}
      </p>
      <div className="panel__actions">
        <button
          type="button"
          className="button"
          onClick={() => void run(refreshNow, 'No se pudo pedir la actualización.')}
        >
          Actualizar
        </button>
        <button
          type="button"
          className="button"
          onClick={() => void run(openSettings, 'No se pudo abrir la configuración.')}
        >
          Configuración
        </button>
      </div>
      {shownError && (
        <p role="alert" className="panel__error">
          {shownError}
        </p>
      )}
      {snapshot && snapshot.cards.length > 0 && (
        <ul className="pr-list">
          {snapshot.cards.map((card) => (
            <li key={card.key} className="pr-list__item">
              <button
                type="button"
                className="pr-list__link"
                title={card.title}
                onClick={() => void run(() => openPr(card.key), 'No se pudo abrir el PR.')}
              >
                {card.title}
              </button>
              <span className="pr-list__meta">{cardMeta(card)}</span>
              <button
                type="button"
                className="pr-list__remove"
                aria-label={`Quitar ${card.title}`}
                onClick={() => setToRemove(card)}
              >
                Quitar
              </button>
            </li>
          ))}
        </ul>
      )}
      <ConfirmDialog
        open={toRemove !== null}
        title="¿Quitar este PR del escritorio?"
        description="Vuelve a aparecer si piden cambios."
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
    </section>
  );
}
```

**Por qué:** **Agregado respecto de la revisión:** un botón **Quitar** con `ConfirmDialog` (reutilizado), para que la prueba de reaparición (S12) y B5 del Hito 3 se puedan hacer ya en este hito. El título va en `title` porque se trunca.

### Paso 27: Montar el panel en el widget

**Archivo:** `src/windows/widget/WidgetApp.tsx`
**Líneas:** import, doc, JSX
**Resuelve:** G17

**Cambio 1** (líneas 3-6 del archivo actual)

**ANTES:**

```tsx
import { errorMessage, getLayerMode, setLayerMode } from '../../ipc/commands';
import type { LayerMode } from '../../ipc/types';

const LAYER_OPTIONS: ReadonlyArray<{ mode: LayerMode; label: string }> = [
```

**DESPUÉS:**

```tsx
import { errorMessage, getLayerMode, setLayerMode } from '../../ipc/commands';
import type { LayerMode } from '../../ipc/types';
import { SnapshotPanel } from './SnapshotPanel';

const LAYER_OPTIONS: ReadonlyArray<{ mode: LayerMode; label: string }> = [
```

**Cambio 2** (líneas 10-16 del archivo actual)

**ANTES:**

```tsx

/**
 * Vista provisoria del Hito 1: sirve para validar la ventana (posición, capa y modal).
 * Las tarjetas de PRs reemplazan este contenido en el Hito 6 y el selector de capa
 * se muda a la ventana de configuración en el Hito 7.
 */
export function WidgetApp() {
```

**DESPUÉS:**

```tsx

/**
 * Vista provisoria: el snapshot real (Hito 4) y los controles del Hito 1 para validar la
 * ventana (capa y modal). Las tarjetas de PRs reemplazan este contenido en el Hito 6 y
 * el selector de capa se muda a la ventana de configuración en el Hito 7.
 */
export function WidgetApp() {
```

**Cambio 3** (líneas 60-63 del archivo actual)

**ANTES:**

```tsx
        <h1 className="widget__title">PR Widget</h1>
      </header>

      <section className="panel" aria-labelledby="layer-title">
```

**DESPUÉS:**

```tsx
        <h1 className="widget__title">PR Widget</h1>
      </header>

      <SnapshotPanel />

      <section className="panel" aria-labelledby="layer-title">
```


**Por qué:** —

### Paso 28: Estilos provisorios

**Archivo:** `src/styles/global.css`
**Líneas:** final
**Resuelve:** G17

**Cambio 1** (líneas 176-179 del archivo actual)

**ANTES:**

```css
  clip: rect(0 0 0 0);
  white-space: nowrap;
  border: 0;
}
```

**DESPUÉS:**

```css
  clip: rect(0 0 0 0);
  white-space: nowrap;
  border: 0;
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
  list-style: none;
}

.pr-list__item {
  display: flex;
  flex-direction: column;
  min-width: 0;
}

.pr-list__link {
  overflow: hidden;
  padding: 0;
  font: inherit;
  font-weight: 600;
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

/* Ventana de configuración provisoria (Hito 4); la reemplaza la del Hito 7. */
.settings {
  display: flex;
  flex-direction: column;
  gap: 12px;
  height: 100vh;
  padding: 16px;
  overflow-y: auto;
  background: Canvas;
}

.settings .panel {
  box-shadow: none;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 4px;
  margin-bottom: 8px;
}

.field__input {
  padding: 6px 8px;
  font: inherit;
  color: inherit;
  background: transparent;
  border: 1px solid var(--border);
  border-radius: 6px;
}

.field__input:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 1px;
}

.checklist {
  display: flex;
  flex-direction: column;
  gap: 4px;
  margin: 8px 0 0;
  padding: 0;
  list-style: none;
}

.checklist__option {
  display: flex;
  align-items: center;
  gap: 8px;
}
```


**Por qué:** **Cambio respecto de la revisión** ("sin estilos nuevos"): la lista y la ventana de configuración necesitan unas pocas clases para ser usables; quedan marcadas como provisorias y usan solo las variables existentes.

### Paso 29: Configuración provisoria

**Archivo:** `src/windows/settings/SettingsApp.tsx`
**Líneas:** 1-381 (nuevo)
**Resuelve:** G6, G17

**DESPUÉS (archivo completo):**

```tsx
import { type FormEvent, useEffect, useId, useState } from 'react';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import type { AccountInfo } from '../../ipc/bindings/AccountInfo';
import type { RepoOption } from '../../ipc/bindings/RepoOption';
import type { SettingsView } from '../../ipc/bindings/SettingsView';
import type { WatchedRepo } from '../../ipc/bindings/WatchedRepo';
import type { WorkspaceOption } from '../../ipc/bindings/WorkspaceOption';
import {
  clearCredentials,
  errorMessage,
  getAccount,
  getSettings,
  listWorkspaces,
  saveCredentials,
  searchRepositories,
  updateSettings,
} from '../../ipc/commands';
import { onSettingsUpdated } from '../../ipc/events';

/**
 * Ventana de configuración provisoria del Hito 4: lo justo para cargar el token y elegir
 * repositorios y verificar el poller de punta a punta. La definitiva llega en el Hito 7
 * (estimación de cuota, aviso de vencimiento, preferencias).
 */
export function SettingsApp() {
  const [account, setAccount] = useState<AccountInfo | null>(null);
  const [settings, setSettings] = useState<SettingsView | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;

    async function load() {
      try {
        const stop = await onSettingsUpdated((next) => {
          if (!cancelled) {
            setSettings(next);
            void getAccount().then((info) => !cancelled && setAccount(info));
          }
        });
        if (cancelled) {
          stop();
          return;
        }
        unlisten = stop;
        const [info, view] = await Promise.all([getAccount(), getSettings()]);
        if (!cancelled) {
          setAccount(info);
          setSettings(view);
        }
      } catch (err) {
        if (!cancelled) {
          setError(errorMessage(err, 'No se pudo leer la configuración.'));
        }
      }
    }

    void load();
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  return (
    <main className="settings">
      <h1 className="widget__title">Configuración (provisoria)</h1>
      {error && (
        <p role="alert" className="panel__error">
          {error}
        </p>
      )}
      <CredentialsSection account={account} onAccountChange={setAccount} />
      {account?.configured && settings && (
        <ReposSection settings={settings} onSettingsChange={setSettings} />
      )}
      {settings && <IntervalSection settings={settings} onSettingsChange={setSettings} />}
    </main>
  );
}

type CredentialsSectionProps = {
  account: AccountInfo | null;
  onAccountChange: (account: AccountInfo) => void;
};

function CredentialsSection({ account, onAccountChange }: CredentialsSectionProps) {
  const tokenId = useId();
  const expiresId = useId();
  const [token, setToken] = useState('');
  const [expiresOn, setExpiresOn] = useState('');
  const [pending, setPending] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [confirmOpen, setConfirmOpen] = useState(false);

  async function save(event: FormEvent) {
    event.preventDefault();
    setPending(true);
    setError(null);
    setMessage(null);
    try {
      const info = await saveCredentials(token, expiresOn || null);
      // El token no queda en el estado de la interfaz más de lo necesario.
      setToken('');
      onAccountChange(info);
      setMessage(`Token guardado para ${info.displayName ?? 'la cuenta'}.`);
    } catch (err) {
      setError(errorMessage(err, 'No se pudo guardar el token.'));
    } finally {
      setPending(false);
    }
  }

  async function clear() {
    setConfirmOpen(false);
    setError(null);
    setMessage(null);
    try {
      await clearCredentials();
      onAccountChange({ configured: false, displayName: null, tokenExpiresOn: null });
      setMessage('Token borrado.');
    } catch (err) {
      setError(errorMessage(err, 'No se pudo borrar el token.'));
    }
  }

  return (
    <section className="panel" aria-labelledby="credentials-title">
      <h2 id="credentials-title" className="panel__title">
        Token de Bitbucket
      </h2>
      <p className="panel__status">
        {account?.configured
          ? `Cuenta: ${account.displayName ?? 'sin nombre'}${
              account.tokenExpiresOn ? ` · vence el ${account.tokenExpiresOn}` : ''
            }`
          : 'Sin token configurado.'}
      </p>
      <form onSubmit={(event) => void save(event)}>
        <div className="field">
          <label htmlFor={tokenId}>API token (scopes de solo lectura)</label>
          <input
            id={tokenId}
            className="field__input"
            type="password"
            autoComplete="off"
            spellCheck={false}
            value={token}
            onChange={(event) => setToken(event.target.value)}
          />
        </div>
        <div className="field">
          <label htmlFor={expiresId}>Vencimiento (opcional)</label>
          <input
            id={expiresId}
            className="field__input"
            type="date"
            value={expiresOn}
            onChange={(event) => setExpiresOn(event.target.value)}
          />
        </div>
        <div className="panel__actions">
          <button type="submit" className="button" disabled={pending || token.trim() === ''}>
            {pending ? 'Verificando…' : 'Guardar token'}
          </button>
          {account?.configured && (
            <button type="button" className="button" onClick={() => setConfirmOpen(true)}>
              Borrar token
            </button>
          )}
        </div>
      </form>
      <p className="panel__hint" aria-live="polite">
        {message}
      </p>
      {error && (
        <p role="alert" className="panel__error">
          {error}
        </p>
      )}
      <ConfirmDialog
        open={confirmOpen}
        title="¿Borrar el token?"
        description="Se borra del llavero del sistema y el widget deja de mostrar PRs hasta que se cargue otro."
        confirmLabel="Borrar"
        onConfirm={() => void clear()}
        onCancel={() => setConfirmOpen(false)}
      />
    </section>
  );
}

type SettingsSectionProps = {
  settings: SettingsView;
  onSettingsChange: (settings: SettingsView) => void;
};

function toWatched(repo: RepoOption): WatchedRepo {
  return { workspace: repo.workspace, slug: repo.slug, uuid: repo.uuid, fullName: repo.fullName };
}

function ReposSection({ settings, onSettingsChange }: SettingsSectionProps) {
  const workspaceId = useId();
  const queryId = useId();
  const [workspaces, setWorkspaces] = useState<WorkspaceOption[]>([]);
  const [workspace, setWorkspace] = useState('');
  const [query, setQuery] = useState('');
  const [results, setResults] = useState<RepoOption[] | null>(null);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    listWorkspaces()
      .then((list) => {
        if (!cancelled) {
          setWorkspaces(list);
          setWorkspace((current) => current || (list[0]?.slug ?? ''));
        }
      })
      .catch((err: unknown) => {
        if (!cancelled) {
          setError(errorMessage(err, 'No se pudieron listar los workspaces.'));
        }
      });
    return () => {
      cancelled = true;
    };
  }, []);

  async function search(event: FormEvent) {
    event.preventDefault();
    setPending(true);
    setError(null);
    try {
      const page = await searchRepositories(workspace, query, 1);
      setResults(page.values);
    } catch (err) {
      setError(errorMessage(err, 'No se pudo buscar.'));
    } finally {
      setPending(false);
    }
  }

  async function save(watchedRepos: WatchedRepo[]) {
    setError(null);
    try {
      onSettingsChange(await updateSettings({ watchedRepos }));
    } catch (err) {
      setError(errorMessage(err, 'No se pudo guardar la lista de repositorios.'));
    }
  }

  const watchedUuids = new Set(settings.watchedRepos.map((repo) => repo.uuid));
  function toggle(repo: RepoOption, checked: boolean) {
    const others = settings.watchedRepos.filter((watched) => watched.uuid !== repo.uuid);
    void save(checked ? [...others, toWatched(repo)] : others);
  }

  return (
    <section className="panel" aria-labelledby="repos-title">
      <h2 id="repos-title" className="panel__title">
        Repositorios seguidos como revisor ({settings.watchedRepos.length}/
        {settings.maxWatchedRepos})
      </h2>
      {settings.watchedRepos.length > 0 && (
        <ul className="checklist">
          {settings.watchedRepos.map((repo) => (
            <li key={repo.uuid} className="checklist__option">
              <span>{repo.fullName}</span>
              <button
                type="button"
                className="button"
                onClick={() =>
                  void save(settings.watchedRepos.filter((watched) => watched.uuid !== repo.uuid))
                }
              >
                Dejar de seguir
              </button>
            </li>
          ))}
        </ul>
      )}
      <form onSubmit={(event) => void search(event)}>
        <div className="field">
          <label htmlFor={workspaceId}>Workspace</label>
          <select
            id={workspaceId}
            className="field__input"
            value={workspace}
            onChange={(event) => setWorkspace(event.target.value)}
          >
            {workspaces.map((option) => (
              <option key={option.uuid} value={option.slug}>
                {option.slug}
              </option>
            ))}
          </select>
        </div>
        <div className="field">
          <label htmlFor={queryId}>Buscar por nombre</label>
          <input
            id={queryId}
            className="field__input"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
          />
        </div>
        <button type="submit" className="button" disabled={pending || workspace === ''}>
          {pending ? 'Buscando…' : 'Buscar'}
        </button>
      </form>
      {results && (
        <ul className="checklist" aria-label="Resultados">
          {results.length === 0 && <li>Sin resultados.</li>}
          {results.map((repo) => (
            <li key={repo.uuid}>
              <label className="checklist__option">
                <input
                  type="checkbox"
                  checked={watchedUuids.has(repo.uuid)}
                  onChange={(event) => toggle(repo, event.target.checked)}
                />
                {repo.fullName}
              </label>
            </li>
          ))}
        </ul>
      )}
      {error && (
        <p role="alert" className="panel__error">
          {error}
        </p>
      )}
    </section>
  );
}

function IntervalSection({ settings, onSettingsChange }: SettingsSectionProps) {
  const intervalId = useId();
  const [error, setError] = useState<string | null>(null);

  async function change(minutes: number) {
    setError(null);
    try {
      onSettingsChange(await updateSettings({ pollIntervalMinutes: minutes }));
    } catch (err) {
      setError(errorMessage(err, 'No se pudo guardar el intervalo.'));
    }
  }

  return (
    <section className="panel" aria-labelledby="interval-title">
      <h2 id="interval-title" className="panel__title">
        Sincronización
      </h2>
      <div className="field">
        <label htmlFor={intervalId}>Actualizar cada</label>
        <select
          id={intervalId}
          className="field__input"
          value={settings.pollIntervalMinutes}
          onChange={(event) => void change(Number(event.target.value))}
        >
          {settings.pollIntervals.map((minutes) => (
            <option key={minutes} value={minutes}>
              {minutes} min
            </option>
          ))}
        </select>
      </div>
      {error && (
        <p role="alert" className="panel__error">
          {error}
        </p>
      )}
    </section>
  );
}
```

**Por qué:** El token se borra del estado apenas se guarda. Repos seguidos con "Dejar de seguir", búsqueda por workspace y checkboxes; intervalo. Escucha `settings://updated` para reflejar cambios hechos desde otra ventana.

### Paso 30: Datos de prueba

**Archivo:** `src/test/fixtures.ts`
**Líneas:** 1-48 (nuevo)
**Resuelve:** G17

**DESPUÉS (archivo completo):**

```ts
import type { PrCard } from '../ipc/bindings/PrCard';
import type { SettingsView } from '../ipc/bindings/SettingsView';
import type { Snapshot } from '../ipc/bindings/Snapshot';

/** Datos inventados para los tests (nunca datos reales). */
export function card(overrides: Partial<PrCard> = {}): PrCard {
  return {
    key: '{00000000-0000-4000-8000-0000000000a1}#1',
    id: 1,
    repoFullName: 'acme/web',
    title: 'Agrega login',
    authorName: 'Ana Pérez',
    authorInitials: 'AP',
    roles: ['reviewer'],
    sourceBranch: 'feature/login',
    destinationBranch: 'main',
    draft: false,
    state: 'OPEN',
    approvals: { approved: 0, reviewers: 1 },
    changesRequestedBy: [],
    build: 'NONE',
    commentCount: 0,
    taskCount: 0,
    updatedOn: '2026-12-09T12:00:00Z',
    collapsed: false,
    ...overrides,
  };
}

export function snapshot(overrides: Partial<Snapshot> = {}): Snapshot {
  return {
    cards: [card()],
    sync: { phase: 'idle', lastSyncAt: null, nextSyncAt: null, message: null },
    tokenExpiresInDays: null,
    ...overrides,
  };
}

export function settingsView(overrides: Partial<SettingsView> = {}): SettingsView {
  return {
    layer: 'bottom',
    pollIntervalMinutes: 2,
    pollIntervals: [1, 2, 5, 10],
    watchedRepos: [],
    maxWatchedRepos: 50,
    ...overrides,
  };
}
```

**Por qué:** Datos inventados, tipados con los bindings: si cambia un DTO, los tests no compilan.

### Paso 31: Tests del panel

**Archivo:** `src/windows/widget/SnapshotPanel.test.tsx`
**Líneas:** 1-130 (nuevo)
**Resuelve:** G16, G17

**DESPUÉS (archivo completo):**

```tsx
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { emit } from '@tauri-apps/api/event';
import { cleanup, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { SNAPSHOT_EVENT } from '../../ipc/events';
import { card, snapshot } from '../../test/fixtures';
import { SnapshotPanel } from './SnapshotPanel';

// Desmontar antes de limpiar los mocks: al desmontar se deja de escuchar eventos, y eso
// usa el mock que `clearMocks` borra.
afterEach(() => {
  cleanup();
  clearMocks();
});

describe('SnapshotPanel', () => {
  it('muestra el snapshot inicial y se actualiza con el evento', async () => {
    mockIPC((cmd) => (cmd === 'get_snapshot' ? snapshot() : null), { shouldMockEvents: true });

    render(<SnapshotPanel />);

    expect(await screen.findByRole('button', { name: 'Agrega login' })).toBeInTheDocument();
    expect(screen.getByText('acme/web · Revisor')).toBeInTheDocument();
    expect(screen.getByText('Al día')).toBeInTheDocument();

    await emit(
      SNAPSHOT_EVENT,
      snapshot({
        cards: [card({ title: 'Otro PR', roles: ['author', 'reviewer'], state: 'DECLINED' })],
        sync: { phase: 'offline', lastSyncAt: null, nextSyncAt: null, message: 'sin red' },
      }),
    );

    expect(await screen.findByRole('button', { name: 'Otro PR' })).toBeInTheDocument();
    expect(screen.getByText('acme/web · Autor y Revisor · Rechazado')).toBeInTheDocument();
    expect(screen.getByText('Sin conexión. sin red')).toBeInTheDocument();
  });

  it('abre el PR por clave y pide actualizar', async () => {
    const user = userEvent.setup();
    const calls: Array<{ cmd: string; args: unknown }> = [];
    mockIPC(
      (cmd, args) => {
        calls.push({ cmd, args });
        return cmd === 'get_snapshot' ? snapshot() : null;
      },
      { shouldMockEvents: true },
    );
    render(<SnapshotPanel />);

    await user.click(await screen.findByRole('button', { name: 'Agrega login' }));
    await user.click(screen.getByRole('button', { name: 'Actualizar' }));

    expect(calls).toContainEqual({
      cmd: 'open_pr',
      args: { key: '{00000000-0000-4000-8000-0000000000a1}#1' },
    });
    expect(calls.map((call) => call.cmd)).toContain('refresh_now');
  });

  it('quita un PR solo después de confirmar', async () => {
    const user = userEvent.setup();
    const removed: unknown[] = [];
    mockIPC(
      (cmd, args) => {
        if (cmd === 'remove_pr') removed.push(args);
        return cmd === 'get_snapshot' ? snapshot() : null;
      },
      { shouldMockEvents: true },
    );
    render(<SnapshotPanel />);

    await user.click(await screen.findByRole('button', { name: 'Quitar Agrega login' }));
    await user.click(screen.getByRole('button', { name: 'Cancelar' }));
    expect(removed).toEqual([]);

    await user.click(screen.getByRole('button', { name: 'Quitar Agrega login' }));
    await user.click(screen.getByRole('button', { name: 'Quitar' }));

    await waitFor(() => {
      expect(removed).toEqual([{ key: '{00000000-0000-4000-8000-0000000000a1}#1' }]);
    });
  });

  it('muestra el error de un comando', async () => {
    const user = userEvent.setup();
    mockIPC(
      (cmd) => {
        if (cmd === 'open_settings') {
          throw { code: 'window', message: 'no se pudo crear la ventana' };
        }
        return cmd === 'get_snapshot' ? snapshot({ cards: [] }) : null;
      },
      { shouldMockEvents: true },
    );
    render(<SnapshotPanel />);

    await user.click(await screen.findByRole('button', { name: 'Configuración' }));

    expect(await screen.findByRole('alert')).toHaveTextContent('no se pudo crear la ventana');
  });

  it('un snapshot inicial que llega después de un evento no lo pisa', async () => {
    let requested = false;
    let resolveInitial: (value: unknown) => void = () => {};
    mockIPC(
      (cmd) => {
        if (cmd !== 'get_snapshot') return null;
        requested = true;
        return new Promise((resolve) => {
          resolveInitial = resolve;
        });
      },
      { shouldMockEvents: true },
    );
    render(<SnapshotPanel />);
    // `get_snapshot` se pide recién después de suscribirse al evento.
    await waitFor(() => expect(requested).toBe(true));

    await emit(SNAPSHOT_EVENT, snapshot({ cards: [card({ title: 'Nuevo' })] }));
    expect(await screen.findByRole('button', { name: 'Nuevo' })).toBeInTheDocument();
    resolveInitial(snapshot({ cards: [card({ title: 'Viejo' })] }));

    await waitFor(() => {
      expect(screen.queryByRole('button', { name: 'Viejo' })).not.toBeInTheDocument();
    });
    expect(screen.getByRole('button', { name: 'Nuevo' })).toBeInTheDocument();
  });
});
```

**Por qué:** Incluye la carrera evento/respuesta inicial y la confirmación de **Quitar**.

### Paso 32: Tests del widget con eventos simulados

**Archivo:** `src/windows/widget/WidgetApp.test.tsx`
**Líneas:** 1-97 (reescrito; antes 77 líneas)
**Resuelve:** G17

**ANTES (archivo completo):**

```tsx
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { WidgetApp } from './WidgetApp';

afterEach(() => {
  clearMocks();
});

describe('WidgetApp (Hito 1)', () => {
  it('muestra la capa actual que informa Rust', async () => {
    mockIPC((cmd) => (cmd === 'get_layer_mode' ? 'top' : null));

    render(<WidgetApp />);

    await waitFor(() => {
      expect(screen.getByRole('radio', { name: 'Siempre encima' })).toBeChecked();
    });
  });

  it('cambia la capa invocando set_layer_mode', async () => {
    const user = userEvent.setup();
    const setCalls: unknown[] = [];
    mockIPC((cmd, args) => {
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
    mockIPC((cmd) => {
      if (cmd === 'get_layer_mode') {
        return 'bottom';
      }
      throw { code: 'window', message: 'No se pudo aplicar la capa.' };
    });
    render(<WidgetApp />);
    await waitFor(() => {
      expect(screen.getByRole('radio', { name: 'Fondo (detrás de las ventanas)' })).toBeChecked();
    });

    await user.click(screen.getByRole('radio', { name: 'Siempre encima' }));

    expect(await screen.findByRole('alert')).toHaveTextContent('No se pudo aplicar la capa.');
    expect(screen.getByRole('radio', { name: 'Fondo (detrás de las ventanas)' })).toBeChecked();
  });

  it('abre el modal de prueba y registra la cancelación', async () => {
    const user = userEvent.setup();
    mockIPC((cmd) => (cmd === 'get_layer_mode' ? 'bottom' : null));
    render(<WidgetApp />);

    await user.click(screen.getByRole('button', { name: 'Abrir modal de prueba' }));
    expect(screen.getByRole('dialog', { name: '¿Quitar este PR del escritorio?' })).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'Cancelar' }));

    expect(await screen.findByText('Última acción: cancelado')).toBeInTheDocument();
  });
});
```

**DESPUÉS (archivo completo):**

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

  it('abre el modal de prueba y registra la cancelación', async () => {
    const user = userEvent.setup();
    mockBackend((cmd) => (cmd === 'get_layer_mode' ? 'bottom' : null));
    render(<WidgetApp />);

    await user.click(screen.getByRole('button', { name: 'Abrir modal de prueba' }));
    expect(screen.getByRole('dialog', { name: '¿Quitar este PR del escritorio?' })).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'Cancelar' }));

    expect(await screen.findByText('Última acción: cancelado')).toBeInTheDocument();
  });
});
```

**Por qué:** El widget ahora escucha eventos: los tests usan `shouldMockEvents` y desmontan (`cleanup`) **antes** de `clearMocks`, porque dejar de escuchar usa el mock que `clearMocks` borra.

### Paso 33: Tests de la configuración

**Archivo:** `src/windows/settings/SettingsApp.test.tsx`
**Líneas:** 1-109 (nuevo)
**Resuelve:** G6, G17

**DESPUÉS (archivo completo):**

```tsx
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { settingsView } from '../../test/fixtures';
import { SettingsApp } from './SettingsApp';

// Desmontar antes de limpiar los mocks: al desmontar se deja de escuchar eventos, y eso
// usa el mock que `clearMocks` borra.
afterEach(() => {
  cleanup();
  clearMocks();
});

const CONFIGURED = { configured: true, displayName: 'Ana Pérez', tokenExpiresOn: null };
const UNCONFIGURED = { configured: false, displayName: null, tokenExpiresOn: null };
const REPO = {
  uuid: '{00000000-0000-4000-8000-0000000000a1}',
  workspace: 'acme',
  slug: 'web',
  name: 'Web',
  fullName: 'acme/web',
};

describe('SettingsApp (provisoria)', () => {
  it('guarda el token y lo borra del campo', async () => {
    const user = userEvent.setup();
    const calls: Array<{ cmd: string; args: unknown }> = [];
    mockIPC(
      (cmd, args) => {
        calls.push({ cmd, args });
        if (cmd === 'get_account') return UNCONFIGURED;
        if (cmd === 'get_settings') return settingsView();
        if (cmd === 'save_credentials') return CONFIGURED;
        if (cmd === 'list_workspaces') return [];
        return null;
      },
      { shouldMockEvents: true },
    );
    render(<SettingsApp />);
    const input = await screen.findByLabelText('API token (scopes de solo lectura)');

    await user.type(input, 'token-de-prueba');
    await user.click(screen.getByRole('button', { name: 'Guardar token' }));

    expect(await screen.findByText('Token guardado para Ana Pérez.')).toBeInTheDocument();
    expect(input).toHaveValue('');
    expect(calls).toContainEqual({
      cmd: 'save_credentials',
      args: { token: 'token-de-prueba', expiresOn: null },
    });
  });

  it('muestra el error si Bitbucket rechaza el token', async () => {
    const user = userEvent.setup();
    mockIPC(
      (cmd) => {
        if (cmd === 'get_account') return UNCONFIGURED;
        if (cmd === 'get_settings') return settingsView();
        if (cmd === 'save_credentials') {
          throw { code: 'missing_scopes', message: 'al token le faltan permisos' };
        }
        return null;
      },
      { shouldMockEvents: true },
    );
    render(<SettingsApp />);

    await user.type(await screen.findByLabelText('API token (scopes de solo lectura)'), 'x');
    await user.click(screen.getByRole('button', { name: 'Guardar token' }));

    expect(await screen.findByRole('alert')).toHaveTextContent('al token le faltan permisos');
  });

  it('busca repositorios y sigue uno', async () => {
    const user = userEvent.setup();
    const updates: unknown[] = [];
    mockIPC(
      (cmd, args) => {
        if (cmd === 'get_account') return CONFIGURED;
        if (cmd === 'get_settings') return settingsView();
        if (cmd === 'list_workspaces') return [{ uuid: '{w}', slug: 'acme' }];
        if (cmd === 'search_repositories') {
          return { values: [REPO], page: 1, hasNext: false, size: 1 };
        }
        if (cmd === 'update_settings') {
          updates.push(args);
          return settingsView({ watchedRepos: [{ ...REPO }] });
        }
        return null;
      },
      { shouldMockEvents: true },
    );
    render(<SettingsApp />);
    await screen.findByRole('option', { name: 'acme' });

    await user.click(screen.getByRole('button', { name: 'Buscar' }));
    await user.click(await screen.findByRole('checkbox', { name: 'acme/web' }));

    expect(updates).toEqual([
      {
        patch: {
          watchedRepos: [{ workspace: 'acme', slug: 'web', uuid: REPO.uuid, fullName: 'acme/web' }],
        },
      },
    ]);
    expect(await screen.findByRole('checkbox', { name: 'acme/web' })).toBeChecked();
  });
});
```

**Por qué:** —

### Paso 34: Tests del enrutado

**Archivo:** `src/windows/AppForWindow.test.tsx`
**Líneas:** 1-40 (nuevo)
**Resuelve:** G11

**DESPUÉS (archivo completo):**

```tsx
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { settingsView } from '../test/fixtures';
import { AppForWindow } from './AppForWindow';

// Desmontar antes de limpiar los mocks: al desmontar se deja de escuchar eventos, y eso
// usa el mock que `clearMocks` borra.
afterEach(() => {
  cleanup();
  clearMocks();
});

describe('AppForWindow', () => {
  it('la ventana settings muestra la configuración', async () => {
    mockIPC(
      (cmd) => {
        if (cmd === 'get_account')
          return { configured: false, displayName: null, tokenExpiresOn: null };
        if (cmd === 'get_settings') return settingsView();
        return null;
      },
      { shouldMockEvents: true },
    );

    render(<AppForWindow label="settings" />);

    expect(
      await screen.findByRole('heading', { name: 'Configuración (provisoria)' }),
    ).toBeInTheDocument();
  });

  it('cualquier otra ventana muestra el widget', () => {
    mockIPC(() => null, { shouldMockEvents: true });

    render(<AppForWindow label="widget" />);

    expect(screen.getByRole('heading', { name: 'PR Widget' })).toBeInTheDocument();
  });
});
```

**Por qué:** —

### Paso 35: README: estado

**Archivo:** `README.md`
**Líneas:** línea de estado
**Resuelve:** G24

**Cambio 1** (líneas 3-7 del archivo actual)

**ANTES:**

```markdown
Widget de escritorio para **Windows** y **macOS** que mantiene a la vista, en la esquina superior derecha de la pantalla, los pull requests de **Bitbucket Cloud** que creaste o en los que sos revisor, hasta que se mergean.

> **Estado:** en desarrollo, Hito 2 de 9 (núcleo en Rust: token en el llavero, configuración y cliente de Bitbucket). Todavía no muestra PRs. macOS está en **beta** hasta validarlo en hardware real (ver `docs/pruebas-manuales.md`).

## Qué hará
```

**DESPUÉS:**

```markdown
Widget de escritorio para **Windows** y **macOS** que mantiene a la vista, en la esquina superior derecha de la pantalla, los pull requests de **Bitbucket Cloud** que creaste o en los que sos revisor, hasta que se mergean.

> **Estado:** en desarrollo, Hito 4 de 9 (sincronización con Bitbucket y ventana de configuración provisoria). El widget ya muestra la lista de PRs reales; las tarjetas definitivas llegan en el Hito 6. macOS está en **beta** hasta validarlo en hardware real (ver `docs/pruebas-manuales.md`).

## Qué hará
```


**Por qué:** —

### Paso 36: Arquitectura: espera y errores, permisos, bindings

**Archivo:** `docs/arquitectura.md`
**Líneas:** poller, contrato
**Resuelve:** G24

**Cambio 1** (líneas 216-226 del archivo actual)

**ANTES:**

```markdown
**Presupuesto de cuota** (ejemplo: 2 workspaces + 10 repos, cada 2 min): (2 + 10) × 30 = **360 req/h** + detalles ocasionales, contra 1.000/h. El selector de repos mostrará la **estimación en vivo** y advertirá por encima de ~600 req/h (la cuota es por usuario y la comparten otras herramientas que use la misma cuenta).

**Errores y backoff**:

- `401` → estado `unauthorized` ("token inválido o vencido"), se detiene el polling hasta que se guarde un token nuevo.
- `429` → backoff exponencial (2×, máx. 30 min), respetando `Retry-After` si llegara.
- Error de red → estado `offline`, reintento con backoff; al volver la red, ciclo inmediato.
- Suspensión detectada (salto del reloj monotónico mayor que 2× el intervalo) → ciclo inmediato al despertar.
- Ciclos **nunca concurrentes** (un único loop; el refresco manual solo "despierta" el loop mediante `tokio::sync::Notify`).

### Reglas de las tarjetas (dominio)
```

**DESPUÉS:**

```markdown
**Presupuesto de cuota** (ejemplo: 2 workspaces + 10 repos, cada 2 min): (2 + 10) × 30 = **360 req/h** + detalles ocasionales, contra 1.000/h. El selector de repos mostrará la **estimación en vivo** y advertirá por encima de ~600 req/h (la cuota es por usuario y la comparten otras herramientas que use la misma cuenta).

**Errores y espera** (`poller.rs`; un solo loop, nunca ciclos concurrentes: "Actualizar" y los cambios de configuración solo lo despiertan con `tokio::sync::Notify`):

| Resultado del ciclo                                   | Fase           | Próximo ciclo                                                             |
| ----------------------------------------------------- | -------------- | ------------------------------------------------------------------------- |
| Bien (aunque alguna fuente haya fallado)              | `idle`         | Después del intervalo                                                     |
| Sin token                                             | `unconfigured` | Cuando se guarde un token                                                 |
| `401`, o al token le faltan scopes                    | `unauthorized` | Cuando se guarde un token nuevo (no se reintenta solo)                    |
| `429`                                                 | `rate_limited` | `max(60 s × 2^(n-1), Retry-After)`, con tope de 30 min                    |
| Sin red o timeout                                     | `offline`      | `30 s × 2^(n-1)`, con tope en el intervalo                                |
| Otro error que impide reconciliar (p. ej. workspaces) | `error`        | Igual que sin red                                                         |
| Las credenciales cambiaron mientras corría            | —              | Se descarta sin tocar el tracker y se repite enseguida con el token nuevo |

- Cortan el ciclo sin tocar el tracker: `401`, scopes faltantes, `429`, red y timeout (todas las fuentes fallarían igual).
- Un `403`/`404` en el listado de un repo cuenta como "respondió sin PRs" (repo borrado o sin acceso). Cualquier otro error marca solo esa fuente como fallida: sus PRs quedan como estaban.
- La espera se hace en tramos de 30 s contra la hora del sistema: después de una suspensión, el ciclo atrasado corre apenas la PC despierta.
- Los logs solo muestran conteos y códigos de error: nunca títulos, nombres de repos ni el token.

### Reglas de las tarjetas (dominio)
```

**Cambio 2** (líneas 254-311 del archivo actual)

**ANTES:**

````markdown
**Comandos** (todos validan su entrada en Rust):

| Comando                                   | Ventana          | Descripción                                                                                                                                  |
| ----------------------------------------- | ---------------- | -------------------------------------------------------------------------------------------------------------------------------------------- |
| `get_snapshot`                            | widget           | Snapshot actual (cards + estado de sync)                                                                                                     |
| `refresh_now`                             | widget, settings | Despierta el poller                                                                                                                          |
| `set_collapsed(key, collapsed)`           | widget           | Persiste colapso                                                                                                                             |
| `remove_pr(key)`                          | widget           | Oculta/elimina (la confirmación es UI)                                                                                                       |
| `open_pr(key)`                            | widget           | Abre en el navegador la URL **guardada en Rust** (nunca una URL enviada por el frontend); se valida que empiece con `https://bitbucket.org/` |
| `report_content_height(px)`               | widget           | Rust ajusta y recorta el alto de la ventana                                                                                                  |
| `open_settings`                           | widget           | Crea/enfoca la ventana settings                                                                                                              |
| `get_settings` / `update_settings(patch)` | settings         | Config no secreta                                                                                                                            |
| `get_account`                             | settings         | `{ configured, displayName, tokenExpiresOn? }` (nunca el token)                                                                              |
| `save_credentials(token, expiresOn?)`     | settings         | Valida con `GET /2.0/user` antes de guardar en el llavero                                                                                    |
| `clear_credentials`                       | settings         | Borra el token del llavero y el estado                                                                                                       |
| `list_workspaces`                         | settings         | Para el selector                                                                                                                             |
| `search_repositories(ws, query, page)`    | settings         | `role=member` + `q=name~"..."`                                                                                                               |

**Eventos**: `snapshot://updated` (payload `Snapshot`), `settings://updated`.

**Tipos compartidos** generados desde Rust con **`ts-rs`** a `src/ipc/bindings/` (evita desalineación de tipos entre front y back).

```ts
// forma orientativa del DTO (el definitivo lo generará ts-rs)
type Snapshot = {
  cards: PrCard[];
  sync: {
    phase:
      'unconfigured' | 'syncing' | 'idle' | 'offline' | 'rate_limited' | 'unauthorized' | 'error';
    lastSyncAt: string | null;
    nextSyncAt: string | null;
    message: string | null;
  };
  tokenExpiresInDays: number | null;
};
type PrCard = {
  key: string;
  id: number;
  repoFullName: string;
  title: string;
  authorName: string;
  authorInitials: string;
  roles: ('author' | 'reviewer')[];
  sourceBranch: string;
  destinationBranch: string;
  draft: boolean;
  state: 'OPEN' | 'DECLINED' | 'SUPERSEDED';
  approvals: { approved: number; reviewers: number };
  changesRequestedBy: string[];
  build: 'SUCCESSFUL' | 'FAILED' | 'INPROGRESS' | 'STOPPED' | 'NONE';
  commentCount: number;
  taskCount: number;
  updatedOn: string;
  collapsed: boolean;
};
```

### Persistencia
````

**DESPUÉS:**

```markdown
**Comandos** (todos validan su entrada en Rust):

| Comando                                   | Ventana          | Descripción                                                                                                                                                            |
| ----------------------------------------- | ---------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `get_snapshot`                            | widget, settings | Snapshot actual (cards + estado de sync)                                                                                                                               |
| `refresh_now`                             | widget, settings | Despierta el poller                                                                                                                                                    |
| `set_collapsed(key, collapsed)`           | widget           | Persiste colapso                                                                                                                                                       |
| `remove_pr(key)`                          | widget           | Oculta/elimina (la confirmación es UI)                                                                                                                                 |
| `open_pr(key)`                            | widget           | Abre en el navegador la URL **guardada en Rust** (nunca una URL enviada por el frontend); se valida el host parseado (`https`, `bitbucket.org`, sin usuario ni puerto) |
| `report_content_height(px)` _(Hito 6)_    | widget           | Rust ajusta y recorta el alto de la ventana                                                                                                                            |
| `open_settings`                           | widget           | Crea/enfoca la ventana settings                                                                                                                                        |
| `get_settings` / `update_settings(patch)` | settings         | Config no secreta                                                                                                                                                      |
| `get_account`                             | settings         | `{ configured, displayName, tokenExpiresOn? }` (nunca el token)                                                                                                        |
| `save_credentials(token, expiresOn?)`     | settings         | Valida con `GET /2.0/user` antes de guardar en el llavero                                                                                                              |
| `clear_credentials`                       | settings         | Borra el token del llavero y el estado                                                                                                                                 |
| `list_workspaces`                         | settings         | Para el selector                                                                                                                                                       |
| `search_repositories(ws, query, page)`    | settings         | `role=member` + `q=name~"..."`                                                                                                                                         |

Cada comando necesita su permiso `allow-<comando>` en la capability de la ventana (`src-tauri/capabilities/widget.json` y `settings.json`): el widget no puede invocar los de credenciales ni los de configuración. `get_layer_mode` y `set_layer_mode` están en las dos (el selector se muda a configuración en el Hito 7).

**Eventos**: `snapshot://updated` (payload `Snapshot`), `settings://updated` (payload `SettingsView`).

**Tipos compartidos** generados desde Rust con **`ts-rs`** a `src/ipc/bindings/` (evita desalineación de tipos entre front y back):

- Se regeneran al correr `cargo test` (`TS_RS_EXPORT_DIR` en `src-tauri/.cargo/config.toml`) y se commitean; la CI falla si quedaron desactualizados.
- No se editan a mano (ESLint y Prettier los ignoran).
- Los ids de PR se exportan como `number` (`#[ts(type = "number")]`): son chicos y un `bigint` no se puede serializar a JSON.
- Las fechas llegan como texto ISO 8601 (`chrono` serializa así).

### Persistencia
```


**Por qué:** Documenta el comportamiento implementado (tabla de retardos) en lugar del previsto.

### Paso 37: Pruebas manuales S1–S13

**Archivo:** `docs/pruebas-manuales.md`
**Líneas:** nueva sección
**Resuelve:** G24

**Cambio 1** (líneas 26-29 del archivo actual)

**ANTES:**

```markdown
| W13 | Cambiar a **Siempre encima**, cerrar la app (Administrador de tareas o Ctrl+C en `pnpm tauri dev`) y volver a abrirla | Arranca en **Siempre encima** (la capa se guarda en `%APPDATA%\io.github.ferrna.prwidget\settings.json`).                                   |

## macOS (requiere un compañero con Mac)
```

**DESPUÉS:**

```markdown
| W13 | Cambiar a **Siempre encima**, cerrar la app (Administrador de tareas o Ctrl+C en `pnpm tauri dev`) y volver a abrirla | Arranca en **Siempre encima** (la capa se guarda en `%APPDATA%\io.github.ferrna.prwidget\settings.json`).                                   |

## Sincronización con Bitbucket (Hito 4)

Usar un token de prueba con los 4 scopes de solo lectura (ver README). Tener a mano un PR propio abierto y otro en un repo donde se es revisor.

| #   | Prueba                                                                                    | Esperado                                                                                                                                            |
| --- | ----------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------- |
| S1  | Iniciar la app sin token                                                                  | El panel dice **Sin configurar** y pide el token.                                                                                                   |
| S2  | **Configuración** → pegar un token inválido → **Guardar token**                           | Error en rojo. No se guarda nada (el widget sigue en **Sin configurar**).                                                                           |
| S3  | Guardar un token válido                                                                   | "Token guardado para …". En segundos el widget pasa a **Al día** y lista los PRs propios abiertos.                                                  |
| S4  | Buscar un repo donde se es revisor y marcarlo                                             | Aparece en "Repositorios seguidos". El widget suma los PRs donde se es revisor.                                                                     |
| S5  | Clic en el título de un PR                                                                | Se abre en el navegador.                                                                                                                            |
| S6  | Mergear un PR propio en Bitbucket y pulsar **Actualizar**                                 | Desaparece del widget.                                                                                                                              |
| S7  | Rechazar (decline) un PR y pulsar **Actualizar**                                          | Queda con "· Rechazado".                                                                                                                            |
| S8  | Desconectar la red y pulsar **Actualizar**                                                | **Sin conexión**; los PRs siguen visibles. Al volver la red, se recupera solo en menos de un intervalo.                                             |
| S9  | Cambiar el intervalo a 1 min y esperar                                                    | "Al día" se refresca cada minuto (la hora del próximo ciclo cambia).                                                                                |
| S10 | **Borrar token** → confirmar                                                              | El widget vuelve a **Sin configurar** y sin PRs.                                                                                                    |
| S11 | Revocar el token en Bitbucket y pulsar **Actualizar**                                     | **Token inválido o vencido**; no reintenta solo hasta guardar otro.                                                                                 |
| S12 | Reaparición: **Quitar** un PR donde se es revisor (confirmar) y que el autor pida cambios | Vuelve a aparecer. Anotar si **comentar** en el PR también lo hace reaparecer (B5 del Hito 3: depende de si Bitbucket actualiza `participated_on`). |
| S13 | Suspender la PC más que el intervalo y reanudar                                           | Sincroniza dentro de los 30 s siguientes al despertar.                                                                                              |

## macOS (requiere un compañero con Mac)
```


**Por qué:** Incluye la reaparición (S12, con la observación de B5) y la suspensión (S13).

### Paso 38: Generar los bindings

**Archivo:** `src/ipc/bindings/*.ts`
**Líneas:** 16 archivos (generados)
**Resuelve:** G12, G13, G14

Se generan con `cargo test` (no se escriben a mano):

- `AccountInfo.ts`
- `Approvals.ts`
- `BuildSummary.ts`
- `CardState.ts`
- `LayerMode.ts`
- `PrCard.ts`
- `RepoOption.ts`
- `RepoSearchPage.ts`
- `Role.ts`
- `SettingsPatch.ts`
- `SettingsView.ts`
- `Snapshot.ts`
- `SyncPhase.ts`
- `SyncStatus.ts`
- `WatchedRepo.ts`
- `WorkspaceOption.ts`

**Por qué:** Se commitean; la CI comprueba que estén al día.

### Paso 39: Verificación

**Archivo:** ninguno (comandos)
**Resuelve:** todos (comprobación)

```powershell
Set-Location src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test                      # regenera los bindings
git status --porcelain -- ../src/ipc/bindings   # sin cambios
# opcional, con BITBUCKET_API_TOKEN en el entorno (solo imprime conteos):
cargo test poller_real -- --ignored --nocapture
```

```bash
pnpm check
git grep --untracked -n -i -I -E -f <patrones privados fuera del repo> -- .
```

**Por qué:** el hito toca casi todos los módulos de Rust y el punto de entrada del frontend, así que corresponde la suite completa de los dos lados.

## Orden de ejecución

1. Pasos 1–2 (dependencias y `TS_RS_EXPORT_DIR`): sin dependencias.
2. Pasos 3–8 (`error`, `window`, `settings`, `tracker`): los usan `dto`, `poller` y `commands`.
3. Paso 9 (`dto.rs`), después el 10 (`poller.rs`, usa `dto`, `reconcile_if` y `NotConfigured`) y el 11 (`commands.rs`, usa los dos).
4. Pasos 12–16 (`lib.rs`, `build.rs`, capabilities, `tauri.conf.json`): un comando sin permiso compila pero falla en tiempo de ejecución.
5. Paso 38 (generar bindings con `cargo test`): el frontend los importa.
6. Pasos 17–18 (`.prettierignore`, CI).
7. Pasos 19–34 (frontend): `types`/`commands`/`events` → hook → enrutado → panel → configuración → tests.
8. Pasos 35–37 (documentación).
9. Paso 39 (verificación).

## Cobertura de gaps

| Gap | Descripción | Paso(s) | Estado |
|---|---|---|---|
| G1 | Poller (loop, ciclo, estado) | 1, 10, 12 | Cubierto |
| G2 | Cobertura y errores dentro del ciclo | 8, 10 (`aborts_cycle`, `means_no_access`, tests wiremock) | Cubierto |
| G3 | Cliente reutilizado (ETag) e invalidado al cambiar credenciales | 8, 10 (`ClientSlot` por generación), 11 | Cubierto |
| G4 | Backoff, suspensión y despertar manual | 10 (`next_delay`, `wait`), 36 | Cubierto |
| G5 | Comandos del widget | 1, 3, 11, 20 | Cubierto |
| G6 | Comandos de configuración | 9, 11, 20, 29, 33 | Cubierto |
| G7 | Token como secreto en el IPC | 1, 11 | Cubierto (`SecretBox<String>`, ver "Cambios") |
| G8 | Eventos | 10, 11, 22 | Cubierto |
| G9 | Ventana `settings` de instancia única | 4, 11 | Cubierto |
| G10 | Permisos por ventana | 13, 14, 15, 16 | Cubierto |
| G11 | Enrutado por label | 24, 25, 34 | Cubierto |
| G12 | DTOs con `TS` | 4, 5, 6, 7, 9, 19, 38 | Cubierto |
| G13 | `id` como `number` | 7, 38 | Cubierto |
| G14 | Bindings al día y fuera de Prettier | 1, 2, 17, 18, 38 | Cubierto |
| G15 | `not_configured` | 3 | Cubierto |
| G16 | `useSnapshot` sin carrera | 23, 31 | Cubierto |
| G17 | Vistas provisorias | 26, 27, 28, 29, 30, 31, 32, 33 | Cubierto |
| G18 | `open_pr` valida el host parseado | 11 (`validate_pr_url` + tests) | Cubierto |
| G19 | `token_expires_in_days` | 9, 10 | Cubierto |
| G20 | Quitar `allow(dead_code)` | 8, 12 | Cubierto |
| G21 | Un PR malformado degrada solo su fuente | 10 | Cubierto (aceptado como está, ver revisión) |
| G22 | Mensajes de estado | 10 (`NOT_CONFIGURED_MESSAGE`, fuentes parciales), 26 | Cubierto |
| G23 | Logs sin datos de la empresa | 10 (`log_source_error`), 11 | Cubierto |
| G24 | Documentación | 35, 36, 37 | Cubierto |

## Checklist de verificación post-implementación

- [ ] `cargo fmt --check` y `cargo clippy --all-targets -- -D warnings` sin errores.
- [ ] `cargo test` pasa y no deja cambios en `src/ipc/bindings`.
- [ ] `pnpm check` pasa (sin errores no manejados de Vitest).
- [ ] Ningún log imprime títulos, repos, URLs ni el token (`grep -n "eprintln" src-tauri/src`).
- [ ] El token no aparece en ningún `Debug`, evento ni respuesta.
- [ ] El widget no tiene permisos de credenciales ni de configuración (`capabilities/widget.json`).
- [ ] `open_pr` solo abre URLs guardadas en Rust y validadas.
- [ ] Cada archivo modificado se leyó completo antes de editarlo.
- [ ] Sin imports sin usar ni `TODO`/`FIXME`.
- [ ] Los tests usan solo datos inventados (`acme`, uuids `{00000000-…}`).
- [ ] Barrido de datos privados limpio.
- [ ] Prueba manual de punta a punta (S1–S13 de `docs/pruebas-manuales.md`) en la Fase 3.
