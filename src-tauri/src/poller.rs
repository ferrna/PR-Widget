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
use crate::dto::{SettingsView, Snapshot, SyncPhase, SyncStatus};
use crate::error::{AppError, AppResult};
use crate::notify;
use crate::settings::{Settings, SettingsState, WatchedRepo};
use crate::tracker::model::{TrackerEvent, pr_key};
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
    /// Repos seguidos que se listaron bien en el último ciclo exitoso, y la generación de
    /// credenciales con la que corrió: es la referencia de las notificaciones (ver
    /// [`notify::plan`]).
    last_success: Mutex<Option<(u64, HashSet<String>)>>,
    /// Workspaces de la cuenta, del último ciclo o de `list_workspaces` (para estimar la
    /// cuota). `None` hasta conocerlos.
    workspaces: Mutex<Option<u32>>,
}

impl Default for PollerState {
    fn default() -> Self {
        Self {
            wake: Notify::new(),
            status: Mutex::new(SyncStatus::initial()),
            client: Mutex::new(ClientSlot::default()),
            last_success: Mutex::new(None),
            workspaces: Mutex::new(None),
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
        // Puede ser otra cuenta, con otros workspaces: la cuota vuelve a "aprox." hasta el
        // próximo ciclo (que corre enseguida).
        *lock(&self.workspaces) = None;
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

    /// Registra cuántos workspaces tiene la cuenta. Devuelve `true` si cambió.
    pub fn record_workspaces(&self, count: usize) -> bool {
        let count = u32::try_from(count).unwrap_or(u32::MAX);
        lock(&self.workspaces).replace(count) != Some(count)
    }

    /// Workspaces de la cuenta, si ya se conocen.
    pub fn workspaces(&self) -> Option<u32> {
        *lock(&self.workspaces)
    }

    fn is_current(&self, generation: u64) -> bool {
        lock(&self.client).generation == generation
    }

    /// Registra un ciclo exitoso y los repos que cubrió, y devuelve los del anterior **con
    /// las mismas credenciales**. `None` en el primer ciclo de la ejecución y en el primero
    /// después de cambiar de cuenta: esos ciclos no notifican.
    fn record_success(&self, generation: u64, covered: HashSet<String>) -> Option<HashSet<String>> {
        let mut last = lock(&self.last_success);
        let previous = last
            .take()
            .filter(|(known, _)| *known == generation)
            .map(|(_, repos)| repos);
        *last = Some((generation, covered));
        previous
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CycleReport {
    /// Fuentes consultadas (workspaces + repos seguidos).
    pub sources: usize,
    /// Workspaces de la cuenta.
    pub workspaces: usize,
    /// Fuentes con error (incluidas las que respondieron 403/404).
    pub failed_sources: usize,
    /// Eventos de dominio producidos (alimentan las notificaciones).
    pub events: Vec<TrackerEvent>,
    /// Repos seguidos cuyo listado respondió (incluidos 403/404, que cuentan como "sin
    /// PRs").
    pub covered_repos: HashSet<String>,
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
        workspaces: workspaces.len(),
        failed_sources,
        events,
        covered_repos: watched
            .iter()
            .map(|repo| repo.uuid.clone())
            .filter(|uuid| !obs.failed_repos.contains(uuid))
            .collect(),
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
    // El cliente (y su generación) se toma **antes** de leer la cuenta: `save_credentials`
    // invalida el cliente también después de guardar la cuenta nueva, así que un ciclo
    // que leyó la cuenta anterior siempre tiene una generación vieja y se descarta.
    let client = poller.client(&KeyringStore::new());
    let settings = app.state::<SettingsState>().current();
    let Some(account) = settings.account else {
        return (
            Outcome::Unconfigured,
            SyncPhase::Unconfigured,
            Some(NOT_CONFIGURED_MESSAGE.to_owned()),
        );
    };

    let result = match client {
        Ok((client, generation)) => {
            poller.update_status(|status| {
                status.phase = SyncPhase::Syncing;
                status.message = None;
            });
            emit_snapshot(app);
            let store = app.state::<TrackerStore>();
            let result = run_cycle(
                &client,
                &store,
                &account.uuid,
                &settings.watched_repos,
                || poller.is_current(generation),
            )
            .await;
            if let Ok(Some(report)) = &result
                && let Some(covered_before) =
                    poller.record_success(generation, report.covered_repos.clone())
            {
                // Preferencias actuales: pueden haber cambiado durante el ciclo.
                let prefs = app.state::<SettingsState>().current().notifications;
                let notices = notify::plan(&report.events, &prefs, &covered_before);
                notify::deliver(app, notices, prefs.sound);
            }
            result
        }
        Err(err) => Err(err),
    };

    match result {
        Ok(Some(report)) => {
            // Cambió la cantidad de workspaces: cambia la cuota estimada en Configuración.
            if poller.record_workspaces(report.workspaces) {
                emit_settings(app, &app.state::<SettingsState>().current());
            }
            eprintln!(
                "[pr-widget] sincronización: {} eventos, {} de {} fuentes con error",
                report.events.len(),
                report.failed_sources,
                report.sources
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
    let settings = app
        .try_state::<SettingsState>()
        .map(|settings| settings.current());
    let me = settings
        .as_ref()
        .and_then(|settings| settings.account.as_ref())
        .map(|account| account.uuid.as_str());
    let cards = app
        .try_state::<TrackerStore>()
        .map(|store| view::cards(&store.snapshot(), me))
        .unwrap_or_default();
    let sync = app
        .try_state::<PollerState>()
        .map_or_else(SyncStatus::initial, |poller| poller.status());
    let expires_on = settings
        .as_ref()
        .and_then(|settings| settings.token_expires_on);
    Snapshot {
        summary: view::summary(&cards),
        cards,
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
            (report.sources, report.failed_sources, report.events.len()),
            (2, 0, 2)
        );
        // Los eventos llevan el rol: lo necesitan las notificaciones.
        assert!(report.events.iter().any(|event| matches!(
            event,
            TrackerEvent::Added {
                is_author: true,
                ..
            }
        )));
        assert!(report.events.iter().any(|event| matches!(
            event,
            TrackerEvent::Added {
                is_author: false,
                is_reviewer: true,
                ..
            }
        )));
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

        assert_eq!(report.events.len(), 1);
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
    fn registra_los_workspaces_y_avisa_si_cambiaron() {
        let poller = PollerState::default();

        assert_eq!(poller.workspaces(), None);
        assert!(poller.record_workspaces(2));
        assert!(!poller.record_workspaces(2));
        assert!(poller.record_workspaces(3));
        assert_eq!(poller.workspaces(), Some(3));

        // Con otras credenciales puede ser otra cuenta.
        poller.invalidate_client();
        assert_eq!(poller.workspaces(), None);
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
        let me = client.verify_token().await.unwrap().user;
        let (_dir, _path, store) = store();

        let report = run_cycle(&client, &store, &me.uuid, &[], || true)
            .await
            .unwrap()
            .unwrap();

        println!(
            "fuentes: {}, con error: {}, tarjetas: {}",
            report.sources,
            report.failed_sources,
            view::cards(&store.snapshot(), None).len()
        );
    }

    #[test]
    fn el_primer_ciclo_y_el_primero_con_otra_cuenta_no_tienen_referencia() {
        let poller = PollerState::default();
        let repos = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();

        assert_eq!(poller.record_success(0, repos(&["a"])), None);
        assert_eq!(
            poller.record_success(0, repos(&["a", "b"])),
            Some(repos(&["a"]))
        );
        // Credenciales nuevas (otra generación): vuelve a empezar.
        assert_eq!(poller.record_success(1, repos(&["c"])), None);
        assert_eq!(poller.record_success(1, repos(&[])), Some(repos(&["c"])));
    }

    #[tokio::test]
    async fn los_repos_cubiertos_excluyen_los_que_fallaron() {
        let server = MockServer::start().await;
        mount_workspaces(&server).await;
        Mock::given(path(format!("/2.0/workspaces/acme/pullrequests/{ME_PATH}")))
            .respond_with(page(vec![]))
            .mount(&server)
            .await;
        Mock::given(path("/2.0/repositories/acme/web/pullrequests"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&server)
            .await;
        let (_dir, _path, store) = store();
        let mut watched = watched_web();
        watched.push(WatchedRepo {
            workspace: "acme".into(),
            slug: "api".into(),
            uuid: "{00000000-0000-4000-8000-0000000000a2}".into(),
            full_name: "acme/api".into(),
        });
        Mock::given(path("/2.0/repositories/acme/api/pullrequests"))
            .respond_with(page(vec![]))
            .mount(&server)
            .await;

        let report = run_cycle(&client(&server), &store, ME, &watched, || true)
            .await
            .unwrap()
            .unwrap();

        assert_eq!(
            report.covered_repos,
            HashSet::from(["{00000000-0000-4000-8000-0000000000a2}".to_owned()])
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
