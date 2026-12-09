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
    /// Usuario dueño del token y los scopes que tiene de más que no son de lectura. Falla
    /// con `missing_scopes` si al token le falta alguno de [`REQUIRED_SCOPES`] (cabecera
    /// `x-oauth-scopes`).
    pub async fn verify_token(&self) -> AppResult<VerifiedToken> {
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
        Ok(VerifiedToken {
            user: parse_json(&fetched.body)?,
            write_scopes: write_scopes(granted),
        })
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
