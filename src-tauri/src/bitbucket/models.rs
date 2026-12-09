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
