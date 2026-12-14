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
use crate::poller::token_expires_in_days;
use crate::quota::{self, QuotaEstimate};
use crate::settings::{
    MAX_WATCHED_REPOS, NotificationPrefs, POLL_INTERVALS_MINUTES, Settings, WatchedRepo,
};
use crate::tracker::view::{PrCard, SnapshotSummary};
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
    /// Contadores del modo compacto.
    pub summary: SnapshotSummary,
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
    /// Días hasta el vencimiento (negativo si ya venció), contados desde `today`.
    pub token_expires_in_days: Option<i32>,
}

impl AccountInfo {
    /// Cuenta de `settings`, con los días que faltan para el vencimiento desde `today`.
    pub fn new(settings: &Settings, today: NaiveDate) -> Self {
        Self {
            configured: settings.account.is_some(),
            display_name: settings
                .account
                .as_ref()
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
    /// Notificaciones del sistema.
    pub notifications: NotificationPrefs,
    /// Consultas por hora estimadas con estos repos e intervalo.
    pub quota: QuotaEstimate,
    /// Si el widget queda fijo en el escritorio (visible sobre Win+D).
    pub show_on_desktop: bool,
}

impl SettingsView {
    /// Vista de `settings`. `workspaces`: los de la cuenta, si ya se conocen (para la
    /// cuota; ver `quota::estimate`).
    pub fn new(settings: &Settings, workspaces: Option<u32>) -> Self {
        Self {
            layer: settings.layer,
            poll_interval_minutes: settings.poll_interval_minutes,
            poll_intervals: POLL_INTERVALS_MINUTES.to_vec(),
            watched_repos: settings.watched_repos.clone(),
            max_watched_repos: u32::try_from(MAX_WATCHED_REPOS).unwrap_or(u32::MAX),
            notifications: settings.notifications,
            quota: quota::estimate(
                workspaces,
                settings.watched_repos.len(),
                settings.poll_interval_minutes,
            ),
            show_on_desktop: settings.show_on_desktop,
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
    /// Notificaciones (reemplaza todas las preferencias).
    #[ts(optional)]
    pub notifications: Option<NotificationPrefs>,
    /// Si el widget queda fijo en el escritorio.
    #[ts(optional)]
    pub show_on_desktop: Option<bool>,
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
        if let Some(notifications) = self.notifications {
            settings.notifications = notifications;
        }
        if let Some(show_on_desktop) = self.show_on_desktop {
            settings.show_on_desktop = show_on_desktop;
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
    fn el_parche_reemplaza_las_preferencias_de_notificaciones() {
        let mut settings = Settings::default();
        let patch: SettingsPatch = serde_json::from_value(serde_json::json!({
            "notifications": {
                "enabled": true,
                "reviewRequested": false,
                "changesRequested": true,
                "closed": false
            }
        }))
        .unwrap();

        patch.apply(&mut settings);

        assert!(!settings.notifications.review_requested);
        assert!(!settings.notifications.closed);
        assert_eq!(
            settings.poll_interval_minutes,
            Settings::default().poll_interval_minutes
        );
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
