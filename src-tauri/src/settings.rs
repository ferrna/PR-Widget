//! Configuración no secreta de la app: `settings.json` en el directorio de
//! configuración de la app.
//!
//! - Se valida al cargar y antes de guardar.
//! - Se escribe de forma atómica (archivo temporal + `rename`).
//! - Si el archivo está dañado o es de una versión desconocida, se respalda en
//!   `settings.json.bak` y se arranca con los valores por defecto.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::bitbucket::{validate_slug, validate_uuid};
use crate::error::{AppError, AppResult};
use crate::fs_util::{self, JsonFile};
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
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

/// Qué notificaciones del sistema se muestran. Todo encendido por defecto; un archivo
/// guardado antes de que existieran carga los valores por defecto.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct NotificationPrefs {
    /// Interruptor general.
    pub enabled: bool,
    /// Me piden revisar (PR nuevo, listo para revisar o que reaparece).
    pub review_requested: bool,
    /// Piden cambios en un PR mío.
    pub changes_requested: bool,
    /// Un PR mío se mergeó o se rechazó.
    pub closed: bool,
    /// Sonido con los avisos (uno por ciclo).
    pub sound: bool,
}

impl Default for NotificationPrefs {
    fn default() -> Self {
        Self {
            enabled: true,
            review_requested: true,
            changes_requested: true,
            closed: true,
            sound: true,
        }
    }
}

/// Posición del widget elegida por el usuario al arrastrarlo: esquina superior izquierda
/// de la ventana, en píxeles físicos. No cruza el IPC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WidgetPosition {
    /// Coordenada horizontal (puede ser negativa con varios monitores).
    pub x: i32,
    /// Coordenada vertical.
    pub y: i32,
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
    /// Sin uso: el inicio con el sistema lo informa el sistema (ver
    /// `commands::get_autostart`). Se conserva para no cambiar el esquema del archivo.
    pub autostart: bool,
    /// Vencimiento del token que indicó el usuario (la API no lo informa).
    pub token_expires_on: Option<NaiveDate>,
    /// Cuenta del token guardado.
    pub account: Option<Account>,
    /// Repositorios seguidos como revisor.
    pub watched_repos: Vec<WatchedRepo>,
    /// Notificaciones del sistema.
    pub notifications: NotificationPrefs,
    /// Posición del widget; `None`: anclado arriba a la derecha.
    pub widget_position: Option<WidgetPosition>,
    /// Widget compacto (solo el logo y los contadores).
    pub compact: bool,
    /// Si el widget queda fijo en el escritorio (visible sobre Win+D y otros
    /// escritorios). Apagado por defecto: el widget se puede ocultar desde la
    /// bandeja.
    pub show_on_desktop: bool,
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
            notifications: NotificationPrefs::default(),
            widget_position: None,
            compact: false,
            show_on_desktop: false,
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
///
/// El `bool` indica que el archivo existe pero no se pudo leer (bloqueado, sin permisos):
/// en ese caso no hay que sobrescribirlo, porque se perderían los datos por un error que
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

/// Configuración compartida entre comandos y eventos de ventana.
#[derive(Debug)]
pub struct SettingsState {
    path: PathBuf,
    current: Mutex<Settings>,
    /// El archivo existía pero no se pudo leer al iniciar: no se sobrescribe.
    unreadable: bool,
}

impl SettingsState {
    /// Carga la configuración de `path` (ver [`load_or_default`]).
    pub fn load(path: PathBuf) -> Self {
        let (current, unreadable) = load_or_default(&path);
        Self {
            path,
            current: Mutex::new(current),
            unreadable,
        }
    }

    /// Copia de la configuración actual.
    pub fn current(&self) -> Settings {
        self.lock().clone()
    }

    /// Capa guardada de la ventana del widget.
    pub fn layer(&self) -> LayerMode {
        self.lock().layer
    }

    /// Posición guardada del widget (`None`: anclado a la esquina).
    pub fn widget_position(&self) -> Option<WidgetPosition> {
        self.lock().widget_position
    }

    /// Si el widget queda fijo en el escritorio.
    pub fn show_on_desktop(&self) -> bool {
        self.lock().show_on_desktop
    }

    /// Si el widget está compacto.
    pub fn compact(&self) -> bool {
        self.lock().compact
    }

    /// Aplica `change` sobre una copia, la valida y la guarda en disco; recién entonces
    /// reemplaza la configuración en memoria. Si algo falla, no cambia nada.
    pub fn update(&self, change: impl FnOnce(&mut Settings)) -> AppResult<Settings> {
        if self.unreadable {
            return Err(AppError::SettingsIo(
                "no se pudo leer la configuración guardada al iniciar; hay que reiniciar la app para no sobrescribirla"
                    .to_owned(),
            ));
        }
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
    use std::fs;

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
        assert_eq!(settings.widget_position, None);
        assert!(!settings.compact);
        assert!(settings.validate().is_ok());
    }

    #[test]
    fn guarda_la_posicion_y_el_modo_compacto() {
        let (_dir, path) = settings_path();
        let state = SettingsState::load(path.clone());

        state
            .update(|settings| {
                settings.widget_position = Some(WidgetPosition { x: -1200, y: 40 });
                settings.compact = true;
            })
            .unwrap();

        let reloaded = SettingsState::load(path.clone());
        assert_eq!(
            reloaded.widget_position(),
            Some(WidgetPosition { x: -1200, y: 40 })
        );
        assert!(reloaded.compact());
        let json: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(
            json["widgetPosition"],
            serde_json::json!({"x": -1200, "y": 40})
        );
    }

    #[test]
    fn un_archivo_sin_preferencias_de_notificaciones_las_enciende_todas() {
        let (_dir, path) = settings_path();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, r#"{"version": 1, "pollIntervalMinutes": 5}"#).unwrap();

        let (settings, unreadable) = load_or_default(&path);

        assert!(!unreadable);
        assert_eq!(settings.poll_interval_minutes, 5);
        assert_eq!(settings.notifications, NotificationPrefs::default());
        assert!(settings.notifications.enabled && settings.notifications.closed);
        assert!(settings.notifications.sound);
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

        assert_eq!(load_or_default(&path), (settings, false));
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

        let settings = load_or_default(&path).0;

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

            let settings = load_or_default(&path).0;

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
        assert_eq!(load_or_default(&path).0.layer, LayerMode::Top);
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

    #[test]
    fn archivo_ilegible_no_se_sobrescribe() {
        let (_dir, path) = settings_path();
        // Un directorio en lugar del archivo: existe, pero leerlo falla.
        fs::create_dir_all(&path).unwrap();

        let state = SettingsState::load(path.clone());
        let err = state.update(|s| s.layer = LayerMode::Top).unwrap_err();

        assert_eq!(err.code(), "settings_io");
        assert_eq!(state.layer(), LayerMode::Bottom);
        assert!(path.is_dir());
    }
}
