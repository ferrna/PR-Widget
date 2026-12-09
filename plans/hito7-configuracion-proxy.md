# Proxy de implementación: Hito 7, UI de configuración

> Basado en: [plans/hito7-configuracion-revision.md](./hito7-configuracion-revision.md)
> Gaps a resolver: G1–G11 (todos).

El código se escribió y verificó en un worktree descartable: `cargo fmt --check`, `cargo clippy --all-targets -D warnings`, `cargo test` (205 ok), bindings regenerados, `pnpm check` (typecheck, lint, formato y 70 tests). Los bloques ANTES salen de `git show HEAD:<archivo>` y se comprobó por script que aplicar cada reemplazo reproduce el archivo final.

## Tabla de referencia rápida

| Paso | Archivo | Acción | Líneas | Descripción |
|---|---|---|---|---|
| 1 | `src-tauri/Cargo.toml` | Modificar | dependencias, después de `tauri-plugin-single-instance` | Plugin de autostart |
| 2 | `src-tauri/src/quota.rs` | Crear | 1-119 (nuevo) | Estimación de la cuota |
| 3 | `src-tauri/src/error.rs` | Modificar | `NotFound`, variante nueva, `code()` | Error de autostart y texto neutro |
| 4 | `src-tauri/src/settings.rs` | Modificar | `SettingsState::update` | Texto neutro |
| 5 | `src-tauri/src/tracker/store.rs` | Modificar | mensaje de estado ilegible | Texto neutro |
| 6 | `src-tauri/src/bitbucket/endpoints.rs` | Modificar | `verify_token`, `VerifiedToken`, `write_scopes`, tests | Scopes de escritura del token |
| 7 | `src-tauri/src/poller.rs` | Modificar | `PollerState`, `CycleReport`, `sync_once`, `settings_view`, `emit_settings`, tests | Workspaces conocidos y vista de configuración |
| 8 | `src-tauri/src/dto.rs` | Modificar | imports, `AccountInfo`, `SavedCredentials`, `SettingsView`, tests | Cuota, días hasta el vencimiento y resultado de guardar el token |
| 9 | `src-tauri/src/commands.rs` | Modificar | imports, `get_settings`, `update_settings`, `get_account`, `set_token_expiry`, `save_credentials`, `list_workspaces`, `get_autostart`, `set_autostart` | Comandos nuevos y vista con cuota |
| 10 | `src-tauri/src/lib.rs` | Modificar | módulos, plugins, `generate_handler!` | Registrar módulo, plugin y comandos |
| 11 | `src-tauri/build.rs` | Modificar | lista de comandos | Manifiesto de comandos |
| 12 | `src-tauri/capabilities/settings.json` | Modificar | descripción y permisos | Permisos de la ventana de configuración |
| 13 | `src-tauri/Cargo.lock` | Generar | 6 archivos (generados) | Regenerar `Cargo.lock` y los bindings |
| 14 | `src/ipc/commands.ts` | Modificar | imports, `saveCredentials`, `setTokenExpiry`, `getAutostart`, `setAutostart` | Comandos del frontend |
| 15 | `src/test/fixtures.ts` | Modificar | imports, `settingsView`, `account`, `NO_ACCOUNT` | Fixtures |
| 16 | `src/windows/tokenExpiry.ts` | Crear | 1-33 (nuevo) | Aviso de vencimiento (compartido) |
| 17 | `src/windows/tokenExpiry.test.ts` | Crear | 1-40 (nuevo) | Tests del aviso de vencimiento |
| 18 | `src/windows/widget/WidgetApp.tsx` | Modificar | imports, aviso antes del error | Aviso de vencimiento en el widget |
| 19 | `src/windows/widget/WidgetApp.test.tsx` | Modificar | dos tests nuevos al final | Tests del aviso en el widget |
| 20 | `src/windows/settings/types.ts` | Crear | 1-21 (nuevo) | Tipos y fechas compartidas |
| 21 | `src/windows/settings/SettingsApp.tsx` | Reescribir | 1-88 (reescrito; antes 506 líneas) | Contenedor de la ventana |
| 22 | `src/windows/settings/CredentialsSection.tsx` | Crear | 1-242 (nuevo) | Sección del token |
| 23 | `src/windows/settings/QuotaSummary.tsx` | Crear | 1-45 (nuevo) | Cuota estimada |
| 24 | `src/windows/settings/RepoSelector.tsx` | Crear | 1-233 (nuevo) | Selector de repositorios |
| 25 | `src/windows/settings/GeneralSection.tsx` | Crear | 1-98 (nuevo) | Sección General |
| 26 | `src/windows/settings/NotificationsSection.tsx` | Crear | 1-85 (nuevo) | Sección de notificaciones |
| 27 | `src/styles/global.css` | Modificar | aviso del widget, ventana de configuración, `checklist__option--row` | Estilos |
| 28 | `src/windows/settings/SettingsApp.test.tsx` | Reescribir | 1-63 (reescrito; antes 263 líneas) | Tests del contenedor |
| 29 | `src/windows/settings/CredentialsSection.test.tsx` | Crear | 1-155 (nuevo) | Tests de la sección del token |
| 30 | `src/windows/settings/RepoSelector.test.tsx` | Crear | 1-189 (nuevo) | Tests del selector |
| 31 | `src/windows/settings/GeneralSection.test.tsx` | Crear | 1-71 (nuevo) | Tests de General |
| 32 | `src/windows/settings/NotificationsSection.test.tsx` | Crear | 1-106 (nuevo) | Tests de notificaciones |
| 33 | `src/windows/AppForWindow.test.tsx` | Modificar | test de la ventana `settings` | Test del enrutamiento |
| 34 | `docs/arquitectura.md` | Modificar | árbol, cuota, comandos, capa, sección nueva, roadmap | Arquitectura |
| 35 | `docs/pruebas-manuales.md` | Modificar | sección nueva y macOS | Pruebas manuales C1–C9 y M11 |
| 36 | `README.md` | Modificar | estado y Configuración | README |

## Pasos de implementación

### Paso 1: Plugin de autostart

**Archivo:** `src-tauri/Cargo.toml`
**Líneas:** dependencias, después de `tauri-plugin-single-instance`
**Resuelve:** G10

**Cambio 1** (líneas 45-48 del archivo actual)

**ANTES:**

```toml
# Una sola instancia: abrir la app de nuevo trae el widget al frente.
tauri-plugin-single-instance = "2.5"

# Ya es dependencia de Tauri: no suma otra versión.
```

**DESPUÉS:**

```toml
# Una sola instancia: abrir la app de nuevo trae el widget al frente.
tauri-plugin-single-instance = "2.5"
# Iniciar con el sistema (interruptor en Configuración). Solo desde Rust: el frontend no
# tiene los permisos del plugin, usa los comandos `get_autostart` / `set_autostart`.
tauri-plugin-autostart = "2.7"

# Ya es dependencia de Tauri: no suma otra versión.
```


**Por qué:** Plugin oficial de Tauri. Se usa solo desde Rust (sin permisos para el frontend), como notificaciones.

### Paso 2: Estimación de la cuota

**Archivo:** `src-tauri/src/quota.rs`
**Líneas:** 1-119 (nuevo)
**Resuelve:** G1

**DESPUÉS (archivo completo):**

```rust
//! Estimación de la cuota de la API de Bitbucket: 1.000 consultas por hora por usuario,
//! compartidas con otras herramientas que use la misma cuenta. Con un token personal
//! Bitbucket no informa el consumo (no llegan las cabeceras `X-RateLimit-*`), así que la
//! app lo estima.
//!
//! Cada ciclo consulta una vez cada workspace (mis PRs) y cada repo seguido (soy
//! revisor). Los builds y los PRs que desaparecen suman consultas ocasionales que la
//! estimación no cuenta.

use serde::Serialize;
use ts_rs::TS;

/// Consultas por hora que permite Bitbucket.
pub const HOURLY_LIMIT: u32 = 1000;
/// Por encima de esto se advierte: deja margen para otras herramientas y los builds.
pub const WARN_ABOVE: u32 = 600;

/// Qué tan cerca del límite queda la estimación.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum QuotaLevel {
    /// Hasta [`WARN_ABOVE`].
    Ok,
    /// Entre [`WARN_ABOVE`] y [`HOURLY_LIMIT`].
    High,
    /// Más que [`HOURLY_LIMIT`]: Bitbucket va a responder 429.
    Over,
}

/// Consultas por hora estimadas con la configuración actual.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct QuotaEstimate {
    /// Consultas por hora (sin las ocasionales de builds).
    pub requests_per_hour: u32,
    /// Workspaces de la cuenta (cada uno es una consulta por ciclo).
    pub workspaces: u32,
    /// `false` si todavía no se conoce cuántos workspaces hay (se asume 1).
    pub workspaces_known: bool,
    /// Repos seguidos como revisor.
    pub repos: u32,
    /// Nivel respecto de los umbrales.
    pub level: QuotaLevel,
    /// Umbral de advertencia ([`WARN_ABOVE`]).
    pub warn_above: u32,
    /// Límite de Bitbucket ([`HOURLY_LIMIT`]).
    pub hourly_limit: u32,
}

/// Estima las consultas por hora: `(workspaces + repos) × ciclos por hora`. Sin el
/// número de workspaces (antes del primer ciclo), se asume 1.
pub fn estimate(workspaces: Option<u32>, repos: usize, interval_minutes: u32) -> QuotaEstimate {
    let known = workspaces.is_some();
    let workspaces = workspaces.unwrap_or(1);
    let repos = u32::try_from(repos).unwrap_or(u32::MAX);
    let cycles_per_hour = 60_u32.div_ceil(interval_minutes.max(1));
    let requests_per_hour = workspaces
        .saturating_add(repos)
        .saturating_mul(cycles_per_hour);
    let level = if requests_per_hour > HOURLY_LIMIT {
        QuotaLevel::Over
    } else if requests_per_hour > WARN_ABOVE {
        QuotaLevel::High
    } else {
        QuotaLevel::Ok
    };
    QuotaEstimate {
        requests_per_hour,
        workspaces,
        workspaces_known: known,
        repos,
        level,
        warn_above: WARN_ABOVE,
        hourly_limit: HOURLY_LIMIT,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ejemplo_de_la_documentacion() {
        // 2 workspaces + 10 repos, cada 2 min: 12 × 30 = 360.
        let estimate = estimate(Some(2), 10, 2);

        assert_eq!(estimate.requests_per_hour, 360);
        assert_eq!(estimate.level, QuotaLevel::Ok);
        assert!(estimate.workspaces_known);
    }

    #[test]
    fn sin_workspaces_conocidos_asume_uno() {
        let estimate = estimate(None, 4, 5);

        assert_eq!(estimate.workspaces, 1);
        assert!(!estimate.workspaces_known);
        assert_eq!(estimate.requests_per_hour, 60);
    }

    #[test]
    fn niveles_en_los_umbrales() {
        // Cada 1 min: (1 + repos) × 60.
        assert_eq!(estimate(Some(10), 0, 1).level, QuotaLevel::Ok); // 600
        assert_eq!(estimate(Some(1), 10, 1).level, QuotaLevel::High); // 660
        assert_eq!(estimate(Some(1), 15, 1).level, QuotaLevel::High); // 960
        assert_eq!(estimate(Some(1), 16, 1).level, QuotaLevel::Over); // 1020
    }

    #[test]
    fn no_desborda_ni_divide_por_cero() {
        assert_eq!(
            estimate(Some(u32::MAX), usize::MAX, 0).requests_per_hour,
            u32::MAX
        );
    }
}
```

**Por qué:** Regla de negocio pura en Rust, con tests (D-1). Umbrales 600 y 1.000 de `arquitectura.md`. `div_ceil` y `saturating_*` evitan dividir por cero y desbordes.

### Paso 3: Error de autostart y texto neutro

**Archivo:** `src-tauri/src/error.rs`
**Líneas:** `NotFound`, variante nueva, `code()`
**Resuelve:** G8, G10

**Cambio 1** (líneas 51-55 del archivo actual)

**ANTES:**

```rust
    Forbidden(String),
    /// 404: el recurso no existe o no es visible para el token.
    #[error("no existe en Bitbucket o no tenés acceso: {0}")]
    NotFound(String),
    /// 429: se agotó la cuota de la API.
```

**DESPUÉS:**

```rust
    Forbidden(String),
    /// 404: el recurso no existe o no es visible para el token.
    #[error("no existe en Bitbucket o no hay acceso: {0}")]
    NotFound(String),
    /// 429: se agotó la cuota de la API.
```

**Cambio 2** (líneas 80-83 del archivo actual)

**ANTES:**

```rust
    #[error("al token le faltan permisos: {}", .0.join(", "))]
    MissingScopes(Vec<String>),
}
```

**DESPUÉS:**

```rust
    #[error("al token le faltan permisos: {}", .0.join(", "))]
    MissingScopes(Vec<String>),
    /// No se pudo leer o cambiar el inicio con el sistema.
    #[error("no se pudo cambiar el inicio con el sistema: {0}")]
    Autostart(String),
}
```

**Cambio 3** (líneas 107-110 del archivo actual)

**ANTES:**

```rust
            Self::InvalidResponse(_) => "invalid_response",
            Self::MissingScopes(_) => "missing_scopes",
        }
    }
```

**DESPUÉS:**

```rust
            Self::InvalidResponse(_) => "invalid_response",
            Self::MissingScopes(_) => "missing_scopes",
            Self::Autostart(_) => "autostart",
        }
    }
```


**Por qué:** Código estable `autostart` para la UI. "no tenés acceso" → "no hay acceso".

### Paso 4: Texto neutro

**Archivo:** `src-tauri/src/settings.rs`
**Líneas:** `SettingsState::update`
**Resuelve:** G8

**Cambio 1** (líneas 252-256 del archivo actual)

**ANTES:**

```rust
        if self.unreadable {
            return Err(AppError::SettingsIo(
                "no se pudo leer la configuración guardada al iniciar; reiniciá la app para no sobrescribirla"
                    .to_owned(),
            ));
```

**DESPUÉS:**

```rust
        if self.unreadable {
            return Err(AppError::SettingsIo(
                "no se pudo leer la configuración guardada al iniciar; hay que reiniciar la app para no sobrescribirla"
                    .to_owned(),
            ));
```


**Por qué:** —

### Paso 5: Texto neutro

**Archivo:** `src-tauri/src/tracker/store.rs`
**Líneas:** mensaje de estado ilegible
**Resuelve:** G8

**Cambio 1** (líneas 51-55 del archivo actual)

**ANTES:**

```rust
        if self.unreadable {
            return Err(AppError::StateIo(
                "no se pudo leer el estado guardado al iniciar; reiniciá la app para no sobrescribirlo"
                    .to_owned(),
            ));
```

**DESPUÉS:**

```rust
        if self.unreadable {
            return Err(AppError::StateIo(
                "no se pudo leer el estado guardado al iniciar; hay que reiniciar la app para no sobrescribirlo"
                    .to_owned(),
            ));
```


**Por qué:** —

### Paso 6: Scopes de escritura del token

**Archivo:** `src-tauri/src/bitbucket/endpoints.rs`
**Líneas:** `verify_token`, `VerifiedToken`, `write_scopes`, tests
**Resuelve:** G7

**Cambio 1** (líneas 59-65 del archivo actual)

**ANTES:**

```rust

impl BitbucketClient {
    /// Usuario dueño del token. Falla con `missing_scopes` si al token le falta alguno
    /// de [`REQUIRED_SCOPES`] (cabecera `x-oauth-scopes`).
    pub async fn verify_token(&self) -> AppResult<User> {
        let mut url = self.url(&["user"]);
        url.query_pairs_mut()
```

**DESPUÉS:**

```rust

impl BitbucketClient {
    /// Usuario dueño del token y los scopes que tiene de más que no son de lectura. Falla
    /// con `missing_scopes` si al token le falta alguno de [`REQUIRED_SCOPES`] (cabecera
    /// `x-oauth-scopes`).
    pub async fn verify_token(&self) -> AppResult<VerifiedToken> {
        let mut url = self.url(&["user"]);
        url.query_pairs_mut()
```

**Cambio 2** (líneas 75-79 del archivo actual)

**ANTES:**

```rust
            return Err(AppError::MissingScopes(missing));
        }
        parse_json(&fetched.body)
    }
```

**DESPUÉS:**

```rust
            return Err(AppError::MissingScopes(missing));
        }
        Ok(VerifiedToken {
            user: parse_json(&fetched.body)?,
            write_scopes: write_scopes(granted),
        })
    }
```

**Cambio 3** (líneas 248-251 del archivo actual)

**ANTES:**

```rust
}

/// Scopes obligatorios que no aparecen en la cabecera `x-oauth-scopes`
/// (`"a, b, c"`). Sin cabecera, faltan todos.
```

**DESPUÉS:**

```rust
}

/// Resultado de verificar un token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedToken {
    /// Dueño del token.
    pub user: User,
    /// Scopes que no son de lectura (`write:`, `admin:`, `delete:`…): la app no los usa.
    pub write_scopes: Vec<String>,
}

/// Scopes de la cabecera `x-oauth-scopes` que no son de lectura, sin repetir y en el
/// orden en que llegan.
pub(crate) fn write_scopes(granted: Option<&str>) -> Vec<String> {
    let mut seen = HashSet::new();
    granted
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|scope| !scope.is_empty() && !scope.starts_with("read:"))
        .filter(|scope| seen.insert(*scope))
        .map(str::to_owned)
        .collect()
}

/// Scopes obligatorios que no aparecen en la cabecera `x-oauth-scopes`
/// (`"a, b, c"`). Sin cabecera, faltan todos.
```

**Cambio 4** (líneas 320-323 del archivo actual)

**ANTES:**

```rust

    #[test]
    fn missing_scopes_compara_con_los_obligatorios() {
        assert!(missing_scopes(Some(ALL_SCOPES)).is_empty());
```

**DESPUÉS:**

```rust

    #[test]
    fn write_scopes_ignora_los_de_lectura_y_los_repetidos() {
        assert!(write_scopes(None).is_empty());
        assert!(write_scopes(Some(ALL_SCOPES)).is_empty());
        assert_eq!(
            write_scopes(Some(
                "read:user:bitbucket, admin:project:bitbucket,write:repository:bitbucket, admin:project:bitbucket"
            )),
            vec!["admin:project:bitbucket", "write:repository:bitbucket"]
        );
    }

    #[test]
    fn missing_scopes_compara_con_los_obligatorios() {
        assert!(missing_scopes(Some(ALL_SCOPES)).is_empty());
```

**Cambio 5** (líneas 354-361 del archivo actual)

**ANTES:**

```rust
            .await;

        let user = client(&server).verify_token().await.unwrap();

        assert_eq!(user.uuid, ME);
        assert_eq!(user.display_name, "Ana Pérez");
    }
```

**DESPUÉS:**

```rust
            .await;

        let verified = client(&server).verify_token().await.unwrap();

        assert_eq!(verified.user.uuid, ME);
        assert_eq!(verified.user.display_name, "Ana Pérez");
        assert!(verified.write_scopes.is_empty());
    }

    #[tokio::test]
    async fn verify_token_informa_los_scopes_de_escritura() {
        let server = MockServer::start().await;
        Mock::given(path("/2.0/user"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header(
                        "x-oauth-scopes",
                        format!("{ALL_SCOPES}, write:repository:bitbucket"),
                    )
                    .set_body_json(serde_json::json!({"uuid": ME, "display_name": "Ana"})),
            )
            .mount(&server)
            .await;

        let verified = client(&server).verify_token().await.unwrap();

        assert_eq!(verified.write_scopes, vec!["write:repository:bitbucket"]);
    }
```


**Por qué:** `verify_token` sigue fallando si falta un scope obligatorio; además informa los que no son de lectura (D-8). Sin repetidos y en el orden de la cabecera.

### Paso 7: Workspaces conocidos y vista de configuración

**Archivo:** `src-tauri/src/poller.rs`
**Líneas:** `PollerState`, `CycleReport`, `sync_once`, `settings_view`, `emit_settings`, tests
**Resuelve:** G1

**Cambio 1** (líneas 26-33 del archivo actual)

**ANTES:**

```rust
use crate::bitbucket::models::PullRequestState;
use crate::credentials::{CredentialStore, KeyringStore};
use crate::dto::{Snapshot, SyncPhase, SyncStatus};
use crate::error::{AppError, AppResult};
use crate::notify;
use crate::settings::{SettingsState, WatchedRepo};
use crate::tracker::model::{TrackerEvent, pr_key};
use crate::tracker::reconcile::{
```

**DESPUÉS:**

```rust
use crate::bitbucket::models::PullRequestState;
use crate::credentials::{CredentialStore, KeyringStore};
use crate::dto::{SettingsView, Snapshot, SyncPhase, SyncStatus};
use crate::error::{AppError, AppResult};
use crate::notify;
use crate::settings::{Settings, SettingsState, WatchedRepo};
use crate::tracker::model::{TrackerEvent, pr_key};
use crate::tracker::reconcile::{
```

**Cambio 2** (líneas 73-76 del archivo actual)

**ANTES:**

```rust
    /// [`notify::plan`]).
    last_success: Mutex<Option<(u64, HashSet<String>)>>,
}
```

**DESPUÉS:**

```rust
    /// [`notify::plan`]).
    last_success: Mutex<Option<(u64, HashSet<String>)>>,
    /// Workspaces de la cuenta, del último ciclo o de `list_workspaces` (para estimar la
    /// cuota). `None` hasta conocerlos.
    workspaces: Mutex<Option<u32>>,
}
```

**Cambio 3** (líneas 82-85 del archivo actual)

**ANTES:**

```rust
            client: Mutex::new(ClientSlot::default()),
            last_success: Mutex::new(None),
        }
    }
```

**DESPUÉS:**

```rust
            client: Mutex::new(ClientSlot::default()),
            last_success: Mutex::new(None),
            workspaces: Mutex::new(None),
        }
    }
```

**Cambio 4** (líneas 124-127 del archivo actual)

**ANTES:**

```rust
        slot.client = Some(Arc::clone(&client));
        Ok((client, slot.generation))
    }
```

**DESPUÉS:**

```rust
        slot.client = Some(Arc::clone(&client));
        Ok((client, slot.generation))
    }

    /// Registra cuántos workspaces tiene la cuenta. Devuelve `true` si cambió.
    pub fn record_workspaces(&self, count: usize) -> bool {
        let count = u32::try_from(count).unwrap_or(u32::MAX);
        lock(&self.workspaces).replace(count) != Some(count)
    }

    /// Workspaces de la cuenta, si ya se conocen.
    pub fn workspaces(&self) -> Option<u32> {
        *lock(&self.workspaces)
    }
```

**Cambio 5** (líneas 235-238 del archivo actual)

**ANTES:**

```rust
    /// Fuentes consultadas (workspaces + repos seguidos).
    pub sources: usize,
    /// Fuentes con error (incluidas las que respondieron 403/404).
    pub failed_sources: usize,
```

**DESPUÉS:**

```rust
    /// Fuentes consultadas (workspaces + repos seguidos).
    pub sources: usize,
    /// Workspaces de la cuenta.
    pub workspaces: usize,
    /// Fuentes con error (incluidas las que respondieron 403/404).
    pub failed_sources: usize,
```

**Cambio 6** (líneas 350-353 del archivo actual)

**ANTES:**

```rust
    Ok(Some(CycleReport {
        sources: workspaces.len() + watched.len(),
        failed_sources,
        events,
```

**DESPUÉS:**

```rust
    Ok(Some(CycleReport {
        sources: workspaces.len() + watched.len(),
        workspaces: workspaces.len(),
        failed_sources,
        events,
```

**Cambio 7** (líneas 438-441 del archivo actual)

**ANTES:**

```rust
    match result {
        Ok(Some(report)) => {
            eprintln!(
                "[pr-widget] sincronización: {} eventos, {} de {} fuentes con error",
```

**DESPUÉS:**

```rust
    match result {
        Ok(Some(report)) => {
            // Cambió la cantidad de workspaces: cambia la cuota estimada en Configuración.
            if poller.record_workspaces(report.workspaces) {
                emit_settings(app, &app.state::<SettingsState>().current());
            }
            eprintln!(
                "[pr-widget] sincronización: {} eventos, {} de {} fuentes con error",
```

**Cambio 8** (líneas 510-513 del archivo actual)

**ANTES:**

```rust
        sync,
        token_expires_in_days: token_expires_in_days(expires_on, Local::now().date_naive()),
    }
}
```

**DESPUÉS:**

```rust
        sync,
        token_expires_in_days: token_expires_in_days(expires_on, Local::now().date_naive()),
    }
}

/// Configuración que ve la ventana de configuración, con la cuota estimada.
pub fn settings_view<R: Runtime>(app: &AppHandle<R>, settings: &Settings) -> SettingsView {
    let workspaces = app
        .try_state::<PollerState>()
        .and_then(|poller| poller.workspaces());
    SettingsView::new(settings, workspaces)
}

/// Emite la configuración a todas las ventanas.
pub fn emit_settings<R: Runtime>(app: &AppHandle<R>, settings: &Settings) {
    if let Err(err) = app.emit(SETTINGS_EVENT, settings_view(app, settings)) {
        eprintln!("[pr-widget] no se pudo emitir la configuración: {err}");
    }
}
```

**Cambio 9** (líneas 877-880 del archivo actual)

**ANTES:**

```rust

    #[test]
    fn dias_hasta_el_vencimiento() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
```

**DESPUÉS:**

```rust

    #[test]
    fn registra_los_workspaces_y_avisa_si_cambiaron() {
        let poller = PollerState::default();

        assert_eq!(poller.workspaces(), None);
        assert!(poller.record_workspaces(2));
        assert!(!poller.record_workspaces(2));
        assert!(poller.record_workspaces(3));
        assert_eq!(poller.workspaces(), Some(3));
    }

    #[test]
    fn dias_hasta_el_vencimiento() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
```

**Cambio 10** (líneas 927-931 del archivo actual)

**ANTES:**

```rust
            .expect("falta BITBUCKET_API_TOKEN o no es válido");
        let client = BitbucketClient::new(&token).unwrap();
        let me = client.verify_token().await.unwrap();
        let (_dir, _path, store) = store();
```

**DESPUÉS:**

```rust
            .expect("falta BITBUCKET_API_TOKEN o no es válido");
        let client = BitbucketClient::new(&token).unwrap();
        let me = client.verify_token().await.unwrap().user;
        let (_dir, _path, store) = store();
```


**Por qué:** `emit_settings` se muda de `commands.rs` a `poller.rs` (junto a `emit_snapshot`) porque el ciclo también la emite cuando cambia la cantidad de workspaces. `record_workspaces` devuelve si cambió: así no se emite en cada ciclo.

### Paso 8: Cuota, días hasta el vencimiento y resultado de guardar el token

**Archivo:** `src-tauri/src/dto.rs`
**Líneas:** imports, `AccountInfo`, `SavedCredentials`, `SettingsView`, tests
**Resuelve:** G1, G2, G7

**Cambio 1** (líneas 11-14 del archivo actual)

**ANTES:**

```rust
use crate::bitbucket::models::{Repository, RepositoryPage, Workspace};
use crate::bitbucket::split_full_name;
use crate::settings::{
    MAX_WATCHED_REPOS, NotificationPrefs, POLL_INTERVALS_MINUTES, Settings, WatchedRepo,
```

**DESPUÉS:**

```rust
use crate::bitbucket::models::{Repository, RepositoryPage, Workspace};
use crate::bitbucket::split_full_name;
use crate::poller::token_expires_in_days;
use crate::quota::{self, QuotaEstimate};
use crate::settings::{
    MAX_WATCHED_REPOS, NotificationPrefs, POLL_INTERVALS_MINUTES, Settings, WatchedRepo,
```

**Cambio 2** (líneas 91-98 del archivo actual)

**ANTES:**

```rust
    /// Vencimiento del token que indicó el usuario.
    pub token_expires_on: Option<NaiveDate>,
}

impl From<&Settings> for AccountInfo {
    fn from(settings: &Settings) -> Self {
        Self {
            configured: settings.account.is_some(),
```

**DESPUÉS:**

```rust
    /// Vencimiento del token que indicó el usuario.
    pub token_expires_on: Option<NaiveDate>,
    /// Días hasta el vencimiento (negativo si ya venció), contados desde `today`.
    pub token_expires_in_days: Option<i32>,
}

impl AccountInfo {
    /// Cuenta de `settings`, con los días que faltan para el vencimiento desde `today`.
    pub fn new(settings: &Settings, today: NaiveDate) -> Self {
        Self {
            configured: settings.account.is_some(),
```

**Cambio 3** (líneas 102-107 del archivo actual)

**ANTES:**

```rust
                .map(|account| account.display_name.clone()),
            token_expires_on: settings.token_expires_on,
        }
    }
}
```

**DESPUÉS:**

```rust
                .map(|account| account.display_name.clone()),
            token_expires_on: settings.token_expires_on,
            token_expires_in_days: token_expires_in_days(settings.token_expires_on, today),
        }
    }
}

/// Resultado de guardar un token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SavedCredentials {
    /// Cuenta del token guardado.
    pub account: AccountInfo,
    /// Scopes que no son de lectura: la app no los usa (aviso, no bloquea).
    pub write_scopes: Vec<String>,
}
```

**Cambio 4** (líneas 123-130 del archivo actual)

**ANTES:**

```rust
    /// Notificaciones del sistema.
    pub notifications: NotificationPrefs,
}

impl From<&Settings> for SettingsView {
    fn from(settings: &Settings) -> Self {
        Self {
            layer: settings.layer,
```

**DESPUÉS:**

```rust
    /// Notificaciones del sistema.
    pub notifications: NotificationPrefs,
    /// Consultas por hora estimadas con estos repos e intervalo.
    pub quota: QuotaEstimate,
}

impl SettingsView {
    /// Vista de `settings`. `workspaces`: los de la cuenta, si ya se conocen (para la
    /// cuota; ver `quota::estimate`).
    pub fn new(settings: &Settings, workspaces: Option<u32>) -> Self {
        Self {
            layer: settings.layer,
```

**Cambio 5** (líneas 134-137 del archivo actual)

**ANTES:**

```rust
            max_watched_repos: u32::try_from(MAX_WATCHED_REPOS).unwrap_or(u32::MAX),
            notifications: settings.notifications,
        }
    }
```

**DESPUÉS:**

```rust
            max_watched_repos: u32::try_from(MAX_WATCHED_REPOS).unwrap_or(u32::MAX),
            notifications: settings.notifications,
            quota: quota::estimate(
                workspaces,
                settings.watched_repos.len(),
                settings.poll_interval_minutes,
            ),
        }
    }
```

**Cambio 6** (líneas 312-321 del archivo actual)

**ANTES:**

```rust
        };

        let json = serde_json::to_value(AccountInfo::from(&settings)).unwrap();

        assert_eq!(
            json,
            serde_json::json!({"configured": true, "displayName": "Ana Pérez", "tokenExpiresOn": null})
        );
    }
```

**DESPUÉS:**

```rust
        };

        let today = NaiveDate::from_ymd_opt(2027, 1, 1).unwrap();
        let json = serde_json::to_value(AccountInfo::new(&settings, today)).unwrap();

        assert_eq!(
            json,
            serde_json::json!({
                "configured": true,
                "displayName": "Ana Pérez",
                "tokenExpiresOn": null,
                "tokenExpiresInDays": null
            })
        );
    }

    #[test]
    fn account_info_cuenta_los_dias_hasta_el_vencimiento() {
        let today = NaiveDate::from_ymd_opt(2027, 6, 20).unwrap();
        let settings = Settings {
            token_expires_on: NaiveDate::from_ymd_opt(2027, 6, 30),
            ..Settings::default()
        };

        assert_eq!(
            AccountInfo::new(&settings, today).token_expires_in_days,
            Some(10)
        );
    }

    #[test]
    fn la_vista_estima_la_cuota_con_los_repos_y_el_intervalo() {
        let repo = |n: u32| WatchedRepo {
            workspace: "acme".into(),
            slug: format!("repo{n}"),
            uuid: format!("{{00000000-0000-4000-8000-0000000000{n:02}}}"),
            full_name: format!("acme/repo{n}"),
        };
        let settings = Settings {
            watched_repos: (1..=10).map(repo).collect(),
            ..Settings::default()
        };

        let view = SettingsView::new(&settings, Some(2));

        // 2 workspaces + 10 repos, cada 2 min (por defecto).
        assert_eq!(view.quota.requests_per_hour, 360);
    }
```


**Por qué:** `From<&Settings>` pasa a `new(...)`: la vista necesita datos que no están en `Settings` (workspaces, fecha de hoy).

### Paso 9: Comandos nuevos y vista con cuota

**Archivo:** `src-tauri/src/commands.rs`
**Líneas:** imports, `get_settings`, `update_settings`, `get_account`, `set_token_expiry`, `save_credentials`, `list_workspaces`, `get_autostart`, `set_autostart`
**Resuelve:** G1, G2, G3, G7, G10

**Cambio 1** (líneas 6-12 del archivo actual)

**ANTES:**

```rust
//! principal.

use chrono::{NaiveDate, Utc};
use secrecy::{ExposeSecret, SecretBox};
use tauri::{AppHandle, Emitter, Manager, Runtime, State};
use tauri_plugin_opener::OpenerExt;
use url::Url;
```

**DESPUÉS:**

```rust
//! principal.

use chrono::{Local, NaiveDate, Utc};
use secrecy::{ExposeSecret, SecretBox};
use tauri::{AppHandle, Manager, Runtime, State};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_opener::OpenerExt;
use url::Url;
```

**Cambio 2** (líneas 15-23 del archivo actual)

**ANTES:**

```rust
use crate::credentials::{self, CredentialStore, KeyringStore};
use crate::dto::{
    AccountInfo, RepoSearchPage, SettingsPatch, SettingsView, Snapshot, WorkspaceOption,
};
use crate::error::{AppError, AppResult};
use crate::poller::{self, PollerState, SETTINGS_EVENT};
use crate::settings::{Account, Settings, SettingsState};
use crate::tracker::model::TrackerState;
use crate::tracker::store::TrackerStore;
```

**DESPUÉS:**

```rust
use crate::credentials::{self, CredentialStore, KeyringStore};
use crate::dto::{
    AccountInfo, RepoSearchPage, SavedCredentials, SettingsPatch, SettingsView, Snapshot,
    WorkspaceOption,
};
use crate::error::{AppError, AppResult};
use crate::poller::{self, PollerState, emit_settings, settings_view};
use crate::settings::{Account, SettingsState};
use crate::tracker::model::TrackerState;
use crate::tracker::store::TrackerStore;
```

**Cambio 3** (líneas 148-155 del archivo actual)

**ANTES:**

```rust
}

/// Configuración no secreta.
#[tauri::command]
pub fn get_settings(settings: State<'_, SettingsState>) -> SettingsView {
    SettingsView::from(&settings.current())
}
```

**DESPUÉS:**

```rust
}

/// Configuración no secreta, con la cuota estimada.
#[tauri::command]
pub fn get_settings(app: AppHandle, settings: State<'_, SettingsState>) -> SettingsView {
    settings_view(&app, &settings.current())
}
```

**Cambio 4** (líneas 166-170 del archivo actual)

**ANTES:**

```rust
    emit_settings(&app, &updated);
    poller.wake();
    Ok(SettingsView::from(&updated))
}
```

**DESPUÉS:**

```rust
    emit_settings(&app, &updated);
    poller.wake();
    Ok(settings_view(&app, &updated))
}
```

**Cambio 5** (líneas 172-181 del archivo actual)

**ANTES:**

```rust
#[tauri::command]
pub fn get_account(settings: State<'_, SettingsState>) -> AccountInfo {
    AccountInfo::from(&settings.current())
}

/// Guarda el token: lo valida contra Bitbucket (usuario y scopes) **antes** de guardarlo
/// en el llavero. Si es de otra cuenta, vacía las tarjetas de la anterior. El token llega
/// como secreto: se borra de memoria al liberarse y no se devuelve nunca.
#[tauri::command]
pub async fn save_credentials(
```

**DESPUÉS:**

```rust
#[tauri::command]
pub fn get_account(settings: State<'_, SettingsState>) -> AccountInfo {
    AccountInfo::new(&settings.current(), today())
}

/// Cambia el vencimiento del token guardado sin volver a pedirlo (la API no lo informa:
/// lo indica el usuario). `None` lo borra.
#[tauri::command]
pub fn set_token_expiry(
    app: AppHandle,
    settings: State<'_, SettingsState>,
    expires_on: Option<NaiveDate>,
) -> AppResult<AccountInfo> {
    if settings.current().account.is_none() {
        return Err(AppError::NotConfigured);
    }
    let updated = settings.update(|settings| settings.token_expires_on = expires_on)?;
    emit_settings(&app, &updated);
    // El widget muestra el aviso de vencimiento.
    poller::emit_snapshot(&app);
    Ok(AccountInfo::new(&updated, today()))
}

/// Guarda el token: lo valida contra Bitbucket (usuario y scopes) **antes** de guardarlo
/// en el llavero. Si es de otra cuenta, vacía las tarjetas de la anterior. El token llega
/// como secreto: se borra de memoria al liberarse y no se devuelve nunca. Devuelve
/// también los scopes de escritura que tenga de más (para avisar, no se guardan).
#[tauri::command]
pub async fn save_credentials(
```

**Cambio 6** (líneas 183-189 del archivo actual)

**ANTES:**

```rust
    token: SecretBox<String>,
    expires_on: Option<NaiveDate>,
) -> AppResult<AccountInfo> {
    let token = credentials::parse_token(token.expose_secret())?;
    let user = BitbucketClient::new(&token)?.verify_token().await?;

    let settings = app.state::<SettingsState>();
```

**DESPUÉS:**

```rust
    token: SecretBox<String>,
    expires_on: Option<NaiveDate>,
) -> AppResult<SavedCredentials> {
    let token = credentials::parse_token(token.expose_secret())?;
    let verified = BitbucketClient::new(&token)?.verify_token().await?;
    let user = verified.user;

    let settings = app.state::<SettingsState>();
```

**Cambio 7** (líneas 221-225 del archivo actual)

**ANTES:**

```rust
    poller::emit_snapshot(&app);
    poller.wake();
    Ok(AccountInfo::from(&updated))
}
```

**DESPUÉS:**

```rust
    poller::emit_snapshot(&app);
    poller.wake();
    Ok(SavedCredentials {
        account: AccountInfo::new(&updated, today()),
        write_scopes: verified.write_scopes,
    })
}
```

**Cambio 8** (líneas 242-250 del archivo actual)

**ANTES:**

```rust
}

/// Workspaces del usuario, para el selector de repositorios.
#[tauri::command]
pub async fn list_workspaces(app: AppHandle) -> AppResult<Vec<WorkspaceOption>> {
    let (client, _) = app.state::<PollerState>().client(&KeyringStore::new())?;
    let workspaces = client.workspaces().await?;
    Ok(workspaces.into_iter().map(WorkspaceOption::from).collect())
}
```

**DESPUÉS:**

```rust
}

/// Workspaces del usuario, para el selector de repositorios. De paso registra cuántos
/// son, para la cuota estimada.
#[tauri::command]
pub async fn list_workspaces(app: AppHandle) -> AppResult<Vec<WorkspaceOption>> {
    let poller = app.state::<PollerState>();
    let (client, _) = poller.client(&KeyringStore::new())?;
    let workspaces = client.workspaces().await?;
    if poller.record_workspaces(workspaces.len()) {
        emit_settings(&app, &app.state::<SettingsState>().current());
    }
    Ok(workspaces.into_iter().map(WorkspaceOption::from).collect())
}
```

**Cambio 9** (líneas 263-266 del archivo actual)

**ANTES:**

```rust
}

fn clear_tracker<R: Runtime>(app: &AppHandle<R>) -> AppResult<()> {
    app.state::<TrackerStore>().update(|state| {
```

**DESPUÉS:**

```rust
}

/// Si la app se inicia con el sistema. Lo informa el sistema (registro de Windows,
/// LaunchAgent de macOS), no la configuración: el usuario puede cambiarlo desde afuera
/// (Administrador de tareas).
#[tauri::command]
pub fn get_autostart(app: AppHandle) -> AppResult<bool> {
    app.autolaunch().is_enabled().map_err(autostart_error)
}

/// Activa o desactiva el inicio con el sistema y devuelve el estado resultante.
#[tauri::command]
pub fn set_autostart(app: AppHandle, enabled: bool) -> AppResult<bool> {
    let manager = app.autolaunch();
    let changed = if enabled {
        manager.enable()
    } else {
        manager.disable()
    };
    changed.map_err(autostart_error)?;
    manager.is_enabled().map_err(autostart_error)
}

fn autostart_error(err: tauri_plugin_autostart::Error) -> AppError {
    AppError::Autostart(err.to_string())
}

/// Fecha local de hoy (para los días hasta el vencimiento del token).
fn today() -> NaiveDate {
    Local::now().date_naive()
}

fn clear_tracker<R: Runtime>(app: &AppHandle<R>) -> AppResult<()> {
    app.state::<TrackerStore>().update(|state| {
```

**Cambio 10** (líneas 268-277 del archivo actual)

**ANTES:**

```rust
        Ok(())
    })
}

fn emit_settings<R: Runtime>(app: &AppHandle<R>, settings: &Settings) {
    if let Err(err) = app.emit(SETTINGS_EVENT, SettingsView::from(settings)) {
        eprintln!("[pr-widget] no se pudo emitir la configuración: {err}");
    }
}
```

**DESPUÉS:**

```rust
        Ok(())
    })
}
```


**Por qué:** Todas las vistas de configuración salen de `poller::settings_view`. `set_token_expiry` emite también el snapshot (el widget muestra el aviso). El autostart devuelve el estado que informa el sistema después de cambiarlo.

### Paso 10: Registrar módulo, plugin y comandos

**Archivo:** `src-tauri/src/lib.rs`
**Líneas:** módulos, plugins, `generate_handler!`
**Resuelve:** G1, G10

**Cambio 1** (líneas 10-13 del archivo actual)

**ANTES:**

```rust
mod notify;
mod poller;
mod settings;
mod sound;
```

**DESPUÉS:**

```rust
mod notify;
mod poller;
mod quota;
mod settings;
mod sound;
```

**Cambio 2** (líneas 41-44 del archivo actual)

**ANTES:**

```rust
        // Solo se usa desde Rust: ninguna capability habilita sus comandos al frontend.
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let settings_path = app.path().app_config_dir()?.join(SETTINGS_FILE);
```

**DESPUÉS:**

```rust
        // Solo se usa desde Rust: ninguna capability habilita sus comandos al frontend.
        .plugin(tauri_plugin_notification::init())
        // Ídem: solo `commands::get_autostart` / `set_autostart`. Sin argumentos extra.
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .setup(|app| {
            let settings_path = app.path().app_config_dir()?.join(SETTINGS_FILE);
```

**Cambio 3** (líneas 143-150 del archivo actual)

**ANTES:**

```rust
            commands::update_settings,
            commands::get_account,
            commands::save_credentials,
            commands::clear_credentials,
            commands::list_workspaces,
            commands::search_repositories,
        ])
        .run(tauri::generate_context!())
```

**DESPUÉS:**

```rust
            commands::update_settings,
            commands::get_account,
            commands::set_token_expiry,
            commands::save_credentials,
            commands::clear_credentials,
            commands::list_workspaces,
            commands::search_repositories,
            commands::get_autostart,
            commands::set_autostart,
        ])
        .run(tauri::generate_context!())
```


**Por qué:** —

### Paso 11: Manifiesto de comandos

**Archivo:** `src-tauri/build.rs`
**Líneas:** lista de comandos
**Resuelve:** G3, G10

**Cambio 1** (líneas 18-25 del archivo actual)

**ANTES:**

```rust
            "update_settings",
            "get_account",
            "save_credentials",
            "clear_credentials",
            "list_workspaces",
            "search_repositories",
        ]),
    ))
```

**DESPUÉS:**

```rust
            "update_settings",
            "get_account",
            "set_token_expiry",
            "save_credentials",
            "clear_credentials",
            "list_workspaces",
            "search_repositories",
            "get_autostart",
            "set_autostart",
        ]),
    ))
```


**Por qué:** Sin esto no existen los permisos `allow-…`.

### Paso 12: Permisos de la ventana de configuración

**Archivo:** `src-tauri/capabilities/settings.json`
**Líneas:** descripción y permisos
**Resuelve:** G3, G10

**Cambio 1** (líneas 2-6 del archivo actual)

**ANTES:**

```json
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "settings",
  "description": "Permisos de la ventana de configuración: credenciales, repositorios y preferencias.",
  "windows": ["settings"],
  "permissions": [
```

**DESPUÉS:**

```json
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "settings",
  "description": "Permisos de la ventana de configuración: credenciales, repositorios, preferencias e inicio con el sistema.",
  "windows": ["settings"],
  "permissions": [
```

**Cambio 2** (líneas 14-21 del archivo actual)

**ANTES:**

```json
    "allow-update-settings",
    "allow-get-account",
    "allow-save-credentials",
    "allow-clear-credentials",
    "allow-list-workspaces",
    "allow-search-repositories"
  ]
}
```

**DESPUÉS:**

```json
    "allow-update-settings",
    "allow-get-account",
    "allow-set-token-expiry",
    "allow-save-credentials",
    "allow-clear-credentials",
    "allow-list-workspaces",
    "allow-search-repositories",
    "allow-get-autostart",
    "allow-set-autostart"
  ]
}
```


**Por qué:** Solo la ventana de configuración: el widget no los necesita (abre Configuración con `open_settings`).

### Paso 13: Regenerar `Cargo.lock` y los bindings

**Archivo:** `src-tauri/Cargo.lock`
**Líneas:** 6 archivos (generados)
**Resuelve:** G1, G2, G7, G10

`cargo clippy`/`cargo build` actualiza `src-tauri/Cargo.lock` (paquetes nuevos: `auto-launch`, `dirs`, `nix`, `objc2-security`, `objc2-service-management`, `os_info`, `smappservice-rs`, `tauri-plugin-autostart`).

`cargo test` regenera los bindings:

- `src/ipc/bindings/AccountInfo.ts` (modificado)
- `src/ipc/bindings/SettingsView.ts` (modificado)
- `src/ipc/bindings/QuotaEstimate.ts` (nuevo)
- `src/ipc/bindings/QuotaLevel.ts` (nuevo)
- `src/ipc/bindings/SavedCredentials.ts` (nuevo)

**Por qué:** Los dos son generados: no se editan a mano. La CI comprueba los bindings.

### Paso 14: Comandos del frontend

**Archivo:** `src/ipc/commands.ts`
**Líneas:** imports, `saveCredentials`, `setTokenExpiry`, `getAutostart`, `setAutostart`
**Resuelve:** G3, G7, G10

**Cambio 1** (líneas 2-5 del archivo actual)

**ANTES:**

```ts
import type { AccountInfo } from './bindings/AccountInfo';
import type { RepoSearchPage } from './bindings/RepoSearchPage';
import type { SettingsPatch } from './bindings/SettingsPatch';
import type { SettingsView } from './bindings/SettingsView';
```

**DESPUÉS:**

```ts
import type { AccountInfo } from './bindings/AccountInfo';
import type { RepoSearchPage } from './bindings/RepoSearchPage';
import type { SavedCredentials } from './bindings/SavedCredentials';
import type { SettingsPatch } from './bindings/SettingsPatch';
import type { SettingsView } from './bindings/SettingsView';
```

**Cambio 2** (líneas 68-72 del archivo actual)

**ANTES:**

```ts
}

/** Cambia el intervalo o los repositorios seguidos. */
export function updateSettings(patch: SettingsPatch): Promise<SettingsView> {
  return invoke<SettingsView>('update_settings', { patch });
```

**DESPUÉS:**

```ts
}

/** Cambia el intervalo, los repositorios seguidos o las notificaciones. */
export function updateSettings(patch: SettingsPatch): Promise<SettingsView> {
  return invoke<SettingsView>('update_settings', { patch });
```

**Cambio 3** (líneas 80-87 del archivo actual)

**ANTES:**

```ts
/**
 * Valida el token contra Bitbucket y lo guarda en el llavero del sistema.
 * `expiresOn` es una fecha `YYYY-MM-DD` o `null`.
 */
export function saveCredentials(token: string, expiresOn: string | null): Promise<AccountInfo> {
  return invoke<AccountInfo>('save_credentials', { token, expiresOn });
}
```

**DESPUÉS:**

```ts
/**
 * Valida el token contra Bitbucket y lo guarda en el llavero del sistema.
 * `expiresOn` es una fecha `YYYY-MM-DD` o `null`. Devuelve la cuenta y los scopes de
 * escritura que tenga de más.
 */
export function saveCredentials(
  token: string,
  expiresOn: string | null,
): Promise<SavedCredentials> {
  return invoke<SavedCredentials>('save_credentials', { token, expiresOn });
}

/** Cambia el vencimiento del token guardado (`YYYY-MM-DD`, o `null` para quitarlo). */
export function setTokenExpiry(expiresOn: string | null): Promise<AccountInfo> {
  return invoke<AccountInfo>('set_token_expiry', { expiresOn });
}
```

**Cambio 4** (líneas 105-108 del archivo actual)

**ANTES:**

```ts
}

/** Convierte cualquier error de `invoke` en un mensaje para el usuario. */
export function errorMessage(error: unknown, fallback: string): string {
```

**DESPUÉS:**

```ts
}

/** Si la app se inicia con el sistema (lo informa el sistema). */
export function getAutostart(): Promise<boolean> {
  return invoke<boolean>('get_autostart');
}

/** Activa o desactiva el inicio con el sistema; devuelve el estado resultante. */
export function setAutostart(enabled: boolean): Promise<boolean> {
  return invoke<boolean>('set_autostart', { enabled });
}

/** Convierte cualquier error de `invoke` en un mensaje para el usuario. */
export function errorMessage(error: unknown, fallback: string): string {
```


**Por qué:** —

### Paso 15: Fixtures

**Archivo:** `src/test/fixtures.ts`
**Líneas:** imports, `settingsView`, `account`, `NO_ACCOUNT`
**Resuelve:** G9

**Cambio 1** (líneas 1-2 del archivo actual)

**ANTES:**

```ts
import type { PrCard } from '../ipc/bindings/PrCard';
import type { SettingsView } from '../ipc/bindings/SettingsView';
```

**DESPUÉS:**

```ts
import type { AccountInfo } from '../ipc/bindings/AccountInfo';
import type { PrCard } from '../ipc/bindings/PrCard';
import type { SettingsView } from '../ipc/bindings/SettingsView';
```

**Cambio 2** (líneas 53-57 del archivo actual)

**ANTES:**

```ts
      sound: true,
    },
    ...overrides,
  };
}
```

**DESPUÉS:**

```ts
      sound: true,
    },
    quota: {
      requestsPerHour: 30,
      workspaces: 1,
      workspacesKnown: true,
      repos: 0,
      level: 'ok',
      warnAbove: 600,
      hourlyLimit: 1000,
    },
    ...overrides,
  };
}

/** Cuenta configurada (o no, con `configured: false`). */
export function account(overrides: Partial<AccountInfo> = {}): AccountInfo {
  return {
    configured: true,
    displayName: 'Ana Pérez',
    tokenExpiresOn: null,
    tokenExpiresInDays: null,
    ...overrides,
  };
}

/** Sin token configurado. */
export const NO_ACCOUNT: AccountInfo = {
  configured: false,
  displayName: null,
  tokenExpiresOn: null,
  tokenExpiresInDays: null,
};
```


**Por qué:** `SettingsView` exige `quota`; `AccountInfo` exige `tokenExpiresInDays`.

### Paso 16: Aviso de vencimiento (compartido)

**Archivo:** `src/windows/tokenExpiry.ts`
**Líneas:** 1-33 (nuevo)
**Resuelve:** G2

**DESPUÉS (archivo completo):**

```ts
/** Días antes del vencimiento en que se empieza a avisar (`docs/arquitectura.md`). */
export const EXPIRY_WARNING_DAYS = 14;

/** Aviso sobre el vencimiento del token. `ok`: falta más que el umbral. */
export type ExpiryNotice = { tone: 'ok' | 'warning' | 'danger'; text: string };

/** `2027-06-30` → `30/06/2027`. Un texto con otro formato se devuelve tal cual. */
export function formatDate(iso: string): string {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso);
  return match ? `${match[3]}/${match[2]}/${match[1]}` : iso;
}

/**
 * Texto del vencimiento a partir de los días que faltan (los calcula Rust con la fecha
 * local). `date` (ISO) se agrega si se conoce. `null` si no hay fecha de vencimiento.
 */
export function expiryNotice(days: number | null, date: string | null): ExpiryNotice | null {
  if (days === null) {
    return null;
  }
  const on = date ? formatDate(date) : null;
  if (days < 0) {
    return { tone: 'danger', text: on ? `El token venció el ${on}.` : 'El token venció.' };
  }
  if (days === 0) {
    return { tone: 'danger', text: 'El token vence hoy.' };
  }
  const when = days === 1 ? 'mañana' : `en ${days} días`;
  if (days <= EXPIRY_WARNING_DAYS) {
    return { tone: 'warning', text: `El token vence ${when}${on ? ` (${on})` : ''}.` };
  }
  return { tone: 'ok', text: on ? `Vence el ${on} (${when}).` : `Vence ${when}.` };
}
```

**Por qué:** Lo usan Configuración y el widget. Los días los calcula Rust; acá solo se arma el texto y el tono.

### Paso 17: Tests del aviso de vencimiento

**Archivo:** `src/windows/tokenExpiry.test.ts`
**Líneas:** 1-40 (nuevo)
**Resuelve:** G2

**DESPUÉS (archivo completo):**

```ts
import { describe, expect, it } from 'vitest';
import { expiryNotice, formatDate } from './tokenExpiry';

describe('expiryNotice', () => {
  it('sin fecha no avisa', () => {
    expect(expiryNotice(null, null)).toBeNull();
  });

  it('lejos del vencimiento solo informa la fecha', () => {
    expect(expiryNotice(203, '2027-06-30')).toEqual({
      tone: 'ok',
      text: 'Vence el 30/06/2027 (en 203 días).',
    });
  });

  it('avisa desde 14 días antes', () => {
    expect(expiryNotice(15, null)?.tone).toBe('ok');
    expect(expiryNotice(14, '2027-06-30')).toEqual({
      tone: 'warning',
      text: 'El token vence en 14 días (30/06/2027).',
    });
    expect(expiryNotice(1, null)).toEqual({ tone: 'warning', text: 'El token vence mañana.' });
  });

  it('hoy o vencido es un error', () => {
    expect(expiryNotice(0, '2027-06-30')).toEqual({
      tone: 'danger',
      text: 'El token vence hoy.',
    });
    expect(expiryNotice(-3, '2027-06-30')).toEqual({
      tone: 'danger',
      text: 'El token venció el 30/06/2027.',
    });
  });

  it('formatea fechas ISO y deja otras como están', () => {
    expect(formatDate('2027-06-30')).toBe('30/06/2027');
    expect(formatDate('mañana')).toBe('mañana');
  });
});
```

**Por qué:** Bordes 15/14/1/0/-3 días.

### Paso 18: Aviso de vencimiento en el widget

**Archivo:** `src/windows/widget/WidgetApp.tsx`
**Líneas:** imports, aviso antes del error
**Resuelve:** G2

**Cambio 1** (líneas 18-21 del archivo actual)

**ANTES:**

```tsx
  setCompact,
} from '../../ipc/commands';
import { LayerControl } from './LayerControl';
import { PrCardView } from './PrCardView';
```

**DESPUÉS:**

```tsx
  setCompact,
} from '../../ipc/commands';
import { expiryNotice } from '../tokenExpiry';
import { LayerControl } from './LayerControl';
import { PrCardView } from './PrCardView';
```

**Cambio 2** (líneas 94-97 del archivo actual)

**ANTES:**

```tsx
  const shownError = actionError ?? error;
  const total = snapshot ? snapshot.summary.total : null;
  return (
    <main className={compact ? 'widget widget--compact' : 'widget'}>
```

**DESPUÉS:**

```tsx
  const shownError = actionError ?? error;
  const total = snapshot ? snapshot.summary.total : null;
  // Aviso de vencimiento del token: desde 14 días antes (también en modo compacto).
  const expiry = snapshot ? expiryNotice(snapshot.tokenExpiresInDays, null) : null;
  return (
    <main className={compact ? 'widget widget--compact' : 'widget'}>
```

**Cambio 3** (líneas 154-157 del archivo actual)

**ANTES:**

```tsx
          </button>
        </header>

        {shownError && (
```

**DESPUÉS:**

```tsx
          </button>
        </header>

        {expiry && expiry.tone !== 'ok' && (
          <div className={`panel banner banner--${expiry.tone}`} role="status">
            <span>{expiry.text}</span>
            <button
              type="button"
              className="link-button"
              onClick={() => void run(openSettings, 'No se pudo abrir la configuración.')}
            >
              Renovarlo
            </button>
          </div>
        )}

        {shownError && (
```


**Por qué:** Solo con tono `warning` o `danger`; también en modo compacto. El botón usa `open_settings`, que el widget ya tiene.

### Paso 19: Tests del aviso en el widget

**Archivo:** `src/windows/widget/WidgetApp.test.tsx`
**Líneas:** dos tests nuevos al final
**Resuelve:** G2

**Cambio 1** (líneas 222-224 del archivo actual)

**ANTES:**

```tsx
    expect(await screen.findByRole('alert')).toHaveTextContent('no se pudo crear la ventana');
  });
});
```

**DESPUÉS:**

```tsx
    expect(await screen.findByRole('alert')).toHaveTextContent('no se pudo crear la ventana');
  });

  it('avisa que el token vence pronto y abre la configuración', async () => {
    const user = userEvent.setup();
    const calls = mockBackend((cmd) =>
      cmd === 'get_snapshot' ? snapshot({ tokenExpiresInDays: 3 }) : undefined,
    );
    render(<WidgetApp />);

    expect(await screen.findByRole('status')).toHaveTextContent('El token vence en 3 días.');
    await user.click(screen.getByRole('button', { name: 'Renovarlo' }));

    expect(calls.map((call) => call.cmd)).toContain('open_settings');
  });

  it('lejos del vencimiento no muestra aviso', async () => {
    mockBackend((cmd) =>
      cmd === 'get_snapshot' ? snapshot({ tokenExpiresInDays: 30 }) : undefined,
    );
    render(<WidgetApp />);

    await screen.findByText('Agrega login');
    expect(screen.queryByRole('status')).not.toBeInTheDocument();
  });
});
```


**Por qué:** —

### Paso 20: Tipos y fechas compartidas

**Archivo:** `src/windows/settings/types.ts`
**Líneas:** 1-21 (nuevo)
**Resuelve:** G2, G9

**DESPUÉS (archivo completo):**

```ts
import type { SettingsView } from '../../ipc/bindings/SettingsView';

/** Props de las secciones que leen y guardan la configuración. */
export type SettingsSectionProps = {
  settings: SettingsView;
  onSettingsChange: (settings: SettingsView) => void;
};

/** Fecha local en formato `YYYY-MM-DD` (el de `<input type="date">`). */
export function isoDate(date: Date): string {
  const month = String(date.getMonth() + 1).padStart(2, '0');
  const day = String(date.getDate()).padStart(2, '0');
  return `${date.getFullYear()}-${month}-${day}`;
}

/** Hoy y dentro de un año (el vencimiento máximo de un token de Atlassian). */
export function expiryRange(today = new Date()): { min: string; max: string } {
  const max = new Date(today);
  max.setFullYear(max.getFullYear() + 1);
  return { min: isoDate(today), max: isoDate(max) };
}
```

**Por qué:** `expiryRange`: de hoy a un año (máximo de Atlassian).

### Paso 21: Contenedor de la ventana

**Archivo:** `src/windows/settings/SettingsApp.tsx`
**Líneas:** 1-88 (reescrito; antes 506 líneas)
**Resuelve:** G9

**ANTES (archivo completo):**

```tsx
import { type FormEvent, useEffect, useId, useState } from 'react';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import type { AccountInfo } from '../../ipc/bindings/AccountInfo';
import type { NotificationPrefs } from '../../ipc/bindings/NotificationPrefs';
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
  // Cambia con cada token guardado o borrado: la sección de repos se vuelve a montar y
  // no muestra workspaces de la cuenta anterior.
  const [accountRevision, setAccountRevision] = useState(0);

  useEffect(() => {
    let cancelled = false;
    let receivedEvent = false;
    let unlisten: (() => void) | undefined;

    async function load() {
      try {
        const stop = await onSettingsUpdated((next) => {
          if (!cancelled) {
            receivedEvent = true;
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
          // Un evento que llegó antes trae una configuración más nueva.
          if (!receivedEvent) {
            setSettings(view);
          }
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
      <CredentialsSection
        account={account}
        onAccountChange={(next) => {
          setAccount(next);
          setAccountRevision((revision) => revision + 1);
        }}
      />
      {account?.configured && settings && (
        <ReposSection key={accountRevision} settings={settings} onSettingsChange={setSettings} />
      )}
      {settings && <IntervalSection settings={settings} onSettingsChange={setSettings} />}
      {settings && <NotificationsSection settings={settings} onSettingsChange={setSettings} />}
    </main>
  );
}

type CredentialsSectionProps = {
  account: AccountInfo | null;
  onAccountChange: (account: AccountInfo) => void;
};

/** Permisos que necesita el token (ver docs/arquitectura.md, "Scopes mínimos"). */
const TOKEN_SCOPES = [
  'read:user:bitbucket',
  'read:workspace:bitbucket',
  'read:repository:bitbucket',
  'read:pullrequest:bitbucket',
] as const;

function CredentialsSection({ account, onAccountChange }: CredentialsSectionProps) {
  const tokenId = useId();
  const expiresId = useId();
  const scopesId = useId();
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
            aria-describedby={scopesId}
            onChange={(event) => setToken(event.target.value)}
          />
          <div id={scopesId} className="field__hint">
            Se crea en la cuenta de Atlassian: Security → “Create API token with scopes”, app
            Bitbucket. Dale estos 4 permisos (todos de solo lectura):
            <ul className="scopes">
              {TOKEN_SCOPES.map((scope) => (
                <li key={scope}>
                  <code>{scope}</code>
                </li>
              ))}
            </ul>
          </div>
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
  // Mientras se guarda la lista no se puede cambiar otra vez: el cambio siguiente se
  // calcularía sobre la lista vieja y pisaría al anterior.
  const [saving, setSaving] = useState(false);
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
    setSaving(true);
    try {
      onSettingsChange(await updateSettings({ watchedRepos }));
    } catch (err) {
      setError(errorMessage(err, 'No se pudo guardar la lista de repositorios.'));
    } finally {
      setSaving(false);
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
                disabled={saving}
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
                  disabled={saving}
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

const NOTIFICATION_KINDS: ReadonlyArray<{
  key: Exclude<keyof NotificationPrefs, 'enabled' | 'sound'>;
  label: string;
}> = [
  { key: 'reviewRequested', label: 'Me piden revisar un PR' },
  { key: 'changesRequested', label: 'Piden cambios en un PR mío' },
  { key: 'closed', label: 'Un PR mío se mergeó o se rechazó' },
];

function NotificationsSection({ settings, onSettingsChange }: SettingsSectionProps) {
  // Mientras se guarda no se puede cambiar otra cosa: el cambio siguiente se calcularía
  // sobre las preferencias viejas y pisaría al anterior.
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const prefs = settings.notifications;

  async function change(next: NotificationPrefs) {
    setError(null);
    setSaving(true);
    try {
      onSettingsChange(await updateSettings({ notifications: next }));
    } catch (err) {
      setError(errorMessage(err, 'No se pudieron guardar las notificaciones.'));
    } finally {
      setSaving(false);
    }
  }

  return (
    <section className="panel" aria-labelledby="notifications-title">
      <h2 id="notifications-title" className="panel__title">
        Notificaciones
      </h2>
      <label className="checklist__option">
        <input
          type="checkbox"
          checked={prefs.enabled}
          disabled={saving}
          onChange={(event) => void change({ ...prefs, enabled: event.target.checked })}
        />
        Mostrar notificaciones del sistema
      </label>
      <ul className="checklist" aria-label="Tipos de notificación">
        {NOTIFICATION_KINDS.map(({ key, label }) => (
          <li key={key}>
            <label className="checklist__option">
              <input
                type="checkbox"
                checked={prefs[key]}
                disabled={saving || !prefs.enabled}
                onChange={(event) => void change({ ...prefs, [key]: event.target.checked })}
              />
              {label}
            </label>
          </li>
        ))}
      </ul>
      <label className="checklist__option">
        <input
          type="checkbox"
          checked={prefs.sound}
          disabled={saving || !prefs.enabled}
          onChange={(event) => void change({ ...prefs, sound: event.target.checked })}
        />
        Reproducir sonido
      </label>
      <p className="panel__hint">
        No se avisa lo que ya estaba al abrir la app. El sonido suena una vez por actualización (en
        Windows, el de "Detención crítica"). Windows y macOS pueden silenciarlas (No molestar /
        Concentración).
      </p>
      {error && (
        <p role="alert" className="panel__error">
          {error}
        </p>
      )}
    </section>
  );
}
```

**DESPUÉS (archivo completo):**

```tsx
import { useEffect, useState } from 'react';
import type { AccountInfo } from '../../ipc/bindings/AccountInfo';
import type { SettingsView } from '../../ipc/bindings/SettingsView';
import { errorMessage, getAccount, getSettings } from '../../ipc/commands';
import { onSettingsUpdated } from '../../ipc/events';
import { CredentialsSection } from './CredentialsSection';
import { GeneralSection } from './GeneralSection';
import { NotificationsSection } from './NotificationsSection';
import { RepoSelector } from './RepoSelector';

/**
 * Ventana de configuración: token, repositorios seguidos (con la cuota estimada),
 * preferencias generales y notificaciones. Cada sección guarda sus cambios en Rust, que
 * valida y avisa a las demás ventanas con `settings://updated`.
 */
export function SettingsApp() {
  const [account, setAccount] = useState<AccountInfo | null>(null);
  const [settings, setSettings] = useState<SettingsView | null>(null);
  const [error, setError] = useState<string | null>(null);
  // Cambia con cada token guardado o borrado: la sección de repos se vuelve a montar y
  // no muestra workspaces de la cuenta anterior.
  const [accountRevision, setAccountRevision] = useState(0);

  useEffect(() => {
    let cancelled = false;
    let receivedEvent = false;
    let unlisten: (() => void) | undefined;

    async function load() {
      try {
        const stop = await onSettingsUpdated((next) => {
          if (!cancelled) {
            receivedEvent = true;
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
          // Un evento que llegó antes trae una configuración más nueva.
          if (!receivedEvent) {
            setSettings(view);
          }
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
      <h1 className="settings__title">Configuración</h1>
      {error && (
        <p role="alert" className="panel__error">
          {error}
        </p>
      )}
      <CredentialsSection
        account={account}
        onAccountChange={(next) => {
          setAccount(next);
          setAccountRevision((revision) => revision + 1);
        }}
        onExpiryChange={setAccount}
      />
      {account?.configured && settings && (
        <RepoSelector key={accountRevision} settings={settings} onSettingsChange={setSettings} />
      )}
      {settings && <GeneralSection settings={settings} onSettingsChange={setSettings} />}
      {settings && <NotificationsSection settings={settings} onSettingsChange={setSettings} />}
    </main>
  );
}
```

**Por qué:** Conserva la carga y el evento (un evento que llega antes gana). Las secciones pasan a sus archivos (D-6). Título sin "(provisoria)" (D-5).

### Paso 22: Sección del token

**Archivo:** `src/windows/settings/CredentialsSection.tsx`
**Líneas:** 1-242 (nuevo)
**Resuelve:** G2, G3, G7

**DESPUÉS (archivo completo):**

```tsx
import { type FormEvent, useId, useState } from 'react';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import type { AccountInfo } from '../../ipc/bindings/AccountInfo';
import {
  clearCredentials,
  errorMessage,
  saveCredentials,
  setTokenExpiry,
} from '../../ipc/commands';
import { EXPIRY_WARNING_DAYS, expiryNotice } from '../tokenExpiry';
import { expiryRange } from './types';

/** Permisos que necesita el token (ver docs/arquitectura.md, "Scopes mínimos"). */
const TOKEN_SCOPES = [
  'read:user:bitbucket',
  'read:workspace:bitbucket',
  'read:repository:bitbucket',
  'read:pullrequest:bitbucket',
] as const;

type CredentialsSectionProps = {
  account: AccountInfo | null;
  /** Se guardó o se borró el token (puede ser otra cuenta). */
  onAccountChange: (account: AccountInfo) => void;
  /** Cambió solo el vencimiento. */
  onExpiryChange: (account: AccountInfo) => void;
};

/** Token de Bitbucket: cuenta, vencimiento y carga de un token nuevo. */
export function CredentialsSection({
  account,
  onAccountChange,
  onExpiryChange,
}: CredentialsSectionProps) {
  const tokenId = useId();
  const expiresId = useId();
  const scopesId = useId();
  const [token, setToken] = useState('');
  const [expiresOn, setExpiresOn] = useState('');
  const [pending, setPending] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [writeScopes, setWriteScopes] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [confirmOpen, setConfirmOpen] = useState(false);
  const range = expiryRange();
  const configured = account?.configured === true;

  async function save(event: FormEvent) {
    event.preventDefault();
    setPending(true);
    setError(null);
    setMessage(null);
    setWriteScopes([]);
    try {
      const saved = await saveCredentials(token, expiresOn || null);
      // El token no queda en el estado de la interfaz más de lo necesario.
      setToken('');
      setExpiresOn('');
      onAccountChange(saved.account);
      setWriteScopes(saved.writeScopes);
      setMessage(`Token guardado para ${saved.account.displayName ?? 'la cuenta'}.`);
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
    setWriteScopes([]);
    try {
      await clearCredentials();
      onAccountChange({
        configured: false,
        displayName: null,
        tokenExpiresOn: null,
        tokenExpiresInDays: null,
      });
      setMessage('Token borrado.');
    } catch (err) {
      setError(errorMessage(err, 'No se pudo borrar el token.'));
    }
  }

  const notice = account ? expiryNotice(account.tokenExpiresInDays, account.tokenExpiresOn) : null;
  return (
    <section className="panel" aria-labelledby="credentials-title">
      <h2 id="credentials-title" className="panel__title">
        Token de Bitbucket
      </h2>
      <p className="panel__status">
        {configured ? `Cuenta: ${account.displayName ?? 'sin nombre'}.` : 'Sin token configurado.'}
      </p>
      {configured && notice && (
        <p
          className={`expiry expiry--${notice.tone}`}
          role={notice.tone === 'ok' ? undefined : 'status'}
        >
          {notice.text}
          {notice.tone !== 'ok' && ' Conviene crear un token nuevo y guardarlo acá.'}
        </p>
      )}
      {configured && !notice && (
        <p className="panel__hint">
          Sin fecha de vencimiento: con la fecha, la app avisa {EXPIRY_WARNING_DAYS} días antes.
        </p>
      )}
      {configured && (
        <ExpiryForm key={account.tokenExpiresOn ?? ''} account={account} onSaved={onExpiryChange} />
      )}

      <form className="panel__form" onSubmit={(event) => void save(event)}>
        <h3 className="panel__subtitle">
          {configured ? 'Reemplazar el token' : 'Cargar el token'}
        </h3>
        <div className="field">
          <label htmlFor={tokenId}>API token (scopes de solo lectura)</label>
          <input
            id={tokenId}
            className="field__input"
            type="password"
            autoComplete="off"
            spellCheck={false}
            value={token}
            aria-describedby={scopesId}
            onChange={(event) => setToken(event.target.value)}
          />
          <div id={scopesId} className="field__hint">
            Se crea en la cuenta de Atlassian: Security → “Create API token with scopes”, app
            Bitbucket. Dale estos 4 permisos (todos de solo lectura):
            <ul className="scopes">
              {TOKEN_SCOPES.map((scope) => (
                <li key={scope}>
                  <code>{scope}</code>
                </li>
              ))}
            </ul>
          </div>
        </div>
        <div className="field">
          <label htmlFor={expiresId}>Vencimiento (opcional)</label>
          <input
            id={expiresId}
            className="field__input"
            type="date"
            min={range.min}
            max={range.max}
            value={expiresOn}
            onChange={(event) => setExpiresOn(event.target.value)}
          />
          <span className="field__hint">El que se eligió al crear el token (máximo un año).</span>
        </div>
        <div className="panel__actions">
          <button type="submit" className="button" disabled={pending || token.trim() === ''}>
            {pending ? 'Verificando…' : 'Guardar token'}
          </button>
          {configured && (
            <button type="button" className="button" onClick={() => setConfirmOpen(true)}>
              Borrar token
            </button>
          )}
        </div>
      </form>
      <p className="panel__hint" aria-live="polite">
        {message}
      </p>
      {writeScopes.length > 0 && (
        <p className="panel__warning" role="status">
          El token tiene permisos que la app no usa ({writeScopes.join(', ')}). Conviene crear uno
          solo con los 4 de lectura.
        </p>
      )}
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

type ExpiryFormProps = {
  account: AccountInfo;
  onSaved: (account: AccountInfo) => void;
};

/** Cambia el vencimiento del token guardado sin volver a pegarlo. */
function ExpiryForm({ account, onSaved }: ExpiryFormProps) {
  const inputId = useId();
  const saved = account.tokenExpiresOn ?? '';
  const [value, setValue] = useState(saved);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function submit(event: FormEvent) {
    event.preventDefault();
    setPending(true);
    setError(null);
    try {
      onSaved(await setTokenExpiry(value || null));
    } catch (err) {
      setError(errorMessage(err, 'No se pudo guardar la fecha.'));
    } finally {
      setPending(false);
    }
  }

  return (
    <form className="panel__form inline-form" onSubmit={(event) => void submit(event)}>
      <div className="field">
        <label htmlFor={inputId}>Vencimiento del token guardado</label>
        <input
          id={inputId}
          className="field__input"
          type="date"
          max={expiryRange().max}
          value={value}
          onChange={(event) => setValue(event.target.value)}
        />
      </div>
      <button type="submit" className="button" disabled={pending || value === saved}>
        {pending ? 'Guardando…' : 'Guardar fecha'}
      </button>
      {error && (
        <p role="alert" className="panel__error">
          {error}
        </p>
      )}
    </form>
  );
}
```

**Por qué:** `onExpiryChange` separado de `onAccountChange`: cambiar la fecha no vuelve a montar el selector de repos. `ExpiryForm` usa `key` con la fecha guardada para reiniciarse cuando cambia.

### Paso 23: Cuota estimada

**Archivo:** `src/windows/settings/QuotaSummary.tsx`
**Líneas:** 1-45 (nuevo)
**Resuelve:** G1

**DESPUÉS (archivo completo):**

```tsx
import type { QuotaEstimate } from '../../ipc/bindings/QuotaEstimate';

/** `1000` → `1.000`. */
function thousands(value: number): string {
  return String(value).replace(/\B(?=(\d{3})+(?!\d))/g, '.');
}

function count(value: number, singular: string, plural: string): string {
  return `${value} ${value === 1 ? singular : plural}`;
}

const TONE = { ok: 'ok', high: 'warning', over: 'danger' } as const;

type QuotaSummaryProps = {
  quota: QuotaEstimate;
  intervalMinutes: number;
};

/** Consultas por hora estimadas (las calcula Rust) y qué hacer si son demasiadas. */
export function QuotaSummary({ quota, intervalMinutes }: QuotaSummaryProps) {
  const workspaces = count(quota.workspaces, 'workspace', 'workspaces');
  return (
    <div className={`quota quota--${TONE[quota.level]}`} aria-live="polite">
      <p className="quota__value">≈ {thousands(quota.requestsPerHour)} consultas por hora</p>
      <p className="quota__detail">
        {workspaces}
        {quota.workspacesKnown ? '' : ' (aprox.)'} + {count(quota.repos, 'repo', 'repos')}, cada{' '}
        {intervalMinutes} min, más algunas de builds. Bitbucket permite{' '}
        {thousands(quota.hourlyLimit)} por hora, compartidas con otras herramientas de la cuenta.
      </p>
      {quota.level === 'high' && (
        <p className="quota__advice">
          Cerca del límite (más de {thousands(quota.warnAbove)}): conviene seguir menos repos o
          actualizar con menos frecuencia.
        </p>
      )}
      {quota.level === 'over' && (
        <p className="quota__advice">
          Supera el límite: Bitbucket va a rechazar consultas. Hay que seguir menos repos o
          actualizar con menos frecuencia.
        </p>
      )}
    </div>
  );
}
```

**Por qué:** El color siempre acompaña a un texto.

### Paso 24: Selector de repositorios

**Archivo:** `src/windows/settings/RepoSelector.tsx`
**Líneas:** 1-233 (nuevo)
**Resuelve:** G1, G4, G5, G6

**DESPUÉS (archivo completo):**

```tsx
import { type FormEvent, useCallback, useEffect, useId, useRef, useState } from 'react';
import type { RepoOption } from '../../ipc/bindings/RepoOption';
import type { WatchedRepo } from '../../ipc/bindings/WatchedRepo';
import type { WorkspaceOption } from '../../ipc/bindings/WorkspaceOption';
import {
  errorMessage,
  listWorkspaces,
  searchRepositories,
  updateSettings,
} from '../../ipc/commands';
import { QuotaSummary } from './QuotaSummary';
import type { SettingsSectionProps } from './types';

function toWatched(repo: RepoOption): WatchedRepo {
  return { workspace: repo.workspace, slug: repo.slug, uuid: repo.uuid, fullName: repo.fullName };
}

/** Última búsqueda que respondió: de ahí sigue "Cargar más". */
type Searched = { workspace: string; query: string; page: number; hasNext: boolean };

/**
 * Repositorios en los que se es revisor: los seguidos, el buscador (al elegir un
 * workspace se listan sus repos; "Buscar" filtra por nombre; "Cargar más" pagina) y la
 * cuota estimada.
 */
export function RepoSelector({ settings, onSettingsChange }: SettingsSectionProps) {
  const workspaceId = useId();
  const queryId = useId();
  const [workspaces, setWorkspaces] = useState<WorkspaceOption[]>([]);
  const [workspace, setWorkspace] = useState('');
  const [query, setQuery] = useState('');
  const [results, setResults] = useState<RepoOption[] | null>(null);
  const [searched, setSearched] = useState<Searched | null>(null);
  const [pending, setPending] = useState(false);
  // Mientras se guarda la lista no se puede cambiar otra vez: el cambio siguiente se
  // calcularía sobre la lista vieja y pisaría al anterior.
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // Solo vale la respuesta de la última búsqueda (cambiar de workspace rápido no mezcla
  // resultados).
  const request = useRef(0);

  const load = useCallback(async (target: string, text: string, page: number) => {
    const id = ++request.current;
    setPending(true);
    setError(null);
    if (page === 1) {
      setResults(null);
      setSearched(null);
    }
    try {
      const found = await searchRepositories(target, text, page);
      if (id !== request.current) {
        return;
      }
      setResults((previous) => {
        if (page === 1 || !previous) {
          return found.values;
        }
        const known = new Set(previous.map((repo) => repo.uuid));
        return [...previous, ...found.values.filter((repo) => !known.has(repo.uuid))];
      });
      setSearched({ workspace: target, query: text, page: found.page, hasNext: found.hasNext });
    } catch (err) {
      if (id === request.current) {
        setError(errorMessage(err, 'No se pudieron listar los repositorios.'));
      }
    } finally {
      if (id === request.current) {
        setPending(false);
      }
    }
  }, []);

  useEffect(() => {
    let cancelled = false;
    listWorkspaces()
      .then((list) => {
        if (cancelled) {
          return;
        }
        setWorkspaces(list);
        const first = list[0]?.slug;
        if (first) {
          setWorkspace(first);
          void load(first, '', 1);
        }
      })
      .catch((err: unknown) => {
        if (!cancelled) {
          setError(errorMessage(err, 'No se pudieron listar los workspaces.'));
        }
      });
    return () => {
      cancelled = true;
      // Una búsqueda en curso ya no actualiza nada.
      request.current += 1;
    };
  }, [load]);

  function changeWorkspace(next: string) {
    setWorkspace(next);
    void load(next, query.trim(), 1);
  }

  function search(event: FormEvent) {
    event.preventDefault();
    void load(workspace, query.trim(), 1);
  }

  async function save(watchedRepos: WatchedRepo[]) {
    setError(null);
    setSaving(true);
    try {
      onSettingsChange(await updateSettings({ watchedRepos }));
    } catch (err) {
      setError(errorMessage(err, 'No se pudo guardar la lista de repositorios.'));
    } finally {
      setSaving(false);
    }
  }

  const watchedUuids = new Set(settings.watchedRepos.map((repo) => repo.uuid));
  const atCap = settings.watchedRepos.length >= settings.maxWatchedRepos;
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
      <p className="panel__hint">
        Los PRs propios aparecen solos. Acá se eligen los repos en los que se es revisor.
      </p>
      <QuotaSummary quota={settings.quota} intervalMinutes={settings.pollIntervalMinutes} />
      {settings.watchedRepos.length > 0 && (
        <ul className="checklist" aria-label="Repositorios seguidos">
          {settings.watchedRepos.map((repo) => (
            <li key={repo.uuid} className="checklist__option checklist__option--row">
              <span>{repo.fullName}</span>
              <button
                type="button"
                className="button"
                disabled={saving}
                aria-label={`Dejar de seguir ${repo.fullName}`}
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
      {atCap && (
        <p className="panel__hint">
          Se alcanzó el máximo de {settings.maxWatchedRepos} repositorios: hay que dejar de seguir
          uno para agregar otro.
        </p>
      )}
      <form className="panel__form" onSubmit={search}>
        <div className="field">
          <label htmlFor={workspaceId}>Workspace</label>
          <select
            id={workspaceId}
            className="field__input"
            value={workspace}
            onChange={(event) => changeWorkspace(event.target.value)}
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
          {results.map((repo) => {
            const watched = watchedUuids.has(repo.uuid);
            return (
              <li key={repo.uuid}>
                <label className="checklist__option">
                  <input
                    type="checkbox"
                    checked={watched}
                    disabled={saving || (!watched && atCap)}
                    onChange={(event) => toggle(repo, event.target.checked)}
                  />
                  {repo.fullName}
                </label>
              </li>
            );
          })}
        </ul>
      )}
      {searched?.hasNext && results && (
        <button
          type="button"
          className="button"
          disabled={pending}
          onClick={() => void load(searched.workspace, searched.query, searched.page + 1)}
        >
          {pending ? 'Cargando…' : 'Cargar más'}
        </button>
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

**Por qué:** `request` descarta respuestas viejas al cambiar de workspace rápido (G5). "Cargar más" agrega sin repetir uuids (G4). En el tope, los no seguidos quedan deshabilitados con el motivo (G6).

### Paso 25: Sección General

**Archivo:** `src/windows/settings/GeneralSection.tsx`
**Líneas:** 1-98 (nuevo)
**Resuelve:** G10

**DESPUÉS (archivo completo):**

```tsx
import { useEffect, useId, useState } from 'react';
import { errorMessage, getAutostart, setAutostart, updateSettings } from '../../ipc/commands';
import type { SettingsSectionProps } from './types';

/** Intervalo de sincronización e inicio con el sistema. */
export function GeneralSection({ settings, onSettingsChange }: SettingsSectionProps) {
  const intervalId = useId();
  const [error, setError] = useState<string | null>(null);
  // `null` mientras se lee del sistema.
  const [autostart, setAutostartState] = useState<boolean | null>(null);
  const [autostartPending, setAutostartPending] = useState(false);
  const [autostartError, setAutostartError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    getAutostart()
      .then((enabled) => {
        if (!cancelled) {
          setAutostartState(enabled);
        }
      })
      .catch((err: unknown) => {
        if (!cancelled) {
          setAutostartError(errorMessage(err, 'No se pudo leer el inicio con el sistema.'));
        }
      });
    return () => {
      cancelled = true;
    };
  }, []);

  async function changeInterval(minutes: number) {
    setError(null);
    try {
      onSettingsChange(await updateSettings({ pollIntervalMinutes: minutes }));
    } catch (err) {
      setError(errorMessage(err, 'No se pudo guardar el intervalo.'));
    }
  }

  async function changeAutostart(enabled: boolean) {
    setAutostartPending(true);
    setAutostartError(null);
    try {
      setAutostartState(await setAutostart(enabled));
    } catch (err) {
      setAutostartError(errorMessage(err, 'No se pudo cambiar el inicio con el sistema.'));
    } finally {
      setAutostartPending(false);
    }
  }

  return (
    <section className="panel" aria-labelledby="general-title">
      <h2 id="general-title" className="panel__title">
        General
      </h2>
      <div className="field">
        <label htmlFor={intervalId}>Actualizar cada</label>
        <select
          id={intervalId}
          className="field__input"
          value={settings.pollIntervalMinutes}
          onChange={(event) => void changeInterval(Number(event.target.value))}
        >
          {settings.pollIntervals.map((minutes) => (
            <option key={minutes} value={minutes}>
              {minutes} min
            </option>
          ))}
        </select>
        <span className="field__hint">
          Más seguido muestra los cambios antes y consume más cuota de la API.
        </span>
      </div>
      {error && (
        <p role="alert" className="panel__error">
          {error}
        </p>
      )}
      <label className="checklist__option">
        <input
          type="checkbox"
          checked={autostart ?? false}
          disabled={autostart === null || autostartPending}
          onChange={(event) => void changeAutostart(event.target.checked)}
        />
        Iniciar con el sistema
      </label>
      <p className="panel__hint">Abre el widget al iniciar sesión en la PC.</p>
      {autostartError && (
        <p role="alert" className="panel__error">
          {autostartError}
        </p>
      )}
    </section>
  );
}
```

**Por qué:** El interruptor queda deshabilitado mientras se lee el estado del sistema o si la lectura falla.

### Paso 26: Sección de notificaciones

**Archivo:** `src/windows/settings/NotificationsSection.tsx`
**Líneas:** 1-85 (nuevo)
**Resuelve:** G9

**DESPUÉS (archivo completo):**

```tsx
import { useState } from 'react';
import type { NotificationPrefs } from '../../ipc/bindings/NotificationPrefs';
import { errorMessage, updateSettings } from '../../ipc/commands';
import type { SettingsSectionProps } from './types';

const NOTIFICATION_KINDS: ReadonlyArray<{
  key: Exclude<keyof NotificationPrefs, 'enabled' | 'sound'>;
  label: string;
}> = [
  { key: 'reviewRequested', label: 'Me piden revisar un PR' },
  { key: 'changesRequested', label: 'Piden cambios en un PR mío' },
  { key: 'closed', label: 'Un PR mío se mergeó o se rechazó' },
];

/** Notificaciones del sistema: interruptor general, tipos y sonido. */
export function NotificationsSection({ settings, onSettingsChange }: SettingsSectionProps) {
  // Mientras se guarda no se puede cambiar otra cosa: el cambio siguiente se calcularía
  // sobre las preferencias viejas y pisaría al anterior.
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const prefs = settings.notifications;

  async function change(next: NotificationPrefs) {
    setError(null);
    setSaving(true);
    try {
      onSettingsChange(await updateSettings({ notifications: next }));
    } catch (err) {
      setError(errorMessage(err, 'No se pudieron guardar las notificaciones.'));
    } finally {
      setSaving(false);
    }
  }

  return (
    <section className="panel" aria-labelledby="notifications-title">
      <h2 id="notifications-title" className="panel__title">
        Notificaciones
      </h2>
      <label className="checklist__option">
        <input
          type="checkbox"
          checked={prefs.enabled}
          disabled={saving}
          onChange={(event) => void change({ ...prefs, enabled: event.target.checked })}
        />
        Mostrar notificaciones del sistema
      </label>
      <ul className="checklist" aria-label="Tipos de notificación">
        {NOTIFICATION_KINDS.map(({ key, label }) => (
          <li key={key}>
            <label className="checklist__option">
              <input
                type="checkbox"
                checked={prefs[key]}
                disabled={saving || !prefs.enabled}
                onChange={(event) => void change({ ...prefs, [key]: event.target.checked })}
              />
              {label}
            </label>
          </li>
        ))}
      </ul>
      <label className="checklist__option">
        <input
          type="checkbox"
          checked={prefs.sound}
          disabled={saving || !prefs.enabled}
          onChange={(event) => void change({ ...prefs, sound: event.target.checked })}
        />
        Reproducir sonido
      </label>
      <p className="panel__hint">
        No se avisa lo que ya estaba al abrir la app. El sonido suena una vez por actualización (en
        Windows, el de "Detención crítica"). Windows y macOS pueden silenciarlas (No molestar /
        Concentración).
      </p>
      {error && (
        <p role="alert" className="panel__error">
          {error}
        </p>
      )}
    </section>
  );
}
```

**Por qué:** Mismo código que antes, en su archivo.

### Paso 27: Estilos

**Archivo:** `src/styles/global.css`
**Líneas:** aviso del widget, ventana de configuración, `checklist__option--row`
**Resuelve:** G2, G9

**Cambio 1** (líneas 448-456 del archivo actual)

**ANTES:**

```css
.layer .segmented {
  margin: 6px 0 4px;
}

/* Ventana de configuración provisoria (Hito 4); la reemplaza la del Hito 7. */
.settings {
  display: flex;
  flex-direction: column;
  gap: 12px;
```

**DESPUÉS:**

```css
.layer .segmented {
  margin: 6px 0 4px;
}

/* Aviso de vencimiento del token en el widget. */
.banner {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 8px;
  align-items: baseline;
  border-left: 3px solid var(--tone);
}

.banner--warning {
  --tone: var(--tone-yellow);
}

.banner--danger {
  --tone: var(--tone-red);
}

.link-button {
  padding: 0;
  font: inherit;
  color: var(--accent);
  text-decoration: underline;
  cursor: pointer;
  background: none;
  border: 0;
}

.link-button:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}

/* Ventana de configuración (Hito 7). */
.settings {
  display: flex;
  flex-direction: column;
  gap: 12px;
```

**Cambio 2** (líneas 461-468 del archivo actual)

**ANTES:**

```css
}

.settings .panel {
  box-shadow: none;
}

.panel__actions {
  display: flex;
```

**DESPUÉS:**

```css
}

.settings .panel {
  box-shadow: none;
}

.settings__title {
  margin: 0;
  font-size: 1.15rem;
}

.panel__subtitle {
  margin: 0 0 8px;
  font-size: 0.95rem;
}

.panel__form {
  margin-top: 12px;
}

.inline-form {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  align-items: flex-end;
}

.inline-form .field {
  flex: 1 1 180px;
  margin-bottom: 0;
}

.inline-form .panel__error {
  flex-basis: 100%;
}

.panel__warning {
  margin: 8px 0 0;
  padding: 6px 8px;
  border-left: 3px solid var(--tone-yellow);
}

/* Vencimiento del token y cuota estimada: el color siempre acompaña al texto. */
.expiry,
.quota {
  margin: 8px 0 0;
  padding: 6px 8px;
  border-left: 3px solid var(--tone);
}

.expiry--ok,
.quota--ok {
  --tone: var(--tone-green);
}

.expiry--warning,
.quota--warning {
  --tone: var(--tone-yellow);
}

.expiry--danger,
.quota--danger {
  --tone: var(--tone-red);
}

.quota p {
  margin: 0;
}

.quota__value {
  font-weight: 600;
}

.quota__detail {
  color: var(--fg-muted);
}

.quota .quota__advice {
  margin-top: 4px;
  font-weight: 600;
}

.panel__actions {
  display: flex;
```

**Cambio 3** (líneas 520-523 del archivo actual)

**ANTES:**

```css
  display: flex;
  align-items: center;
  gap: 8px;
}
```

**DESPUÉS:**

```css
  display: flex;
  align-items: center;
  gap: 8px;
}

.checklist__option--row {
  justify-content: space-between;
}
```


**Por qué:** —

### Paso 28: Tests del contenedor

**Archivo:** `src/windows/settings/SettingsApp.test.tsx`
**Líneas:** 1-63 (reescrito; antes 263 líneas)
**Resuelve:** G9

**ANTES (archivo completo):**

```tsx
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { cleanup, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import type { SettingsView } from '../../ipc/bindings/SettingsView';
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

  it('no deja cambiar la lista de repos mientras se guarda', async () => {
    const user = userEvent.setup();
    let resolveUpdate: (value: unknown) => void = () => {};
    mockIPC(
      (cmd) => {
        if (cmd === 'get_account') return CONFIGURED;
        if (cmd === 'get_settings') return settingsView();
        if (cmd === 'list_workspaces') return [{ uuid: '{w}', slug: 'acme' }];
        if (cmd === 'search_repositories') {
          return { values: [REPO], page: 1, hasNext: false, size: 1 };
        }
        if (cmd === 'update_settings') {
          return new Promise((resolve) => {
            resolveUpdate = resolve;
          });
        }
        return null;
      },
      { shouldMockEvents: true },
    );
    render(<SettingsApp />);
    await screen.findByRole('option', { name: 'acme' });
    await user.click(screen.getByRole('button', { name: 'Buscar' }));

    await user.click(await screen.findByRole('checkbox', { name: 'acme/web' }));

    expect(screen.getByRole('checkbox', { name: 'acme/web' })).toBeDisabled();
    resolveUpdate(settingsView({ watchedRepos: [{ ...REPO }] }));
    await waitFor(() => {
      expect(screen.getByRole('checkbox', { name: 'acme/web' })).toBeEnabled();
    });
  });

  it('guarda las preferencias de notificaciones y apaga los tipos con el general', async () => {
    const user = userEvent.setup();
    const updates: unknown[] = [];
    mockIPC(
      (cmd, args) => {
        if (cmd === 'get_account') return UNCONFIGURED;
        if (cmd === 'get_settings') return settingsView();
        if (cmd === 'update_settings') {
          updates.push(args);
          const patch = (args as { patch: { notifications: SettingsView['notifications'] } }).patch;
          return settingsView({ notifications: patch.notifications });
        }
        return null;
      },
      { shouldMockEvents: true },
    );
    render(<SettingsApp />);

    await user.click(await screen.findByRole('checkbox', { name: 'Piden cambios en un PR mío' }));
    await waitFor(() => {
      expect(
        screen.getByRole('checkbox', { name: 'Piden cambios en un PR mío' }),
      ).not.toBeChecked();
    });
    await user.click(screen.getByRole('checkbox', { name: 'Mostrar notificaciones del sistema' }));

    await waitFor(() => {
      expect(screen.getByRole('checkbox', { name: 'Me piden revisar un PR' })).toBeDisabled();
    });
    expect(updates).toEqual([
      {
        patch: {
          notifications: {
            enabled: true,
            reviewRequested: true,
            changesRequested: false,
            closed: true,
            sound: true,
          },
        },
      },
      {
        patch: {
          notifications: {
            enabled: false,
            reviewRequested: true,
            changesRequested: false,
            closed: true,
            sound: true,
          },
        },
      },
    ]);
  });

  it('indica los 4 permisos que necesita el token', async () => {
    mockIPC(
      (cmd) => {
        if (cmd === 'get_account') return UNCONFIGURED;
        if (cmd === 'get_settings') return settingsView();
        return null;
      },
      { shouldMockEvents: true },
    );
    render(<SettingsApp />);

    const input = await screen.findByLabelText('API token (scopes de solo lectura)');
    const hint = document.getElementById(input.getAttribute('aria-describedby') ?? '');
    expect(hint).not.toBeNull();
    const scopes = Array.from(hint?.querySelectorAll('code') ?? [], (code) => code.textContent);
    expect(scopes).toEqual([
      'read:user:bitbucket',
      'read:workspace:bitbucket',
      'read:repository:bitbucket',
      'read:pullrequest:bitbucket',
    ]);
  });

  it('silencia el sonido y lo deshabilita con el general apagado', async () => {
    const user = userEvent.setup();
    const updates: unknown[] = [];
    mockIPC(
      (cmd, args) => {
        if (cmd === 'get_account') return UNCONFIGURED;
        if (cmd === 'get_settings') return settingsView();
        if (cmd === 'update_settings') {
          updates.push(args);
          const patch = (args as { patch: { notifications: SettingsView['notifications'] } }).patch;
          return settingsView({ notifications: patch.notifications });
        }
        return null;
      },
      { shouldMockEvents: true },
    );
    render(<SettingsApp />);

    const sound = await screen.findByRole('checkbox', { name: 'Reproducir sonido' });
    expect(sound).toBeChecked();
    await user.click(sound);
    await waitFor(() => {
      expect(screen.getByRole('checkbox', { name: 'Reproducir sonido' })).not.toBeChecked();
    });
    await user.click(screen.getByRole('checkbox', { name: 'Mostrar notificaciones del sistema' }));

    await waitFor(() => {
      expect(screen.getByRole('checkbox', { name: 'Reproducir sonido' })).toBeDisabled();
    });
    expect(updates[0]).toEqual({
      patch: {
        notifications: {
          enabled: true,
          reviewRequested: true,
          changesRequested: true,
          closed: true,
          sound: false,
        },
      },
    });
  });
});
```

**DESPUÉS (archivo completo):**

```tsx
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { emit } from '@tauri-apps/api/event';
import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { SETTINGS_EVENT } from '../../ipc/events';
import { NO_ACCOUNT, account, settingsView } from '../../test/fixtures';
import { SettingsApp } from './SettingsApp';

// Desmontar antes de limpiar los mocks: al desmontar se deja de escuchar eventos, y eso
// usa el mock que `clearMocks` borra.
afterEach(() => {
  cleanup();
  clearMocks();
});

function mockBackend(configured: boolean) {
  mockIPC(
    (cmd) => {
      if (cmd === 'get_account') return configured ? account() : NO_ACCOUNT;
      if (cmd === 'get_settings') return settingsView();
      if (cmd === 'list_workspaces') return [];
      if (cmd === 'get_autostart') return false;
      return null;
    },
    { shouldMockEvents: true },
  );
}

describe('SettingsApp', () => {
  it('sin token muestra todo menos los repositorios', async () => {
    mockBackend(false);
    render(<SettingsApp />);

    expect(screen.getByRole('heading', { level: 1, name: 'Configuración' })).toBeInTheDocument();
    expect(await screen.findByRole('heading', { name: 'General' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Notificaciones' })).toBeInTheDocument();
    expect(screen.getByText('Sin token configurado.')).toBeInTheDocument();
    expect(screen.queryByRole('heading', { name: /Repositorios/ })).not.toBeInTheDocument();
  });

  it('con token muestra los repositorios y se actualiza con el evento', async () => {
    mockBackend(true);
    render(<SettingsApp />);
    expect(await screen.findByText('≈ 30 consultas por hora')).toBeInTheDocument();

    await emit(
      SETTINGS_EVENT,
      settingsView({
        quota: {
          requestsPerHour: 720,
          workspaces: 2,
          workspacesKnown: true,
          repos: 10,
          level: 'high',
          warnAbove: 600,
          hourlyLimit: 1000,
        },
      }),
    );

    expect(await screen.findByText('≈ 720 consultas por hora')).toBeInTheDocument();
  });
});
```

**Por qué:** Los tests de cada sección se mudan a su archivo.

### Paso 29: Tests de la sección del token

**Archivo:** `src/windows/settings/CredentialsSection.test.tsx`
**Líneas:** 1-155 (nuevo)
**Resuelve:** G2, G3, G7

**DESPUÉS (archivo completo):**

```tsx
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { AccountInfo } from '../../ipc/bindings/AccountInfo';
import { NO_ACCOUNT, account } from '../../test/fixtures';
import { CredentialsSection } from './CredentialsSection';

afterEach(() => {
  cleanup();
  clearMocks();
});

type Call = { cmd: string; args: unknown };

function setup(
  current: AccountInfo,
  handler: (cmd: string, args: unknown) => unknown = () => null,
): {
  calls: Call[];
  onAccountChange: ReturnType<typeof vi.fn>;
  onExpiryChange: ReturnType<typeof vi.fn>;
} {
  const calls: Call[] = [];
  mockIPC((cmd, args) => {
    calls.push({ cmd, args });
    return handler(cmd, args);
  });
  const onAccountChange = vi.fn();
  const onExpiryChange = vi.fn();
  render(
    <CredentialsSection
      account={current}
      onAccountChange={onAccountChange}
      onExpiryChange={onExpiryChange}
    />,
  );
  return { calls, onAccountChange, onExpiryChange };
}

describe('CredentialsSection', () => {
  it('guarda el token y lo borra del campo', async () => {
    const user = userEvent.setup();
    const { calls, onAccountChange } = setup(NO_ACCOUNT, (cmd) =>
      cmd === 'save_credentials' ? { account: account(), writeScopes: [] } : null,
    );
    const input = screen.getByLabelText('API token (scopes de solo lectura)');

    await user.type(input, 'token-de-prueba');
    await user.click(screen.getByRole('button', { name: 'Guardar token' }));

    expect(await screen.findByText('Token guardado para Ana Pérez.')).toBeInTheDocument();
    expect(input).toHaveValue('');
    expect(onAccountChange).toHaveBeenCalledWith(account());
    expect(calls).toContainEqual({
      cmd: 'save_credentials',
      args: { token: 'token-de-prueba', expiresOn: null },
    });
    expect(screen.queryByRole('status')).not.toBeInTheDocument();
  });

  it('avisa si el token tiene permisos de escritura', async () => {
    const user = userEvent.setup();
    setup(NO_ACCOUNT, (cmd) =>
      cmd === 'save_credentials'
        ? { account: account(), writeScopes: ['write:repository:bitbucket'] }
        : null,
    );

    await user.type(screen.getByLabelText('API token (scopes de solo lectura)'), 'x');
    await user.click(screen.getByRole('button', { name: 'Guardar token' }));

    expect(await screen.findByRole('status')).toHaveTextContent(
      'El token tiene permisos que la app no usa (write:repository:bitbucket).',
    );
  });

  it('muestra el error si Bitbucket rechaza el token', async () => {
    const user = userEvent.setup();
    setup(NO_ACCOUNT, (cmd) => {
      if (cmd === 'save_credentials') {
        throw { code: 'missing_scopes', message: 'al token le faltan permisos' };
      }
      return null;
    });

    await user.type(screen.getByLabelText('API token (scopes de solo lectura)'), 'x');
    await user.click(screen.getByRole('button', { name: 'Guardar token' }));

    expect(await screen.findByRole('alert')).toHaveTextContent('al token le faltan permisos');
  });

  it('indica los 4 permisos que necesita el token', () => {
    setup(NO_ACCOUNT);

    const input = screen.getByLabelText('API token (scopes de solo lectura)');
    const hint = document.getElementById(input.getAttribute('aria-describedby') ?? '');
    expect(hint).not.toBeNull();
    const scopes = Array.from(hint?.querySelectorAll('code') ?? [], (code) => code.textContent);
    expect(scopes).toEqual([
      'read:user:bitbucket',
      'read:workspace:bitbucket',
      'read:repository:bitbucket',
      'read:pullrequest:bitbucket',
    ]);
  });

  it('avisa que el token vence pronto', () => {
    setup(account({ tokenExpiresOn: '2027-06-30', tokenExpiresInDays: 5 }));

    expect(screen.getByRole('status')).toHaveTextContent(
      'El token vence en 5 días (30/06/2027). Conviene crear un token nuevo y guardarlo acá.',
    );
  });

  it('sin fecha de vencimiento explica para qué sirve', () => {
    setup(account());

    expect(
      screen.getByText('Sin fecha de vencimiento: con la fecha, la app avisa 14 días antes.'),
    ).toBeInTheDocument();
  });

  it('cambia el vencimiento sin volver a pegar el token', async () => {
    const user = userEvent.setup();
    const updated = account({ tokenExpiresOn: '2027-07-15', tokenExpiresInDays: 200 });
    const { calls, onExpiryChange, onAccountChange } = setup(
      account({ tokenExpiresOn: '2027-06-30', tokenExpiresInDays: 185 }),
      (cmd) => (cmd === 'set_token_expiry' ? updated : null),
    );
    const save = screen.getByRole('button', { name: 'Guardar fecha' });
    expect(save).toBeDisabled();

    const input = screen.getByLabelText('Vencimiento del token guardado');
    await user.clear(input);
    await user.type(input, '2027-07-15');
    await user.click(save);

    expect(calls).toContainEqual({ cmd: 'set_token_expiry', args: { expiresOn: '2027-07-15' } });
    expect(onExpiryChange).toHaveBeenCalledWith(updated);
    expect(onAccountChange).not.toHaveBeenCalled();
  });

  it('borra el token solo después de confirmar', async () => {
    const user = userEvent.setup();
    const { calls, onAccountChange } = setup(account());

    await user.click(screen.getByRole('button', { name: 'Borrar token' }));
    expect(calls.map((call) => call.cmd)).not.toContain('clear_credentials');
    await user.click(screen.getByRole('button', { name: 'Borrar' }));

    expect(await screen.findByText('Token borrado.')).toBeInTheDocument();
    expect(onAccountChange).toHaveBeenCalledWith(NO_ACCOUNT);
  });
});
```

**Por qué:** —

### Paso 30: Tests del selector

**Archivo:** `src/windows/settings/RepoSelector.test.tsx`
**Líneas:** 1-189 (nuevo)
**Resuelve:** G1, G4, G5, G6

**DESPUÉS (archivo completo):**

```tsx
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { cleanup, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { afterEach, describe, expect, it } from 'vitest';
import type { RepoOption } from '../../ipc/bindings/RepoOption';
import type { SettingsView } from '../../ipc/bindings/SettingsView';
import { settingsView } from '../../test/fixtures';
import { RepoSelector } from './RepoSelector';

afterEach(() => {
  cleanup();
  clearMocks();
});

function repo(slug: string, workspace = 'acme', n = 1): RepoOption {
  return {
    uuid: `{00000000-0000-4000-8000-0000000000${String(n).padStart(2, '0')}}`,
    workspace,
    slug,
    name: slug,
    fullName: `${workspace}/${slug}`,
  };
}

const WEB = repo('web', 'acme', 1);

/** La sección con la configuración en estado, como en la ventana. */
function Harness({ initial }: { initial: SettingsView }) {
  const [settings, setSettings] = useState(initial);
  return <RepoSelector settings={settings} onSettingsChange={setSettings} />;
}

type Search = { workspace: string; query: string; page: number };

function mockBackend(
  search: (args: Search) => unknown,
  update: (args: unknown) => unknown = () => null,
) {
  mockIPC((cmd, args) => {
    if (cmd === 'list_workspaces') {
      return [
        { uuid: '{w1}', slug: 'acme' },
        { uuid: '{w2}', slug: 'otro' },
      ];
    }
    if (cmd === 'search_repositories') return search(args as Search);
    if (cmd === 'update_settings') return update(args);
    return null;
  });
}

describe('RepoSelector', () => {
  it('lista los repos del primer workspace y sigue uno', async () => {
    const user = userEvent.setup();
    const updates: unknown[] = [];
    mockBackend(
      () => ({ values: [WEB], page: 1, hasNext: false, size: 1 }),
      (args) => {
        updates.push(args);
        return settingsView({ watchedRepos: [{ ...WEB }] });
      },
    );
    render(<Harness initial={settingsView()} />);

    await user.click(await screen.findByRole('checkbox', { name: 'acme/web' }));

    expect(updates).toEqual([
      {
        patch: {
          watchedRepos: [{ workspace: 'acme', slug: 'web', uuid: WEB.uuid, fullName: 'acme/web' }],
        },
      },
    ]);
    expect(await screen.findByRole('checkbox', { name: 'acme/web' })).toBeChecked();
    expect(screen.getByRole('heading', { name: /\(1\/50\)/ })).toBeInTheDocument();
  });

  it('no deja cambiar la lista mientras se guarda', async () => {
    const user = userEvent.setup();
    let resolveUpdate: (value: unknown) => void = () => {};
    mockBackend(
      () => ({ values: [WEB], page: 1, hasNext: false, size: 1 }),
      () =>
        new Promise((resolve) => {
          resolveUpdate = resolve;
        }),
    );
    render(<Harness initial={settingsView()} />);

    await user.click(await screen.findByRole('checkbox', { name: 'acme/web' }));

    expect(screen.getByRole('checkbox', { name: 'acme/web' })).toBeDisabled();
    resolveUpdate(settingsView({ watchedRepos: [{ ...WEB }] }));
    await waitFor(() => {
      expect(screen.getByRole('checkbox', { name: 'acme/web' })).toBeEnabled();
    });
  });

  it('al cambiar de workspace limpia los resultados y lista los del nuevo', async () => {
    const user = userEvent.setup();
    const searches: Search[] = [];
    mockBackend((args) => {
      searches.push(args);
      const values = args.workspace === 'acme' ? [WEB] : [repo('api', 'otro', 2)];
      return { values, page: 1, hasNext: false, size: 1 };
    });
    render(<Harness initial={settingsView()} />);
    await screen.findByRole('checkbox', { name: 'acme/web' });

    await user.selectOptions(screen.getByLabelText('Workspace'), 'otro');

    expect(await screen.findByRole('checkbox', { name: 'otro/api' })).toBeInTheDocument();
    expect(screen.queryByRole('checkbox', { name: 'acme/web' })).not.toBeInTheDocument();
    expect(searches).toEqual([
      { workspace: 'acme', query: '', page: 1 },
      { workspace: 'otro', query: '', page: 1 },
    ]);
  });

  it('busca por nombre y carga más páginas', async () => {
    const user = userEvent.setup();
    const searches: Search[] = [];
    mockBackend((args) => {
      searches.push(args);
      if (args.page === 1) {
        return { values: [repo('web-a', 'acme', 1)], page: 1, hasNext: true, size: 2 };
      }
      return { values: [repo('web-b', 'acme', 2)], page: 2, hasNext: false, size: 2 };
    });
    render(<Harness initial={settingsView()} />);
    await screen.findByRole('checkbox', { name: 'acme/web-a' });

    await user.type(screen.getByLabelText('Buscar por nombre'), ' web ');
    await user.click(screen.getByRole('button', { name: 'Buscar' }));
    await user.click(await screen.findByRole('button', { name: 'Cargar más' }));

    const results = screen.getByRole('list', { name: 'Resultados' });
    expect(
      await within(results).findByRole('checkbox', { name: 'acme/web-b' }),
    ).toBeInTheDocument();
    expect(within(results).getByRole('checkbox', { name: 'acme/web-a' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Cargar más' })).not.toBeInTheDocument();
    expect(searches.slice(1)).toEqual([
      { workspace: 'acme', query: 'web', page: 1 },
      { workspace: 'acme', query: 'web', page: 2 },
    ]);
  });

  it('en el máximo no deja seguir otro repo', async () => {
    mockBackend(() => ({ values: [WEB], page: 1, hasNext: false, size: 1 }));
    render(
      <Harness
        initial={settingsView({
          maxWatchedRepos: 1,
          watchedRepos: [{ ...repo('api', 'acme', 2) }],
        })}
      />,
    );

    expect(await screen.findByRole('checkbox', { name: 'acme/web' })).toBeDisabled();
    expect(screen.getByText(/Se alcanzó el máximo de 1 repositorios/)).toBeInTheDocument();
  });

  it('muestra la cuota estimada y advierte cerca del límite', async () => {
    mockBackend(() => ({ values: [], page: 1, hasNext: false, size: 0 }));
    render(
      <Harness
        initial={settingsView({
          pollIntervalMinutes: 1,
          quota: {
            requestsPerHour: 1020,
            workspaces: 1,
            workspacesKnown: false,
            repos: 16,
            level: 'over',
            warnAbove: 600,
            hourlyLimit: 1000,
          },
        })}
      />,
    );

    expect(await screen.findByText('Sin resultados.')).toBeInTheDocument();
    expect(screen.getByText('≈ 1.020 consultas por hora')).toBeInTheDocument();
    expect(screen.getByText(/1 workspace \(aprox\.\) \+ 16 repos, cada 1 min/)).toBeInTheDocument();
    expect(screen.getByText(/Supera el límite/)).toBeInTheDocument();
  });
});
```

**Por qué:** —

### Paso 31: Tests de General

**Archivo:** `src/windows/settings/GeneralSection.test.tsx`
**Líneas:** 1-71 (nuevo)
**Resuelve:** G10

**DESPUÉS (archivo completo):**

```tsx
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { cleanup, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { settingsView } from '../../test/fixtures';
import { GeneralSection } from './GeneralSection';

afterEach(() => {
  cleanup();
  clearMocks();
});

describe('GeneralSection', () => {
  it('cambia el intervalo', async () => {
    const user = userEvent.setup();
    const onSettingsChange = vi.fn();
    const updates: unknown[] = [];
    mockIPC((cmd, args) => {
      if (cmd === 'get_autostart') return false;
      if (cmd === 'update_settings') {
        updates.push(args);
        return settingsView({ pollIntervalMinutes: 5 });
      }
      return null;
    });
    render(<GeneralSection settings={settingsView()} onSettingsChange={onSettingsChange} />);

    await user.selectOptions(screen.getByLabelText('Actualizar cada'), '5');

    expect(updates).toEqual([{ patch: { pollIntervalMinutes: 5 } }]);
    await waitFor(() => {
      expect(onSettingsChange).toHaveBeenCalledWith(settingsView({ pollIntervalMinutes: 5 }));
    });
  });

  it('lee y cambia el inicio con el sistema', async () => {
    const user = userEvent.setup();
    const calls: unknown[] = [];
    mockIPC((cmd, args) => {
      if (cmd === 'get_autostart') return false;
      if (cmd === 'set_autostart') {
        calls.push(args);
        return (args as { enabled: boolean }).enabled;
      }
      return null;
    });
    render(<GeneralSection settings={settingsView()} onSettingsChange={vi.fn()} />);
    const checkbox = screen.getByRole('checkbox', { name: 'Iniciar con el sistema' });
    expect(checkbox).toBeDisabled();

    await waitFor(() => expect(checkbox).toBeEnabled());
    expect(checkbox).not.toBeChecked();
    await user.click(checkbox);

    await waitFor(() => expect(checkbox).toBeChecked());
    expect(calls).toEqual([{ enabled: true }]);
  });

  it('si no puede leer el inicio con el sistema, lo deja deshabilitado con el error', async () => {
    mockIPC((cmd) => {
      if (cmd === 'get_autostart') {
        throw { code: 'autostart', message: 'no se pudo cambiar el inicio con el sistema: x' };
      }
      return null;
    });
    render(<GeneralSection settings={settingsView()} onSettingsChange={vi.fn()} />);

    expect(await screen.findByRole('alert')).toHaveTextContent('no se pudo cambiar el inicio');
    expect(screen.getByRole('checkbox', { name: 'Iniciar con el sistema' })).toBeDisabled();
  });
});
```

**Por qué:** —

### Paso 32: Tests de notificaciones

**Archivo:** `src/windows/settings/NotificationsSection.test.tsx`
**Líneas:** 1-106 (nuevo)
**Resuelve:** G9

**DESPUÉS (archivo completo):**

```tsx
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { cleanup, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { afterEach, describe, expect, it } from 'vitest';
import type { SettingsView } from '../../ipc/bindings/SettingsView';
import { settingsView } from '../../test/fixtures';
import { NotificationsSection } from './NotificationsSection';

afterEach(() => {
  cleanup();
  clearMocks();
});

/** La sección con la configuración en estado, como en la ventana. */
function Harness() {
  const [settings, setSettings] = useState(settingsView());
  return <NotificationsSection settings={settings} onSettingsChange={setSettings} />;
}

/** `update_settings` responde con las preferencias enviadas y anota cada parche. */
function mockUpdates(updates: unknown[]) {
  mockIPC((cmd, args) => {
    if (cmd === 'update_settings') {
      updates.push(args);
      const patch = (args as { patch: { notifications: SettingsView['notifications'] } }).patch;
      return settingsView({ notifications: patch.notifications });
    }
    return null;
  });
}

describe('NotificationsSection', () => {
  it('guarda las preferencias de notificaciones y apaga los tipos con el general', async () => {
    const user = userEvent.setup();
    const updates: unknown[] = [];
    mockUpdates(updates);
    render(<Harness />);

    await user.click(await screen.findByRole('checkbox', { name: 'Piden cambios en un PR mío' }));
    await waitFor(() => {
      expect(
        screen.getByRole('checkbox', { name: 'Piden cambios en un PR mío' }),
      ).not.toBeChecked();
    });
    await user.click(screen.getByRole('checkbox', { name: 'Mostrar notificaciones del sistema' }));

    await waitFor(() => {
      expect(screen.getByRole('checkbox', { name: 'Me piden revisar un PR' })).toBeDisabled();
    });
    expect(updates).toEqual([
      {
        patch: {
          notifications: {
            enabled: true,
            reviewRequested: true,
            changesRequested: false,
            closed: true,
            sound: true,
          },
        },
      },
      {
        patch: {
          notifications: {
            enabled: false,
            reviewRequested: true,
            changesRequested: false,
            closed: true,
            sound: true,
          },
        },
      },
    ]);
  });

  it('silencia el sonido y lo deshabilita con el general apagado', async () => {
    const user = userEvent.setup();
    const updates: unknown[] = [];
    mockUpdates(updates);
    render(<Harness />);

    const sound = await screen.findByRole('checkbox', { name: 'Reproducir sonido' });
    expect(sound).toBeChecked();
    await user.click(sound);
    await waitFor(() => {
      expect(screen.getByRole('checkbox', { name: 'Reproducir sonido' })).not.toBeChecked();
    });
    await user.click(screen.getByRole('checkbox', { name: 'Mostrar notificaciones del sistema' }));

    await waitFor(() => {
      expect(screen.getByRole('checkbox', { name: 'Reproducir sonido' })).toBeDisabled();
    });
    expect(updates[0]).toEqual({
      patch: {
        notifications: {
          enabled: true,
          reviewRequested: true,
          changesRequested: true,
          closed: true,
          sound: false,
        },
      },
    });
  });
});
```

**Por qué:** Los dos tests de antes, sin cambios de comportamiento.

### Paso 33: Test del enrutamiento

**Archivo:** `src/windows/AppForWindow.test.tsx`
**Líneas:** test de la ventana `settings`
**Resuelve:** G9

**Cambio 1** (líneas 2-6 del archivo actual)

**ANTES:**

```tsx
import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { settingsView } from '../test/fixtures';
import { AppForWindow } from './AppForWindow';
```

**DESPUÉS:**

```tsx
import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { NO_ACCOUNT, settingsView } from '../test/fixtures';
import { AppForWindow } from './AppForWindow';
```

**Cambio 2** (líneas 16-22 del archivo actual)

**ANTES:**

```tsx
    mockIPC(
      (cmd) => {
        if (cmd === 'get_account')
          return { configured: false, displayName: null, tokenExpiresOn: null };
        if (cmd === 'get_settings') return settingsView();
        return null;
      },
```

**DESPUÉS:**

```tsx
    mockIPC(
      (cmd) => {
        if (cmd === 'get_account') return NO_ACCOUNT;
        if (cmd === 'get_settings') return settingsView();
        if (cmd === 'get_autostart') return false;
        return null;
      },
```

**Cambio 3** (líneas 27-31 del archivo actual)

**ANTES:**

```tsx

    expect(
      await screen.findByRole('heading', { name: 'Configuración (provisoria)' }),
    ).toBeInTheDocument();
  });
```

**DESPUÉS:**

```tsx

    expect(
      await screen.findByRole('heading', { level: 1, name: 'Configuración' }),
    ).toBeInTheDocument();
  });
```


**Por qué:** —

### Paso 34: Arquitectura

**Archivo:** `docs/arquitectura.md`
**Líneas:** árbol, cuota, comandos, capa, sección nueva, roadmap
**Resuelve:** G11

**Cambio 1** (líneas 138-145 del archivo actual)

**ANTES:**

```markdown
│  │  │  └─ EmptyState.tsx
│  │  └─ settings/
│  │     ├─ SettingsApp.tsx
│  │     ├─ CredentialsForm.tsx
│  │     ├─ RepoSelector.tsx  # workspace + búsqueda + checkboxes + estimación de cuota
│  │     └─ GeneralSettings.tsx # capa (fondo/encima), intervalo, inicio con el sistema
│  ├─ ipc/
│  │  ├─ commands.ts          # wrappers tipados de invoke
```

**DESPUÉS:**

```markdown
│  │  │  └─ EmptyState.tsx
│  │  └─ settings/
│  │     ├─ SettingsApp.tsx   # carga y evento `settings://updated`; arma las secciones
│  │     ├─ CredentialsSection.tsx # token, cuenta, vencimiento (aviso), scopes de más
│  │     ├─ RepoSelector.tsx  # workspace + búsqueda paginada + checkboxes + tope
│  │     ├─ QuotaSummary.tsx  # consultas por hora estimadas (las calcula Rust)
│  │     ├─ GeneralSection.tsx # intervalo, inicio con el sistema
│  │     └─ NotificationsSection.tsx
│  ├─ ipc/
│  │  ├─ commands.ts          # wrappers tipados de invoke
```

**Cambio 2** (líneas 168-171 del archivo actual)

**ANTES:**

```markdown
│     ├─ tray.rs              # icono de bandeja/menú
│     ├─ poller.rs            # loop de sincronización, backoff, refresco manual
│     ├─ notify.rs            # notificaciones: qué avisar (puro), entrega y clic
│     ├─ bitbucket/
```

**DESPUÉS:**

```markdown
│     ├─ tray.rs              # icono de bandeja/menú
│     ├─ poller.rs            # loop de sincronización, backoff, refresco manual
│     ├─ quota.rs             # estimación de consultas por hora (función pura)
│     ├─ notify.rs            # notificaciones: qué avisar (puro), entrega y clic
│     ├─ bitbucket/
```

**Cambio 3** (líneas 220-224 del archivo actual)

**ANTES:**

```markdown
7. Persistir (escritura atómica) y emitir `snapshot://updated` al frontend.

**Presupuesto de cuota** (ejemplo: 2 workspaces + 10 repos, cada 2 min): (2 + 10) × 30 = **360 req/h** + detalles ocasionales, contra 1.000/h. El selector de repos mostrará la **estimación en vivo** y advertirá por encima de ~600 req/h (la cuota es por usuario y la comparten otras herramientas que use la misma cuenta).

**Errores y espera** (`poller.rs`; un solo loop, nunca ciclos concurrentes: "Actualizar" y los cambios de configuración solo lo despiertan con `tokio::sync::Notify`):
```

**DESPUÉS:**

```markdown
7. Persistir (escritura atómica) y emitir `snapshot://updated` al frontend.

**Presupuesto de cuota** (ejemplo: 2 workspaces + 10 repos, cada 2 min): (2 + 10) × 30 = **360 req/h** + detalles ocasionales, contra 1.000/h. Configuración muestra la **estimación en vivo** (`quota::estimate`, en `SettingsView.quota`): se recalcula con cada repo seguido y cada cambio de intervalo, advierte por encima de 600 req/h y marca en rojo por encima de 1.000 (la cuota es por usuario y la comparten otras herramientas que use la misma cuenta). Los workspaces salen del último ciclo o de `list_workspaces`; antes de conocerlos se asume 1 y la UI dice "aprox.".

**Errores y espera** (`poller.rs`; un solo loop, nunca ciclos concurrentes: "Actualizar" y los cambios de configuración solo lo despiertan con `tokio::sync::Notify`):
```

**Cambio 4** (líneas 255-258 del archivo actual)

**ANTES:**

```markdown

"Aprobado" con todos los revisores es la lectura más estricta de "listo para mergear"; si el equipo usa "una aprobación alcanza", se cambia en `view::author_approved`. Los colores siempre van con texto (chip) o con su descripción accesible (contadores).

### Notificaciones (R12, Hito 4b)
```

**DESPUÉS:**

```markdown

"Aprobado" con todos los revisores es la lectura más estricta de "listo para mergear"; si el equipo usa "una aprobación alcanza", se cambia en `view::author_approved`. Los colores siempre van con texto (chip) o con su descripción accesible (contadores).

### Ventana de configuración (Hito 7)

Secciones (un componente cada una, `src/windows/settings/`):

- **Token de Bitbucket:** cuenta, vencimiento y carga de un token nuevo (con los 4 scopes listados). El vencimiento lo indica el usuario (la API no lo informa): días restantes con aviso desde 14 días antes y en rojo el día del vencimiento o después. Se puede cambiar la fecha sin volver a pegar el token (`set_token_expiry`). Si el token tiene scopes que no son de lectura, se avisa (no se bloquea).
- **Repositorios seguidos como revisor:** al elegir un workspace se listan sus repos; "Buscar" filtra por nombre; "Cargar más" pagina (25 por página). Cambiar de workspace limpia los resultados y solo cuenta la respuesta de la última búsqueda. Con 50 seguidos, los demás quedan deshabilitados con el motivo. Muestra la cuota estimada.
- **General:** intervalo de sincronización e **Iniciar con el sistema** (apagado por defecto, D13). El estado se lee del sistema (registro de Windows, LaunchAgent en macOS), no de `settings.json`: el usuario puede cambiarlo desde el Administrador de tareas. En `tauri dev` registra el ejecutable de desarrollo: se prueba con la app compilada.
- **Notificaciones:** general, tipos y sonido.

El widget muestra el mismo aviso de vencimiento (desde 14 días antes, también en modo compacto) con un botón que abre Configuración.

### Notificaciones (R12, Hito 4b)
```

**Cambio 5** (líneas 306-327 del archivo actual)

**ANTES:**

```markdown
**Comandos** (todos validan su entrada en Rust):

| Comando                                   | Ventana          | Descripción                                                                                                                                                            |
| ----------------------------------------- | ---------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `get_snapshot`                            | widget, settings | Snapshot actual (cards + estado de sync)                                                                                                                               |
| `refresh_now`                             | widget, settings | Despierta el poller                                                                                                                                                    |
| `set_collapsed(key, collapsed)`           | widget           | Persiste colapso                                                                                                                                                       |
| `remove_pr(key)`                          | widget           | Oculta/elimina (la confirmación es UI)                                                                                                                                 |
| `open_pr(key)`                            | widget           | Abre en el navegador la URL **guardada en Rust** (nunca una URL enviada por el frontend); se valida el host parseado (`https`, `bitbucket.org`, sin usuario ni puerto) |
| `report_content_height(px)`               | widget           | Rust ajusta y recorta el alto de la ventana                                                                                                                            |
| `get_compact` / `set_compact(compact)`    | widget           | Modo compacto del widget (se guarda en la configuración)                                                                                                               |
| `open_settings`                           | widget           | Crea/enfoca la ventana settings                                                                                                                                        |
| `get_settings` / `update_settings(patch)` | settings         | Config no secreta                                                                                                                                                      |
| `get_account`                             | settings         | `{ configured, displayName, tokenExpiresOn? }` (nunca el token)                                                                                                        |
| `save_credentials(token, expiresOn?)`     | settings         | Valida con `GET /2.0/user` antes de guardar en el llavero                                                                                                              |
| `clear_credentials`                       | settings         | Borra el token del llavero y el estado                                                                                                                                 |
| `list_workspaces`                         | settings         | Para el selector                                                                                                                                                       |
| `search_repositories(ws, query, page)`    | settings         | `role=member` + `q=name~"..."`                                                                                                                                         |

Cada comando necesita su permiso `allow-<comando>` en la capability de la ventana (`src-tauri/capabilities/widget.json` y `settings.json`): el widget no puede invocar los de credenciales ni los de configuración. `get_layer_mode` y `set_layer_mode` están en las dos (el selector se muda a configuración en el Hito 7).

**Eventos**: `snapshot://updated` (payload `Snapshot`), `settings://updated` (payload `SettingsView`).
```

**DESPUÉS:**

```markdown
**Comandos** (todos validan su entrada en Rust):

| Comando                                    | Ventana          | Descripción                                                                                                                                                            |
| ------------------------------------------ | ---------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `get_snapshot`                             | widget, settings | Snapshot actual (cards + estado de sync)                                                                                                                               |
| `refresh_now`                              | widget, settings | Despierta el poller                                                                                                                                                    |
| `set_collapsed(key, collapsed)`            | widget           | Persiste colapso                                                                                                                                                       |
| `remove_pr(key)`                           | widget           | Oculta/elimina (la confirmación es UI)                                                                                                                                 |
| `open_pr(key)`                             | widget           | Abre en el navegador la URL **guardada en Rust** (nunca una URL enviada por el frontend); se valida el host parseado (`https`, `bitbucket.org`, sin usuario ni puerto) |
| `report_content_height(px)`                | widget           | Rust ajusta y recorta el alto de la ventana                                                                                                                            |
| `get_compact` / `set_compact(compact)`     | widget           | Modo compacto del widget (se guarda en la configuración)                                                                                                               |
| `open_settings`                            | widget           | Crea/enfoca la ventana settings                                                                                                                                        |
| `get_settings` / `update_settings(patch)`  | settings         | Config no secreta                                                                                                                                                      |
| `get_account`                              | settings         | `{ configured, displayName, tokenExpiresOn?, tokenExpiresInDays? }` (nunca el token)                                                                                   |
| `save_credentials(token, expiresOn?)`      | settings         | Valida con `GET /2.0/user` antes de guardar en el llavero; devuelve `{ account, writeScopes }` (scopes que no son de lectura, para avisar)                             |
| `set_token_expiry(expiresOn?)`             | settings         | Cambia el vencimiento sin volver a pedir el token                                                                                                                      |
| `get_autostart` / `set_autostart(enabled)` | settings         | Inicio con el sistema (`tauri-plugin-autostart`; el estado lo informa el sistema)                                                                                      |
| `clear_credentials`                        | settings         | Borra el token del llavero y el estado                                                                                                                                 |
| `list_workspaces`                          | settings         | Para el selector                                                                                                                                                       |
| `search_repositories(ws, query, page)`     | settings         | `role=member` + `q=name~"..."`                                                                                                                                         |

Cada comando necesita su permiso `allow-<comando>` en la capability de la ventana (`src-tauri/capabilities/widget.json` y `settings.json`): el widget no puede invocar los de credenciales ni los de configuración. `get_layer_mode` y `set_layer_mode` están en las dos; el selector de capa queda en el widget (`LayerControl`), como lo pidió el usuario en los Hitos 5/6. Los plugins de notificación y autostart no dan permisos al frontend: se usan solo desde Rust.

**Eventos**: `snapshot://updated` (payload `Snapshot`), `settings://updated` (payload `SettingsView`).
```

**Cambio 6** (líneas 414-420 del archivo actual)

**ANTES:**

```markdown
| **4. Poller + IPC**                  | `poller`, `commands`, eventos, `ts-rs`                                                                                                                                                                                                                                             | Snapshot real llega al frontend                                                      |
| **4b. Notificaciones**               | Eventos con rol, `notify` (plan puro + entrega con `tauri-plugin-notification`), preferencias, clic que abre el PR                                                                                                                                                                 | Tests del plan de avisos + pruebas manuales N1–N9                                    |
| **5. Ventanas y sistema**            | `window` (capa, alto, mover con el mouse y recordar la posición, traer al frente), tray, single-instance, Dock en macOS. Pendiente: autostart                                                                                                                                      | Checklist manual Windows/macOS                                                       |
| **6. UI widget**                     | Header arrastrable, tarjetas con estado por rol, colapsar, modal de quitar, modo compacto con contadores, capa colapsable, estados vacíos. Pendiente: banners (token por vencer)                                                                                                   | Tests Vitest + revisión visual                                                       |
| **7. UI configuración**              | Credenciales, selector de repos con estimación de cuota, preferencias                                                                                                                                                                                                              | Tests Vitest + flujo completo manual                                                 |
| **8. Endurecimiento**                | Manifiesto de permisos por comando, CSP final, revisión de seguridad, `cargo audit` / `pnpm audit`                                                                                                                                                                                 | `/security-review` sin hallazgos altos                                               |
| **9. Distribución**                  | `release.yml`, claves del updater, `SHA256SUMS`, guías de instalación                                                                                                                                                                                                              | Release de prueba instalable en ambos SO                                             |
```

**DESPUÉS:**

```markdown
| **4. Poller + IPC**                  | `poller`, `commands`, eventos, `ts-rs`                                                                                                                                                                                                                                             | Snapshot real llega al frontend                                                      |
| **4b. Notificaciones**               | Eventos con rol, `notify` (plan puro + entrega con `tauri-plugin-notification`), preferencias, clic que abre el PR                                                                                                                                                                 | Tests del plan de avisos + pruebas manuales N1–N9                                    |
| **5. Ventanas y sistema**            | `window` (capa, alto, mover con el mouse y recordar la posición, traer al frente), tray, single-instance, Dock en macOS                                                                                                                                                            | Checklist manual Windows/macOS                                                       |
| **6. UI widget**                     | Header arrastrable, tarjetas con estado por rol, colapsar, modal de quitar, modo compacto con contadores, capa colapsable, estados vacíos, aviso de vencimiento del token                                                                                                          | Tests Vitest + revisión visual                                                       |
| **7. UI configuración**              | Credenciales (vencimiento con aviso, scopes de más), selector de repos paginado con estimación de cuota, preferencias, inicio con el sistema                                                                                                                                       | Tests Vitest + flujo completo manual                                                 |
| **8. Endurecimiento**                | Manifiesto de permisos por comando, CSP final, revisión de seguridad, `cargo audit` / `pnpm audit`                                                                                                                                                                                 | `/security-review` sin hallazgos altos                                               |
| **9. Distribución**                  | `release.yml`, claves del updater, `SHA256SUMS`, guías de instalación                                                                                                                                                                                                              | Release de prueba instalable en ambos SO                                             |
```


**Por qué:** —

### Paso 35: Pruebas manuales C1–C9 y M11

**Archivo:** `docs/pruebas-manuales.md`
**Líneas:** sección nueva y macOS
**Resuelve:** G11

**Cambio 1** (líneas 57-60 del archivo actual)

**ANTES:**

```markdown
| S13 | Suspender la PC más que el intervalo y reanudar                                           | Sincroniza dentro de los 30 s siguientes al despertar.                                                                                              |

## Notificaciones (Hito 4b)
```

**DESPUÉS:**

```markdown
| S13 | Suspender la PC más que el intervalo y reanudar                                           | Sincroniza dentro de los 30 s siguientes al despertar.                                                                                              |

## Configuración (Hito 7)

Con un token de prueba guardado (ver "Sincronización con Bitbucket").

| #   | Prueba                                                                                                            | Esperado                                                                                                                                                                |
| --- | ----------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| C1  | Abrir **Configuración**                                                                                           | Título "Configuración"; secciones Token de Bitbucket, Repositorios seguidos como revisor, General y Notificaciones.                                                     |
| C2  | Token sin fecha → **Vencimiento del token guardado** = dentro de 10 días → **Guardar fecha**                      | Aviso amarillo "El token vence en 10 días (…)" en Configuración. En el widget, "El token vence en 10 días." con **Renovarlo**, que abre Configuración.                  |
| C3  | Poner la fecha de ayer                                                                                            | Aviso rojo "El token venció el …" en los dos lugares. Con una fecha a más de 14 días, ningún aviso en el widget.                                                        |
| C4  | Guardar un token que además tenga un permiso de escritura                                                         | Se guarda y avisa "El token tiene permisos que la app no usa (…)".                                                                                                      |
| C5  | Repositorios: abrir la sección, cambiar de workspace, buscar por nombre                                           | Al abrir se listan los repos del primer workspace; al cambiar, los resultados del anterior desaparecen; "Buscar" filtra.                                                |
| C6  | En un workspace con más de 25 repos, **Cargar más**                                                               | Se agregan los siguientes sin repetir; el botón desaparece en la última página.                                                                                         |
| C7  | Seguir repos y cambiar **Actualizar cada** a 1 min                                                                | La estimación sube; por encima de 600 consultas por hora aparece el consejo en amarillo y por encima de 1.000, en rojo. Después del primer ciclo desaparece "(aprox.)". |
| C8  | Con la app compilada (`pnpm tauri build`), **Iniciar con el sistema** encendido → cerrar sesión y volver a entrar | El widget arranca solo. En el Administrador de tareas → Aplicaciones de arranque aparece la app.                                                                        |
| C9  | Deshabilitarla en el Administrador de tareas y volver a abrir Configuración                                       | El interruptor aparece apagado. Apagarlo desde Configuración: al volver a entrar, no arranca.                                                                           |

## Notificaciones (Hito 4b)
```

**Cambio 2** (líneas 78-91 del archivo actual)

**ANTES:**

```markdown
## macOS (requiere un compañero con Mac)

| #   | Prueba                                                            | Esperado                                                                                                                           |
| --- | ----------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| M1  | Iniciar la app                                                    | El widget aparece arriba a la derecha del monitor principal, debajo de la barra de menús. Fondo transparente fuera de los paneles. |
| M2  | Modo **Fondo**: mover otra ventana encima                         | La otra ventana tapa al widget.                                                                                                    |
| M3  | Modo **Fondo**: hacer clic en el widget y después en otra ventana | El widget no queda por encima.                                                                                                     |
| M4  | Cambiar de escritorio (Spaces)                                    | El widget aparece en todos los escritorios.                                                                                        |
| M5  | Mission Control y "Mostrar escritorio" (gesto o F11)              | Anotar el comportamiento.                                                                                                          |
| M6  | Cambiar a **Siempre encima** y volver a **Fondo**                 | Igual que W5 y W6.                                                                                                                 |
| M7  | **Quitar** en un PR                                               | Igual que W7.                                                                                                                      |
| M8  | Pantalla externa con distinta escala                              | El widget queda en la esquina del monitor principal.                                                                               |
| M9  | Ícono en el Dock                                                  | No aparece; la app está en la barra de menús (clic → trae el widget; menú con Salir).                                              |
| M10 | Arrastrar el widget, salir y volver a abrir                       | Igual que W14 y W15.                                                                                                               |
```

**DESPUÉS:**

```markdown
## macOS (requiere un compañero con Mac)

| #   | Prueba                                                                      | Esperado                                                                                                                           |
| --- | --------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| M1  | Iniciar la app                                                              | El widget aparece arriba a la derecha del monitor principal, debajo de la barra de menús. Fondo transparente fuera de los paneles. |
| M2  | Modo **Fondo**: mover otra ventana encima                                   | La otra ventana tapa al widget.                                                                                                    |
| M3  | Modo **Fondo**: hacer clic en el widget y después en otra ventana           | El widget no queda por encima.                                                                                                     |
| M4  | Cambiar de escritorio (Spaces)                                              | El widget aparece en todos los escritorios.                                                                                        |
| M5  | Mission Control y "Mostrar escritorio" (gesto o F11)                        | Anotar el comportamiento.                                                                                                          |
| M6  | Cambiar a **Siempre encima** y volver a **Fondo**                           | Igual que W5 y W6.                                                                                                                 |
| M7  | **Quitar** en un PR                                                         | Igual que W7.                                                                                                                      |
| M8  | Pantalla externa con distinta escala                                        | El widget queda en la esquina del monitor principal.                                                                               |
| M9  | Ícono en el Dock                                                            | No aparece; la app está en la barra de menús (clic → trae el widget; menú con Salir).                                              |
| M10 | Arrastrar el widget, salir y volver a abrir                                 | Igual que W14 y W15.                                                                                                               |
| M11 | Configuración → **Iniciar con el sistema**, cerrar sesión y volver a entrar | Igual que C8 (LaunchAgent en `~/Library/LaunchAgents`).                                                                            |
```


**Por qué:** —

### Paso 36: README

**Archivo:** `README.md`
**Líneas:** estado y Configuración
**Resuelve:** G11

**Cambio 1** (líneas 3-7 del archivo actual)

**ANTES:**

```markdown
Widget de escritorio para **Windows** y **macOS** que mantiene a la vista, en la esquina superior derecha de la pantalla, los pull requests de **Bitbucket Cloud** que creaste o en los que sos revisor, hasta que se mergean.

> **Estado:** en desarrollo, Hitos 5 y 6 de 9 (widget movible con tarjetas y modo compacto, ícono en la bandeja, notificaciones y ventana de configuración provisoria). Pendientes: inicio con el sistema y la ventana de configuración definitiva. macOS está en **beta** hasta validarlo en hardware real (ver `docs/pruebas-manuales.md`).

## Qué hará
```

**DESPUÉS:**

```markdown
Widget de escritorio para **Windows** y **macOS** que mantiene a la vista, en la esquina superior derecha de la pantalla, los pull requests de **Bitbucket Cloud** que creaste o en los que sos revisor, hasta que se mergean.

> **Estado:** en desarrollo, Hitos 5, 6 y 7 de 9 (widget movible con tarjetas y modo compacto, ícono en la bandeja, notificaciones con sonido, configuración con la cuota estimada y el aviso de vencimiento del token, inicio con el sistema). Pendientes: endurecimiento de seguridad y distribución (instaladores). macOS está en **beta** hasta validarlo en hardware real (ver `docs/pruebas-manuales.md`).

## Qué hará
```

**Cambio 2** (líneas 50-56 del archivo actual)

**ANTES:**

```markdown
- **Clic derecho:** Mostrar widget · Actualizar ahora · Configuración · Volver a la esquina · **Salir**.

**Configuración** (provisoria): token, repositorios seguidos, intervalo de sincronización y notificaciones del sistema.

<img src="docs/img/configuracion.png" alt="Ventana de configuración: token de Bitbucket, repositorios seguidos, intervalo de sincronización y notificaciones" width="420">

## Seguridad en pocas palabras
```

**DESPUÉS:**

```markdown
- **Clic derecho:** Mostrar widget · Actualizar ahora · Configuración · Volver a la esquina · **Salir**.

**Configuración:** token (con aviso antes de que venza), repositorios seguidos con la cuota de la API estimada, intervalo de sincronización, inicio con el sistema y notificaciones.

<img src="docs/img/configuracion.png" alt="Ventana de configuración: token de Bitbucket, repositorios seguidos con la cuota estimada, general y notificaciones" width="420">

## Seguridad en pocas palabras
```


**Por qué:** La captura `docs/img/configuracion.png` se regenera en la Fase 3, con la app ya implementada.

### Paso 37: Verificación

**Archivo:** ninguno (comandos)
**Resuelve:** todos (comprobación)

```powershell
Set-Location src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test        # regenera los bindings
git status --porcelain -- ../src/ipc/bindings
```

```bash
pnpm check
git grep --untracked -n -i -I -E -f <patrones privados fuera del repo> -- .
```

## Orden de ejecución

1. Pasos 1–12 (Rust): `quota.rs` antes que `dto.rs`, `dto.rs` y `poller.rs` antes que `commands.rs`, y `build.rs` con la capability juntos (un permiso sin comando, o al revés, no compila).
2. Paso 13 (generar): `cargo clippy` actualiza el lockfile; `cargo test` los bindings que importa el frontend.
3. Pasos 14–27 (frontend; los pasos 17 y 19 son los tests del aviso de vencimiento), con `fixtures.ts` antes que los tests.
4. Pasos 28–33 (tests de Configuración y del enrutamiento).
5. Pasos 34–36 (docs).
6. Paso 37 (verificación). Después, en la Fase 3: captura de Configuración y pruebas manuales C1–C9.

## Cobertura de gaps

| Gap | Descripción | Paso(s) | Estado |
|---|---|---|---|
| G1 | Cuota estimada en vivo | 2, 7, 8, 9, 23, 24 | Cubierto |
| G2 | Aviso de vencimiento (Configuración y widget) | 8, 16, 18, 22 | Cubierto |
| G3 | Cambiar el vencimiento sin el token | 9, 11, 12, 14, 22 | Cubierto |
| G4 | Paginación del buscador | 24 | Cubierto |
| G5 | Resultados de otro workspace | 24 | Cubierto |
| G6 | Tope de 50 en la UI | 24 | Cubierto |
| G7 | Aviso de scopes de escritura | 6, 8, 9, 22 | Cubierto |
| G8 | Voseo en mensajes | 3, 4, 5 | Cubierto |
| G9 | Ventana definitiva en componentes | 21, 26, 27 y tests | Cubierto |
| G10 | Iniciar con el sistema | 1, 9, 10, 11, 12, 25 | Cubierto (prueba real con la app compilada: C8–C9) |
| G11 | Documentación | 34, 35, 36 | Cubierto (la captura, en la Fase 3) |

## Checklist de verificación post-implementación

- [ ] fmt, clippy y `cargo test` sin errores; bindings al día.
- [ ] `pnpm check` pasa.
- [ ] Los comandos nuevos están en `build.rs`, en `capabilities/settings.json` y en `generate_handler!`, y **no** en `widget.json`.
- [ ] Ningún permiso de los plugins de notificación ni autostart en las capabilities.
- [ ] Textos de la UI en español neutro (sin voseo).
- [ ] Barrido de datos privados limpio.
- [ ] Captura `docs/img/configuracion.png` regenerada con datos inventados.
- [ ] Pruebas manuales C1–C9.
