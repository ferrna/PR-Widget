# Proxy de implementación: Hito 2, núcleo Rust (error, credentials, settings, bitbucket)

> Basado en: [plans/hito2-nucleo-rust-revision.md](./hito2-nucleo-rust-revision.md)
> Gaps a resolver: G1–G24 (todos).
>
> **Código verificado antes de escribir este documento:** se aplicó tal cual en un worktree descartable (`git worktree add --detach` en el scratchpad, fuera del repo) y pasó `cargo fmt`, `cargo clippy --all-targets -- -D warnings` y `cargo test` (**60 tests ok**, 1 ignorado). El test ignorado del llavero real también pasó en Windows (`cargo test -- --ignored keyring_real`). Los bloques DESPUÉS de este documento son esos archivos, copiados por script (no a mano); los bloques ANTES salen de `git show HEAD`. El script verifica que aplicar los reemplazos de `window.rs` y `Cargo.toml` al ANTES reproduce exactamente el DESPUÉS.

## Tabla de referencia rápida

| # | Archivo | Acción | Líneas afectadas | Descripción breve |
|---|---|---|---|---|
| 1 | `src-tauri/Cargo.toml` | Modificar | 21-27 | Dependencias: keyring, reqwest (rustls), secrecy, serde_json, chrono, url; dev: tokio, wiremock, tempfile |
| 2 | `src-tauri/src/error.rs` | Reemplazar | 1-58 → 1-150 | 16 variantes nuevas con códigos estables |
| 3 | `src-tauri/src/bitbucket/mod.rs` | Crear | 1-96 | Submódulos y validación de slug y uuid |
| 4 | `src-tauri/src/bitbucket/models.rs` | Crear | 1-348 | Modelos serde de la API, enums con `Unknown` |
| 5 | `src-tauri/src/bitbucket/client.rs` | Crear | 1-731 | HTTP, Bearer sensible, límites, paginación segura, ETag, errores |
| 6 | `src-tauri/src/bitbucket/endpoints.rs` | Crear | 1-577 | verify_token, workspaces, search_repositories, my_pull_requests, review_requests, pull_request, pull_request_statuses |
| 7 | `src-tauri/src/credentials.rs` | Crear | 1-224 | CredentialStore, KeyringStore, parse_token, mapeo de errores sin payload |
| 8 | `src-tauri/src/settings.rs` | Crear | 1-425 | Settings versionado, validación, escritura atómica, SettingsState |
| 9 | `src-tauri/src/window.rs` | Modificar | 4-5, 17, 28-46, 184-193 | Se quita LayerState (la capa pasa a la configuración) |
| 10 | `src-tauri/src/commands.rs` | Reemplazar | 1-27 → 1-28 | Comandos de capa sobre SettingsState (guardar y después aplicar) |
| 11 | `src-tauri/src/lib.rs` | Reemplazar | 1-60 → 1-80 | Módulos nuevos, carga de configuración en setup, `try_state` en eventos |
| 12 | `src-tauri/Cargo.lock` | Regenerar | — | Lo actualiza cargo |
| 13 | `docs/arquitectura.md` | Modificar | 72, 164-168, 301, 304, 334 | Validaciones nuevas, estructura de bitbucket/, persistencia, tests |
| 14 | `docs/pruebas-manuales.md` | Modificar | 25 | Prueba W13: la capa persiste |
| 15 | `README.md` | Modificar | 5 | Estado: Hito 2 |

## Pasos de implementación

### Paso 1: Dependencias
**Archivo:** `src-tauri/Cargo.toml`
**Líneas:** 21-27
**Resuelve:** G2, G6, G12, G17, G18 (base de G1–G4, G8)

**ANTES:**
```toml
[dependencies]
tauri = { version = "2.13", features = [] }
serde = { version = "1", features = ["derive"] }
thiserror = "2"

[dev-dependencies]
serde_json = "1"
```

**DESPUÉS:**
```toml
[dependencies]
tauri = { version = "2.13", features = [] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
thiserror = "2"
# Token en el llavero del sistema (Windows Credential Manager / macOS Keychain).
keyring = "4.2"
# Cliente HTTP con rustls (certificados del sistema) y el proxy del sistema.
reqwest = { version = "0.13", default-features = false, features = ["rustls", "http2", "system-proxy"] }
# El token en memoria: no se imprime y se borra al liberarse.
secrecy = "0.10"
chrono = { version = "0.4", default-features = false, features = ["std", "clock", "serde"] }
url = "2"

[dev-dependencies]
tokio = { version = "1", features = ["macros", "rt"] }
wiremock = "0.6"
tempfile = "3"
```

**Por qué:** Las dependencias validadas en la revisión: `reqwest` sin features por defecto (sin `charset`; el JSON se parsea con `serde_json`) con `rustls` (verificador de certificados del SO) y `system-proxy`. `serde_json` pasa a dependencia normal porque la configuración y el cliente lo usan fuera de los tests. `tokio` es solo para `#[tokio::test]`: en runtime, el runtime es el de Tauri.

### Paso 2: Errores con códigos estables
**Archivo:** `src-tauri/src/error.rs`
**Líneas:** 1-58 → 1-150 (archivo completo)
**Resuelve:** G5

**ANTES:**
```rust
//! Errores que los comandos devuelven al frontend.

use serde::ser::{Serialize, SerializeStruct, Serializer};

/// Error de la app.
///
/// Se serializa como `{ "code": "...", "message": "..." }`. El `code` es estable para
/// que la interfaz decida qué mostrar; el `message` es para el usuario y **nunca debe
/// incluir secretos** (tokens, cabeceras HTTP).
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// Falla de la API de ventanas de Tauri (posición, capa, visibilidad).
    #[error("error de ventana: {0}")]
    Window(#[from] tauri::Error),
    /// No existe la ventana esperada (configuración inconsistente).
    #[error("no se encontró la ventana '{0}'")]
    WindowNotFound(&'static str),
}

impl AppError {
    /// Código estable del error, para el frontend.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Window(_) => "window",
            Self::WindowNotFound(_) => "window_not_found",
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("AppError", 2)?;
        state.serialize_field("code", self.code())?;
        state.serialize_field("message", &self.to_string())?;
        state.end()
    }
}

/// Resultado de las operaciones de la app.
pub type AppResult<T> = Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn se_serializa_con_code_y_message() {
        let json = serde_json::to_value(AppError::WindowNotFound("widget")).unwrap();

        assert_eq!(
            json,
            serde_json::json!({
                "code": "window_not_found",
                "message": "no se encontró la ventana 'widget'"
            })
        );
    }
}
```

**DESPUÉS:**
```rust
//! Errores que los comandos devuelven al frontend.

use serde::ser::{Serialize, SerializeStruct, Serializer};

/// Error de la app.
///
/// Se serializa como `{ "code": "...", "message": "..." }`. El `code` es estable para
/// que la interfaz y el poller decidan qué hacer; el `message` es para el usuario y
/// **nunca debe incluir secretos** (tokens, cabeceras HTTP).
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// Falla de la API de ventanas de Tauri (posición, capa, visibilidad).
    #[error("error de ventana: {0}")]
    Window(#[from] tauri::Error),
    /// No existe la ventana esperada (configuración inconsistente).
    #[error("no se encontró la ventana '{0}'")]
    WindowNotFound(&'static str),

    /// El token no tiene un formato válido (vacío, con espacios, demasiado largo).
    #[error("el token no es válido: {0}")]
    InvalidToken(&'static str),
    /// Falla del llavero del sistema. El detalle nunca incluye el secreto.
    #[error("no se pudo acceder al llavero del sistema: {0}")]
    Credentials(String),

    /// No se pudo leer o escribir `settings.json`.
    #[error("no se pudo guardar la configuración: {0}")]
    SettingsIo(String),
    /// La configuración no pasa la validación.
    #[error("configuración inválida: {0}")]
    InvalidSettings(String),
    /// Un dato de entrada no tiene el formato esperado (slug, uuid, búsqueda).
    #[error("dato inválido: {0}")]
    InvalidInput(String),

    /// 401: token inválido, vencido o revocado.
    #[error("Bitbucket rechazó el token (inválido o vencido): {0}")]
    Unauthorized(String),
    /// 403: el token no tiene acceso a ese recurso.
    #[error("sin acceso en Bitbucket: {0}")]
    Forbidden(String),
    /// 404: el recurso no existe o no es visible para el token.
    #[error("no existe en Bitbucket o no tenés acceso: {0}")]
    NotFound(String),
    /// 429: se agotó la cuota de la API.
    #[error("se alcanzó el límite de la API de Bitbucket")]
    RateLimited {
        /// Segundos de espera que indicó Bitbucket (`Retry-After`), si los indicó.
        retry_after_secs: Option<u64>,
    },
    /// 400: Bitbucket rechazó la consulta (filtro o parámetro inválido).
    #[error("Bitbucket rechazó la consulta: {0}")]
    BadRequest(String),
    /// 5xx: Bitbucket no está disponible.
    #[error("Bitbucket no está disponible (HTTP {0})")]
    Server(u16),
    /// Cualquier otro status que la app no espera (incluidas las redirecciones).
    #[error("respuesta inesperada de Bitbucket (HTTP {0})")]
    UnexpectedStatus(u16),
    /// Sin conexión: DNS, TCP, TLS o proxy.
    #[error("no se pudo conectar con Bitbucket: {0}")]
    Network(String),
    /// Bitbucket no respondió a tiempo.
    #[error("Bitbucket tardó demasiado en responder")]
    Timeout,
    /// La respuesta no tiene el formato esperado o viola un límite de seguridad.
    #[error("respuesta inválida de Bitbucket: {0}")]
    InvalidResponse(String),
    /// Al token le faltan scopes obligatorios.
    #[error("al token le faltan permisos: {}", .0.join(", "))]
    MissingScopes(Vec<String>),
}

impl AppError {
    /// Código estable del error, para el frontend y el poller.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Window(_) => "window",
            Self::WindowNotFound(_) => "window_not_found",
            Self::InvalidToken(_) => "invalid_token",
            Self::Credentials(_) => "credentials",
            Self::SettingsIo(_) => "settings_io",
            Self::InvalidSettings(_) => "invalid_settings",
            Self::InvalidInput(_) => "invalid_input",
            Self::Unauthorized(_) => "unauthorized",
            Self::Forbidden(_) => "forbidden",
            Self::NotFound(_) => "not_found",
            Self::RateLimited { .. } => "rate_limited",
            Self::BadRequest(_) => "bad_request",
            Self::Server(_) => "server_error",
            Self::UnexpectedStatus(_) => "unexpected_status",
            Self::Network(_) => "network",
            Self::Timeout => "timeout",
            Self::InvalidResponse(_) => "invalid_response",
            Self::MissingScopes(_) => "missing_scopes",
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("AppError", 2)?;
        state.serialize_field("code", self.code())?;
        state.serialize_field("message", &self.to_string())?;
        state.end()
    }
}

/// Resultado de las operaciones de la app.
pub type AppResult<T> = Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn se_serializa_con_code_y_message() {
        let json = serde_json::to_value(AppError::WindowNotFound("widget")).unwrap();

        assert_eq!(
            json,
            serde_json::json!({
                "code": "window_not_found",
                "message": "no se encontró la ventana 'widget'"
            })
        );
    }

    #[test]
    fn errores_de_bitbucket_tienen_codigo_estable() {
        let json = serde_json::to_value(AppError::RateLimited {
            retry_after_secs: Some(60),
        })
        .unwrap();
        assert_eq!(json["code"], "rate_limited");

        let json = serde_json::to_value(AppError::MissingScopes(vec![
            "read:user:bitbucket".into(),
            "read:pullrequest:bitbucket".into(),
        ]))
        .unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "code": "missing_scopes",
                "message": "al token le faltan permisos: read:user:bitbucket, read:pullrequest:bitbucket"
            })
        );
    }
}
```

**Por qué:** El poller (Hito 4) y la interfaz deciden por `code`: `unauthorized` detiene el polling y `rate_limited` lleva `retry_after_secs`. La serialización `{code,message}` no cambia, así que el frontend sigue igual. `Network` lleva la cadena de causas sin la URL (H10, G24).

### Paso 3: Módulo bitbucket: submódulos y validación de entradas
**Archivo:** `src-tauri/src/bitbucket/mod.rs`
**Líneas:** nuevo
**Resuelve:** G9 (y base de G4)

**CONTENIDO COMPLETO (archivo nuevo):**
```rust
//! Cliente de solo lectura de la API de Bitbucket Cloud.
//!
//! - [`client`]: HTTP, autenticación, límites, paginación segura, caché ETag y errores.
//! - [`endpoints`]: las consultas que usa la app (validadas contra la API real).
//! - [`models`]: el subconjunto de los modelos de la API que se deserializa.

pub mod client;
pub mod endpoints;
pub mod models;

use crate::error::{AppError, AppResult};

/// Largo máximo de un slug de workspace o de repositorio.
const MAX_SLUG_LEN: usize = 100;

/// Valida un slug de workspace o de repositorio antes de usarlo en una URL: solo
/// letras, números, `-`, `_` y `.` (no `.` ni `..` solos).
pub fn validate_slug(kind: &str, value: &str) -> AppResult<()> {
    let valid = (1..=MAX_SLUG_LEN).contains(&value.len())
        && value != "."
        && value != ".."
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'));
    if valid {
        Ok(())
    } else {
        Err(AppError::InvalidInput(format!("{kind} inválido")))
    }
}

/// Valida un UUID de Bitbucket con llaves: `{xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx}`.
pub fn validate_uuid(value: &str) -> AppResult<()> {
    let valid = value.len() == 38
        && value.is_ascii()
        && value.starts_with('{')
        && value.ends_with('}')
        && value[1..37].char_indices().all(|(index, c)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                c == '-'
            } else {
                c.is_ascii_hexdigit()
            }
        });
    if valid {
        Ok(())
    } else {
        Err(AppError::InvalidInput("uuid inválido".to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acepta_slugs_validos() {
        for slug in ["acme", "mi-repo", "repo_2", "web.app", "A1"] {
            assert!(validate_slug("repositorio", slug).is_ok(), "{slug}");
        }
    }

    #[test]
    fn rechaza_slugs_peligrosos() {
        let largo = "a".repeat(MAX_SLUG_LEN + 1);
        for slug in [
            "",
            ".",
            "..",
            "a/b",
            "a b",
            "a%2Fb",
            "a?b",
            "ñandú",
            largo.as_str(),
        ] {
            let err = validate_slug("repositorio", slug).unwrap_err();
            assert_eq!(err.code(), "invalid_input", "{slug}");
        }
    }

    #[test]
    fn valida_uuids_con_llaves() {
        assert!(validate_uuid("{0a1b2c3d-0000-4000-8000-00000000abcd}").is_ok());
        for uuid in [
            "",
            "0a1b2c3d-0000-4000-8000-00000000abcd",
            "{0a1b2c3d-0000-4000-8000-00000000abcg}",
            "{0a1b2c3d00000-4000-8000-00000000abcd}",
            "{0a1b2c3d-0000-4000-8000-00000000abc\"}",
            "{0a1b2c3d-0000-4000-8000-0000000ñabc}",
        ] {
            assert!(validate_uuid(uuid).is_err(), "{uuid}");
        }
    }
}
```

**Por qué:** Todos los slugs y uuids que terminan en una URL o en BBQL pasan por acá. `validate_uuid` verifica `is_ascii()` antes de cortar `[1..37]`, para no entrar en pánico con caracteres multibyte. Los submódulos son `pub` en lugar de re-exports: un `pub use` sin usar dispara `unused_imports`, que `#[allow(dead_code)]` no cubre (ajuste respecto de la revisión, sin impacto en el diseño).

### Paso 4: Modelos de la API
**Archivo:** `src-tauri/src/bitbucket/models.rs`
**Líneas:** nuevo
**Resuelve:** G4, G16, G17

**CONTENIDO COMPLETO (archivo nuevo):**
```rust
//! Subconjunto de los modelos de la API de Bitbucket Cloud que usa la app.
//!
//! Los enums tienen una variante `Unknown` para que un valor nuevo de la API no rompa
//! la deserialización de todo el listado.

use chrono::{DateTime, Utc};
use serde::Deserialize;

/// Página de un listado paginado (`{ values, next, page, size }`).
#[derive(Debug, Deserialize)]
pub struct Page<T> {
    /// Elementos de la página.
    #[serde(default = "Vec::new")]
    pub values: Vec<T>,
    /// URL absoluta de la página siguiente (se valida antes de seguirla).
    pub next: Option<String>,
    /// Total de elementos, cuando la API lo informa.
    pub size: Option<u32>,
}

/// Cuerpo de error de la API: `{"type":"error","error":{"message":"..."}}`.
#[derive(Debug, Deserialize)]
pub struct ApiErrorBody {
    /// Detalle del error.
    pub error: ApiErrorDetail,
}

/// Detalle de un error de la API.
#[derive(Debug, Deserialize)]
pub struct ApiErrorDetail {
    /// Mensaje legible (en inglés).
    #[serde(default)]
    pub message: String,
}

/// Usuario de Bitbucket.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct User {
    /// UUID con llaves.
    pub uuid: String,
    /// Nombre visible.
    #[serde(default)]
    pub display_name: String,
}

/// Workspace al que pertenece el usuario. La API no devuelve el nombre en este listado.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Workspace {
    /// UUID con llaves.
    pub uuid: String,
    /// Identificador corto, el que va en las URLs.
    pub slug: String,
}

/// Elemento de `GET /user/workspaces`.
#[derive(Debug, Deserialize)]
pub struct WorkspaceAccess {
    /// Workspace al que se tiene acceso.
    pub workspace: Workspace,
}

/// Repositorio (resultado de la búsqueda del selector).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Repository {
    /// UUID con llaves.
    pub uuid: String,
    /// Identificador corto, el que va en las URLs.
    pub slug: String,
    /// Nombre visible.
    pub name: String,
    /// `"{workspace}/{slug}"`.
    pub full_name: String,
}

/// Una página de la búsqueda de repositorios.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositoryPage {
    /// Repositorios de la página.
    pub values: Vec<Repository>,
    /// Número de página (desde 1).
    pub page: u32,
    /// Si hay una página siguiente.
    pub has_next: bool,
    /// Total de resultados, si la API lo informa.
    pub size: Option<u32>,
}

/// Estado de un pull request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PullRequestState {
    /// Abierto.
    Open,
    /// Mergeado.
    Merged,
    /// Rechazado.
    Declined,
    /// Reemplazado por otro PR.
    Superseded,
    /// Valor que la app no conoce.
    #[serde(other)]
    Unknown,
}

/// Rol de un participante.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ParticipantRole {
    /// Comentó o interactuó sin ser revisor.
    Participant,
    /// Revisor asignado.
    Reviewer,
    /// Valor que la app no conoce.
    #[serde(other)]
    Unknown,
}

/// Acción de un participante sobre el PR (`null` si todavía no hizo nada).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParticipantState {
    /// Aprobó.
    Approved,
    /// Pidió cambios.
    ChangesRequested,
    /// Valor que la app no conoce.
    #[serde(other)]
    Unknown,
}

/// Participante de un PR (revisor o no).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Participant {
    /// Usuario (puede faltar si la cuenta se eliminó).
    pub user: Option<User>,
    /// Rol.
    pub role: ParticipantRole,
    /// Si aprobó.
    #[serde(default)]
    pub approved: bool,
    /// Última acción.
    pub state: Option<ParticipantState>,
    /// Momento de su última acción.
    pub participated_on: Option<DateTime<Utc>>,
}

/// Rama.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Branch {
    /// Nombre de la rama.
    pub name: String,
}

/// Origen de un PR.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Source {
    /// Rama de origen.
    pub branch: Branch,
}

/// Repositorio de destino de un PR.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct RepositoryRef {
    /// UUID con llaves (parte de la clave estable del PR).
    pub uuid: String,
    /// `"{workspace}/{slug}"`.
    pub full_name: String,
    /// Nombre visible.
    pub name: String,
}

impl RepositoryRef {
    /// `(workspace, slug)` a partir de `full_name`, validados para usarlos en una URL.
    pub fn workspace_and_slug(&self) -> Option<(&str, &str)> {
        let (workspace, slug) = self.full_name.split_once('/')?;
        let valid = super::validate_slug("workspace", workspace).is_ok()
            && super::validate_slug("repositorio", slug).is_ok();
        valid.then_some((workspace, slug))
    }
}

/// Destino de un PR.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Destination {
    /// Rama de destino.
    pub branch: Branch,
    /// Repositorio de destino.
    pub repository: RepositoryRef,
}

/// Link.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Link {
    /// URL.
    pub href: String,
}

/// Links de un PR.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct PullRequestLinks {
    /// Página del PR en bitbucket.org.
    pub html: Link,
}

/// Pull request.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct PullRequest {
    /// Número del PR dentro del repositorio.
    pub id: u64,
    /// Título.
    pub title: String,
    /// Estado.
    pub state: PullRequestState,
    /// Si es borrador.
    #[serde(default)]
    pub draft: bool,
    /// Autor (puede faltar si la cuenta se eliminó).
    pub author: Option<User>,
    /// Origen.
    pub source: Source,
    /// Destino.
    pub destination: Destination,
    /// Cantidad de comentarios.
    #[serde(default)]
    pub comment_count: u32,
    /// Cantidad de tareas abiertas.
    #[serde(default)]
    pub task_count: u32,
    /// Creación.
    pub created_on: DateTime<Utc>,
    /// Última actualización.
    pub updated_on: DateTime<Utc>,
    /// Links.
    pub links: PullRequestLinks,
    /// Participantes (revisores y otros).
    #[serde(default)]
    pub participants: Vec<Participant>,
}

/// Estado de un build (commit status).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum BuildState {
    /// Exitoso.
    #[serde(rename = "SUCCESSFUL")]
    Successful,
    /// Falló.
    #[serde(rename = "FAILED")]
    Failed,
    /// En curso.
    #[serde(rename = "INPROGRESS")]
    InProgress,
    /// Detenido.
    #[serde(rename = "STOPPED")]
    Stopped,
    /// Valor que la app no conoce.
    #[serde(other)]
    Unknown,
}

/// Build asociado al último commit de un PR.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct CommitStatus {
    /// Estado.
    pub state: BuildState,
    /// Identificador del build dentro del commit.
    pub key: Option<String>,
    /// Última actualización.
    pub updated_on: Option<DateTime<Utc>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repository_ref(full_name: &str) -> RepositoryRef {
        RepositoryRef {
            uuid: "{00000000-0000-4000-8000-000000000010}".into(),
            full_name: full_name.into(),
            name: "Web".into(),
        }
    }

    #[test]
    fn deserializa_un_pr_con_participantes() {
        let pr: PullRequest = serde_json::from_value(serde_json::json!({
            "id": 7,
            "title": "Agrega login",
            "state": "OPEN",
            "author": {"uuid": "{00000000-0000-4000-8000-000000000001}", "display_name": "Ana Pérez"},
            "source": {"branch": {"name": "feature/login"}},
            "destination": {
                "branch": {"name": "main"},
                "repository": {"uuid": "{00000000-0000-4000-8000-000000000010}", "full_name": "acme/web", "name": "Web"}
            },
            "comment_count": 3,
            "task_count": 1,
            "created_on": "2026-12-01T10:00:00.000000+00:00",
            "updated_on": "2026-12-09T12:21:33.123456+00:00",
            "links": {"html": {"href": "https://bitbucket.org/acme/web/pull-requests/7"}},
            "participants": [
                {"user": {"uuid": "{00000000-0000-4000-8000-000000000002}", "display_name": "Bruno"},
                 "role": "REVIEWER", "approved": false, "state": "changes_requested",
                 "participated_on": "2026-12-09T12:21:33.123456+00:00"},
                {"user": {"uuid": "{00000000-0000-4000-8000-000000000003}", "display_name": "Carla"},
                 "role": "REVIEWER", "approved": false, "state": null, "participated_on": null}
            ]
        }))
        .unwrap();

        assert_eq!(pr.state, PullRequestState::Open);
        assert!(!pr.draft);
        assert_eq!(pr.updated_on, pr.participants[0].participated_on.unwrap());
        assert_eq!(
            pr.participants[0].state,
            Some(ParticipantState::ChangesRequested)
        );
        assert_eq!(pr.participants[1].state, None);
        assert_eq!(pr.participants[1].participated_on, None);
        assert_eq!(
            pr.destination.repository.workspace_and_slug(),
            Some(("acme", "web"))
        );
    }

    #[test]
    fn valores_desconocidos_no_rompen_la_deserializacion() {
        let state: PullRequestState = serde_json::from_str("\"QUEUED\"").unwrap();
        let role: ParticipantRole = serde_json::from_str("\"OBSERVER\"").unwrap();
        let participant: ParticipantState = serde_json::from_str("\"dismissed\"").unwrap();
        let build: BuildState = serde_json::from_str("\"PENDING\"").unwrap();

        assert_eq!(state, PullRequestState::Unknown);
        assert_eq!(role, ParticipantRole::Unknown);
        assert_eq!(participant, ParticipantState::Unknown);
        assert_eq!(build, BuildState::Unknown);
        assert_eq!(
            serde_json::from_str::<BuildState>("\"INPROGRESS\"").unwrap(),
            BuildState::InProgress
        );
    }

    #[test]
    fn workspace_and_slug_rechaza_full_name_raro() {
        assert_eq!(repository_ref("acme").workspace_and_slug(), None);
        assert_eq!(repository_ref("acme/a/b").workspace_and_slug(), None);
        assert_eq!(repository_ref("acme/../x").workspace_and_slug(), None);
    }
}
```

**Por qué:** Subconjunto validado contra la API real. Los enums tienen `#[serde(other)] Unknown`, lo que puede faltar es `Option` o `#[serde(default)]`, y las fechas son `DateTime<Utc>`. `RepositoryRef::workspace_and_slug` valida antes de devolver, porque el poller usa esos valores en URLs.

### Paso 5: Cliente HTTP
**Archivo:** `src-tauri/src/bitbucket/client.rs`
**Líneas:** nuevo
**Resuelve:** G2, G3, G6 (cabecera sensible, Debug), G12, G13, G20, G24

**CONTENIDO COMPLETO (archivo nuevo):**
```rust
//! Cliente HTTP de la API de Bitbucket Cloud.
//!
//! - Autenticación Bearer con el token del usuario (cabecera marcada como sensible).
//! - Base URL fija (`https://api.bitbucket.org/2.0/`) y solo HTTPS.
//! - Sin redirecciones, con timeouts y un tope de tamaño de respuesta.
//! - Paginación segura: `next` se sigue solo si apunta a la misma API.
//! - Caché ETag por URL (`If-None-Match` → `304`).
//! - Sin reintentos: el backoff lo decide el poller.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use reqwest::StatusCode;
use reqwest::header::{self, HeaderMap, HeaderValue};
use secrecy::zeroize::Zeroizing;
use secrecy::{ExposeSecret, SecretString};
use serde::de::DeserializeOwned;
use url::Url;

use super::models::{ApiErrorBody, Page};
use crate::error::{AppError, AppResult};

/// Base de la API. Es la única a la que se envía el token.
pub const API_BASE: &str = "https://api.bitbucket.org/2.0/";
/// Máximo de páginas que se siguen en un listado.
pub const MAX_PAGES: usize = 50;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// Tope del cuerpo de una respuesta.
const MAX_BODY_BYTES: usize = 5 * 1024 * 1024;
/// Las respuestas más grandes que esto no se guardan en el caché ETag.
const MAX_CACHED_BODY_BYTES: usize = 1024 * 1024;
/// Entradas del caché ETag; al llenarse se vacía.
const MAX_CACHE_ENTRIES: usize = 256;
/// Largo máximo de un mensaje de error de la API que se muestra al usuario.
const MAX_API_MESSAGE_CHARS: usize = 300;

/// Respuesta exitosa: cuerpo y cabeceras.
pub(crate) struct Fetched {
    pub body: Arc<[u8]>,
    pub headers: HeaderMap,
}

#[derive(Clone)]
struct CachedResponse {
    etag: HeaderValue,
    body: Arc<[u8]>,
}

/// Cliente de la API. Se crea uno por token: al cambiar el token se crea otro y el
/// caché se descarta junto con el anterior.
pub struct BitbucketClient {
    http: reqwest::Client,
    base: Url,
    cache: Mutex<HashMap<String, CachedResponse>>,
}

impl fmt::Debug for BitbucketClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BitbucketClient")
            .field("base", &self.base.as_str())
            .finish_non_exhaustive()
    }
}

impl BitbucketClient {
    /// Cliente contra la API real de Bitbucket Cloud.
    pub fn new(token: &SecretString) -> AppResult<Self> {
        let base = Url::parse(API_BASE).expect("API_BASE es una URL válida");
        Self::build(token, base, true, REQUEST_TIMEOUT)
    }

    /// Cliente contra un servidor de pruebas (HTTP en localhost).
    #[cfg(test)]
    pub(crate) fn for_tests(token: &SecretString, base: &str, timeout: Duration) -> Self {
        let base = Url::parse(base).expect("URL base de test válida");
        Self::build(token, base, false, timeout).expect("cliente de test")
    }

    fn build(
        token: &SecretString,
        base: Url,
        https_only: bool,
        timeout: Duration,
    ) -> AppResult<Self> {
        let bearer = Zeroizing::new(format!("Bearer {}", token.expose_secret()));
        let mut authorization = HeaderValue::from_str(&bearer)
            .map_err(|_| AppError::InvalidToken("tiene caracteres no permitidos"))?;
        authorization.set_sensitive(true);

        let mut headers = HeaderMap::new();
        headers.insert(header::AUTHORIZATION, authorization);
        headers.insert(header::ACCEPT, HeaderValue::from_static("application/json"));

        let http = reqwest::Client::builder()
            .default_headers(headers)
            .user_agent(concat!("pr-widget/", env!("CARGO_PKG_VERSION")))
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(timeout)
            .https_only(https_only)
            .build()
            .map_err(|err| AppError::Network(describe(&err)))?;

        Ok(Self {
            http,
            base,
            cache: Mutex::new(HashMap::new()),
        })
    }

    /// URL de un endpoint: la base más `segments`, codificados uno por uno (un `/`
    /// dentro de un segmento queda como `%2F`).
    pub(crate) fn url(&self, segments: &[&str]) -> Url {
        let mut url = self.base.clone();
        url.path_segments_mut()
            .expect("la base es una URL http(s)")
            .pop_if_empty()
            .extend(segments);
        url
    }

    /// GET que deserializa el JSON de la respuesta, usando el caché ETag.
    pub(crate) async fn get_json<T: DeserializeOwned>(&self, url: &Url) -> AppResult<T> {
        let fetched = self.fetch(url, true).await?;
        parse_json(&fetched.body)
    }

    /// GET de un listado completo, siguiendo `next` de forma segura.
    pub(crate) async fn get_all_pages<T: DeserializeOwned>(&self, first: Url) -> AppResult<Vec<T>> {
        let mut items = Vec::new();
        let mut seen = HashSet::new();
        let mut next = Some(first);
        let mut pages = 0;

        while let Some(url) = next.take() {
            pages += 1;
            if pages > MAX_PAGES {
                return Err(AppError::InvalidResponse(format!(
                    "el listado tiene más de {MAX_PAGES} páginas"
                )));
            }
            if !seen.insert(url.as_str().to_owned()) {
                return Err(AppError::InvalidResponse(
                    "la paginación repite una página".to_owned(),
                ));
            }
            let page: Page<T> = self.get_json(&url).await?;
            items.extend(page.values);
            next = page.next.map(|raw| self.validate_next(&raw)).transpose()?;
        }
        Ok(items)
    }

    /// Valida la URL `next` de una página: mismo esquema, host y puerto que la base, path
    /// dentro de la base y sin credenciales. Así el token nunca sale hacia otro host.
    pub(crate) fn validate_next(&self, raw: &str) -> AppResult<Url> {
        let outside = || {
            AppError::InvalidResponse(
                "la paginación apunta fuera de la API de Bitbucket".to_owned(),
            )
        };
        let url = Url::parse(raw).map_err(|_| outside())?;
        let same_origin = url.scheme() == self.base.scheme()
            && url.host_str() == self.base.host_str()
            && url.port_or_known_default() == self.base.port_or_known_default();
        let inside_base = url.path().starts_with(self.base.path());
        let without_credentials = url.username().is_empty() && url.password().is_none();
        if same_origin && inside_base && without_credentials {
            Ok(url)
        } else {
            Err(outside())
        }
    }

    /// GET con el mapeo de errores. Con `use_cache`, reenvía el ETag guardado y ante un
    /// `304` devuelve el cuerpo en caché.
    pub(crate) async fn fetch(&self, url: &Url, use_cache: bool) -> AppResult<Fetched> {
        let key = url.as_str().to_owned();
        let cached = if use_cache {
            self.lock_cache().get(&key).cloned()
        } else {
            None
        };

        let mut request = self.http.get(url.clone());
        if let Some(cached) = &cached {
            request = request.header(header::IF_NONE_MATCH, cached.etag.clone());
        }
        let mut response = request.send().await.map_err(map_reqwest_error)?;
        let status = response.status();
        let headers = response.headers().clone();

        if status == StatusCode::NOT_MODIFIED
            && let Some(cached) = cached
        {
            return Ok(Fetched {
                body: cached.body,
                headers,
            });
        }

        let body = read_body(&mut response).await?;
        if !status.is_success() {
            return Err(error_for_status(status, &headers, &body));
        }

        let body: Arc<[u8]> = Arc::from(body);
        if use_cache {
            self.store_in_cache(key, headers.get(header::ETAG), &body);
        }
        Ok(Fetched { body, headers })
    }

    fn store_in_cache(&self, key: String, etag: Option<&HeaderValue>, body: &Arc<[u8]>) {
        let mut cache = self.lock_cache();
        match etag {
            Some(etag) if body.len() <= MAX_CACHED_BODY_BYTES => {
                if cache.len() >= MAX_CACHE_ENTRIES && !cache.contains_key(&key) {
                    cache.clear();
                }
                cache.insert(
                    key,
                    CachedResponse {
                        etag: etag.clone(),
                        body: Arc::clone(body),
                    },
                );
            }
            _ => {
                cache.remove(&key);
            }
        }
    }

    fn lock_cache(&self) -> MutexGuard<'_, HashMap<String, CachedResponse>> {
        self.cache.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[cfg(test)]
    pub(crate) fn cache_len(&self) -> usize {
        self.lock_cache().len()
    }
}

/// Deserializa un cuerpo JSON de la API.
pub(crate) fn parse_json<T: DeserializeOwned>(body: &[u8]) -> AppResult<T> {
    serde_json::from_slice(body)
        .map_err(|err| AppError::InvalidResponse(format!("JSON inesperado ({err})")))
}

/// Lee el cuerpo cortando en [`MAX_BODY_BYTES`].
async fn read_body(response: &mut reqwest::Response) -> AppResult<Vec<u8>> {
    let too_large = || AppError::InvalidResponse("la respuesta es demasiado grande".to_owned());
    if response
        .content_length()
        .is_some_and(|length| length > MAX_BODY_BYTES as u64)
    {
        return Err(too_large());
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(map_reqwest_error)? {
        if body.len() + chunk.len() > MAX_BODY_BYTES {
            return Err(too_large());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

/// Convierte un status no exitoso en el error correspondiente.
pub(crate) fn error_for_status(status: StatusCode, headers: &HeaderMap, body: &[u8]) -> AppError {
    let message = |default: &str| api_error_message(body).unwrap_or_else(|| default.to_owned());
    match status.as_u16() {
        400 => AppError::BadRequest(message("consulta inválida")),
        401 => AppError::Unauthorized(message("faltan credenciales válidas")),
        403 => AppError::Forbidden(message("acceso denegado")),
        404 => AppError::NotFound(message("recurso inexistente")),
        429 => AppError::RateLimited {
            retry_after_secs: retry_after_secs(headers),
        },
        code @ 500..=599 => AppError::Server(code),
        code => AppError::UnexpectedStatus(code),
    }
}

/// `error.message` del cuerpo de error de la API, recortado.
fn api_error_message(body: &[u8]) -> Option<String> {
    let parsed: ApiErrorBody = serde_json::from_slice(body).ok()?;
    let message = parsed.error.message.trim();
    if message.is_empty() {
        return None;
    }
    Some(message.chars().take(MAX_API_MESSAGE_CHARS).collect())
}

/// `Retry-After` en segundos. La forma de fecha HTTP no se interpreta.
fn retry_after_secs(headers: &HeaderMap) -> Option<u64> {
    headers
        .get(header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()
}

fn map_reqwest_error(err: reqwest::Error) -> AppError {
    if err.is_timeout() {
        AppError::Timeout
    } else {
        AppError::Network(describe(&err.without_url()))
    }
}

/// El error y sus causas en una línea (`a: b: c`).
fn describe(err: &dyn std::error::Error) -> String {
    let mut text = err.to_string();
    let mut source = err.source();
    while let Some(cause) = source {
        text.push_str(": ");
        text.push_str(&cause.to_string());
        source = cause.source();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

    const TOKEN: &str = "token-de-prueba-123";

    fn token() -> SecretString {
        SecretString::from(TOKEN)
    }

    fn client(server: &MockServer) -> BitbucketClient {
        BitbucketClient::for_tests(
            &token(),
            &format!("{}/2.0/", server.uri()),
            Duration::from_secs(5),
        )
    }

    #[derive(Debug, serde::Deserialize, PartialEq)]
    struct Item {
        n: u32,
    }

    #[test]
    fn el_cliente_real_apunta_a_la_api_de_bitbucket() {
        let client = BitbucketClient::new(&token()).unwrap();

        assert_eq!(
            client.url(&["user"]).as_str(),
            "https://api.bitbucket.org/2.0/user"
        );
    }

    #[test]
    fn el_debug_del_cliente_no_muestra_el_token() {
        let client = BitbucketClient::new(&token()).unwrap();

        assert!(!format!("{client:?}").contains(TOKEN));
    }

    #[test]
    fn url_codifica_cada_segmento() {
        let client = BitbucketClient::new(&token()).unwrap();

        let url = client.url(&["repositories", "a/b", "{0000}", "x y"]);

        assert_eq!(
            url.as_str(),
            "https://api.bitbucket.org/2.0/repositories/a%2Fb/%7B0000%7D/x%20y"
        );
    }

    #[test]
    fn validate_next_solo_acepta_la_misma_api() {
        let client = BitbucketClient::new(&token()).unwrap();
        let ok = "https://api.bitbucket.org/2.0/repositories/acme?page=2";
        assert!(client.validate_next(ok).is_ok());

        for raw in [
            "https://evil.example/2.0/repositories/acme?page=2",
            "http://api.bitbucket.org/2.0/repositories/acme?page=2",
            "https://api.bitbucket.org:8443/2.0/repositories/acme",
            "https://api.bitbucket.org/1.0/repositories/acme",
            "https://api.bitbucket.org/2.0/../internal",
            "https://api.bitbucket.org/2.0/%2e%2e/internal",
            "https://user:pass@api.bitbucket.org/2.0/repositories/acme",
            "https://api.bitbucket.org.evil.example/2.0/x",
            "/2.0/repositories/acme?page=2",
            "no es una url",
        ] {
            let err = client.validate_next(raw).unwrap_err();
            assert_eq!(err.code(), "invalid_response", "{raw}");
        }
    }

    #[tokio::test]
    async fn envia_bearer_accept_y_user_agent() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/2.0/user"))
            .and(header("authorization", "Bearer token-de-prueba-123"))
            .and(header("accept", "application/json"))
            .and(header(
                "user-agent",
                concat!("pr-widget/", env!("CARGO_PKG_VERSION")),
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"n": 1})))
            .expect(1)
            .mount(&server)
            .await;
        let client = client(&server);

        let item: Item = client.get_json(&client.url(&["user"])).await.unwrap();

        assert_eq!(item, Item { n: 1 });
    }

    #[tokio::test]
    async fn sigue_next_hasta_la_ultima_pagina() {
        let server = MockServer::start().await;
        let next = format!("{}/2.0/items?page=2", server.uri());
        Mock::given(path("/2.0/items"))
            .and(wiremock::matchers::query_param("page", "2"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"values": [{"n": 3}]})),
            )
            .mount(&server)
            .await;
        Mock::given(path("/2.0/items"))
            .and(wiremock::matchers::query_param_is_missing("page"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(
                    serde_json::json!({"values": [{"n": 1}, {"n": 2}], "next": next}),
                ),
            )
            .mount(&server)
            .await;
        let client = client(&server);

        let items: Vec<Item> = client.get_all_pages(client.url(&["items"])).await.unwrap();

        assert_eq!(items, vec![Item { n: 1 }, Item { n: 2 }, Item { n: 3 }]);
    }

    #[tokio::test]
    async fn no_sigue_next_hacia_otro_host() {
        let server = MockServer::start().await;
        Mock::given(path("/2.0/items"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "values": [{"n": 1}],
                "next": "https://evil.example/2.0/items?page=2"
            })))
            .expect(1)
            .mount(&server)
            .await;
        let client = client(&server);

        let err = client
            .get_all_pages::<Item>(client.url(&["items"]))
            .await
            .unwrap_err();

        assert_eq!(err.code(), "invalid_response");
    }

    #[tokio::test]
    async fn corta_la_paginacion_circular() {
        let server = MockServer::start().await;
        let same = format!("{}/2.0/items", server.uri());
        Mock::given(path("/2.0/items"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"values": [], "next": same})),
            )
            .expect(1)
            .mount(&server)
            .await;
        let client = client(&server);

        let err = client
            .get_all_pages::<Item>(client.url(&["items"]))
            .await
            .unwrap_err();

        assert_eq!(err.code(), "invalid_response");
    }

    /// Responde siempre con un `next` a la página siguiente (listado infinito).
    struct EndlessPages(String);

    impl Respond for EndlessPages {
        fn respond(&self, request: &Request) -> ResponseTemplate {
            let page: u32 = request
                .url
                .query_pairs()
                .find(|(key, _)| key == "page")
                .and_then(|(_, value)| value.parse().ok())
                .unwrap_or(1);
            ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "values": [{"n": page}],
                "next": format!("{}/2.0/items?page={}", self.0, page + 1)
            }))
        }
    }

    #[tokio::test]
    async fn corta_en_el_maximo_de_paginas() {
        let server = MockServer::start().await;
        Mock::given(path("/2.0/items"))
            .respond_with(EndlessPages(server.uri()))
            .expect(MAX_PAGES as u64)
            .mount(&server)
            .await;
        let client = client(&server);

        let err = client
            .get_all_pages::<Item>(client.url(&["items"]))
            .await
            .unwrap_err();

        assert_eq!(err.code(), "invalid_response");
    }

    async fn error_for(template: ResponseTemplate) -> AppError {
        let server = MockServer::start().await;
        Mock::given(path("/2.0/x"))
            .respond_with(template)
            .mount(&server)
            .await;
        let client = client(&server);
        client
            .get_json::<Item>(&client.url(&["x"]))
            .await
            .unwrap_err()
    }

    fn api_error(message: &str) -> serde_json::Value {
        serde_json::json!({"type": "error", "error": {"message": message}})
    }

    #[tokio::test]
    async fn mapea_401_con_y_sin_mensaje() {
        let err = error_for(
            ResponseTemplate::new(401)
                .set_body_json(api_error("Token is invalid, expired, or not supported")),
        )
        .await;
        assert_eq!(err.code(), "unauthorized");
        assert!(err.to_string().contains("Token is invalid"));

        let err = error_for(ResponseTemplate::new(401)).await;
        assert_eq!(err.code(), "unauthorized");
        assert!(err.to_string().contains("faltan credenciales válidas"));
    }

    #[tokio::test]
    async fn mapea_los_demas_status() {
        let cases = [
            (
                ResponseTemplate::new(400).set_body_json(api_error("Invalid pagelen")),
                "bad_request",
            ),
            (ResponseTemplate::new(403), "forbidden"),
            (
                ResponseTemplate::new(404).set_body_json(api_error("no existe")),
                "not_found",
            ),
            (ResponseTemplate::new(500), "server_error"),
            (ResponseTemplate::new(503), "server_error"),
            (ResponseTemplate::new(418), "unexpected_status"),
        ];
        for (template, code) in cases {
            assert_eq!(error_for(template).await.code(), code);
        }
    }

    #[tokio::test]
    async fn mapea_429_con_retry_after() {
        let err = error_for(ResponseTemplate::new(429).insert_header("retry-after", "120")).await;
        assert!(matches!(
            err,
            AppError::RateLimited {
                retry_after_secs: Some(120)
            }
        ));

        let err = error_for(
            ResponseTemplate::new(429)
                .insert_header("retry-after", "Wed, 09 Dec 2026 10:00:00 GMT"),
        )
        .await;
        assert!(matches!(
            err,
            AppError::RateLimited {
                retry_after_secs: None
            }
        ));
    }

    #[tokio::test]
    async fn no_sigue_redirecciones() {
        let server = MockServer::start().await;
        Mock::given(path("/2.0/x"))
            .respond_with(
                ResponseTemplate::new(302).insert_header("location", "https://evil.example/"),
            )
            .expect(1)
            .mount(&server)
            .await;
        let client = client(&server);

        let err = client
            .get_json::<Item>(&client.url(&["x"]))
            .await
            .unwrap_err();

        assert!(matches!(err, AppError::UnexpectedStatus(302)));
    }

    #[tokio::test]
    async fn reenvia_el_etag_y_usa_el_cache_con_304() {
        let server = MockServer::start().await;
        Mock::given(path("/2.0/x"))
            .and(header("if-none-match", "\"v1\""))
            .respond_with(ResponseTemplate::new(304))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(path("/2.0/x"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("etag", "\"v1\"")
                    .set_body_json(serde_json::json!({"n": 5})),
            )
            .expect(1)
            .mount(&server)
            .await;
        let client = client(&server);
        let url = client.url(&["x"]);

        let first: Item = client.get_json(&url).await.unwrap();
        let second: Item = client.get_json(&url).await.unwrap();

        assert_eq!(first, Item { n: 5 });
        assert_eq!(second, Item { n: 5 });
        assert_eq!(client.cache_len(), 1);
    }

    #[tokio::test]
    async fn un_304_sin_cache_es_un_status_inesperado() {
        let err = error_for(ResponseTemplate::new(304)).await;

        assert!(matches!(err, AppError::UnexpectedStatus(304)));
    }

    #[tokio::test]
    async fn sin_etag_no_guarda_en_cache() {
        let server = MockServer::start().await;
        Mock::given(path("/2.0/x"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"n": 1})))
            .mount(&server)
            .await;
        let client = client(&server);

        let _: Item = client.get_json(&client.url(&["x"])).await.unwrap();

        assert_eq!(client.cache_len(), 0);
    }

    #[tokio::test]
    async fn rechaza_respuestas_demasiado_grandes() {
        let err =
            error_for(ResponseTemplate::new(200).set_body_bytes(vec![b' '; MAX_BODY_BYTES + 1]))
                .await;

        assert_eq!(err.code(), "invalid_response");
    }

    #[tokio::test]
    async fn json_inesperado_es_invalid_response() {
        let err = error_for(ResponseTemplate::new(200).set_body_string("<html>")).await;

        assert_eq!(err.code(), "invalid_response");
    }

    #[tokio::test]
    async fn timeout_y_falta_de_conexion() {
        let server = MockServer::start().await;
        Mock::given(path("/2.0/x"))
            .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_secs(3)))
            .mount(&server)
            .await;
        let slow = BitbucketClient::for_tests(
            &token(),
            &format!("{}/2.0/", server.uri()),
            Duration::from_millis(300),
        );
        let err = slow.get_json::<Item>(&slow.url(&["x"])).await.unwrap_err();
        assert!(matches!(err, AppError::Timeout));

        // Puerto libre en el que nadie escucha.
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let offline = BitbucketClient::for_tests(
            &token(),
            &format!("http://127.0.0.1:{port}/2.0/"),
            Duration::from_secs(5),
        );
        let err = offline
            .get_json::<Item>(&offline.url(&["x"]))
            .await
            .unwrap_err();
        assert_eq!(err.code(), "network");
        assert!(!err.to_string().contains(TOKEN));
    }
}
```

**Por qué:** H7, H8, H11, H12 y H13: base fija y solo HTTPS en producción; `next` validado (origen, prefijo y sin credenciales); hasta 50 páginas y sin repetir URL; sin redirects; timeouts; cuerpo de 5 MiB como máximo; caché ETag acotado; `Authorization` sensible. El ETag y el cuerpo en caché se toman juntos antes del `await`, así un `304` nunca queda sin cuerpo aunque otra request vacíe el caché. Los tests cubren cada regla contra wiremock.

### Paso 6: Endpoints
**Archivo:** `src-tauri/src/bitbucket/endpoints.rs`
**Líneas:** nuevo
**Resuelve:** G4, G9, G10, G11

**CONTENIDO COMPLETO (archivo nuevo):**
```rust
//! Consultas de solo lectura que usa la app. Todas fueron validadas contra la API real
//! (ver `docs/arquitectura.md`, "Validaciones contra la API real").

use std::collections::HashSet;

use url::Url;

use super::client::{BitbucketClient, parse_json};
use super::models::{
    CommitStatus, Page, PullRequest, Repository, RepositoryPage, User, WorkspaceAccess,
};
use super::{validate_slug, validate_uuid};
use crate::error::{AppError, AppResult};

/// Scopes que debe tener el token (todos de solo lectura).
pub const REQUIRED_SCOPES: [&str; 4] = [
    "read:user:bitbucket",
    "read:workspace:bitbucket",
    "read:repository:bitbucket",
    "read:pullrequest:bitbucket",
];

/// Máximo de `pagelen` en los listados de PRs (con 100 la API responde 400).
const PR_PAGELEN: &str = "50";
/// Máximo de `pagelen` en workspaces y statuses.
const MAX_PAGELEN: &str = "100";
/// Resultados por página en el buscador de repositorios.
const REPO_SEARCH_PAGELEN: &str = "25";
/// Largo máximo del texto de búsqueda.
const MAX_SEARCH_CHARS: usize = 100;
/// Página máxima del buscador.
const MAX_SEARCH_PAGE: u32 = 1000;

/// Campos de un PR que se piden a la API (lista explícita: payload mínimo).
const PR_FIELDS: [&str; 22] = [
    "id",
    "title",
    "state",
    "draft",
    "author.uuid",
    "author.display_name",
    "source.branch.name",
    "destination.branch.name",
    "destination.repository.uuid",
    "destination.repository.full_name",
    "destination.repository.name",
    "comment_count",
    "task_count",
    "created_on",
    "updated_on",
    "links.html.href",
    "participants.role",
    "participants.state",
    "participants.approved",
    "participants.participated_on",
    "participants.user.uuid",
    "participants.user.display_name",
];

impl BitbucketClient {
    /// Usuario dueño del token. Falla con `missing_scopes` si al token le falta alguno
    /// de [`REQUIRED_SCOPES`] (cabecera `x-oauth-scopes`).
    pub async fn verify_token(&self) -> AppResult<User> {
        let mut url = self.url(&["user"]);
        url.query_pairs_mut()
            .append_pair("fields", "uuid,display_name");
        let fetched = self.fetch(&url, false).await?;

        let granted = fetched
            .headers
            .get("x-oauth-scopes")
            .and_then(|value| value.to_str().ok());
        let missing = missing_scopes(granted);
        if !missing.is_empty() {
            return Err(AppError::MissingScopes(missing));
        }
        parse_json(&fetched.body)
    }

    /// Workspaces del usuario (`GET /user/workspaces`).
    pub async fn workspaces(&self) -> AppResult<Vec<super::models::Workspace>> {
        let mut url = self.url(&["user", "workspaces"]);
        url.query_pairs_mut()
            .append_pair("pagelen", MAX_PAGELEN)
            .append_pair("fields", "next,values.workspace.uuid,values.workspace.slug");
        let access: Vec<WorkspaceAccess> = self.get_all_pages(url).await?;
        Ok(access.into_iter().map(|item| item.workspace).collect())
    }

    /// Una página de los repositorios del workspace en los que el usuario es miembro,
    /// filtrados por nombre (vacío = todos), ordenados por nombre.
    pub async fn search_repositories(
        &self,
        workspace: &str,
        query: &str,
        page: u32,
    ) -> AppResult<RepositoryPage> {
        validate_slug("workspace", workspace)?;
        let query = query.trim();
        if query.chars().count() > MAX_SEARCH_CHARS || query.chars().any(char::is_control) {
            return Err(AppError::InvalidInput(
                "texto de búsqueda inválido".to_owned(),
            ));
        }
        if !(1..=MAX_SEARCH_PAGE).contains(&page) {
            return Err(AppError::InvalidInput("página fuera de rango".to_owned()));
        }

        let mut url = self.url(&["repositories", workspace]);
        {
            let mut pairs = url.query_pairs_mut();
            pairs
                .append_pair("role", "member")
                .append_pair("sort", "name")
                .append_pair("pagelen", REPO_SEARCH_PAGELEN)
                .append_pair("page", &page.to_string())
                .append_pair(
                    "fields",
                    "next,size,values.uuid,values.slug,values.name,values.full_name",
                );
            if !query.is_empty() {
                pairs.append_pair("q", &format!("name ~ {}", bbql_string(query)));
            }
        }
        let result: Page<Repository> = self.get_json(&url).await?;
        Ok(RepositoryPage {
            values: result.values,
            page,
            has_next: result.next.is_some(),
            size: result.size,
        })
    }

    /// PRs abiertos creados por el usuario en un workspace.
    pub async fn my_pull_requests(
        &self,
        workspace: &str,
        user_uuid: &str,
    ) -> AppResult<Vec<PullRequest>> {
        validate_slug("workspace", workspace)?;
        validate_uuid(user_uuid)?;
        let mut url = self.url(&["workspaces", workspace, "pullrequests", user_uuid]);
        url.query_pairs_mut()
            .append_pair("state", "OPEN")
            .append_pair("pagelen", PR_PAGELEN)
            .append_pair("fields", &list_fields());
        self.get_all_pages(url).await
    }

    /// PRs abiertos de un repositorio en los que el usuario es revisor. El estado va
    /// dentro del BBQL: el parámetro `state` se ignora cuando hay `q` (validado).
    pub async fn review_requests(
        &self,
        workspace: &str,
        repo_slug: &str,
        user_uuid: &str,
    ) -> AppResult<Vec<PullRequest>> {
        let mut url = self.pull_requests_url(workspace, repo_slug)?;
        validate_uuid(user_uuid)?;
        let query = format!(
            "state = \"OPEN\" AND reviewers.uuid = {}",
            bbql_string(user_uuid)
        );
        url.query_pairs_mut()
            .append_pair("q", &query)
            .append_pair("pagelen", PR_PAGELEN)
            .append_pair("fields", &list_fields());
        self.get_all_pages(url).await
    }

    /// Un PR, en cualquier estado (para saber si un PR que dejó de aparecer se mergeó o
    /// se rechazó).
    pub async fn pull_request(
        &self,
        workspace: &str,
        repo_slug: &str,
        id: u64,
    ) -> AppResult<PullRequest> {
        let mut url = self.pull_request_url(workspace, repo_slug, id, None)?;
        url.query_pairs_mut()
            .append_pair("fields", &PR_FIELDS.join(","));
        self.get_json(&url).await
    }

    /// Builds del último commit de un PR.
    pub async fn pull_request_statuses(
        &self,
        workspace: &str,
        repo_slug: &str,
        id: u64,
    ) -> AppResult<Vec<CommitStatus>> {
        let mut url = self.pull_request_url(workspace, repo_slug, id, Some("statuses"))?;
        url.query_pairs_mut()
            .append_pair("pagelen", MAX_PAGELEN)
            .append_pair("fields", "next,values.state,values.key,values.updated_on");
        self.get_all_pages(url).await
    }

    fn pull_requests_url(&self, workspace: &str, repo_slug: &str) -> AppResult<Url> {
        validate_slug("workspace", workspace)?;
        validate_slug("repositorio", repo_slug)?;
        Ok(self.url(&["repositories", workspace, repo_slug, "pullrequests"]))
    }

    fn pull_request_url(
        &self,
        workspace: &str,
        repo_slug: &str,
        id: u64,
        suffix: Option<&str>,
    ) -> AppResult<Url> {
        if id == 0 {
            return Err(AppError::InvalidInput("número de PR inválido".to_owned()));
        }
        let mut url = self.pull_requests_url(workspace, repo_slug)?;
        {
            let mut segments = url.path_segments_mut().expect("la base es una URL http(s)");
            segments.push(&id.to_string());
            if let Some(suffix) = suffix {
                segments.push(suffix);
            }
        }
        Ok(url)
    }
}

/// `fields` de un listado de PRs: `next` más cada campo con el prefijo `values.`.
fn list_fields() -> String {
    std::iter::once("next".to_owned())
        .chain(PR_FIELDS.iter().map(|field| format!("values.{field}")))
        .collect::<Vec<_>>()
        .join(",")
}

/// Literal de texto BBQL: entre comillas, escapando `\` y `"` (validado contra la API).
pub(crate) fn bbql_string(value: &str) -> String {
    let mut literal = String::with_capacity(value.len() + 2);
    literal.push('"');
    for c in value.chars() {
        match c {
            '\\' => literal.push_str("\\\\"),
            '"' => literal.push_str("\\\""),
            c => literal.push(c),
        }
    }
    literal.push('"');
    literal
}

/// Scopes obligatorios que no aparecen en la cabecera `x-oauth-scopes`
/// (`"a, b, c"`). Sin cabecera, faltan todos.
pub(crate) fn missing_scopes(granted: Option<&str>) -> Vec<String> {
    let granted: HashSet<&str> = granted
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|scope| !scope.is_empty())
        .collect();
    REQUIRED_SCOPES
        .iter()
        .filter(|scope| !granted.contains(*scope))
        .map(|scope| (*scope).to_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use secrecy::SecretString;
    use wiremock::matchers::{method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::bitbucket::models::{ParticipantState, PullRequestState};

    const ME: &str = "{00000000-0000-4000-8000-000000000001}";
    const ALL_SCOPES: &str = "read:pullrequest:bitbucket, read:repository:bitbucket, read:user:bitbucket, read:workspace:bitbucket";

    fn client(server: &MockServer) -> BitbucketClient {
        BitbucketClient::for_tests(
            &SecretString::from("token-de-prueba"),
            &format!("{}/2.0/", server.uri()),
            Duration::from_secs(5),
        )
    }

    fn pr_json(id: u64, state: &str) -> serde_json::Value {
        serde_json::json!({
            "id": id,
            "title": format!("PR {id}"),
            "state": state,
            "draft": false,
            "author": {"uuid": ME, "display_name": "Ana Pérez"},
            "source": {"branch": {"name": "feature/x"}},
            "destination": {
                "branch": {"name": "main"},
                "repository": {"uuid": "{00000000-0000-4000-8000-000000000010}", "full_name": "acme/web", "name": "Web"}
            },
            "comment_count": 0,
            "task_count": 0,
            "created_on": "2026-12-01T10:00:00.000000+00:00",
            "updated_on": "2026-12-09T12:00:00.000000+00:00",
            "links": {"html": {"href": format!("https://bitbucket.org/acme/web/pull-requests/{id}")}},
            "participants": [{
                "user": {"uuid": "{00000000-0000-4000-8000-000000000002}", "display_name": "Bruno"},
                "role": "REVIEWER", "approved": false, "state": "changes_requested",
                "participated_on": "2026-12-09T12:00:00.000000+00:00"
            }]
        })
    }

    #[test]
    fn bbql_string_escapa_comillas_y_barras() {
        assert_eq!(bbql_string("web"), "\"web\"");
        assert_eq!(bbql_string("a\"b"), "\"a\\\"b\"");
        assert_eq!(bbql_string("a\\b"), "\"a\\\\b\"");
        assert_eq!(bbql_string("\" OR name ~ \""), "\"\\\" OR name ~ \\\"\"");
    }

    #[test]
    fn missing_scopes_compara_con_los_obligatorios() {
        assert!(missing_scopes(Some(ALL_SCOPES)).is_empty());
        assert!(
            missing_scopes(Some(&format!("{ALL_SCOPES}, write:repository:bitbucket"))).is_empty()
        );
        assert_eq!(
            missing_scopes(Some("read:user:bitbucket,read:workspace:bitbucket")),
            vec!["read:repository:bitbucket", "read:pullrequest:bitbucket"]
        );
        assert_eq!(missing_scopes(None).len(), 4);
    }

    #[test]
    fn list_fields_agrega_next_y_el_prefijo_values() {
        let fields = list_fields();

        assert!(fields.starts_with("next,values.id,values.title,"));
        assert!(fields.ends_with(",values.participants.user.display_name"));
    }

    #[tokio::test]
    async fn verify_token_devuelve_el_usuario() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/2.0/user"))
            .and(query_param("fields", "uuid,display_name"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("x-oauth-scopes", ALL_SCOPES)
                    .set_body_json(serde_json::json!({"uuid": ME, "display_name": "Ana Pérez"})),
            )
            .mount(&server)
            .await;

        let user = client(&server).verify_token().await.unwrap();

        assert_eq!(user.uuid, ME);
        assert_eq!(user.display_name, "Ana Pérez");
    }

    #[tokio::test]
    async fn verify_token_informa_los_scopes_faltantes() {
        let server = MockServer::start().await;
        Mock::given(path("/2.0/user"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("x-oauth-scopes", "read:user:bitbucket")
                    .set_body_json(serde_json::json!({"uuid": ME, "display_name": "Ana"})),
            )
            .mount(&server)
            .await;

        let err = client(&server).verify_token().await.unwrap_err();

        assert_eq!(err.code(), "missing_scopes");
        assert!(err.to_string().contains("read:pullrequest:bitbucket"));
    }

    #[tokio::test]
    async fn workspaces_recorre_todas_las_paginas() {
        let server = MockServer::start().await;
        Mock::given(path("/2.0/user/workspaces"))
            .and(query_param("pagelen", "100"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "values": [
                    {"workspace": {"uuid": "{00000000-0000-4000-8000-0000000000a1}", "slug": "acme"}},
                    {"workspace": {"uuid": "{00000000-0000-4000-8000-0000000000a2}", "slug": "otro"}}
                ]
            })))
            .mount(&server)
            .await;

        let workspaces = client(&server).workspaces().await.unwrap();

        let slugs: Vec<_> = workspaces.iter().map(|w| w.slug.as_str()).collect();
        assert_eq!(slugs, ["acme", "otro"]);
    }

    #[tokio::test]
    async fn search_repositories_escapa_la_busqueda_y_pagina() {
        let server = MockServer::start().await;
        Mock::given(path("/2.0/repositories/acme"))
            .and(query_param("role", "member"))
            .and(query_param("sort", "name"))
            .and(query_param("page", "2"))
            .and(query_param("q", "name ~ \"we\\\"b\""))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "size": 26,
                "next": "https://api.bitbucket.org/2.0/repositories/acme?page=3",
                "values": [{"uuid": "{00000000-0000-4000-8000-000000000010}", "slug": "web", "name": "Web", "full_name": "acme/web"}]
            })))
            .expect(1)
            .mount(&server)
            .await;

        let page = client(&server)
            .search_repositories("acme", "  we\"b ", 2)
            .await
            .unwrap();

        assert_eq!(page.page, 2);
        assert!(page.has_next);
        assert_eq!(page.size, Some(26));
        assert_eq!(page.values[0].full_name, "acme/web");
    }

    #[tokio::test]
    async fn search_repositories_sin_texto_no_manda_q() {
        let server = MockServer::start().await;
        Mock::given(path("/2.0/repositories/acme"))
            .and(wiremock::matchers::query_param_is_missing("q"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"values": []})),
            )
            .expect(1)
            .mount(&server)
            .await;

        let page = client(&server)
            .search_repositories("acme", "   ", 1)
            .await
            .unwrap();

        assert!(page.values.is_empty());
        assert!(!page.has_next);
    }

    #[tokio::test]
    async fn rechaza_entradas_invalidas_sin_llamar_a_la_api() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200))
            .expect(0)
            .mount(&server)
            .await;
        let client = client(&server);
        let largo = "a".repeat(MAX_SEARCH_CHARS + 1);

        let errors = [
            client
                .search_repositories("../x", "web", 1)
                .await
                .unwrap_err(),
            client
                .search_repositories("acme", &largo, 1)
                .await
                .unwrap_err(),
            client
                .search_repositories("acme", "a\nb", 1)
                .await
                .unwrap_err(),
            client
                .search_repositories("acme", "web", 0)
                .await
                .unwrap_err(),
            client
                .my_pull_requests("acme", "no-es-uuid")
                .await
                .unwrap_err(),
            client.review_requests("acme", "a/b", ME).await.unwrap_err(),
            client
                .review_requests("acme", "web", "\" OR 1=1")
                .await
                .unwrap_err(),
            client.pull_request("acme", "web", 0).await.unwrap_err(),
            client
                .pull_request_statuses("acme", "..", 1)
                .await
                .unwrap_err(),
        ];

        for err in errors {
            assert_eq!(err.code(), "invalid_input");
        }
    }

    #[tokio::test]
    async fn my_pull_requests_pide_los_abiertos_del_usuario() {
        let server = MockServer::start().await;
        Mock::given(path(
            "/2.0/workspaces/acme/pullrequests/%7B00000000-0000-4000-8000-000000000001%7D",
        ))
        .and(query_param("state", "OPEN"))
        .and(query_param("pagelen", "50"))
        .and(query_param("fields", list_fields().as_str()))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(serde_json::json!({"values": [pr_json(7, "OPEN")]})),
        )
        .expect(1)
        .mount(&server)
        .await;

        let prs = client(&server).my_pull_requests("acme", ME).await.unwrap();

        assert_eq!(prs.len(), 1);
        assert_eq!(prs[0].id, 7);
        assert_eq!(
            prs[0].participants[0].state,
            Some(ParticipantState::ChangesRequested)
        );
    }

    #[tokio::test]
    async fn review_requests_filtra_estado_y_revisor_en_bbql() {
        let server = MockServer::start().await;
        Mock::given(path("/2.0/repositories/acme/web/pullrequests"))
            .and(query_param(
                "q",
                format!("state = \"OPEN\" AND reviewers.uuid = \"{ME}\"").as_str(),
            ))
            .and(query_param("pagelen", "50"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"values": [pr_json(8, "OPEN")]})),
            )
            .expect(1)
            .mount(&server)
            .await;

        let prs = client(&server)
            .review_requests("acme", "web", ME)
            .await
            .unwrap();

        assert_eq!(prs[0].id, 8);
    }

    #[tokio::test]
    async fn pull_request_y_statuses() {
        let server = MockServer::start().await;
        Mock::given(path("/2.0/repositories/acme/web/pullrequests/9"))
            .and(query_param("fields", PR_FIELDS.join(",").as_str()))
            .respond_with(ResponseTemplate::new(200).set_body_json(pr_json(9, "MERGED")))
            .mount(&server)
            .await;
        Mock::given(path("/2.0/repositories/acme/web/pullrequests/9/statuses"))
            .and(query_param("pagelen", "100"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "values": [{"state": "INPROGRESS", "key": "ci", "updated_on": "2026-12-09T12:00:00+00:00"}]
            })))
            .mount(&server)
            .await;
        let client = client(&server);

        let pr = client.pull_request("acme", "web", 9).await.unwrap();
        let statuses = client
            .pull_request_statuses("acme", "web", 9)
            .await
            .unwrap();

        assert_eq!(pr.state, PullRequestState::Merged);
        assert_eq!(statuses.len(), 1);
        assert_eq!(statuses[0].key.as_deref(), Some("ci"));
    }
}
```

**Por qué:** Consultas validadas en la revisión: estado dentro del BBQL en `review_requests`, `pagelen` 50 en PRs y 100 en el resto, `fields` explícitos, búsqueda escapada y acotada, scopes verificados en `verify_token`. Ninguna entrada inválida llega a la red (test `rechaza_entradas_invalidas_sin_llamar_a_la_api` con `expect(0)`).

### Paso 7: Llavero
**Archivo:** `src-tauri/src/credentials.rs`
**Líneas:** nuevo
**Resuelve:** G1, G6, G15

**CONTENIDO COMPLETO (archivo nuevo):**
```rust
//! Token de Bitbucket en el llavero del sistema (Windows Credential Manager / macOS
//! Keychain).
//!
//! El token nunca se escribe en archivos ni en logs y nunca se envía al frontend. En
//! memoria viaja como [`SecretString`]: su `Debug` no lo muestra y se borra al liberarse.

use secrecy::{ExposeSecret, SecretString};

use crate::error::{AppError, AppResult};

/// Servicio del llavero: el identificador de la app (`tauri.conf.json`).
pub const KEYRING_SERVICE: &str = "io.github.ferrna.prwidget";
/// Cuenta dentro del servicio.
pub const KEYRING_USER: &str = "bitbucket-api-token";
/// Largo máximo aceptado. Los tokens de Atlassian rondan los 200 caracteres y el
/// Credential Manager de Windows admite secretos de hasta 2560 bytes.
const MAX_TOKEN_LEN: usize = 1024;

/// Dónde se guarda el token. La implementación real es [`KeyringStore`]; los tests usan
/// una en memoria para no tocar el llavero del sistema (en CI no siempre está disponible).
pub trait CredentialStore: Send + Sync {
    /// Token guardado, o `None` si no hay ninguno.
    fn load(&self) -> AppResult<Option<SecretString>>;
    /// Guarda el token, reemplazando el anterior.
    fn save(&self, token: &SecretString) -> AppResult<()>;
    /// Borra el token. No falla si no había ninguno.
    fn delete(&self) -> AppResult<()>;
}

/// Valida el token tal como lo pega el usuario: sin espacios alrededor, no vacío, solo
/// ASCII visible (si no, no sería una cabecera HTTP válida) y con un largo razonable.
pub fn parse_token(raw: &str) -> AppResult<SecretString> {
    let token = raw.trim();
    if token.is_empty() {
        return Err(AppError::InvalidToken("está vacío"));
    }
    if token.len() > MAX_TOKEN_LEN {
        return Err(AppError::InvalidToken("es demasiado largo"));
    }
    if !token.bytes().all(|byte| byte.is_ascii_graphic()) {
        return Err(AppError::InvalidToken(
            "tiene espacios o caracteres no permitidos",
        ));
    }
    Ok(SecretString::from(token))
}

/// Token en el llavero del sistema operativo.
#[derive(Debug)]
pub struct KeyringStore {
    service: String,
    user: String,
}

impl KeyringStore {
    /// Entrada de la app en el llavero.
    pub fn new() -> Self {
        Self::with_names(KEYRING_SERVICE, KEYRING_USER)
    }

    fn with_names(service: &str, user: &str) -> Self {
        Self {
            service: service.to_owned(),
            user: user.to_owned(),
        }
    }

    fn entry(&self) -> AppResult<keyring::Entry> {
        keyring::Entry::new(&self.service, &self.user).map_err(map_keyring_error)
    }
}

impl Default for KeyringStore {
    fn default() -> Self {
        Self::new()
    }
}

impl CredentialStore for KeyringStore {
    fn load(&self) -> AppResult<Option<SecretString>> {
        match self.entry()?.get_password() {
            Ok(password) => {
                let password = SecretString::from(password);
                // Un valor guardado a mano o por otra versión se valida igual que uno nuevo.
                parse_token(password.expose_secret()).map(Some)
            }
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(map_keyring_error(err)),
        }
    }

    fn save(&self, token: &SecretString) -> AppResult<()> {
        self.entry()?
            .set_password(token.expose_secret())
            .map_err(map_keyring_error)
    }

    fn delete(&self) -> AppResult<()> {
        match self.entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(map_keyring_error(err)),
        }
    }
}

/// Convierte el error del llavero en uno propio **sin el payload original**: las
/// variantes `BadEncoding` y `BadDataFormat` traen los bytes del secreto y su `Debug`
/// los imprimiría.
fn map_keyring_error(err: keyring::Error) -> AppError {
    let detail = match err {
        keyring::Error::NoEntry => "no hay un token guardado".to_owned(),
        keyring::Error::NoStorageAccess(platform) => {
            format!("el llavero está bloqueado o no da acceso ({platform})")
        }
        keyring::Error::PlatformFailure(platform) => format!("falla del sistema ({platform})"),
        keyring::Error::BadEncoding(_) | keyring::Error::BadDataFormat(..) => {
            "el valor guardado está dañado".to_owned()
        }
        keyring::Error::TooLong(..) => "el valor es demasiado largo".to_owned(),
        keyring::Error::NoDefaultStore => "no hay un llavero disponible en este sistema".to_owned(),
        _ => "error desconocido del llavero".to_owned(),
    };
    AppError::Credentials(detail)
}

/// Llavero en memoria para tests.
#[cfg(test)]
#[derive(Debug, Default)]
pub struct MemoryStore(std::sync::Mutex<Option<String>>);

#[cfg(test)]
impl CredentialStore for MemoryStore {
    fn load(&self) -> AppResult<Option<SecretString>> {
        Ok(self.0.lock().unwrap().as_deref().map(SecretString::from))
    }

    fn save(&self, token: &SecretString) -> AppResult<()> {
        *self.0.lock().unwrap() = Some(token.expose_secret().to_owned());
        Ok(())
    }

    fn delete(&self) -> AppResult<()> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_token_recorta_espacios_alrededor() {
        let token = parse_token("  ATCTT3x-abc_123=  \n").unwrap();

        assert_eq!(token.expose_secret(), "ATCTT3x-abc_123=");
    }

    #[test]
    fn parse_token_rechaza_vacio_espacios_internos_y_no_ascii() {
        for raw in ["", "   ", "abc def", "abc\tdef", "tokén", "abc\u{0}"] {
            let err = parse_token(raw).unwrap_err();
            assert_eq!(err.code(), "invalid_token", "entrada: {raw:?}");
        }
    }

    #[test]
    fn parse_token_rechaza_tokens_demasiado_largos() {
        assert!(parse_token(&"a".repeat(MAX_TOKEN_LEN)).is_ok());
        assert!(parse_token(&"a".repeat(MAX_TOKEN_LEN + 1)).is_err());
    }

    #[test]
    fn el_debug_del_token_no_lo_muestra() {
        let token = parse_token("secreto-123").unwrap();

        assert!(!format!("{token:?}").contains("secreto-123"));
    }

    #[test]
    fn los_errores_del_llavero_no_incluyen_el_secreto() {
        let err = map_keyring_error(keyring::Error::BadEncoding(b"secreto-123".to_vec()));

        assert_eq!(err.code(), "credentials");
        assert!(!err.to_string().contains("secreto-123"));
        assert!(!format!("{err:?}").contains("secreto-123"));
        assert!(!format!("{err:?}").contains("115, 101, 99")); // bytes de "sec"
    }

    #[test]
    fn memory_store_guarda_lee_y_borra() {
        let store = MemoryStore::default();
        assert!(store.load().unwrap().is_none());

        store.save(&parse_token("abc").unwrap()).unwrap();
        assert_eq!(store.load().unwrap().unwrap().expose_secret(), "abc");

        store.delete().unwrap();
        store.delete().unwrap();
        assert!(store.load().unwrap().is_none());
    }

    /// Toca el llavero real del sistema: se corre a mano con
    /// `cargo test -- --ignored keyring_real`.
    #[test]
    #[ignore = "usa el llavero real del sistema"]
    fn keyring_real_guarda_lee_y_borra() {
        let store = KeyringStore::with_names("io.github.ferrna.prwidget.test", KEYRING_USER);
        store.delete().unwrap();
        assert!(store.load().unwrap().is_none());

        store
            .save(&parse_token("valor-de-prueba").unwrap())
            .unwrap();
        assert_eq!(
            store.load().unwrap().unwrap().expose_secret(),
            "valor-de-prueba"
        );

        store.delete().unwrap();
        store.delete().unwrap();
        assert!(store.load().unwrap().is_none());
    }
}
```

**Por qué:** `CredentialStore` permite testear sin el llavero real (H4). `map_keyring_error` descarta el payload de `BadEncoding` y `BadDataFormat` (G6). `delete` trata `NoEntry` como éxito (validado: borrar dos veces devuelve `NoEntry`). Lo que se lee del llavero se valida con `parse_token`.

### Paso 8: Configuración
**Archivo:** `src-tauri/src/settings.rs`
**Líneas:** nuevo
**Resuelve:** G7, G8, G22

**CONTENIDO COMPLETO (archivo nuevo):**
```rust
//! Configuración no secreta de la app: `settings.json` en el directorio de
//! configuración de la app.
//!
//! - Se valida al cargar y antes de guardar.
//! - Se escribe de forma atómica (archivo temporal + `rename`).
//! - Si el archivo está dañado o es de una versión desconocida, se respalda en
//!   `settings.json.bak` y se arranca con los valores por defecto.

use std::collections::HashSet;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::bitbucket::{validate_slug, validate_uuid};
use crate::error::{AppError, AppResult};
use crate::window::LayerMode;

/// Nombre del archivo dentro del directorio de configuración.
pub const SETTINGS_FILE: &str = "settings.json";
/// Versión actual del esquema.
pub const SETTINGS_VERSION: u32 = 1;
/// Intervalos de sincronización permitidos, en minutos.
pub const POLL_INTERVALS_MINUTES: [u32; 4] = [1, 2, 5, 10];
/// Intervalo por defecto, en minutos.
pub const DEFAULT_POLL_INTERVAL_MINUTES: u32 = 2;
/// Máximo de repositorios seguidos (cuida la cuota de la API).
pub const MAX_WATCHED_REPOS: usize = 50;
/// Largo máximo de los textos que vienen de la API (nombres).
const MAX_TEXT_LEN: usize = 300;

/// Cuenta de Bitbucket del token guardado (no es secreta).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    /// UUID con llaves.
    pub uuid: String,
    /// Nombre visible.
    pub display_name: String,
}

/// Repositorio en el que se buscan PRs donde el usuario es revisor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchedRepo {
    /// Slug del workspace.
    pub workspace: String,
    /// Slug del repositorio.
    pub slug: String,
    /// UUID del repositorio (clave estable ante renombres).
    pub uuid: String,
    /// `"{workspace}/{slug}"`, para mostrar.
    pub full_name: String,
}

/// Configuración de la app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Versión del esquema.
    pub version: u32,
    /// Capa de la ventana del widget.
    pub layer: LayerMode,
    /// Minutos entre sincronizaciones (uno de [`POLL_INTERVALS_MINUTES`]).
    pub poll_interval_minutes: u32,
    /// Iniciar con el sistema (desactivado por defecto).
    pub autostart: bool,
    /// Vencimiento del token que indicó el usuario (la API no lo informa).
    pub token_expires_on: Option<NaiveDate>,
    /// Cuenta del token guardado.
    pub account: Option<Account>,
    /// Repositorios seguidos como revisor.
    pub watched_repos: Vec<WatchedRepo>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            layer: LayerMode::default(),
            poll_interval_minutes: DEFAULT_POLL_INTERVAL_MINUTES,
            autostart: false,
            token_expires_on: None,
            account: None,
            watched_repos: Vec::new(),
        }
    }
}

impl Settings {
    /// Verifica que todos los valores estén dentro de lo permitido.
    pub fn validate(&self) -> AppResult<()> {
        let invalid = |message: String| Err(AppError::InvalidSettings(message));

        if self.version != SETTINGS_VERSION {
            return invalid(format!("versión {} no soportada", self.version));
        }
        if !POLL_INTERVALS_MINUTES.contains(&self.poll_interval_minutes) {
            return invalid(format!(
                "intervalo de {} minutos no permitido",
                self.poll_interval_minutes
            ));
        }
        if let Some(account) = &self.account {
            validate_uuid(&account.uuid)?;
            validate_text("nombre de la cuenta", &account.display_name)?;
        }
        if self.watched_repos.len() > MAX_WATCHED_REPOS {
            return invalid(format!(
                "se pueden seguir hasta {MAX_WATCHED_REPOS} repositorios"
            ));
        }
        let mut seen = HashSet::new();
        for repo in &self.watched_repos {
            validate_slug("workspace", &repo.workspace)?;
            validate_slug("repositorio", &repo.slug)?;
            validate_uuid(&repo.uuid)?;
            validate_text("nombre del repositorio", &repo.full_name)?;
            if !seen.insert(repo.uuid.as_str()) {
                return invalid(format!("el repositorio {} está repetido", repo.full_name));
            }
        }
        Ok(())
    }
}

fn validate_text(kind: &str, value: &str) -> AppResult<()> {
    if value.chars().count() > MAX_TEXT_LEN || value.chars().any(char::is_control) {
        return Err(AppError::InvalidSettings(format!("{kind} inválido")));
    }
    Ok(())
}

/// Lee la configuración. Nunca falla: si no existe, devuelve los valores por defecto; si
/// está dañada o es de otra versión, la respalda en `settings.json.bak` y devuelve los
/// valores por defecto.
pub fn load_or_default(path: &Path) -> Settings {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == ErrorKind::NotFound => return Settings::default(),
        Err(err) => {
            eprintln!(
                "[pr-widget] no se pudo leer la configuración, se usan los valores por defecto: {err}"
            );
            return Settings::default();
        }
    };
    let parsed = serde_json::from_slice::<Settings>(&bytes)
        .map_err(|err| err.to_string())
        .and_then(|settings| {
            settings
                .validate()
                .map(|()| settings)
                .map_err(|err| err.to_string())
        });
    match parsed {
        Ok(settings) => settings,
        Err(reason) => {
            let backup = backup_path(path);
            eprintln!(
                "[pr-widget] configuración inválida ({reason}); se respalda en {} y se usan los valores por defecto",
                backup.display()
            );
            if let Err(err) = fs::rename(path, &backup) {
                eprintln!("[pr-widget] no se pudo respaldar la configuración: {err}");
            }
            Settings::default()
        }
    }
}

/// Guarda la configuración de forma atómica: se escribe un archivo temporal en el mismo
/// directorio, se sincroniza con el disco y se renombra sobre el definitivo.
pub fn save(path: &Path, settings: &Settings) -> AppResult<()> {
    settings.validate()?;
    let io_error = |err: std::io::Error| AppError::SettingsIo(err.to_string());

    let dir = path
        .parent()
        .ok_or_else(|| AppError::SettingsIo("la ruta no tiene directorio".to_owned()))?;
    fs::create_dir_all(dir).map_err(io_error)?;
    let json =
        serde_json::to_vec_pretty(settings).map_err(|err| AppError::SettingsIo(err.to_string()))?;

    let temp = path.with_extension("json.tmp");
    let written = fs::File::create(&temp).and_then(|mut file| {
        file.write_all(&json)?;
        file.sync_all()
    });
    if let Err(err) = written.and_then(|()| fs::rename(&temp, path)) {
        let _ = fs::remove_file(&temp);
        return Err(io_error(err));
    }
    Ok(())
}

fn backup_path(path: &Path) -> PathBuf {
    path.with_extension("json.bak")
}

/// Configuración compartida entre comandos y eventos de ventana.
#[derive(Debug)]
pub struct SettingsState {
    path: PathBuf,
    current: Mutex<Settings>,
}

impl SettingsState {
    /// Carga la configuración de `path` (ver [`load_or_default`]).
    pub fn load(path: PathBuf) -> Self {
        let current = load_or_default(&path);
        Self {
            path,
            current: Mutex::new(current),
        }
    }

    /// Capa guardada de la ventana del widget.
    pub fn layer(&self) -> LayerMode {
        self.lock().layer
    }

    /// Aplica `change` sobre una copia, la valida y la guarda en disco; recién entonces
    /// reemplaza la configuración en memoria. Si algo falla, no cambia nada.
    pub fn update(&self, change: impl FnOnce(&mut Settings)) -> AppResult<Settings> {
        let mut current = self.lock();
        let mut next = current.clone();
        change(&mut next);
        save(&self.path, &next)?;
        *current = next.clone();
        Ok(next)
    }

    fn lock(&self) -> MutexGuard<'_, Settings> {
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(slug: &str, uuid_suffix: u32) -> WatchedRepo {
        WatchedRepo {
            workspace: "acme".into(),
            slug: slug.into(),
            uuid: format!("{{00000000-0000-4000-8000-{uuid_suffix:012}}}"),
            full_name: format!("acme/{slug}"),
        }
    }

    fn settings_path() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config").join(SETTINGS_FILE);
        (dir, path)
    }

    #[test]
    fn valores_por_defecto() {
        let settings = Settings::default();

        assert_eq!(settings.layer, LayerMode::Bottom);
        assert_eq!(settings.poll_interval_minutes, 2);
        assert!(!settings.autostart);
        assert!(settings.validate().is_ok());
    }

    #[test]
    fn sin_archivo_usa_los_valores_por_defecto_y_no_escribe() {
        let (_dir, path) = settings_path();

        let state = SettingsState::load(path.clone());

        assert_eq!(state.layer(), LayerMode::Bottom);
        assert!(!path.exists());
    }

    #[test]
    fn guarda_y_vuelve_a_cargar() {
        let (_dir, path) = settings_path();
        let settings = Settings {
            layer: LayerMode::Top,
            poll_interval_minutes: 5,
            token_expires_on: NaiveDate::from_ymd_opt(2027, 6, 30),
            account: Some(Account {
                uuid: "{00000000-0000-4000-8000-000000000001}".into(),
                display_name: "Ana Pérez".into(),
            }),
            watched_repos: vec![repo("web", 10), repo("api", 11)],
            ..Settings::default()
        };

        save(&path, &settings).unwrap();

        assert_eq!(load_or_default(&path), settings);
        assert!(!path.with_extension("json.tmp").exists());
        let json: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(json["pollIntervalMinutes"], 5);
        assert_eq!(json["tokenExpiresOn"], "2027-06-30");
        assert_eq!(json["watchedRepos"][0]["fullName"], "acme/web");
    }

    #[test]
    fn completa_campos_faltantes_e_ignora_los_desconocidos() {
        let (_dir, path) = settings_path();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, r#"{"version": 1, "layer": "top", "futuro": true}"#).unwrap();

        let settings = load_or_default(&path);

        assert_eq!(settings.layer, LayerMode::Top);
        assert_eq!(
            settings.poll_interval_minutes,
            DEFAULT_POLL_INTERVAL_MINUTES
        );
    }

    #[test]
    fn archivo_danado_o_de_otra_version_se_respalda() {
        for content in [
            "{no es json",
            r#"{"version": 2}"#,
            r#"{"version": 1, "pollIntervalMinutes": 3}"#,
        ] {
            let (_dir, path) = settings_path();
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, content).unwrap();

            let settings = load_or_default(&path);

            assert_eq!(settings, Settings::default(), "{content}");
            assert!(!path.exists());
            assert_eq!(
                fs::read_to_string(path.with_extension("json.bak")).unwrap(),
                content
            );
        }
    }

    #[test]
    fn validate_rechaza_valores_fuera_de_rango() {
        let cases = [
            Settings {
                poll_interval_minutes: 3,
                ..Settings::default()
            },
            Settings {
                watched_repos: (0..=MAX_WATCHED_REPOS as u32)
                    .map(|i| repo(&format!("r{i}"), i))
                    .collect(),
                ..Settings::default()
            },
            Settings {
                watched_repos: vec![repo("web", 10), repo("web-2", 10)],
                ..Settings::default()
            },
            Settings {
                watched_repos: vec![repo("../web", 10)],
                ..Settings::default()
            },
            Settings {
                account: Some(Account {
                    uuid: "no-es-uuid".into(),
                    display_name: "Ana".into(),
                }),
                ..Settings::default()
            },
            Settings {
                account: Some(Account {
                    uuid: "{00000000-0000-4000-8000-000000000001}".into(),
                    display_name: "Ana\u{0}".into(),
                }),
                ..Settings::default()
            },
        ];
        for settings in cases {
            assert!(settings.validate().is_err(), "{settings:?}");
        }
    }

    #[test]
    fn update_guarda_y_actualiza_la_memoria() {
        let (_dir, path) = settings_path();
        let state = SettingsState::load(path.clone());

        state.update(|s| s.layer = LayerMode::Top).unwrap();

        assert_eq!(state.layer(), LayerMode::Top);
        assert_eq!(load_or_default(&path).layer, LayerMode::Top);
    }

    #[test]
    fn update_invalido_no_cambia_nada() {
        let (_dir, path) = settings_path();
        let state = SettingsState::load(path.clone());

        let err = state
            .update(|s| {
                s.layer = LayerMode::Top;
                s.poll_interval_minutes = 7;
            })
            .unwrap_err();

        assert_eq!(err.code(), "invalid_settings");
        assert_eq!(state.layer(), LayerMode::Bottom);
        assert!(!path.exists());
    }

    #[test]
    fn update_que_no_puede_escribir_no_cambia_la_memoria() {
        let dir = tempfile::tempdir().unwrap();
        // El "directorio" de configuración es un archivo: no se puede crear.
        let blocker = dir.path().join("bloqueo");
        fs::write(&blocker, "").unwrap();
        let state = SettingsState::load(blocker.join(SETTINGS_FILE));

        let err = state.update(|s| s.layer = LayerMode::Top).unwrap_err();

        assert_eq!(err.code(), "settings_io");
        assert_eq!(state.layer(), LayerMode::Bottom);
    }
}
```

**Por qué:** H5, H6, H14, H15 y H16. `update` clona, aplica, valida, guarda y recién entonces reemplaza en memoria; no hay `await` con el lock tomado. Una configuración ilegible se respalda en `.bak` sin abortar el arranque. Nota: un uuid o slug inválido en la configuración devuelve `invalid_input` (lo produce el validador compartido de `bitbucket`); el resto, `invalid_settings`.

### Paso 9: Quitar LayerState de window.rs (1/3: imports)
**Archivo:** `src-tauri/src/window.rs`
**Líneas:** 4-5
**Resuelve:** G7

**ANTES:**
```rust
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
```

**DESPUÉS:**
```rust
use serde::{Deserialize, Serialize};
```

**Por qué:** `Mutex` y `PoisonError` solo los usaba `LayerState`.

### Paso 10: Quitar LayerState de window.rs (2/3: tipo)
**Archivo:** `src-tauri/src/window.rs`
**Líneas:** 17-46
**Resuelve:** G7

**ANTES:**
```rust
/// Capa de la ventana. Debe coincidir con `LayerMode` en `src/ipc/types.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LayerMode {
    /// Detrás de todas las ventanas (capa de escritorio).
    #[default]
    Bottom,
    /// Siempre encima de las demás ventanas.
    Top,
}

/// Capa actual, compartida entre comandos y eventos de ventana.
///
/// En el Hito 1 vive solo en memoria (arranca en `Bottom`); se persiste en la
/// configuración a partir del Hito 2.
#[derive(Debug, Default)]
pub struct LayerState(Mutex<LayerMode>);

impl LayerState {
    /// Capa actual.
    pub fn get(&self) -> LayerMode {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Guarda la capa actual.
    pub fn set(&self, mode: LayerMode) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = mode;
    }
}
```

**DESPUÉS:**
```rust
/// Capa de la ventana. Se guarda en la configuración (`settings.rs`). Debe coincidir con
/// `LayerMode` en `src/ipc/types.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LayerMode {
    /// Detrás de todas las ventanas (capa de escritorio).
    #[default]
    Bottom,
    /// Siempre encima de las demás ventanas.
    Top,
}
```

**Por qué:** La configuración pasa a ser la fuente única de la capa (H6); se cumple lo que prometía el comentario del Hito 1.

### Paso 11: Quitar LayerState de window.rs (3/3: test)
**Archivo:** `src-tauri/src/window.rs`
**Líneas:** 184-193
**Resuelve:** G7

**ANTES:**
```rust


    #[test]
    fn layer_state_arranca_en_bottom_y_guarda_cambios() {
        let state = LayerState::default();
        assert_eq!(state.get(), LayerMode::Bottom);

        state.set(LayerMode::Top);

        assert_eq!(state.get(), LayerMode::Top);
    }
```

**DESPUÉS:**
```rust
(se borra el bloque: el módulo de tests termina en `layer_mode_se_serializa_en_minusculas`)
```

**Por qué:** Lo equivalente lo cubren `settings::tests::update_guarda_y_actualiza_la_memoria` y `sin_archivo_usa_los_valores_por_defecto_y_no_escribe`.

### Paso 12: Comandos de capa sobre la configuración
**Archivo:** `src-tauri/src/commands.rs`
**Líneas:** 1-27 (archivo completo)
**Resuelve:** G7, G23

**ANTES:**
```rust
//! Comandos IPC. Cada uno necesita su permiso `allow-<comando>` en la capability de
//! la ventana que lo usa (ver `build.rs` y `capabilities/`).

use tauri::{AppHandle, State};

use crate::error::AppResult;
use crate::window::{self, LayerMode, LayerState};

/// Devuelve la capa actual de la ventana del widget.
#[tauri::command]
pub fn get_layer_mode(state: State<'_, LayerState>) -> LayerMode {
    state.get()
}

/// Cambia la capa de la ventana del widget. El estado solo se actualiza si la
/// ventana aceptó el cambio.
#[tauri::command]
pub fn set_layer_mode(
    app: AppHandle,
    state: State<'_, LayerState>,
    mode: LayerMode,
) -> AppResult<()> {
    let widget = window::widget_window(&app)?;
    window::apply_layer(&widget, mode)?;
    state.set(mode);
    Ok(())
}
```

**DESPUÉS:**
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

**Por qué:** Primero se guarda y después se aplica (G23). La firma IPC no cambia (`mode` y `LayerMode` en minúsculas), así que `src/ipc/commands.ts` y sus tests quedan igual.

### Paso 13: Arranque: módulos, configuración y eventos
**Archivo:** `src-tauri/src/lib.rs`
**Líneas:** 1-60 (archivo completo)
**Resuelve:** G7, G14, G21

**ANTES:**
```rust
//! PR Widget: widget de escritorio para seguir pull requests de Bitbucket Cloud.

mod commands;
mod error;
mod window;

use tauri::{Manager, WindowEvent};

use crate::window::{LayerState, WIDGET_LABEL};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(LayerState::default())
        .setup(|app| {
            let widget = window::widget_window(app.handle())?;
            // Si no se puede ubicar, se muestra igual donde la deje el sistema en vez de
            // cerrar la app sin ventana.
            if let Err(err) = window::position_top_right(&widget) {
                eprintln!("[pr-widget] no se pudo ubicar la ventana: {err}");
            }
            widget.show()?;
            // Se aplica después de mostrarla: en Windows, una ventana recién mostrada
            // puede quedar arriba aunque tenga `alwaysOnBottom` (tauri#9597).
            window::apply_layer(&widget, app.state::<LayerState>().get())?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != WIDGET_LABEL {
                return;
            }
            let result = match event {
                // El widget no se cierra (Alt+F4, "Cerrar ventana" en la barra de tareas):
                // tiene que quedar a la vista. Solo se sale desde el tray (Hito 5).
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    Ok(())
                }
                // Al perder el foco se reafirma la capa (tauri#9597).
                WindowEvent::Focused(false) => {
                    window::apply_layer(window, window.state::<LayerState>().get())
                }
                // Cambio de resolución, de escala o de monitor: se recalcula la esquina con
                // el tamaño nuevo que trae el evento (`outer_size()` puede estar desactualizado).
                WindowEvent::ScaleFactorChanged { new_inner_size, .. } => {
                    window::position_top_right_with_size(window, *new_inner_size)
                }
                _ => Ok(()),
            };
            if let Err(err) = result {
                eprintln!("[pr-widget] ventana: {err}");
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_layer_mode,
            commands::set_layer_mode
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar PR Widget");
}
```

**DESPUÉS:**
```rust
//! PR Widget: widget de escritorio para seguir pull requests de Bitbucket Cloud.

mod commands;
mod error;
mod settings;
mod window;

// El cliente de Bitbucket y el llavero se conectan a comandos y al poller en el Hito 4;
// hasta entonces solo los usan sus tests. Quitar estos `allow` en ese hito.
#[allow(dead_code)]
mod bitbucket;
#[allow(dead_code)]
mod credentials;

use tauri::{Manager, Runtime, WindowEvent};

use crate::settings::{SETTINGS_FILE, SettingsState};
use crate::window::{LayerMode, WIDGET_LABEL};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let settings_path = app.path().app_config_dir()?.join(SETTINGS_FILE);
            let settings = SettingsState::load(settings_path);
            let layer = settings.layer();
            app.manage(settings);

            let widget = window::widget_window(app.handle())?;
            // Si no se puede ubicar, se muestra igual donde la deje el sistema en vez de
            // cerrar la app sin ventana.
            if let Err(err) = window::position_top_right(&widget) {
                eprintln!("[pr-widget] no se pudo ubicar la ventana: {err}");
            }
            widget.show()?;
            // Se aplica después de mostrarla: en Windows, una ventana recién mostrada
            // puede quedar arriba aunque tenga `alwaysOnBottom` (tauri#9597).
            window::apply_layer(&widget, layer)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != WIDGET_LABEL {
                return;
            }
            let result = match event {
                // El widget no se cierra (Alt+F4, "Cerrar ventana" en la barra de tareas):
                // tiene que quedar a la vista. Solo se sale desde el tray (Hito 5).
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    Ok(())
                }
                // Al perder el foco se reafirma la capa (tauri#9597).
                WindowEvent::Focused(false) => window::apply_layer(window, saved_layer(window)),
                // Cambio de resolución, de escala o de monitor: se recalcula la esquina con
                // el tamaño nuevo que trae el evento (`outer_size()` puede estar desactualizado).
                WindowEvent::ScaleFactorChanged { new_inner_size, .. } => {
                    window::position_top_right_with_size(window, *new_inner_size)
                }
                _ => Ok(()),
            };
            if let Err(err) = result {
                eprintln!("[pr-widget] ventana: {err}");
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_layer_mode,
            commands::set_layer_mode
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar PR Widget");
}

/// Capa guardada en la configuración. Los eventos de ventana pueden llegar antes de que
/// `setup` registre la configuración: en ese caso, la capa por defecto.
fn saved_layer<R: Runtime>(manager: &impl Manager<R>) -> LayerMode {
    manager
        .try_state::<SettingsState>()
        .map(|settings| settings.layer())
        .unwrap_or_default()
}
```

**Por qué:** La configuración se carga en `setup` (necesita `app_config_dir`) y se registra con `manage`. Los eventos de ventana usan `try_state` (G21). `bitbucket` y `credentials` llevan `#[allow(dead_code)]` hasta el Hito 4 (G14, H17).

### Paso 14: Arquitectura: validaciones nuevas
**Archivo:** `docs/arquitectura.md`
**Líneas:** 72
**Resuelve:** G19

**ANTES:**
```markdown
| Token de Atlassian sin scopes de Bitbucket                         | 401 con `error.message` explicativo                                                                         | La app muestra `error.message`.                                                                                                                    |
```

**DESPUÉS:**
```markdown
| Token de Atlassian sin scopes de Bitbucket                         | 401 con `error.message` explicativo                                                                         | La app muestra `error.message`.                                                                                                                    |
| `pagelen=100` en listados de PRs (Hito 2) | ❌ **400 "Invalid pagelen"**; 50 funciona | PRs con `pagelen=50`; repos y statuses con 100. |
| BBQL con `\"` dentro de un literal (Hito 2) | ✅ 200 | El texto de búsqueda se escapa (`\` y `"`). |
| `GET /user/workspaces` con `fields` de nombre (Hito 2) | Sin `name` | El selector muestra el slug del workspace. |
| Sin cabecera `Authorization` (Hito 2) | 401 con cuerpo vacío | Mensaje por defecto cuando no hay `error.message`. |
| `fields` explícitos sin `+` en listados de PRs (Hito 2) | ✅ Devuelve `participants` | Lista de campos mínima. |
| `destination.repository.full_name` (Hito 2) | Siempre `"{workspace}/{slug}"` | De ahí salen workspace y slug para el detalle y los builds. |
```

**Por qué:** Deja registradas las validaciones de esta revisión. Prettier realinea la tabla en la verificación.

### Paso 15: Arquitectura: estructura de bitbucket/
**Archivo:** `docs/arquitectura.md`
**Líneas:** 164-168
**Resuelve:** G19

**ANTES:**
```text
│     ├─ bitbucket/
│     │  ├─ mod.rs
│     │  ├─ client.rs         # reqwest, auth, paginación segura, mapeo de errores
│     │  ├─ endpoints.rs      # user, workspaces, repos, PRs, detalle, statuses
│     │  └─ models.rs         # structs serde (subset de la API)
```

**DESPUÉS:**
```text
│     ├─ bitbucket/
│     │  ├─ mod.rs            # validación de slugs y uuids antes de armar URLs
│     │  ├─ client.rs         # reqwest + rustls, Bearer, paginación segura, ETag, límites, errores
│     │  ├─ endpoints.rs      # user + scopes, workspaces, repos, PRs, detalle, statuses
│     │  └─ models.rs         # structs serde (subset de la API, enums con `Unknown`)
```

**Por qué:** Describe lo que hace cada archivo.

### Paso 16: Arquitectura: fila de configuración
**Archivo:** `docs/arquitectura.md`
**Líneas:** 301
**Resuelve:** G19

**ANTES:**
```markdown
| Configuración (repos, intervalo, capa, autostart, fecha de vencimiento del token) | `settings.json` en el directorio de config de la app           | JSON con `version`                                   |
```

**DESPUÉS:**
```markdown
| Configuración (repos, intervalo, capa, autostart, fecha de vencimiento del token, cuenta) | `settings.json` en el directorio de config de la app | JSON con `version`, escritura atómica (tmp + rename); si está dañado → `settings.json.bak` y valores por defecto |
```

**Por qué:** Agrega la cuenta, la escritura atómica y el respaldo `.bak`.

### Paso 17: Arquitectura: persistencia sin plugin
**Archivo:** `docs/arquitectura.md`
**Líneas:** 304
**Resuelve:** G19

**ANTES:**
```markdown
Se usa `tauri-plugin-store` **solo desde Rust** (o serde_json directo); el frontend **no recibe permisos de store**: todo cambio pasa por comandos que validan.
```

**DESPUÉS:**
```markdown
Se usa `serde_json` directo desde Rust (sin `tauri-plugin-store`); el frontend **no tiene acceso a archivos**: todo cambio pasa por comandos que validan. El token se guarda en el llavero con servicio `io.github.ferrna.prwidget` y cuenta `bitbucket-api-token`.
```

**Por qué:** H5: sin `tauri-plugin-store`. Documenta el servicio y la cuenta del llavero.

### Paso 18: Arquitectura: tests del llavero
**Archivo:** `docs/arquitectura.md`
**Líneas:** 334
**Resuelve:** G15, G19

**ANTES:**
```markdown
- Rust: `cargo fmt`, `cargo clippy -D warnings`, `cargo test`. Tests unitarios de `tracker::reconcile` (todas las filas de la tabla de reglas), `bitbucket::client` contra servidor HTTP simulado (`wiremock`): paginación, validación de host en `next`, mapeo 401/403/404/429, y `settings` (validación).
```

**DESPUÉS:**
```markdown
- Rust: `cargo fmt`, `cargo clippy -D warnings`, `cargo test`. Tests unitarios de `tracker::reconcile` (todas las filas de la tabla de reglas), `bitbucket::client` contra servidor HTTP simulado (`wiremock`): paginación, validación de host en `next`, mapeo 401/403/404/429, y `settings` (validación). El test contra el llavero real está marcado `#[ignore]` (en CI no hay llavero utilizable) y se corre a mano: `cargo test -- --ignored keyring_real`.
```

**Por qué:** Explica por qué hay un test ignorado y cómo correrlo.

### Paso 19: Prueba manual de persistencia de la capa
**Archivo:** `docs/pruebas-manuales.md`
**Líneas:** 25
**Resuelve:** G7

**ANTES:**
```markdown
| W12 | Con el widget enfocado, Alt+F4; y clic derecho en la barra de tareas → "Cerrar ventana" | El widget no se cierra.                                                                                                                     |
```

**DESPUÉS:**
```markdown
| W12 | Con el widget enfocado, Alt+F4; y clic derecho en la barra de tareas → "Cerrar ventana" | El widget no se cierra.                                                                                                                     |
| W13 | Cambiar a **Siempre encima**, cerrar la app (Administrador de tareas o Ctrl+C en `pnpm tauri dev`) y volver a abrirla | Arranca en **Siempre encima** (la capa se guarda en `%APPDATA%\io.github.ferrna.prwidget\settings.json`). |
```

**Por qué:** La persistencia de la capa solo se puede verificar con la app real.

### Paso 20: README: estado
**Archivo:** `README.md`
**Líneas:** 5
**Resuelve:** G19

**ANTES:**
```markdown
> **Estado:** en desarrollo, Hito 1 de 9 (estructura del proyecto). Todavía no muestra PRs. macOS está en **beta** hasta validarlo en hardware real (ver `docs/pruebas-manuales.md`).
```

**DESPUÉS:**
```markdown
> **Estado:** en desarrollo, Hito 2 de 9 (núcleo en Rust: token en el llavero, configuración y cliente de Bitbucket). Todavía no muestra PRs. macOS está en **beta** hasta validarlo en hardware real (ver `docs/pruebas-manuales.md`).
```

**Por qué:** Refleja el hito actual.

### Paso 21: Verificación

Desde `src-tauri/` (PowerShell, con `~/.cargo/bin` en el PATH):

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo test -- --ignored keyring_real
```

Desde la raíz:

```powershell
pnpm format; pnpm format:check
pnpm tauri dev
```

- Con `pnpm tauri dev`: cambiar a **Siempre encima**, verificar que se creó `%APPDATA%\io.github.ferrna.prwidget\settings.json` con `"layer": "top"`, cerrar y volver a abrir: la app arranca encima (W13; también se le pide al usuario).
- Barrido de datos privados: `git grep -n -i -I -E -f <scratchpad>\private-patterns.txt`.
- Quitar el worktree de validación: `git worktree remove --force <scratchpad>\h2wt`.
- Commit: `feat: núcleo Rust: llavero, configuración y cliente de Bitbucket`.

**Resuelve:** verificación de todos los gaps.

## Orden de ejecución

1. Paso 1 (Cargo.toml): sin dependencias; los demás lo necesitan para compilar.
2. Paso 2 (error.rs): lo usan todos los módulos nuevos.
3. Pasos 3 → 4 → 5 → 6 (bitbucket): `client` usa `models` y `endpoints` usa `client`; `mod.rs` declara los tres.
4. Paso 7 (credentials.rs): depende de `error`.
5. Paso 8 (settings.rs): depende de `bitbucket` (validadores) y de `window::LayerMode`.
6. Pasos 9 → 11 (window.rs): quitar `LayerState`. Rompe la compilación de `commands.rs` y `lib.rs` hasta los pasos 12 y 13.
7. Paso 12 (commands.rs) y Paso 13 (lib.rs): el crate vuelve a compilar.
8. Pasos 14 → 20 (documentación): independientes del código.
9. Paso 21 (verificación).

## Cobertura de gaps

| Gap # | Descripción | Paso(s) que lo resuelven | Estado |
|---|---|---|---|
| G1 | Manejo del token en el llavero + formato | 7 | Cubierto |
| G2 | Cliente HTTP (Bearer, timeouts, sin redirects, HTTPS, UA, ETag, errores) | 1, 5 | Cubierto |
| G3 | Paginación segura (origen, prefijo, tope, circular) | 5 | Cubierto |
| G4 | Endpoints y modelos | 4, 6 | Cubierto |
| G5 | Códigos de error estables | 2 | Cubierto |
| G6 | Secreto fuera de logs (keyring sin payload, SecretString, cabecera sensible, Debug del cliente) | 5, 7 | Cubierto |
| G7 | Persistir la capa | 8, 9, 10, 11, 12, 13, 19 | Cubierto |
| G8 | Configuración versionada, validada y atómica | 8 | Cubierto |
| G9 | Validación de path y BBQL | 3, 6 | Cubierto |
| G10 | Límites de `pagelen` | 6 | Cubierto |
| G11 | Verificación de scopes | 6 | Cubierto |
| G12 | Tope del cuerpo | 5 | Cubierto |
| G13 | Caché ETag acotado | 5 | Cubierto |
| G14 | `dead_code` hasta el Hito 4 | 3 (`pub mod`), 13 | Cubierto |
| G15 | Tests sin llavero real en CI | 7, 18 | Cubierto |
| G16 | Valores desconocidos de enums | 4 | Cubierto |
| G17 | Fechas tipadas | 1, 4 | Cubierto |
| G18 | Proxy corporativo / certificados del SO | 1 | Cubierto |
| G19 | Documentación | 14, 15, 16, 17, 18, 20 | Cubierto |
| G20 | `Retry-After` en segundos | 5 | Cubierto |
| G21 | `try_state` en eventos de ventana | 13 | Cubierto |
| G22 | Configuración dañada o de otra versión | 8 | Cubierto |
| G23 | Orden guardar → aplicar | 12 | Cubierto |
| G24 | Errores de red sin URL y legibles | 2, 5 | Cubierto |

**24/24 gaps cubiertos.**

## Checklist de verificación post-implementación

- [ ] `cargo fmt --check` sin diferencias
- [ ] `cargo clippy --all-targets -- -D warnings` sin warnings
- [ ] `cargo test`: 60 ok, 1 ignorado
- [ ] `cargo test -- --ignored keyring_real` ok en Windows
- [ ] `pnpm format:check` ok (documentación)
- [ ] Frontend sin cambios: no hace falta correr Vitest
- [ ] Cada archivo modificado se leyó completo antes de editarlo
- [ ] Sin imports sin usar ni `TODO` sin documentar (los `allow(dead_code)` llevan comentario y hito)
- [ ] `pnpm tauri dev`: la capa se guarda en `settings.json` y se restaura al reiniciar
- [ ] Ningún test ni fixture usa datos reales de la empresa (barrido con la lista local)
- [ ] El token no aparece en ningún `Debug` ni `Display` (tests `el_debug_del_token_no_lo_muestra`, `los_errores_del_llavero_no_incluyen_el_secreto`, `el_debug_del_cliente_no_muestra_el_token`, `timeout_y_falta_de_conexion`)
