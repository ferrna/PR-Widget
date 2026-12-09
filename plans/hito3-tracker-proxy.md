# Proxy de implementación: Hito 3, tracker (modelo, reconcile, view, store)

> Basado en: [plans/hito3-tracker-revision.md](./hito3-tracker-revision.md)
> Gaps a resolver: G1–G18 (todos).

El código de este documento se escribió y verificó en un worktree descartable (`cargo fmt --check`, `cargo clippy --all-targets -D warnings`, `cargo test`: 114 ok + 1 ignorado). Los bloques ANTES se generaron con `git show HEAD:<archivo>` y se comprobó por script que aplicar cada reemplazo reproduce exactamente el archivo final.

## Tabla de referencia rápida

| Paso | Archivo | Acción | Líneas | Descripción |
|---|---|---|---|---|
| 1 | `src-tauri/src/error.rs` | Modificar | variantes y `code()` | Código de error `state_io` |
| 2 | `src-tauri/src/fs_util.rs` | Crear | 1-159 (nuevo) | Módulo compartido de persistencia JSON (nuevo) |
| 3 | `src-tauri/src/settings.rs` | Modificar | imports, `load_or_default`, `save`, `backup_path`, imports de tests | `settings.rs` usa `fs_util` (sin cambio de comportamiento) |
| 4 | `src-tauri/src/bitbucket/mod.rs` | Modificar | antes de `validate_uuid` | `split_full_name` reutilizable |
| 5 | `src-tauri/src/bitbucket/models.rs` | Modificar | `impl RepositoryRef` | `RepositoryRef::workspace_and_slug` delega en `split_full_name` |
| 6 | `src-tauri/src/tracker/mod.rs` | Crear | 1-12 (nuevo) | `tracker/mod.rs` (nuevo) |
| 7 | `src-tauri/src/tracker/model.rs` | Crear | 1-479 (nuevo) | `tracker/model.rs` (nuevo) |
| 8 | `src-tauri/src/tracker/reconcile.rs` | Crear | 1-1207 (nuevo) | `tracker/reconcile.rs` (nuevo) |
| 9 | `src-tauri/src/tracker/view.rs` | Crear | 1-258 (nuevo) | `tracker/view.rs` (nuevo) |
| 10 | `src-tauri/src/tracker/store.rs` | Crear | 1-185 (nuevo) | `tracker/store.rs` (nuevo) |
| 11 | `src-tauri/src/lib.rs` | Modificar | 3-16 | Declarar `fs_util` y `tracker` |
| 12 | `docs/arquitectura.md` | Modificar | flujo del poller (paso 5), tabla de reglas, persistencia | Documentar reglas y API del tracker |

## Pasos de implementación

### Paso 1: Código de error `state_io`

**Archivo:** `src-tauri/src/error.rs`
**Líneas:** variantes y `code()`
**Resuelve:** G7

**Cambio 1** (líneas 27-30 del archivo actual)

**ANTES:**

```rust
    #[error("no se pudo guardar la configuración: {0}")]
    SettingsIo(String),
    /// La configuración no pasa la validación.
    #[error("configuración inválida: {0}")]
```

**DESPUÉS:**

```rust
    #[error("no se pudo guardar la configuración: {0}")]
    SettingsIo(String),
    /// No se pudo guardar `tracker.json` (estado de las tarjetas).
    #[error("no se pudo guardar el estado de las tarjetas: {0}")]
    StateIo(String),
    /// La configuración no pasa la validación.
    #[error("configuración inválida: {0}")]
```

**Cambio 2** (líneas 81-84 del archivo actual)

**ANTES:**

```rust
            Self::Credentials(_) => "credentials",
            Self::SettingsIo(_) => "settings_io",
            Self::InvalidSettings(_) => "invalid_settings",
            Self::InvalidInput(_) => "invalid_input",
```

**DESPUÉS:**

```rust
            Self::Credentials(_) => "credentials",
            Self::SettingsIo(_) => "settings_io",
            Self::StateIo(_) => "state_io",
            Self::InvalidSettings(_) => "invalid_settings",
            Self::InvalidInput(_) => "invalid_input",
```


**Por qué:** El tracker necesita su propio código para que el poller y la UI distingan un fallo al guardar las tarjetas de uno de configuración.

### Paso 2: Módulo compartido de persistencia JSON (nuevo)

**Archivo:** `src-tauri/src/fs_util.rs`
**Líneas:** 1-159 (nuevo)
**Resuelve:** G7

**DESPUÉS (archivo completo):**

```rust
//! Lectura tolerante y escritura atómica de los archivos JSON de la app
//! (`settings.json`, `tracker.json`).

use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

/// Resultado de leer un archivo JSON de la app.
#[derive(Debug, PartialEq, Eq)]
pub enum JsonFile<T> {
    /// Se leyó y es válido.
    Loaded(T),
    /// No existe, o estaba dañado y se respaldó en `.bak`: corresponden los valores por
    /// defecto y se puede sobrescribir.
    Missing,
    /// Existe pero no se pudo leer (bloqueado, sin permisos): corresponden los valores por
    /// defecto, pero **no** hay que sobrescribirlo, porque se perderían los datos por un
    /// error que puede ser transitorio.
    Unreadable,
}

/// Lee y valida un archivo JSON. Nunca falla: si el contenido no se puede interpretar o
/// `validate` lo rechaza, lo respalda en `<archivo>.json.bak` y devuelve
/// [`JsonFile::Missing`]. `label` nombra el archivo en los mensajes ("la configuración").
pub fn read_json<T: DeserializeOwned>(
    path: &Path,
    label: &str,
    validate: impl FnOnce(&T) -> Result<(), String>,
) -> JsonFile<T> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == ErrorKind::NotFound => return JsonFile::Missing,
        Err(err) => {
            eprintln!(
                "[pr-widget] no se pudo leer {label}, se usan los valores por defecto: {err}"
            );
            return JsonFile::Unreadable;
        }
    };
    let parsed = serde_json::from_slice::<T>(&bytes)
        .map_err(|err| err.to_string())
        .and_then(|value| validate(&value).map(|()| value));
    match parsed {
        Ok(value) => JsonFile::Loaded(value),
        Err(reason) => {
            let backup = backup_path(path);
            eprintln!(
                "[pr-widget] {label} es inválido ({reason}); se respalda en {} y se usan los valores por defecto",
                backup.display()
            );
            if let Err(err) = fs::rename(path, &backup) {
                eprintln!("[pr-widget] no se pudo respaldar {label}: {err}");
            }
            JsonFile::Missing
        }
    }
}

/// Guarda `value` como JSON de forma atómica: se escribe un archivo temporal en el mismo
/// directorio, se sincroniza con el disco y se renombra sobre el definitivo.
pub fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::other("la ruta no tiene directorio"))?;
    fs::create_dir_all(dir)?;
    let json = serde_json::to_vec_pretty(value)?;

    let temp = path.with_extension("json.tmp");
    let written = fs::File::create(&temp).and_then(|mut file| {
        file.write_all(&json)?;
        file.sync_all()
    });
    if let Err(err) = written.and_then(|()| fs::rename(&temp, path)) {
        let _ = fs::remove_file(&temp);
        return Err(err);
    }
    Ok(())
}

/// Ruta del respaldo de un archivo dañado.
pub fn backup_path(path: &Path) -> PathBuf {
    path.with_extension("json.bak")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
    struct Sample {
        n: u32,
    }

    fn accept(_: &Sample) -> Result<(), String> {
        Ok(())
    }

    #[test]
    fn escribe_y_lee() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join("x.json");

        write_json_atomic(&path, &Sample { n: 3 }).unwrap();

        assert_eq!(
            read_json(&path, "x", accept),
            JsonFile::Loaded(Sample { n: 3 })
        );
        assert!(!path.with_extension("json.tmp").exists());
    }

    #[test]
    fn inexistente_es_missing() {
        let dir = tempfile::tempdir().unwrap();

        assert_eq!(
            read_json::<Sample>(&dir.path().join("x.json"), "x", accept),
            JsonFile::Missing
        );
    }

    #[test]
    fn invalido_se_respalda() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.json");
        fs::write(&path, "{\"n\": 5}").unwrap();

        let result = read_json(&path, "x", |s: &Sample| {
            if s.n > 4 {
                Err("n muy grande".into())
            } else {
                Ok(())
            }
        });

        assert_eq!(result, JsonFile::Missing);
        assert!(!path.exists());
        assert_eq!(
            fs::read_to_string(backup_path(&path)).unwrap(),
            "{\"n\": 5}"
        );
    }

    #[test]
    fn ilegible_es_unreadable() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.json");
        fs::create_dir_all(&path).unwrap();

        assert_eq!(
            read_json::<Sample>(&path, "x", accept),
            JsonFile::Unreadable
        );
        assert!(path.is_dir());
    }
}
```

**Por qué:** Extrae tal cual el patrón de `settings.rs` (lectura tolerante, respaldo `.bak`, escritura atómica y la distinción "existe pero no se pudo leer" del fix B1) para usarlo también en `tracker.json` sin duplicarlo.

### Paso 3: `settings.rs` usa `fs_util` (sin cambio de comportamiento)

**Archivo:** `src-tauri/src/settings.rs`
**Líneas:** imports, `load_or_default`, `save`, `backup_path`, imports de tests
**Resuelve:** G7

**Cambio 1** (líneas 8-13 del archivo actual)

**ANTES:**

```rust

use std::collections::HashSet;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
```

**DESPUÉS:**

```rust

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
```

**Cambio 2** (líneas 18-21 del archivo actual)

**ANTES:**

```rust
use crate::bitbucket::{validate_slug, validate_uuid};
use crate::error::{AppError, AppResult};
use crate::window::LayerMode;
```

**DESPUÉS:**

```rust
use crate::bitbucket::{validate_slug, validate_uuid};
use crate::error::{AppError, AppResult};
use crate::fs_util::{self, JsonFile};
use crate::window::LayerMode;
```

**Cambio 3** (líneas 143-207 del archivo actual)

**ANTES:**

```rust
/// puede ser transitorio.
pub fn load_or_default(path: &Path) -> (Settings, bool) {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == ErrorKind::NotFound => return (Settings::default(), false),
        Err(err) => {
            eprintln!(
                "[pr-widget] no se pudo leer la configuración, se usan los valores por defecto: {err}"
            );
            return (Settings::default(), true);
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
        Ok(settings) => (settings, false),
        Err(reason) => {
            let backup = backup_path(path);
            eprintln!(
                "[pr-widget] configuración inválida ({reason}); se respalda en {} y se usan los valores por defecto",
                backup.display()
            );
            if let Err(err) = fs::rename(path, &backup) {
                eprintln!("[pr-widget] no se pudo respaldar la configuración: {err}");
            }
            (Settings::default(), false)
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
```

**DESPUÉS:**

```rust
/// puede ser transitorio.
pub fn load_or_default(path: &Path) -> (Settings, bool) {
    let validate = |settings: &Settings| settings.validate().map_err(|err| err.to_string());
    match fs_util::read_json(path, "la configuración", validate) {
        JsonFile::Loaded(settings) => (settings, false),
        JsonFile::Missing => (Settings::default(), false),
        JsonFile::Unreadable => (Settings::default(), true),
    }
}

/// Guarda la configuración de forma atómica (ver [`fs_util::write_json_atomic`]).
pub fn save(path: &Path, settings: &Settings) -> AppResult<()> {
    settings.validate()?;
    fs_util::write_json_atomic(path, settings).map_err(|err| AppError::SettingsIo(err.to_string()))
}
```

**Cambio 4** (líneas 255-258 del archivo actual)

**ANTES:**

```rust
#[cfg(test)]
mod tests {
    use super::*;
```

**DESPUÉS:**

```rust
#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
```


**Por qué:** Las firmas públicas (`load_or_default`, `save`) y su comportamiento no cambian: los 11 tests existentes de configuración tienen que pasar sin tocar sus asserts.

### Paso 4: `split_full_name` reutilizable

**Archivo:** `src-tauri/src/bitbucket/mod.rs`
**Líneas:** antes de `validate_uuid`
**Resuelve:** G12

**Cambio 1** (líneas 28-31 del archivo actual)

**ANTES:**

```rust
        Err(AppError::InvalidInput(format!("{kind} inválido")))
    }
}
```

**DESPUÉS:**

```rust
        Err(AppError::InvalidInput(format!("{kind} inválido")))
    }
}

/// `(workspace, slug)` a partir de un `full_name` (`"{workspace}/{slug}"`), validados para
/// usarlos en una URL.
pub fn split_full_name(full_name: &str) -> Option<(&str, &str)> {
    let (workspace, slug) = full_name.split_once('/')?;
    let valid =
        validate_slug("workspace", workspace).is_ok() && validate_slug("repositorio", slug).is_ok();
    valid.then_some((workspace, slug))
}
```


**Por qué:** El tracker guarda `repo_full_name` como texto y necesita la misma validación que `RepositoryRef::workspace_and_slug` para armar la consulta de detalle.

### Paso 5: `RepositoryRef::workspace_and_slug` delega en `split_full_name`

**Archivo:** `src-tauri/src/bitbucket/models.rs`
**Líneas:** `impl RepositoryRef`
**Resuelve:** G12

**Cambio 1** (líneas 173-180 del archivo actual)

**ANTES:**

```rust
    /// `(workspace, slug)` a partir de `full_name`, validados para usarlos en una URL.
    pub fn workspace_and_slug(&self) -> Option<(&str, &str)> {
        let (workspace, slug) = self.full_name.split_once('/')?;
        let valid = super::validate_slug("workspace", workspace).is_ok()
            && super::validate_slug("repositorio", slug).is_ok();
        valid.then_some((workspace, slug))
    }
}
```

**DESPUÉS:**

```rust
    /// `(workspace, slug)` a partir de `full_name`, validados para usarlos en una URL.
    pub fn workspace_and_slug(&self) -> Option<(&str, &str)> {
        super::split_full_name(&self.full_name)
    }
}
```


**Por qué:** Una sola implementación de la validación; el test `workspace_and_slug_rechaza_full_name_raro` la sigue cubriendo.

### Paso 6: `tracker/mod.rs` (nuevo)

**Archivo:** `src-tauri/src/tracker/mod.rs`
**Líneas:** 1-12 (nuevo)
**Resuelve:** G1

**DESPUÉS (archivo completo):**

```rust
//! Dominio de las tarjetas: qué PRs se muestran, cuáles están colapsados u ocultos, cuándo
//! reaparece uno quitado y qué eventos se emiten. Todo es puro salvo [`store`].
//!
//! - [`model`]: estado persistido (`TrackerState`), eventos y acciones del usuario.
//! - [`reconcile`]: aplica lo que trajo el poller sobre el estado anterior (tabla de reglas).
//! - [`view`]: convierte el estado en las tarjetas que ve el frontend.
//! - [`store`]: `tracker.json` (carga tolerante, escritura atómica).

pub mod model;
pub mod reconcile;
pub mod store;
pub mod view;
```

**Por qué:** Declara los cuatro submódulos (sin re-exports, para no disparar `unused_imports` mientras el módulo no se use fuera de los tests).

### Paso 7: `tracker/model.rs` (nuevo)

**Archivo:** `src-tauri/src/tracker/model.rs`
**Líneas:** 1-479 (nuevo)
**Resuelve:** G1, G10, G18 (T1, T3, T10)

**DESPUÉS (archivo completo):**

```rust
//! Estado del tracker: lo que se persiste en `tracker.json`.
//!
//! Es un modelo propio (no los tipos de la API) para que un cambio en la API no rompa el
//! archivo guardado.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::bitbucket::validate_uuid;
use crate::error::{AppError, AppResult};

/// Nombre del archivo dentro del directorio de datos de la app.
pub const TRACKER_FILE: &str = "tracker.json";
/// Versión actual del esquema.
pub const TRACKER_VERSION: u32 = 1;
/// Máximo de tarjetas cerradas (rechazadas) que se conservan; se descartan las más viejas.
pub const MAX_CLOSED_CARDS: usize = 50;
/// Máximo de PRs en el archivo (cota de seguridad al cargarlo).
pub const MAX_TRACKED_PRS: usize = 1000;

/// Clave estable de un PR: `"{repository.uuid}#{id}"` (no cambia si se renombra el repo).
pub type PrKey = String;

/// Arma la clave de un PR.
pub fn pr_key(repo_uuid: &str, id: u64) -> PrKey {
    format!("{repo_uuid}#{id}")
}

/// Estado de una tarjeta. Los mergeados no tienen tarjeta: se eliminan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CardState {
    /// Abierto.
    Open,
    /// Rechazado.
    Declined,
    /// Reemplazado por otro PR (se muestra como rechazado).
    Superseded,
}

impl CardState {
    /// Si la tarjeta está cerrada (rechazada o reemplazada).
    pub fn is_closed(self) -> bool {
        self != Self::Open
    }
}

/// Resumen de los builds del último commit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BuildSummary {
    /// Sin builds.
    #[default]
    None,
    /// Todos los builds pasaron.
    Successful,
    /// Algún build falló.
    Failed,
    /// Algún build está en curso.
    #[serde(rename = "INPROGRESS")]
    InProgress,
    /// Algún build se detuvo.
    Stopped,
}

/// Rol del usuario en un PR.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// Lo creó.
    Author,
    /// Es revisor.
    Reviewer,
}

/// Participante de un PR, tal como se guarda.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParticipantInfo {
    /// UUID con llaves (`None` si la cuenta se eliminó).
    pub uuid: Option<String>,
    /// Nombre visible.
    pub display_name: String,
    /// Si es revisor asignado.
    pub reviewer: bool,
    /// Si aprobó.
    pub approved: bool,
    /// Si pidió cambios.
    pub changes_requested: bool,
    /// Momento de su última acción (reloj de Bitbucket).
    pub participated_on: Option<DateTime<Utc>>,
}

/// Datos de un PR quitado por el usuario: alcanzan para decidir si tiene que reaparecer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HiddenInfo {
    /// `updated_on` del PR al quitarlo. Es el reloj de Bitbucket: con él se compara el
    /// `participated_on` de un pedido de cambios, sin depender del reloj de la PC.
    pub pr_updated_on: DateTime<Utc>,
    /// UUIDs que tenían `changes_requested` al quitarlo.
    pub changes_requested_by: Vec<String>,
    /// Momento (reloj local) en que se quitó. Solo informativo.
    pub hidden_at: DateTime<Utc>,
}

/// Un PR seguido.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackedPr {
    /// Número del PR dentro del repositorio.
    pub id: u64,
    /// UUID del repositorio de destino.
    pub repo_uuid: String,
    /// `"{workspace}/{slug}"` del repositorio de destino.
    pub repo_full_name: String,
    /// Título.
    pub title: String,
    /// UUID del autor (`None` si la cuenta se eliminó).
    pub author_uuid: Option<String>,
    /// Nombre visible del autor.
    pub author_name: String,
    /// Rama de origen.
    pub source_branch: String,
    /// Rama de destino.
    pub destination_branch: String,
    /// Si es borrador.
    pub draft: bool,
    /// Estado.
    pub state: CardState,
    /// Si el usuario es el autor.
    pub is_author: bool,
    /// Si el usuario es revisor.
    pub is_reviewer: bool,
    /// Participantes (revisores y otros).
    pub participants: Vec<ParticipantInfo>,
    /// Cantidad de comentarios.
    pub comment_count: u32,
    /// Cantidad de tareas abiertas.
    pub task_count: u32,
    /// Última actualización (reloj de Bitbucket).
    pub updated_on: DateTime<Utc>,
    /// Página del PR en bitbucket.org (se valida antes de abrirla).
    pub url: String,
    /// Resumen de los builds.
    pub build: BuildSummary,
    /// Si el usuario la colapsó.
    pub collapsed: bool,
    /// Si el usuario la quitó.
    pub hidden: Option<HiddenInfo>,
}

impl TrackedPr {
    /// Clave del PR.
    pub fn key(&self) -> PrKey {
        pr_key(&self.repo_uuid, self.id)
    }

    /// UUIDs de los participantes que piden cambios.
    pub fn changes_requested_uuids(&self) -> Vec<String> {
        self.participants
            .iter()
            .filter(|participant| participant.changes_requested)
            .filter_map(|participant| participant.uuid.clone())
            .collect()
    }
}

/// Evento de dominio que produce la reconciliación. Es el punto de extensión de las
/// notificaciones de la v2.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TrackerEvent {
    /// Apareció un PR nuevo.
    Added {
        /// Clave.
        key: PrKey,
        /// Título.
        title: String,
        /// Repositorio.
        repo_full_name: String,
    },
    /// Cambió algo visible de una tarjeta.
    Updated {
        /// Clave.
        key: PrKey,
    },
    /// Alguien pidió cambios en una tarjeta visible.
    ChangesRequested {
        /// Clave.
        key: PrKey,
        /// Título.
        title: String,
        /// Nombres de quienes pidieron cambios.
        by: Vec<String>,
    },
    /// Un PR quitado volvió porque pidieron cambios (R6).
    Reappeared {
        /// Clave.
        key: PrKey,
        /// Título.
        title: String,
        /// Nombres de quienes pidieron cambios.
        by: Vec<String>,
    },
    /// Se mergeó (la tarjeta desaparece).
    Merged {
        /// Clave.
        key: PrKey,
        /// Título.
        title: String,
    },
    /// Se rechazó (la tarjeta queda cerrada).
    Declined {
        /// Clave.
        key: PrKey,
        /// Título.
        title: String,
    },
    /// Dejó de seguirse (ya no soy revisor, repo des-configurado, sin acceso, oculto y
    /// rechazado, o descartado por el tope de cerradas).
    Removed {
        /// Clave.
        key: PrKey,
    },
}

/// Estado completo del tracker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TrackerState {
    /// Versión del esquema.
    pub version: u32,
    /// Si ya hubo al menos una reconciliación (el primer ciclo trae todo como `Added`).
    pub synced_once: bool,
    /// PRs seguidos, por clave.
    pub prs: BTreeMap<PrKey, TrackedPr>,
}

impl Default for TrackerState {
    fn default() -> Self {
        Self {
            version: TRACKER_VERSION,
            synced_once: false,
            prs: BTreeMap::new(),
        }
    }
}

impl TrackerState {
    /// Valida el estado cargado de disco.
    pub fn validate(&self) -> Result<(), String> {
        if self.version != TRACKER_VERSION {
            return Err(format!("versión {} desconocida", self.version));
        }
        if self.prs.len() > MAX_TRACKED_PRS {
            return Err("demasiados PRs".to_owned());
        }
        for (key, pr) in &self.prs {
            validate_uuid(&pr.repo_uuid).map_err(|err| err.to_string())?;
            if *key != pr.key() {
                return Err(format!("la clave {key} no corresponde al PR"));
            }
        }
        Ok(())
    }

    /// Colapsa o expande una tarjeta.
    pub fn set_collapsed(&mut self, key: &str, collapsed: bool) -> AppResult<()> {
        self.get_mut(key)?.collapsed = collapsed;
        Ok(())
    }

    /// Quita una tarjeta (el usuario ya confirmó). Una abierta se oculta y guarda lo
    /// necesario para reaparecer si piden cambios; una cerrada se elimina definitivamente.
    /// Quitar una ya oculta no cambia nada.
    pub fn remove(&mut self, key: &str, now: DateTime<Utc>) -> AppResult<()> {
        let pr = self.get_mut(key)?;
        if pr.state.is_closed() {
            self.prs.remove(key);
        } else if pr.hidden.is_none() {
            pr.hidden = Some(HiddenInfo {
                pr_updated_on: pr.updated_on,
                changes_requested_by: pr.changes_requested_uuids(),
                hidden_at: now,
            });
        }
        Ok(())
    }

    fn get_mut(&mut self, key: &str) -> AppResult<&mut TrackedPr> {
        self.prs
            .get_mut(key)
            .ok_or_else(|| AppError::InvalidInput("la tarjeta no existe".to_owned()))
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    //! Datos inventados para los tests del tracker.

    use super::*;

    pub const ME: &str = "{00000000-0000-4000-8000-000000000001}";
    pub const BRUNO: &str = "{00000000-0000-4000-8000-000000000002}";
    pub const CARLA: &str = "{00000000-0000-4000-8000-000000000003}";
    pub const REPO_WEB: &str = "{00000000-0000-4000-8000-0000000000a1}";
    pub const REPO_API: &str = "{00000000-0000-4000-8000-0000000000a2}";

    /// Fecha fija a partir de minutos desde un origen.
    pub fn at(minutes: i64) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-12-09T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc)
            + chrono::Duration::minutes(minutes)
    }

    /// PR guardado mínimo, abierto y visible, donde soy revisor.
    pub fn tracked(repo_uuid: &str, id: u64, updated: i64) -> TrackedPr {
        TrackedPr {
            id,
            repo_uuid: repo_uuid.into(),
            repo_full_name: "acme/web".into(),
            title: format!("PR {id}"),
            author_uuid: Some(BRUNO.into()),
            author_name: "Bruno Díaz".into(),
            source_branch: "feature/x".into(),
            destination_branch: "main".into(),
            draft: false,
            state: CardState::Open,
            is_author: false,
            is_reviewer: true,
            participants: Vec::new(),
            comment_count: 0,
            task_count: 0,
            updated_on: at(updated),
            url: format!("https://bitbucket.org/acme/web/pull-requests/{id}"),
            build: BuildSummary::None,
            collapsed: false,
            hidden: None,
        }
    }

    /// Estado con los PRs dados.
    pub fn state_with(prs: Vec<TrackedPr>) -> TrackerState {
        TrackerState {
            version: TRACKER_VERSION,
            synced_once: true,
            prs: prs.into_iter().map(|pr| (pr.key(), pr)).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;

    fn requested_by(uuid: &str, minutes: i64) -> ParticipantInfo {
        ParticipantInfo {
            uuid: Some(uuid.into()),
            display_name: "Carla Ruiz".into(),
            reviewer: true,
            approved: false,
            changes_requested: true,
            participated_on: Some(at(minutes)),
        }
    }

    #[test]
    fn la_clave_usa_el_uuid_del_repo_y_el_id() {
        assert_eq!(pr_key(REPO_WEB, 7), format!("{REPO_WEB}#7"));
        assert_eq!(tracked(REPO_WEB, 7, 0).key(), pr_key(REPO_WEB, 7));
    }

    #[test]
    fn colapsar_y_expandir() {
        let key = pr_key(REPO_WEB, 1);
        let mut state = state_with(vec![tracked(REPO_WEB, 1, 0)]);

        state.set_collapsed(&key, true).unwrap();
        assert!(state.prs[&key].collapsed);
        state.set_collapsed(&key, false).unwrap();
        assert!(!state.prs[&key].collapsed);
    }

    #[test]
    fn clave_inexistente_es_invalid_input() {
        let mut state = TrackerState::default();

        assert_eq!(
            state.set_collapsed("x#1", true).unwrap_err().code(),
            "invalid_input"
        );
        assert_eq!(
            state.remove("x#1", at(0)).unwrap_err().code(),
            "invalid_input"
        );
    }

    #[test]
    fn quitar_una_abierta_la_oculta_con_el_reloj_del_servidor() {
        let key = pr_key(REPO_WEB, 1);
        let mut pr = tracked(REPO_WEB, 1, 10);
        pr.participants.push(requested_by(CARLA, 10));
        let mut state = state_with(vec![pr]);

        state.remove(&key, at(500)).unwrap();

        assert_eq!(
            state.prs[&key].hidden,
            Some(HiddenInfo {
                pr_updated_on: at(10),
                changes_requested_by: vec![CARLA.to_owned()],
                hidden_at: at(500),
            })
        );
    }

    #[test]
    fn quitar_dos_veces_conserva_el_primer_ocultamiento() {
        let key = pr_key(REPO_WEB, 1);
        let mut state = state_with(vec![tracked(REPO_WEB, 1, 10)]);

        state.remove(&key, at(20)).unwrap();
        state.remove(&key, at(30)).unwrap();

        assert_eq!(state.prs[&key].hidden.as_ref().unwrap().hidden_at, at(20));
    }

    #[test]
    fn quitar_una_cerrada_la_elimina() {
        let key = pr_key(REPO_WEB, 1);
        let mut pr = tracked(REPO_WEB, 1, 10);
        pr.state = CardState::Declined;
        let mut state = state_with(vec![pr]);

        state.remove(&key, at(20)).unwrap();

        assert!(state.prs.is_empty());
    }

    #[test]
    fn validate_rechaza_version_y_clave_inconsistente() {
        let mut state = state_with(vec![tracked(REPO_WEB, 1, 0)]);
        assert!(state.validate().is_ok());

        state.version = 2;
        assert!(state.validate().is_err());

        let mut state = state_with(vec![]);
        state.prs.insert("otra#9".into(), tracked(REPO_WEB, 1, 0));
        assert!(state.validate().is_err());

        let mut state = state_with(vec![]);
        let pr = tracked("no-es-uuid", 1, 0);
        state.prs.insert(pr.key(), pr);
        assert!(state.validate().is_err());
    }

    #[test]
    fn se_serializa_en_camel_case_y_vuelve_igual() {
        let mut pr = tracked(REPO_WEB, 1, 0);
        pr.build = BuildSummary::InProgress;
        let state = state_with(vec![pr]);

        let json = serde_json::to_value(&state).unwrap();
        let back: TrackerState = serde_json::from_value(json.clone()).unwrap();

        assert_eq!(back, state);
        assert_eq!(json["syncedOnce"], true);
        let pr = &json["prs"][pr_key(REPO_WEB, 1)];
        assert_eq!(pr["repoUuid"], REPO_WEB);
        assert_eq!(pr["build"], "INPROGRESS");
        assert_eq!(pr["state"], "OPEN");
    }
}
```

**Por qué:** Modelo propio y serializable (camelCase, `BTreeMap` para un JSON estable), `HiddenInfo` con `pr_updated_on` (reloj de Bitbucket), eventos de dominio, acciones del usuario (`set_collapsed`, `remove`) y `validate()` para la carga. `test_support` comparte datos inventados con los tests de los otros submódulos.

### Paso 8: `tracker/reconcile.rs` (nuevo)

**Archivo:** `src-tauri/src/tracker/reconcile.rs`
**Líneas:** 1-1207 (nuevo)
**Resuelve:** G2, G3, G4, G5, G6, G9, G11, G12, G13, G14, G15 (T2–T7, T11)

**DESPUÉS (archivo completo):**

```rust
//! Reconciliación: aplica lo que trajo el poller sobre el estado anterior.
//!
//! Es puro (no hace red ni lee el reloj) y funciona en dos pasos:
//!
//! 1. [`pending_lookups`]: qué PRs seguidos dejaron de aparecer y hay que consultar uno
//!    por uno (`GET .../pullrequests/{id}`) para saber si se mergearon, se rechazaron o
//!    ya no corresponden.
//! 2. [`reconcile`]: con los listados, esas consultas y los builds refrescados, produce el
//!    estado nuevo y los eventos de dominio.
//!
//! El poller (Hito 4) decide qué builds refrescar con [`needs_build_refresh`] y los resume
//! con [`summarize_builds`]. Si no pudo obtener la lista de workspaces, no debe llamar a
//! [`reconcile`] en ese ciclo: sin ella no sabe qué fuentes respondieron.

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{DateTime, Utc};

use super::model::{
    BuildSummary, CardState, HiddenInfo, MAX_CLOSED_CARDS, ParticipantInfo, PrKey, TrackedPr,
    TrackerEvent, TrackerState, pr_key,
};
use crate::bitbucket::models::{
    BuildState, CommitStatus, Participant, ParticipantRole, ParticipantState, PullRequest,
    PullRequestState,
};
use crate::bitbucket::split_full_name;

/// Lo que trajo un ciclo del poller.
#[derive(Debug, Clone, Default)]
pub struct Observation {
    /// UUID del usuario.
    pub me: String,
    /// PRs abiertos que creé (listado por workspace).
    pub authored: Vec<PullRequest>,
    /// PRs abiertos donde soy revisor (listado por repo seguido).
    pub reviewing: Vec<PullRequest>,
    /// UUIDs de los repos seguidos.
    pub watched_repos: HashSet<String>,
    /// Slugs de los workspaces cuyo listado de "mis PRs" falló en este ciclo.
    pub failed_workspaces: HashSet<String>,
    /// UUIDs de los repos cuyo listado de "soy revisor" falló en este ciclo.
    pub failed_repos: HashSet<String>,
}

/// Consulta de detalle de un PR que dejó de aparecer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lookup {
    /// Clave del PR.
    pub key: PrKey,
    /// Workspace del repositorio.
    pub workspace: String,
    /// Slug del repositorio.
    pub repo_slug: String,
    /// Número del PR.
    pub id: u64,
}

/// Resultado de una consulta de detalle. Si la consulta falló por otra causa (red, 5xx,
/// 429), no se pasa ningún resultado para esa clave y el PR queda como estaba.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LookupResult {
    /// El PR existe (con su estado actual).
    Found(Box<PullRequest>),
    /// 403 o 404: el repo se borró o ya no hay acceso.
    Gone,
}

/// Estado nuevo y eventos de una reconciliación.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reconciled {
    /// Estado nuevo.
    pub state: TrackerState,
    /// Eventos, en orden de clave.
    pub events: Vec<TrackerEvent>,
}

/// Qué hacer con un PR seguido que no apareció en los listados.
#[derive(Debug, PartialEq, Eq)]
enum Missing<'a> {
    /// Dejarlo como está: está cerrado o alguna de sus fuentes falló.
    Keep,
    /// Eliminarlo sin consultar.
    RemoveNow,
    /// Consultar su detalle.
    Lookup {
        workspace: &'a str,
        repo_slug: &'a str,
    },
}

/// Un PR solo cuenta como desaparecido si respondieron todas las fuentes que podían
/// traerlo (G3): si falló alguna, no se sabe y se deja como está.
fn missing_disposition<'a>(pr: &'a TrackedPr, obs: &Observation) -> Missing<'a> {
    // Las tarjetas cerradas no se vuelven a consultar: se quedan hasta que el usuario las quite.
    if pr.state.is_closed() {
        return Missing::Keep;
    }
    let location = split_full_name(&pr.repo_full_name);
    let watched = obs.watched_repos.contains(&pr.repo_uuid);
    let author_source_failed = pr.is_author
        && location.is_some_and(|(workspace, _)| obs.failed_workspaces.contains(workspace));
    let reviewer_source_failed =
        pr.is_reviewer && watched && obs.failed_repos.contains(&pr.repo_uuid);
    if author_source_failed || reviewer_source_failed {
        return Missing::Keep;
    }
    // Repo des-configurado y no soy autor: se elimina sin gastar una consulta.
    if !pr.is_author && !watched {
        return Missing::RemoveNow;
    }
    match location {
        Some((workspace, repo_slug)) => Missing::Lookup {
            workspace,
            repo_slug,
        },
        // Sin un `full_name` válido no se puede consultar.
        None => Missing::RemoveNow,
    }
}

/// PRs observados en este ciclo, por clave, con los roles según el listado de origen.
fn observed(obs: &Observation) -> BTreeMap<PrKey, (&PullRequest, bool, bool)> {
    let mut seen: BTreeMap<PrKey, (&PullRequest, bool, bool)> = BTreeMap::new();
    let sources = obs
        .authored
        .iter()
        .map(|pr| (pr, true))
        .chain(obs.reviewing.iter().map(|pr| (pr, false)));
    for (pr, authored) in sources {
        let key = pr_key(&pr.destination.repository.uuid, pr.id);
        let entry = seen.entry(key).or_insert((pr, false, false));
        // Si vino en los dos listados, se queda con la versión más nueva.
        if pr.updated_on > entry.0.updated_on {
            entry.0 = pr;
        }
        if authored {
            entry.1 = true;
        } else {
            entry.2 = true;
        }
    }
    seen
}

/// PRs que dejaron de aparecer y hay que consultar antes de [`reconcile`].
pub fn pending_lookups(state: &TrackerState, obs: &Observation) -> Vec<Lookup> {
    let seen = observed(obs);
    state
        .prs
        .iter()
        .filter(|(key, _)| !seen.contains_key(*key))
        .filter_map(|(key, pr)| match missing_disposition(pr, obs) {
            Missing::Lookup {
                workspace,
                repo_slug,
            } => Some(Lookup {
                key: key.clone(),
                workspace: workspace.to_owned(),
                repo_slug: repo_slug.to_owned(),
                id: pr.id,
            }),
            Missing::Keep | Missing::RemoveNow => None,
        })
        .collect()
}

/// Si hay que refrescar los builds de un PR abierto: es nuevo, cambió o tenía un build en
/// curso (D6).
pub fn needs_build_refresh(state: &TrackerState, pr: &PullRequest) -> bool {
    let key = pr_key(&pr.destination.repository.uuid, pr.id);
    state
        .prs
        .get(&key)
        .is_none_or(|old| old.updated_on != pr.updated_on || old.build == BuildSummary::InProgress)
}

/// Resume los statuses del PR: se toma el último de cada `key` y gana el peor estado
/// (falló > en curso > detenido > exitoso).
pub fn summarize_builds(statuses: &[CommitStatus]) -> BuildSummary {
    let mut latest: HashMap<Option<&str>, &CommitStatus> = HashMap::new();
    for status in statuses {
        latest
            .entry(status.key.as_deref())
            .and_modify(|current| {
                if status.updated_on > current.updated_on {
                    *current = status;
                }
            })
            .or_insert(status);
    }
    let has = |state: BuildState| latest.values().any(|status| status.state == state);
    if has(BuildState::Failed) {
        BuildSummary::Failed
    } else if has(BuildState::InProgress) {
        BuildSummary::InProgress
    } else if has(BuildState::Stopped) {
        BuildSummary::Stopped
    } else if has(BuildState::Successful) {
        BuildSummary::Successful
    } else {
        BuildSummary::None
    }
}

/// Aplica un ciclo del poller sobre `previous` (tabla de reglas de `docs/arquitectura.md`).
///
/// - `lookups`: resultados de [`pending_lookups`]. Una clave sin resultado es una consulta
///   que falló: el PR queda como estaba y se reintenta en el ciclo siguiente.
/// - `builds`: builds refrescados en este ciclo; los PRs que no estén conservan el anterior.
pub fn reconcile(
    previous: &TrackerState,
    obs: &Observation,
    lookups: &HashMap<PrKey, LookupResult>,
    builds: &HashMap<PrKey, BuildSummary>,
) -> Reconciled {
    let mut next = previous.clone();
    let mut events = Vec::new();
    let seen = observed(obs);

    for (key, (pr, in_authored, in_reviewing)) in &seen {
        if pr.state == PullRequestState::Open {
            let is_author = *in_authored
                || pr
                    .author
                    .as_ref()
                    .is_some_and(|author| author.uuid == obs.me);
            let is_reviewer = *in_reviewing
                || pr.participants.iter().any(|participant| {
                    participant.role == ParticipantRole::Reviewer
                        && participant
                            .user
                            .as_ref()
                            .is_some_and(|user| user.uuid == obs.me)
                });
            let build = builds.get(key).copied();
            upsert_open(
                &mut next,
                &mut events,
                key,
                pr,
                is_author,
                is_reviewer,
                build,
                &obs.me,
            );
        } else {
            apply_closed(&mut next, &mut events, key, pr);
        }
    }

    for (key, pr) in &previous.prs {
        if seen.contains_key(key) {
            continue;
        }
        match missing_disposition(pr, obs) {
            Missing::Keep => {}
            Missing::RemoveNow => remove(&mut next, &mut events, key),
            Missing::Lookup { .. } => match lookups.get(key) {
                None => {}
                Some(LookupResult::Gone) => remove(&mut next, &mut events, key),
                // Sigue abierto pero ya no aparece en mis listados: ya no soy revisor (ni autor).
                Some(LookupResult::Found(found)) if found.state == PullRequestState::Open => {
                    remove(&mut next, &mut events, key);
                }
                Some(LookupResult::Found(found)) => {
                    apply_closed(&mut next, &mut events, key, found);
                }
            },
        }
    }

    enforce_closed_cap(&mut next, &mut events);
    next.synced_once = true;
    Reconciled {
        state: next,
        events,
    }
}

/// Alta o actualización de un PR abierto.
#[allow(clippy::too_many_arguments)]
fn upsert_open(
    next: &mut TrackerState,
    events: &mut Vec<TrackerEvent>,
    key: &PrKey,
    pr: &PullRequest,
    is_author: bool,
    is_reviewer: bool,
    build: Option<BuildSummary>,
    me: &str,
) {
    let mut card = tracked_from_api(pr, CardState::Open, is_author, is_reviewer);
    let Some(old) = next.prs.get(key) else {
        card.build = build.unwrap_or_default();
        events.push(TrackerEvent::Added {
            key: key.clone(),
            title: card.title.clone(),
            repo_full_name: card.repo_full_name.clone(),
        });
        next.prs.insert(key.clone(), card);
        return;
    };
    card.build = build.unwrap_or(old.build);
    card.collapsed = old.collapsed;
    card.hidden = old.hidden.clone();

    if let Some(hidden) = &old.hidden {
        // Oculto: se actualiza en silencio y solo vuelve si piden cambios (R6).
        let by = names(
            card.participants
                .iter()
                .filter(|participant| is_reappear_trigger(participant, hidden, me)),
        );
        if !by.is_empty() {
            card.hidden = None;
            card.collapsed = false;
            events.push(TrackerEvent::Reappeared {
                key: key.clone(),
                title: card.title.clone(),
                by,
            });
        }
    } else {
        let by = names(card.participants.iter().filter(|participant| {
            participant.changes_requested
                && participant.uuid.as_deref() != Some(me)
                && is_new_request(participant, &old.participants, old.updated_on)
        }));
        if card != *old {
            events.push(TrackerEvent::Updated { key: key.clone() });
        }
        if !by.is_empty() {
            events.push(TrackerEvent::ChangesRequested {
                key: key.clone(),
                title: card.title.clone(),
                by,
            });
        }
    }
    next.prs.insert(key.clone(), card);
}

/// Un PR mergeado, rechazado o reemplazado (desde un listado o desde una consulta).
fn apply_closed(
    next: &mut TrackerState,
    events: &mut Vec<TrackerEvent>,
    key: &PrKey,
    pr: &PullRequest,
) {
    let closed_state = match pr.state {
        PullRequestState::Merged => {
            if next.prs.remove(key).is_some() {
                events.push(TrackerEvent::Merged {
                    key: key.clone(),
                    title: pr.title.clone(),
                });
            }
            return;
        }
        PullRequestState::Declined => CardState::Declined,
        PullRequestState::Superseded => CardState::Superseded,
        // Estado desconocido: no se toca.
        PullRequestState::Open | PullRequestState::Unknown => return,
    };
    // Un PR cerrado que no se seguía no genera tarjeta.
    let Some(old) = next.prs.get(key) else {
        return;
    };
    // Lo había quitado el usuario: no se resucita como "Rechazado" (T6).
    if old.hidden.is_some() {
        remove(next, events, key);
        return;
    }
    let mut card = tracked_from_api(pr, closed_state, old.is_author, old.is_reviewer);
    card.build = old.build;
    card.collapsed = old.collapsed;
    let was_open = !old.state.is_closed();
    let changed = card != *old;
    next.prs.insert(key.clone(), card);
    if was_open {
        events.push(TrackerEvent::Declined {
            key: key.clone(),
            title: pr.title.clone(),
        });
    } else if changed {
        events.push(TrackerEvent::Updated { key: key.clone() });
    }
}

fn remove(next: &mut TrackerState, events: &mut Vec<TrackerEvent>, key: &PrKey) {
    if next.prs.remove(key).is_some() {
        events.push(TrackerEvent::Removed { key: key.clone() });
    }
}

/// Conserva como máximo [`MAX_CLOSED_CARDS`] tarjetas cerradas (G14).
fn enforce_closed_cap(next: &mut TrackerState, events: &mut Vec<TrackerEvent>) {
    let mut closed: Vec<(DateTime<Utc>, PrKey)> = next
        .prs
        .iter()
        .filter(|(_, pr)| pr.state.is_closed())
        .map(|(key, pr)| (pr.updated_on, key.clone()))
        .collect();
    if closed.len() <= MAX_CLOSED_CARDS {
        return;
    }
    closed.sort();
    let excess = closed.len() - MAX_CLOSED_CARDS;
    for (_, key) in closed.into_iter().take(excess) {
        remove(next, events, &key);
    }
}

/// Reaparece si pide cambios alguien que no los pedía al quitarlo, o si el pedido es
/// posterior al `updated_on` que tenía el PR al quitarlo (reloj de Bitbucket, G4). Los
/// pedidos propios no cuentan.
fn is_reappear_trigger(participant: &ParticipantInfo, hidden: &HiddenInfo, me: &str) -> bool {
    if !participant.changes_requested || participant.uuid.as_deref() == Some(me) {
        return false;
    }
    let new_person = participant
        .uuid
        .as_ref()
        .is_some_and(|uuid| !hidden.changes_requested_by.contains(uuid));
    let newer = participant
        .participated_on
        .is_some_and(|participated| participated > hidden.pr_updated_on);
    new_person || newer
}

/// Si un pedido de cambios es nuevo respecto de lo que ya se había visto.
fn is_new_request(
    participant: &ParticipantInfo,
    before: &[ParticipantInfo],
    seen_until: DateTime<Utc>,
) -> bool {
    match &participant.uuid {
        Some(uuid) => match before
            .iter()
            .find(|previous| previous.uuid.as_ref() == Some(uuid))
        {
            Some(previous) if previous.changes_requested => {
                participant.participated_on > previous.participated_on
            }
            _ => true,
        },
        None => participant
            .participated_on
            .is_some_and(|participated| participated > seen_until),
    }
}

fn names<'a>(participants: impl Iterator<Item = &'a ParticipantInfo>) -> Vec<String> {
    participants
        .map(|participant| display_name_or_default(&participant.display_name))
        .collect()
}

/// Nombre a mostrar; si la API no lo trae, uno genérico.
pub(crate) fn display_name_or_default(name: &str) -> String {
    if name.trim().is_empty() {
        "Usuario desconocido".to_owned()
    } else {
        name.to_owned()
    }
}

fn participant_info(participant: &Participant) -> ParticipantInfo {
    ParticipantInfo {
        uuid: participant.user.as_ref().map(|user| user.uuid.clone()),
        display_name: participant
            .user
            .as_ref()
            .map(|user| user.display_name.clone())
            .unwrap_or_default(),
        reviewer: participant.role == ParticipantRole::Reviewer,
        approved: participant.approved,
        changes_requested: participant.state == Some(ParticipantState::ChangesRequested),
        participated_on: participant.participated_on,
    }
}

fn tracked_from_api(
    pr: &PullRequest,
    state: CardState,
    is_author: bool,
    is_reviewer: bool,
) -> TrackedPr {
    TrackedPr {
        id: pr.id,
        repo_uuid: pr.destination.repository.uuid.clone(),
        repo_full_name: pr.destination.repository.full_name.clone(),
        title: pr.title.clone(),
        author_uuid: pr.author.as_ref().map(|author| author.uuid.clone()),
        author_name: pr
            .author
            .as_ref()
            .map(|author| author.display_name.clone())
            .unwrap_or_default(),
        source_branch: pr.source.branch.name.clone(),
        destination_branch: pr.destination.branch.name.clone(),
        draft: pr.draft,
        state,
        is_author,
        is_reviewer,
        participants: pr.participants.iter().map(participant_info).collect(),
        comment_count: pr.comment_count,
        task_count: pr.task_count,
        updated_on: pr.updated_on,
        url: pr.links.html.href.clone(),
        build: BuildSummary::None,
        collapsed: false,
        hidden: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bitbucket::models::{
        Branch, Destination, Link, PullRequestLinks, RepositoryRef, Source, User,
    };
    use crate::tracker::model::test_support::{
        BRUNO, CARLA, ME, REPO_API, REPO_WEB, at, state_with, tracked,
    };

    fn user(uuid: &str, name: &str) -> User {
        User {
            uuid: uuid.into(),
            display_name: name.into(),
        }
    }

    /// PR abierto de la API, de Bruno, en `acme/web` (o `acme/api`).
    fn api_pr(repo_uuid: &str, id: u64, updated: i64) -> PullRequest {
        let slug = if repo_uuid == REPO_API { "api" } else { "web" };
        PullRequest {
            id,
            title: format!("PR {id}"),
            state: PullRequestState::Open,
            draft: false,
            author: Some(user(BRUNO, "Bruno Díaz")),
            source: Source {
                branch: Branch {
                    name: "feature/x".into(),
                },
            },
            destination: Destination {
                branch: Branch {
                    name: "main".into(),
                },
                repository: RepositoryRef {
                    uuid: repo_uuid.into(),
                    full_name: format!("acme/{slug}"),
                    name: slug.into(),
                },
            },
            comment_count: 0,
            task_count: 0,
            created_on: at(0),
            updated_on: at(updated),
            links: PullRequestLinks {
                html: Link {
                    href: format!("https://bitbucket.org/acme/{slug}/pull-requests/{id}"),
                },
            },
            participants: Vec::new(),
        }
    }

    fn mine(mut pr: PullRequest) -> PullRequest {
        pr.author = Some(user(ME, "Yo Mismo"));
        pr
    }

    fn with_state(mut pr: PullRequest, state: PullRequestState) -> PullRequest {
        pr.state = state;
        pr
    }

    fn reviewer(
        uuid: &str,
        name: &str,
        state: Option<ParticipantState>,
        at_min: Option<i64>,
    ) -> Participant {
        Participant {
            user: Some(user(uuid, name)),
            role: ParticipantRole::Reviewer,
            approved: state == Some(ParticipantState::Approved),
            state,
            participated_on: at_min.map(at),
        }
    }

    fn changes(uuid: &str, name: &str, at_min: i64) -> Participant {
        reviewer(
            uuid,
            name,
            Some(ParticipantState::ChangesRequested),
            Some(at_min),
        )
    }

    fn obs() -> Observation {
        Observation {
            me: ME.into(),
            watched_repos: [REPO_WEB.to_owned()].into(),
            ..Observation::default()
        }
    }

    fn run(state: &TrackerState, obs: &Observation) -> Reconciled {
        reconcile(state, obs, &HashMap::new(), &HashMap::new())
    }

    fn run_with_lookup(
        state: &TrackerState,
        obs: &Observation,
        key: &PrKey,
        result: LookupResult,
    ) -> Reconciled {
        reconcile(
            state,
            obs,
            &HashMap::from([(key.clone(), result)]),
            &HashMap::new(),
        )
    }

    fn hidden(mut pr: TrackedPr, updated: i64, by: &[&str], hidden_at: i64) -> TrackedPr {
        pr.hidden = Some(HiddenInfo {
            pr_updated_on: at(updated),
            changes_requested_by: by.iter().map(|uuid| (*uuid).to_owned()).collect(),
            hidden_at: at(hidden_at),
        });
        pr
    }

    // --- Fila: PR abierto, soy autor y/o revisor ---

    #[test]
    fn pr_nuevo_como_revisor_aparece_con_evento_added() {
        let mut o = obs();
        o.reviewing.push(api_pr(REPO_WEB, 1, 0));

        let result = run(&TrackerState::default(), &o);

        let key = pr_key(REPO_WEB, 1);
        let pr = &result.state.prs[&key];
        assert!(pr.is_reviewer && !pr.is_author);
        assert_eq!(pr.state, CardState::Open);
        assert!(result.state.synced_once);
        assert_eq!(
            result.events,
            vec![TrackerEvent::Added {
                key,
                title: "PR 1".into(),
                repo_full_name: "acme/web".into()
            }]
        );
    }

    #[test]
    fn pr_propio_en_repo_no_seguido_aparece_como_autor() {
        let mut o = obs();
        o.authored.push(mine(api_pr(REPO_API, 2, 0)));

        let result = run(&TrackerState::default(), &o);

        let pr = &result.state.prs[&pr_key(REPO_API, 2)];
        assert!(pr.is_author && !pr.is_reviewer);
    }

    #[test]
    fn pr_en_los_dos_listados_tiene_los_dos_roles_y_una_sola_tarjeta() {
        let mut o = obs();
        let mut pr = mine(api_pr(REPO_WEB, 3, 0));
        pr.participants.push(reviewer(ME, "Yo Mismo", None, None));
        o.authored.push(pr.clone());
        o.reviewing.push(pr);

        let result = run(&TrackerState::default(), &o);

        assert_eq!(result.state.prs.len(), 1);
        let pr = &result.state.prs[&pr_key(REPO_WEB, 3)];
        assert!(pr.is_author && pr.is_reviewer);
        assert_eq!(result.events.len(), 1);
    }

    #[test]
    fn sin_cambios_no_hay_eventos() {
        let mut o = obs();
        o.reviewing.push(api_pr(REPO_WEB, 1, 0));
        let first = run(&TrackerState::default(), &o);

        let second = run(&first.state, &o);

        assert_eq!(second.state, first.state);
        assert!(second.events.is_empty());
    }

    #[test]
    fn un_cambio_visible_emite_updated() {
        let mut o = obs();
        o.reviewing.push(api_pr(REPO_WEB, 1, 0));
        let first = run(&TrackerState::default(), &o);
        o.reviewing[0].title = "Título nuevo".into();
        o.reviewing[0].updated_on = at(5);

        let second = run(&first.state, &o);

        let key = pr_key(REPO_WEB, 1);
        assert_eq!(second.state.prs[&key].title, "Título nuevo");
        assert_eq!(second.events, vec![TrackerEvent::Updated { key }]);
    }

    // --- Fila: usuario colapsa ---

    #[test]
    fn el_colapso_se_conserva_al_actualizar() {
        let key = pr_key(REPO_WEB, 1);
        let mut pr = tracked(REPO_WEB, 1, 0);
        pr.collapsed = true;
        let state = state_with(vec![pr]);
        let mut o = obs();
        o.reviewing.push(api_pr(REPO_WEB, 1, 5));

        let result = run(&state, &o);

        assert!(result.state.prs[&key].collapsed);
    }

    // --- Filas: usuario quita / reaparece si piden cambios (R6) ---

    #[test]
    fn oculto_sin_pedidos_nuevos_sigue_oculto_y_se_actualiza_en_silencio() {
        let key = pr_key(REPO_WEB, 1);
        let state = state_with(vec![hidden(tracked(REPO_WEB, 1, 10), 10, &[], 10)]);
        let mut o = obs();
        let mut pr = api_pr(REPO_WEB, 1, 20);
        pr.title = "Otro título".into();
        pr.participants.push(reviewer(
            CARLA,
            "Carla",
            Some(ParticipantState::Approved),
            Some(20),
        ));
        o.reviewing.push(pr);

        let result = run(&state, &o);

        let pr = &result.state.prs[&key];
        assert!(pr.hidden.is_some());
        assert_eq!(pr.title, "Otro título");
        assert!(result.events.is_empty());
    }

    #[test]
    fn oculto_reaparece_si_pide_cambios_alguien_nuevo() {
        let key = pr_key(REPO_WEB, 1);
        let mut pr = hidden(tracked(REPO_WEB, 1, 10), 10, &[], 10);
        pr.collapsed = true;
        let state = state_with(vec![pr]);
        let mut o = obs();
        let mut pr = api_pr(REPO_WEB, 1, 30);
        pr.participants.push(changes(CARLA, "Carla Ruiz", 30));
        o.reviewing.push(pr);

        let result = run(&state, &o);

        let pr = &result.state.prs[&key];
        assert!(pr.hidden.is_none());
        assert!(!pr.collapsed, "reaparece expandido");
        assert_eq!(
            result.events,
            vec![TrackerEvent::Reappeared {
                key,
                title: "PR 1".into(),
                by: vec!["Carla Ruiz".into()]
            }]
        );
    }

    #[test]
    fn oculto_reaparece_si_el_mismo_revisor_vuelve_a_pedir_cambios() {
        let key = pr_key(REPO_WEB, 1);
        let state = state_with(vec![hidden(tracked(REPO_WEB, 1, 10), 10, &[CARLA], 10)]);
        let mut o = obs();
        let mut pr = api_pr(REPO_WEB, 1, 40);
        pr.participants.push(changes(CARLA, "Carla Ruiz", 40));
        o.reviewing.push(pr);

        let result = run(&state, &o);

        assert!(result.state.prs[&key].hidden.is_none());
    }

    #[test]
    fn un_pedido_que_ya_existia_al_quitar_no_lo_hace_reaparecer_aunque_el_reloj_local_este_desfasado()
     {
        let key = pr_key(REPO_WEB, 1);
        // Carla pidió cambios a los 10; el usuario quitó el PR con el reloj de la PC
        // atrasado una hora (hidden_at = -50). La comparación usa el updated_on del PR.
        let state = state_with(vec![hidden(tracked(REPO_WEB, 1, 10), 10, &[CARLA], -50)]);
        let mut o = obs();
        let mut pr = api_pr(REPO_WEB, 1, 10);
        pr.participants.push(changes(CARLA, "Carla Ruiz", 10));
        o.reviewing.push(pr);

        let result = run(&state, &o);

        assert!(result.state.prs[&key].hidden.is_some());
        assert!(result.events.is_empty());
    }

    #[test]
    fn mi_propio_pedido_de_cambios_no_hace_reaparecer() {
        let key = pr_key(REPO_WEB, 1);
        let state = state_with(vec![hidden(tracked(REPO_WEB, 1, 10), 10, &[], 10)]);
        let mut o = obs();
        let mut pr = api_pr(REPO_WEB, 1, 30);
        pr.participants.push(changes(ME, "Yo Mismo", 30));
        o.reviewing.push(pr);

        let result = run(&state, &o);

        assert!(result.state.prs[&key].hidden.is_some());
    }

    #[test]
    fn pedido_de_cambios_en_tarjeta_visible_se_avisa_una_sola_vez() {
        let key = pr_key(REPO_WEB, 1);
        let state = state_with(vec![tracked(REPO_WEB, 1, 0)]);
        let mut o = obs();
        let mut pr = api_pr(REPO_WEB, 1, 30);
        pr.participants.push(changes(CARLA, "Carla Ruiz", 30));
        o.reviewing.push(pr);

        let first = run(&state, &o);
        let second = run(&first.state, &o);

        assert_eq!(
            first.events,
            vec![
                TrackerEvent::Updated { key: key.clone() },
                TrackerEvent::ChangesRequested {
                    key,
                    title: "PR 1".into(),
                    by: vec!["Carla Ruiz".into()]
                }
            ]
        );
        assert!(second.events.is_empty());
    }

    // --- Fila: MERGED ---

    #[test]
    fn mergeado_se_elimina_aunque_estuviera_oculto() {
        let visible = pr_key(REPO_WEB, 1);
        let oculto = pr_key(REPO_WEB, 2);
        let state = state_with(vec![
            tracked(REPO_WEB, 1, 0),
            hidden(tracked(REPO_WEB, 2, 0), 0, &[], 0),
        ]);
        let o = obs();
        let lookups = HashMap::from([
            (
                visible.clone(),
                LookupResult::Found(Box::new(with_state(
                    api_pr(REPO_WEB, 1, 9),
                    PullRequestState::Merged,
                ))),
            ),
            (
                oculto.clone(),
                LookupResult::Found(Box::new(with_state(
                    api_pr(REPO_WEB, 2, 9),
                    PullRequestState::Merged,
                ))),
            ),
        ]);

        assert_eq!(pending_lookups(&state, &o).len(), 2);
        let result = reconcile(&state, &o, &lookups, &HashMap::new());

        assert!(result.state.prs.is_empty());
        assert_eq!(
            result.events,
            vec![
                TrackerEvent::Merged {
                    key: visible,
                    title: "PR 1".into()
                },
                TrackerEvent::Merged {
                    key: oculto,
                    title: "PR 2".into()
                },
            ]
        );
    }

    // --- Fila: DECLINED / SUPERSEDED ---

    #[test]
    fn rechazado_queda_como_tarjeta_cerrada_y_no_se_vuelve_a_consultar() {
        let key = pr_key(REPO_WEB, 1);
        let mut pr = tracked(REPO_WEB, 1, 0);
        pr.collapsed = true;
        let state = state_with(vec![pr]);
        let o = obs();

        let result = run_with_lookup(
            &state,
            &o,
            &key,
            LookupResult::Found(Box::new(with_state(
                api_pr(REPO_WEB, 1, 9),
                PullRequestState::Declined,
            ))),
        );

        let pr = &result.state.prs[&key];
        assert_eq!(pr.state, CardState::Declined);
        assert!(pr.collapsed, "conserva el colapso");
        assert_eq!(pr.updated_on, at(9));
        assert_eq!(
            result.events,
            vec![TrackerEvent::Declined {
                key: key.clone(),
                title: "PR 1".into()
            }]
        );
        assert!(pending_lookups(&result.state, &o).is_empty());
        let again = run(&result.state, &o);
        assert_eq!(again.state.prs[&key].state, CardState::Declined);
        assert!(again.events.is_empty());
    }

    #[test]
    fn reemplazado_se_muestra_como_cerrado() {
        let key = pr_key(REPO_WEB, 1);
        let state = state_with(vec![tracked(REPO_WEB, 1, 0)]);

        let result = run_with_lookup(
            &state,
            &obs(),
            &key,
            LookupResult::Found(Box::new(with_state(
                api_pr(REPO_WEB, 1, 9),
                PullRequestState::Superseded,
            ))),
        );

        assert_eq!(result.state.prs[&key].state, CardState::Superseded);
    }

    #[test]
    fn oculto_y_rechazado_se_elimina_sin_mostrarse() {
        let key = pr_key(REPO_WEB, 1);
        let state = state_with(vec![hidden(tracked(REPO_WEB, 1, 0), 0, &[], 0)]);

        let result = run_with_lookup(
            &state,
            &obs(),
            &key,
            LookupResult::Found(Box::new(with_state(
                api_pr(REPO_WEB, 1, 9),
                PullRequestState::Declined,
            ))),
        );

        assert!(result.state.prs.is_empty());
        assert_eq!(result.events, vec![TrackerEvent::Removed { key }]);
    }

    #[test]
    fn solo_se_conservan_las_cerradas_mas_recientes() {
        let prs = (1..=(MAX_CLOSED_CARDS as u64 + 2))
            .map(|id| {
                let mut pr = tracked(REPO_WEB, id, id as i64);
                pr.state = CardState::Declined;
                pr
            })
            .collect();
        let state = state_with(prs);

        let result = run(&state, &obs());

        assert_eq!(result.state.prs.len(), MAX_CLOSED_CARDS);
        assert!(!result.state.prs.contains_key(&pr_key(REPO_WEB, 1)));
        assert!(!result.state.prs.contains_key(&pr_key(REPO_WEB, 2)));
        assert_eq!(
            result.events,
            vec![
                TrackerEvent::Removed {
                    key: pr_key(REPO_WEB, 1)
                },
                TrackerEvent::Removed {
                    key: pr_key(REPO_WEB, 2)
                },
            ]
        );
    }

    // --- Fila: dejo de ser revisor y no soy autor ---

    #[test]
    fn si_sigue_abierto_pero_ya_no_aparece_se_elimina() {
        let key = pr_key(REPO_WEB, 1);
        let state = state_with(vec![tracked(REPO_WEB, 1, 0)]);

        let result = run_with_lookup(
            &state,
            &obs(),
            &key,
            LookupResult::Found(Box::new(api_pr(REPO_WEB, 1, 9))),
        );

        assert!(result.state.prs.is_empty());
        assert_eq!(result.events, vec![TrackerEvent::Removed { key }]);
    }

    #[test]
    fn sin_acceso_se_elimina() {
        let key = pr_key(REPO_WEB, 1);
        let state = state_with(vec![tracked(REPO_WEB, 1, 0)]);

        let result = run_with_lookup(&state, &obs(), &key, LookupResult::Gone);

        assert!(result.state.prs.is_empty());
    }

    #[test]
    fn si_la_consulta_falla_queda_como_estaba() {
        let key = pr_key(REPO_WEB, 1);
        let state = state_with(vec![tracked(REPO_WEB, 1, 0)]);
        let o = obs();

        assert_eq!(
            pending_lookups(&state, &o),
            vec![Lookup {
                key,
                workspace: "acme".into(),
                repo_slug: "web".into(),
                id: 1
            }]
        );
        let result = run(&state, &o);

        assert_eq!(result.state.prs, state.prs);
        assert!(result.events.is_empty());
    }

    // --- Fila: repo des-configurado (y no soy autor) ---

    #[test]
    fn repo_des_configurado_se_elimina_sin_consultar() {
        let key = pr_key(REPO_API, 1);
        let mut pr = tracked(REPO_API, 1, 0);
        pr.repo_full_name = "acme/api".into();
        let state = state_with(vec![pr]);
        let o = obs();

        assert!(pending_lookups(&state, &o).is_empty());
        let result = run(&state, &o);

        assert!(result.state.prs.is_empty());
        assert_eq!(result.events, vec![TrackerEvent::Removed { key }]);
    }

    #[test]
    fn repo_des_configurado_siendo_autor_queda_como_autor() {
        let key = pr_key(REPO_API, 1);
        let mut pr = tracked(REPO_API, 1, 0);
        pr.is_author = true;
        let state = state_with(vec![pr]);
        let mut o = obs();
        o.authored.push(mine(api_pr(REPO_API, 1, 0)));

        let result = run(&state, &o);

        let pr = &result.state.prs[&key];
        assert!(pr.is_author && !pr.is_reviewer);
    }

    // --- Cobertura parcial (G3) ---

    #[test]
    fn si_falla_el_listado_del_repo_no_se_consulta_ni_se_elimina() {
        let state = state_with(vec![tracked(REPO_WEB, 1, 0)]);
        let mut o = obs();
        o.failed_repos.insert(REPO_WEB.into());

        assert!(pending_lookups(&state, &o).is_empty());
        let result = run(&state, &o);

        assert_eq!(result.state.prs, state.prs);
        assert!(result.events.is_empty());
    }

    #[test]
    fn si_falla_el_listado_del_workspace_mis_prs_se_conservan() {
        let mut pr = tracked(REPO_API, 1, 0);
        pr.repo_full_name = "acme/api".into();
        pr.is_author = true;
        pr.is_reviewer = false;
        let state = state_with(vec![pr]);
        let mut o = obs();
        o.failed_workspaces.insert("acme".into());

        assert!(pending_lookups(&state, &o).is_empty());
        assert_eq!(run(&state, &o).state.prs, state.prs);
    }

    #[test]
    fn full_name_invalido_se_elimina_sin_consultar() {
        let mut pr = tracked(REPO_WEB, 1, 0);
        pr.repo_full_name = "acme/../x".into();
        let state = state_with(vec![pr]);
        let o = obs();

        assert!(pending_lookups(&state, &o).is_empty());
        assert!(run(&state, &o).state.prs.is_empty());
    }

    // --- Builds ---

    #[test]
    fn builds_se_refrescan_si_es_nuevo_cambio_o_esta_en_curso() {
        let mut in_progress = tracked(REPO_WEB, 2, 0);
        in_progress.build = BuildSummary::InProgress;
        let state = state_with(vec![tracked(REPO_WEB, 1, 0), in_progress]);

        assert!(!needs_build_refresh(&state, &api_pr(REPO_WEB, 1, 0)));
        assert!(needs_build_refresh(&state, &api_pr(REPO_WEB, 1, 1)));
        assert!(needs_build_refresh(&state, &api_pr(REPO_WEB, 2, 0)));
        assert!(needs_build_refresh(&state, &api_pr(REPO_WEB, 3, 0)));
    }

    #[test]
    fn el_build_anterior_se_conserva_si_no_se_refresco() {
        let key = pr_key(REPO_WEB, 1);
        let mut pr = tracked(REPO_WEB, 1, 0);
        pr.build = BuildSummary::Successful;
        let state = state_with(vec![pr]);
        let mut o = obs();
        o.reviewing.push(api_pr(REPO_WEB, 1, 0));

        let kept = run(&state, &o);
        let refreshed = reconcile(
            &state,
            &o,
            &HashMap::new(),
            &HashMap::from([(key.clone(), BuildSummary::Failed)]),
        );

        assert_eq!(kept.state.prs[&key].build, BuildSummary::Successful);
        assert_eq!(refreshed.state.prs[&key].build, BuildSummary::Failed);
        assert_eq!(refreshed.events, vec![TrackerEvent::Updated { key }]);
    }

    fn status(state: BuildState, key: &str, minutes: i64) -> CommitStatus {
        CommitStatus {
            state,
            key: Some(key.into()),
            updated_on: Some(at(minutes)),
        }
    }

    #[test]
    fn resumen_de_builds_por_prioridad_y_ultimo_de_cada_key() {
        assert_eq!(summarize_builds(&[]), BuildSummary::None);
        assert_eq!(
            summarize_builds(&[status(BuildState::Unknown, "a", 0)]),
            BuildSummary::None
        );
        assert_eq!(
            summarize_builds(&[
                status(BuildState::Successful, "a", 0),
                status(BuildState::InProgress, "b", 0),
            ]),
            BuildSummary::InProgress
        );
        assert_eq!(
            summarize_builds(&[
                status(BuildState::InProgress, "b", 0),
                status(BuildState::Failed, "a", 0),
            ]),
            BuildSummary::Failed
        );
        // El build "a" falló y después pasó: cuenta el último.
        assert_eq!(
            summarize_builds(&[
                status(BuildState::Failed, "a", 0),
                status(BuildState::Successful, "a", 5),
            ]),
            BuildSummary::Successful
        );
        assert_eq!(
            summarize_builds(&[status(BuildState::Stopped, "a", 0)]),
            BuildSummary::Stopped
        );
    }
}
```

**Por qué:** Toda la tabla de reglas como funciones puras, con un test por fila más los casos de cobertura parcial, consultas fallidas, builds y tope de cerradas.

### Paso 9: `tracker/view.rs` (nuevo)

**Archivo:** `src-tauri/src/tracker/view.rs`
**Líneas:** 1-258 (nuevo)
**Resuelve:** G8 (T9)

**DESPUÉS (archivo completo):**

```rust
//! Tarjetas que ve el frontend (`PrCard` del contrato). El frontend solo las presenta:
//! filtrado y orden se deciden acá.

use chrono::{DateTime, Utc};
use serde::Serialize;

use super::model::{BuildSummary, CardState, PrKey, Role, TrackedPr, TrackerState};
use super::reconcile::display_name_or_default;

/// Aprobaciones de una tarjeta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Approvals {
    /// Revisores que aprobaron.
    pub approved: u32,
    /// Revisores asignados.
    pub reviewers: u32,
}

/// Una tarjeta del widget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrCard {
    /// Clave estable (la que reciben `set_collapsed`, `remove_pr` y `open_pr`).
    pub key: PrKey,
    /// Número del PR.
    pub id: u64,
    /// `"{workspace}/{slug}"`.
    pub repo_full_name: String,
    /// Título.
    pub title: String,
    /// Nombre del autor.
    pub author_name: String,
    /// Iniciales del autor (no se cargan avatares remotos).
    pub author_initials: String,
    /// Roles del usuario: `author`, `reviewer` o ambos, en ese orden.
    pub roles: Vec<Role>,
    /// Rama de origen.
    pub source_branch: String,
    /// Rama de destino.
    pub destination_branch: String,
    /// Si es borrador.
    pub draft: bool,
    /// Estado.
    pub state: CardState,
    /// Aprobaciones.
    pub approvals: Approvals,
    /// Nombres de quienes piden cambios.
    pub changes_requested_by: Vec<String>,
    /// Resumen de builds.
    pub build: BuildSummary,
    /// Comentarios.
    pub comment_count: u32,
    /// Tareas abiertas.
    pub task_count: u32,
    /// Última actualización.
    pub updated_on: DateTime<Utc>,
    /// Si está colapsada.
    pub collapsed: bool,
}

/// Tarjetas visibles (sin las ocultas): abiertas por `updated_on` descendente y cerradas al
/// final, también por `updated_on` descendente; la clave desempata.
pub fn cards(state: &TrackerState) -> Vec<PrCard> {
    let mut visible: Vec<&TrackedPr> = state
        .prs
        .values()
        .filter(|pr| pr.hidden.is_none())
        .collect();
    visible.sort_by(|a, b| {
        a.state
            .is_closed()
            .cmp(&b.state.is_closed())
            .then_with(|| b.updated_on.cmp(&a.updated_on))
            .then_with(|| a.key().cmp(&b.key()))
    });
    visible.into_iter().map(card).collect()
}

fn card(pr: &TrackedPr) -> PrCard {
    let reviewers = pr.participants.iter().filter(|p| p.reviewer);
    let approvals = Approvals {
        approved: count(reviewers.clone().filter(|p| p.approved)),
        reviewers: count(reviewers),
    };
    let mut roles = Vec::new();
    if pr.is_author {
        roles.push(Role::Author);
    }
    if pr.is_reviewer {
        roles.push(Role::Reviewer);
    }
    let author_name = display_name_or_default(&pr.author_name);
    PrCard {
        key: pr.key(),
        id: pr.id,
        repo_full_name: pr.repo_full_name.clone(),
        title: pr.title.clone(),
        author_initials: initials(&pr.author_name),
        author_name,
        roles,
        source_branch: pr.source_branch.clone(),
        destination_branch: pr.destination_branch.clone(),
        draft: pr.draft,
        state: pr.state,
        approvals,
        changes_requested_by: pr
            .participants
            .iter()
            .filter(|p| p.changes_requested)
            .map(|p| display_name_or_default(&p.display_name))
            .collect(),
        build: pr.build,
        comment_count: pr.comment_count,
        task_count: pr.task_count,
        updated_on: pr.updated_on,
        collapsed: pr.collapsed,
    }
}

fn count<T>(items: impl Iterator<Item = T>) -> u32 {
    u32::try_from(items.count()).unwrap_or(u32::MAX)
}

/// Hasta dos iniciales en mayúscula (primera letra de las dos primeras palabras); `?` si
/// no hay nombre.
pub fn initials(name: &str) -> String {
    let result: String = name
        .split_whitespace()
        .filter_map(|word| word.chars().find(|c| c.is_alphanumeric()))
        .take(2)
        .flat_map(char::to_uppercase)
        .collect();
    if result.is_empty() {
        "?".to_owned()
    } else {
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tracker::model::test_support::{CARLA, REPO_WEB, at, state_with, tracked};
    use crate::tracker::model::{HiddenInfo, ParticipantInfo, pr_key};

    fn participant(name: &str, reviewer: bool, approved: bool, changes: bool) -> ParticipantInfo {
        ParticipantInfo {
            uuid: Some(CARLA.into()),
            display_name: name.into(),
            reviewer,
            approved,
            changes_requested: changes,
            participated_on: Some(at(0)),
        }
    }

    #[test]
    fn iniciales() {
        assert_eq!(initials("Ana Pérez"), "AP");
        assert_eq!(initials("bruno"), "B");
        assert_eq!(initials("  carla  de la  Ruiz "), "CD");
        assert_eq!(initials("élida ñandú"), "ÉÑ");
        assert_eq!(initials(""), "?");
        assert_eq!(initials("   "), "?");
        assert_eq!(initials("(bot)"), "B");
    }

    #[test]
    fn ordena_abiertas_por_fecha_y_cerradas_al_final_sin_ocultas() {
        let older = tracked(REPO_WEB, 1, 10);
        let newer = tracked(REPO_WEB, 2, 20);
        let mut closed = tracked(REPO_WEB, 3, 30);
        closed.state = CardState::Declined;
        let mut hidden = tracked(REPO_WEB, 4, 40);
        hidden.hidden = Some(HiddenInfo {
            pr_updated_on: at(40),
            changes_requested_by: Vec::new(),
            hidden_at: at(40),
        });
        let state = state_with(vec![older, newer, closed, hidden]);

        let keys: Vec<PrKey> = cards(&state).into_iter().map(|card| card.key).collect();

        assert_eq!(
            keys,
            vec![
                pr_key(REPO_WEB, 2),
                pr_key(REPO_WEB, 1),
                pr_key(REPO_WEB, 3)
            ]
        );
    }

    #[test]
    fn empate_de_fecha_se_desempata_por_clave() {
        let state = state_with(vec![tracked(REPO_WEB, 2, 0), tracked(REPO_WEB, 1, 0)]);

        let keys: Vec<PrKey> = cards(&state).into_iter().map(|card| card.key).collect();

        assert_eq!(keys, vec![pr_key(REPO_WEB, 1), pr_key(REPO_WEB, 2)]);
    }

    #[test]
    fn aprobaciones_roles_y_pedidos_de_cambios() {
        let mut pr = tracked(REPO_WEB, 1, 0);
        pr.is_author = true;
        pr.is_reviewer = true;
        pr.participants = vec![
            participant("Ana", true, true, false),
            participant("Carla Ruiz", true, false, true),
            participant("", true, false, true),
            // Aprobó sin ser revisor: no cuenta.
            participant("Dani", false, true, false),
        ];
        let state = state_with(vec![pr]);

        let card = cards(&state).remove(0);

        assert_eq!(
            card.approvals,
            Approvals {
                approved: 1,
                reviewers: 3
            }
        );
        assert_eq!(card.roles, vec![Role::Author, Role::Reviewer]);
        assert_eq!(
            card.changes_requested_by,
            vec!["Carla Ruiz".to_owned(), "Usuario desconocido".to_owned()]
        );
        assert_eq!(card.author_initials, "BD");
    }

    #[test]
    fn se_serializa_segun_el_contrato() {
        let mut pr = tracked(REPO_WEB, 1, 0);
        pr.author_name = String::new();
        let state = state_with(vec![pr]);

        let json = serde_json::to_value(cards(&state)).unwrap();

        let card = &json[0];
        assert_eq!(card["key"], pr_key(REPO_WEB, 1));
        assert_eq!(card["repoFullName"], "acme/web");
        assert_eq!(card["authorName"], "Usuario desconocido");
        assert_eq!(card["authorInitials"], "?");
        assert_eq!(card["roles"], serde_json::json!(["reviewer"]));
        assert_eq!(card["state"], "OPEN");
        assert_eq!(card["build"], "NONE");
        assert_eq!(
            card["approvals"],
            serde_json::json!({"approved": 0, "reviewers": 0})
        );
        assert_eq!(card["updatedOn"], "2026-12-09T12:00:00Z");
        assert_eq!(card["collapsed"], false);
        assert!(card.get("url").is_none(), "la URL no cruza al frontend");
    }
}
```

**Por qué:** Tarjetas del contrato `PrCard`: sin ocultas, orden estable, aprobaciones, roles, iniciales; la URL no cruza al frontend (`open_pr` la busca por clave en Rust).

### Paso 10: `tracker/store.rs` (nuevo)

**Archivo:** `src-tauri/src/tracker/store.rs`
**Líneas:** 1-185 (nuevo)
**Resuelve:** G7 (T8)

**DESPUÉS (archivo completo):**

```rust
//! `tracker.json` en el directorio de datos de la app: carga tolerante (si está dañado se
//! respalda en `tracker.json.bak`), escritura atómica y nunca se sobrescribe un archivo
//! que existía pero no se pudo leer.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::model::TrackerState;
use crate::error::{AppError, AppResult};
use crate::fs_util::{self, JsonFile};

/// Estado del tracker compartido entre el poller y los comandos.
#[derive(Debug)]
pub struct TrackerStore {
    path: PathBuf,
    current: Mutex<TrackerState>,
    /// El archivo existía pero no se pudo leer al iniciar: no se sobrescribe.
    unreadable: bool,
}

impl TrackerStore {
    /// Carga el estado de `path`. Nunca falla: si no existe o está dañado, arranca vacío.
    pub fn load(path: PathBuf) -> Self {
        let (current, unreadable) =
            match fs_util::read_json(&path, "el estado de las tarjetas", TrackerState::validate) {
                JsonFile::Loaded(state) => (state, false),
                JsonFile::Missing => (TrackerState::default(), false),
                JsonFile::Unreadable => (TrackerState::default(), true),
            };
        Self {
            path,
            current: Mutex::new(current),
            unreadable,
        }
    }

    /// Copia del estado actual.
    pub fn snapshot(&self) -> TrackerState {
        self.lock().clone()
    }

    /// Aplica `change` sobre una copia; si cambió algo, la guarda en disco y recién
    /// entonces reemplaza el estado en memoria. Si `change` o la escritura fallan, no
    /// cambia nada. Si no cambió nada, no escribe.
    pub fn update<R>(
        &self,
        change: impl FnOnce(&mut TrackerState) -> AppResult<R>,
    ) -> AppResult<R> {
        if self.unreadable {
            return Err(AppError::StateIo(
                "no se pudo leer el estado guardado al iniciar; reiniciá la app para no sobrescribirlo"
                    .to_owned(),
            ));
        }
        let mut current = self.lock();
        let mut next = current.clone();
        let result = change(&mut next)?;
        if next != *current {
            fs_util::write_json_atomic(&self.path, &next)
                .map_err(|err| AppError::StateIo(err.to_string()))?;
            *current = next;
        }
        Ok(result)
    }

    fn lock(&self) -> MutexGuard<'_, TrackerState> {
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::tracker::model::test_support::{REPO_WEB, at, state_with, tracked};
    use crate::tracker::model::{TRACKER_FILE, pr_key};

    fn tracker_path() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data").join(TRACKER_FILE);
        (dir, path)
    }

    #[test]
    fn sin_archivo_arranca_vacio_y_no_lo_crea() {
        let (_dir, path) = tracker_path();

        let store = TrackerStore::load(path.clone());

        assert_eq!(store.snapshot(), TrackerState::default());
        assert!(!path.exists());
    }

    #[test]
    fn guarda_y_vuelve_a_cargar() {
        let (_dir, path) = tracker_path();
        let store = TrackerStore::load(path.clone());
        let expected = state_with(vec![tracked(REPO_WEB, 1, 0)]);

        store
            .update(|state| {
                *state = expected.clone();
                Ok(())
            })
            .unwrap();
        store
            .update(|state| state.set_collapsed(&pr_key(REPO_WEB, 1), true))
            .unwrap();

        let reloaded = TrackerStore::load(path).snapshot();
        assert!(reloaded.prs[&pr_key(REPO_WEB, 1)].collapsed);
        assert_eq!(reloaded.prs.len(), 1);
    }

    #[test]
    fn si_no_cambia_nada_no_escribe() {
        let (_dir, path) = tracker_path();
        let store = TrackerStore::load(path.clone());

        store.update(|_| Ok(())).unwrap();

        assert!(!path.exists());
    }

    #[test]
    fn si_el_cambio_falla_no_cambia_nada() {
        let (_dir, path) = tracker_path();
        let store = TrackerStore::load(path.clone());

        let err = store
            .update(|state| state.remove("no-existe#1", at(0)))
            .unwrap_err();

        assert_eq!(err.code(), "invalid_input");
        assert!(!path.exists());
    }

    #[test]
    fn archivo_danado_se_respalda() {
        let (_dir, path) = tracker_path();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, r#"{"version": 99}"#).unwrap();

        let store = TrackerStore::load(path.clone());

        assert_eq!(store.snapshot(), TrackerState::default());
        assert!(path.with_extension("json.bak").exists());
    }

    #[test]
    fn archivo_ilegible_no_se_sobrescribe() {
        let (_dir, path) = tracker_path();
        fs::create_dir_all(&path).unwrap();

        let store = TrackerStore::load(path.clone());
        let err = store
            .update(|state| {
                state.synced_once = true;
                Ok(())
            })
            .unwrap_err();

        assert_eq!(err.code(), "state_io");
        assert!(path.is_dir());
    }

    #[test]
    fn si_no_se_puede_escribir_no_cambia_la_memoria() {
        let dir = tempfile::tempdir().unwrap();
        let blocker = dir.path().join("bloqueo");
        fs::write(&blocker, "").unwrap();
        let store = TrackerStore::load(blocker.join(TRACKER_FILE));

        let err = store
            .update(|state| {
                state.synced_once = true;
                Ok(())
            })
            .unwrap_err();

        assert_eq!(err.code(), "state_io");
        assert!(!store.snapshot().synced_once);
    }
}
```

**Por qué:** `TrackerStore` igual que `SettingsState`: carga tolerante, no sobrescribe un archivo ilegible, escribe solo si cambió algo (el poller corre cada pocos minutos) y nunca deja la memoria distinta del disco.

### Paso 11: Declarar `fs_util` y `tracker`

**Archivo:** `src-tauri/src/lib.rs`
**Líneas:** 3-16
**Resuelve:** G16

**Cambio 1** (líneas 3-15 del archivo actual)

**ANTES:**

```rust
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
```

**DESPUÉS:**

```rust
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
```


**Por qué:** `tracker` se conecta al poller y a los comandos en el Hito 4; hasta entonces lleva `#[allow(dead_code)]` como `bitbucket` y `credentials`.

### Paso 12: Documentar reglas y API del tracker

**Archivo:** `docs/arquitectura.md`
**Líneas:** flujo del poller (paso 5), tabla de reglas, persistencia
**Resuelve:** G17, G3, G4

**Cambio 1** (líneas 206-210 del archivo actual)

**ANTES:**

```markdown
4. **Builds**: `GET .../statuses` solo para PRs nuevos, con `updated_on` cambiado o con algún status `INPROGRESS`.
   Todas las requests reenvían el `ETag` guardado (`If-None-Match`); un `304` reutiliza la respuesta cacheada (validado).
5. **Desaparecidos**: un PR seguido que ya no aparece como `OPEN` → `GET .../pullrequests/{id}` una vez:
   - `MERGED` → se elimina del estado (R7).
   - `DECLINED` / `SUPERSEDED` → queda como tarjeta cerrada "Rechazado", sin volver a consultarse (R7).
```

**DESPUÉS:**

```markdown
4. **Builds**: `GET .../statuses` solo para PRs nuevos, con `updated_on` cambiado o con algún status `INPROGRESS`.
   Todas las requests reenvían el `ETag` guardado (`If-None-Match`); un `304` reutiliza la respuesta cacheada (validado).
5. **Desaparecidos**: un PR seguido que ya no aparece como `OPEN` → `GET .../pullrequests/{id}` una vez. Solo cuenta como desaparecido si respondieron **todas** las fuentes que podían traerlo (el listado de su workspace si soy autor, el de su repo si soy revisor): si alguna falló, queda como estaba y no se consulta. Si la consulta falla (red, 5xx, 429), también queda como estaba y se reintenta en el ciclo siguiente. Si no se pudo obtener la lista de workspaces, el ciclo no reconcilia.
   - `MERGED` → se elimina del estado (R7).
   - `DECLINED` / `SUPERSEDED` → queda como tarjeta cerrada "Rechazado", sin volver a consultarse (R7).
```

**Cambio 2** (líneas 228-243 del archivo actual)

**ANTES:**

```markdown
Clave de un PR: `"{repository.uuid}#{id}"` (estable ante renombres de repo).

| Situación                                                                                                                                                          | Resultado                                                                           |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------- |
| PR abierto, soy autor y/o revisor                                                                                                                                  | Tarjeta visible (rol: Autor / Revisor / ambos)                                      |
| Usuario colapsa                                                                                                                                                    | `collapsed=true` persistido; tarjeta en una línea                                   |
| Usuario quita (tras confirmar)                                                                                                                                     | `hidden = { at, changesRequestedBy: [uuids con changes_requested en ese momento] }` |
| PR oculto y aparece un participante con `changes_requested` que **no estaba** en `changesRequestedBy`, **o** cuyo `participated_on` es **posterior** a `hidden.at` | Se borra `hidden` → **reaparece** (R6), evento `Reappeared`                         |
| `MERGED`                                                                                                                                                           | Se elimina del estado (aunque estuviera oculto)                                     |
| `DECLINED` / `SUPERSEDED`                                                                                                                                          | Tarjeta cerrada "Rechazado"; al quitarla se elimina definitivamente                 |
| Dejo de ser revisor y no soy autor                                                                                                                                 | Se elimina                                                                          |
| Repo des-configurado (y no soy autor)                                                                                                                              | Se elimina                                                                          |

Orden de tarjetas: abiertas por `updated_on` descendente; cerradas (rechazadas) al final.

### Contrato frontend ↔ backend
```

**DESPUÉS:**

```markdown
Clave de un PR: `"{repository.uuid}#{id}"` (estable ante renombres de repo).

| Situación                                                                                                                                                                                   | Resultado                                                                                                                                                   |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------- |
| PR abierto, soy autor y/o revisor                                                                                                                                                           | Tarjeta visible (rol: Autor / Revisor / ambos)                                                                                                              |
| Usuario colapsa                                                                                                                                                                             | `collapsed=true` persistido; tarjeta en una línea                                                                                                           |
| Usuario quita (tras confirmar)                                                                                                                                                              | `hidden = { prUpdatedOn, changesRequestedBy: [uuids con changes_requested en ese momento], hiddenAt }`                                                      |
| PR oculto y aparece un participante (que no soy yo) con `changes_requested` que **no estaba** en `changesRequestedBy`, **o** cuyo `participated_on` es **posterior** a `hidden.prUpdatedOn` | Se borra `hidden` → **reaparece** expandido (R6), evento `Reappeared`                                                                                       |
| `MERGED`                                                                                                                                                                                    | Se elimina del estado (aunque estuviera oculto)                                                                                                             |
| `DECLINED` / `SUPERSEDED`                                                                                                                                                                   | Tarjeta cerrada "Rechazado"; al quitarla se elimina definitivamente. Si estaba oculto, se elimina sin mostrarse. Se conservan las 50 cerradas más recientes |
| Dejo de ser revisor y no soy autor                                                                                                                                                          | Se elimina                                                                                                                                                  |
| Repo des-configurado (y no soy autor)                                                                                                                                                       | Se elimina                                                                                                                                                  |

Orden de tarjetas: abiertas por `updated_on` descendente; cerradas (rechazadas) al final.

La reaparición compara contra el `updated_on` que tenía el PR al quitarlo, que es **reloj de Bitbucket** (validado: pedir cambios actualiza `updated_on` y el `participated_on` de quien los pidió coincide con él). Así no depende del reloj de la PC: con el reloj atrasado, un pedido que ya existía al quitar no lo hace reaparecer, y con el reloj adelantado no se pierde uno nuevo. `hiddenAt` (reloj local) es solo informativo.

**API del tracker para el poller** (`src-tauri/src/tracker/`, todo puro salvo `store`):

1. `pending_lookups(&estado, &observación)` → PRs a consultar en detalle. La observación lleva los listados, los repos seguidos y qué fuentes fallaron (`failed_workspaces`, `failed_repos`).
2. `needs_build_refresh(&estado, &pr)` y `summarize_builds(&statuses)` → builds a refrescar y su resumen.
3. `reconcile(&estado, &observación, &consultas, &builds)` → estado nuevo + eventos (`Added`, `Updated`, `ChangesRequested`, `Reappeared`, `Merged`, `Declined`, `Removed`). `synced_once` indica si ya hubo un primer ciclo (el primero trae todo como `Added`).
4. `TrackerStore::update` persiste (solo si cambió algo) y `view::cards(&estado)` arma las tarjetas.

### Contrato frontend ↔ backend
```

**Cambio 3** (líneas 302-310 del archivo actual)

**ANTES:**

```markdown
### Persistencia

| Dato                                                                                      | Dónde                                                          | Formato                                                                                                          |
| ----------------------------------------------------------------------------------------- | -------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| Token                                                                                     | Llavero del SO (`keyring`), servicio = identificador de la app | Secreto                                                                                                          |
| Configuración (repos, intervalo, capa, autostart, fecha de vencimiento del token, cuenta) | `settings.json` en el directorio de config de la app           | JSON con `version`, escritura atómica (tmp + rename); si está dañado → `settings.json.bak` y valores por defecto |
| Estado del tracker (colapsados, ocultos, rechazados, cache `updated_on`)                  | `tracker.json` en el directorio de datos de la app             | JSON con `version`, escritura atómica (tmp + rename)                                                             |

Se usa `serde_json` directo desde Rust (sin `tauri-plugin-store`); el frontend **no tiene acceso a archivos**: todo cambio pasa por comandos que validan. El token se guarda en el llavero con servicio `io.github.ferrna.prwidget` y cuenta `bitbucket-api-token`.
```

**DESPUÉS:**

```markdown
### Persistencia

| Dato                                                                                      | Dónde                                                          | Formato                                                                                                                                                      |
| ----------------------------------------------------------------------------------------- | -------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Token                                                                                     | Llavero del SO (`keyring`), servicio = identificador de la app | Secreto                                                                                                                                                      |
| Configuración (repos, intervalo, capa, autostart, fecha de vencimiento del token, cuenta) | `settings.json` en el directorio de config de la app           | JSON con `version`, escritura atómica (tmp + rename); si está dañado → `settings.json.bak` y valores por defecto                                             |
| Estado del tracker (colapsados, ocultos, rechazados, cache `updated_on`)                  | `tracker.json` en el directorio de datos de la app             | JSON con `version`, escritura atómica (tmp + rename); si está dañado → `tracker.json.bak` y estado vacío; si existe pero no se puede leer, no se sobrescribe |

Se usa `serde_json` directo desde Rust (sin `tauri-plugin-store`); el frontend **no tiene acceso a archivos**: todo cambio pasa por comandos que validan. El token se guarda en el llavero con servicio `io.github.ferrna.prwidget` y cuenta `bitbucket-api-token`.
```


**Por qué:** La documentación describía `hidden.at` con el reloj local y no mencionaba la cobertura parcial; además el Hito 4 necesita la API del tracker documentada.

### Paso 13: Verificación

**Archivo:** ninguno (comandos)
**Resuelve:** todos (comprobación)

```powershell
Set-Location src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test fs_util:: ; cargo test settings:: ; cargo test tracker:: ; cargo test bitbucket::models
```

```bash
pnpm exec prettier --check docs plans
git grep --untracked -n -i -I -E -f <patrones privados fuera del repo> -- .
```

**Por qué:** solo los tests de lo modificado; la suite completa se corre una vez al final del hito.

## Orden de ejecución

1. Paso 1 (`error.rs`): sin dependencias; lo usa el paso 10.
2. Paso 2 (`fs_util.rs`) y paso 11 en su parte de `mod fs_util;` (el módulo tiene que estar declarado para compilar).
3. Paso 3 (`settings.rs`): depende del 2. Correr `cargo test settings::` acá: el refactor no debe cambiar ningún resultado.
4. Pasos 4 y 5 (`split_full_name`): el 5 depende del 4.
5. Pasos 6 a 10 (`tracker/`): `model` primero (lo usan todos), después `reconcile` (usa `split_full_name`), `view` (usa `display_name_or_default` de `reconcile`) y `store` (usa `fs_util` y `StateIo`).
6. Paso 11 (`lib.rs`, `mod tracker;`).
7. Paso 12 (documentación).
8. Paso 13 (verificación).

## Cobertura de gaps

| Gap | Descripción | Paso(s) | Estado |
|---|---|---|---|
| G1 | Modelo de estado | 6, 7 | Cubierto |
| G2 | Reconciliación de la tabla de reglas | 8 (un test por fila) | Cubierto |
| G3 | Cobertura parcial | 8 (`missing_disposition`, tests `si_falla_el_listado_*`), 12 | Cubierto |
| G4 | Reaparición con reloj del servidor | 7 (`HiddenInfo.pr_updated_on`), 8 (`is_reappear_trigger`, test con reloj desfasado), 12 | Cubierto |
| G5 | Consultas de detalle en dos pasos | 8 (`pending_lookups`, `LookupResult`, consulta fallida = sin cambios) | Cubierto |
| G6 | Builds: cuándo refrescar y resumen | 8 (`needs_build_refresh`, `summarize_builds` con el último status por `key`) | Cubierto |
| G7 | Persistencia de `tracker.json` sin duplicar código | 1, 2, 3, 10 | Cubierto |
| G8 | Vista `PrCard` | 9 | Cubierto |
| G9 | Eventos de dominio exactos | 7 (`TrackerEvent`), 8 (sin `Updated` si no cambió, `ChangesRequested` una sola vez) | Cubierto |
| G10 | Acciones del usuario | 7 (`set_collapsed`, `remove`) | Cubierto |
| G11 | Roles y deduplicación | 8 (`observed`, roles por listado o por `author`/`participants`) | Cubierto |
| G12 | Estado desconocido, `full_name` inválido, 403/404 | 4, 5, 8 | Cubierto |
| G13 | Oculto + rechazado | 8 (`apply_closed`, test `oculto_y_rechazado_*`) | Cubierto |
| G14 | Tope de cerradas | 7 (`MAX_CLOSED_CARDS`), 8 (`enforce_closed_cap`) | Cubierto |
| G15 | Reaparece expandido | 8 | Cubierto |
| G16 | `dead_code` hasta el Hito 4 | 11 | Cubierto |
| G17 | Documentación | 12 | Cubierto |
| G18 | Primer ciclo (`synced_once`) | 7, 8 | Cubierto (la decisión de silenciar el primer ciclo es del poller/notificaciones; queda documentada) |

## Checklist de verificación post-implementación

- [ ] `cargo fmt --check` y `cargo clippy --all-targets -- -D warnings` sin errores.
- [ ] `cargo test settings::` pasa sin cambios en los asserts (el refactor no cambia comportamiento).
- [ ] `cargo test tracker::` y `cargo test fs_util::` pasan.
- [ ] Cada archivo modificado se leyó completo antes de editarlo.
- [ ] Sin imports sin usar ni `TODO`/`FIXME`.
- [ ] Los tests usan solo datos inventados (`acme`, uuids `{00000000-…}`).
- [ ] La URL del PR no aparece en `PrCard`.
- [ ] Barrido de datos privados limpio.
- [ ] Prettier ok en `docs/` y `plans/`.
