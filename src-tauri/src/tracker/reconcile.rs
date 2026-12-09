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
    /// Eventos: primero los de los PRs observados, después los de los desaparecidos y al
    /// final los del tope de cerradas (cada grupo en orden de clave).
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
            is_author: card.is_author,
            is_reviewer: card.is_reviewer,
            draft: card.draft,
            repo_uuid: card.repo_uuid.clone(),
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
                is_author: card.is_author,
                is_reviewer: card.is_reviewer,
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
        if old.draft && !card.draft {
            events.push(TrackerEvent::ReadyForReview {
                key: key.clone(),
                title: card.title.clone(),
                repo_full_name: card.repo_full_name.clone(),
                is_author: card.is_author,
                is_reviewer: card.is_reviewer,
            });
        }
        if !by.is_empty() {
            events.push(TrackerEvent::ChangesRequested {
                key: key.clone(),
                title: card.title.clone(),
                by,
                is_author: card.is_author,
                is_reviewer: card.is_reviewer,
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
            if let Some(old) = next.prs.remove(key) {
                events.push(TrackerEvent::Merged {
                    key: key.clone(),
                    title: pr.title.clone(),
                    is_author: old.is_author,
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
    let old_is_author = old.is_author;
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
            is_author: old_is_author,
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
                repo_full_name: "acme/web".into(),
                is_author: false,
                is_reviewer: true,
                draft: false,
                repo_uuid: REPO_WEB.into(),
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
                by: vec!["Carla Ruiz".into()],
                is_author: false,
                is_reviewer: true,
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
                    by: vec!["Carla Ruiz".into()],
                    is_author: false,
                    is_reviewer: true,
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
                    title: "PR 1".into(),
                    is_author: false,
                },
                TrackerEvent::Merged {
                    key: oculto,
                    title: "PR 2".into(),
                    is_author: false,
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
                title: "PR 1".into(),
                is_author: false,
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

    // --- Datos para las notificaciones ---

    #[test]
    fn borrador_que_pasa_a_listo_emite_ready_for_review() {
        let key = pr_key(REPO_WEB, 1);
        let mut pr = tracked(REPO_WEB, 1, 0);
        pr.draft = true;
        let state = state_with(vec![pr]);
        let mut o = obs();
        o.reviewing.push(api_pr(REPO_WEB, 1, 5));

        let result = run(&state, &o);

        assert!(result.events.contains(&TrackerEvent::ReadyForReview {
            key,
            title: "PR 1".into(),
            repo_full_name: "acme/web".into(),
            is_author: false,
            is_reviewer: true,
        }));
    }

    #[test]
    fn mergeado_lleva_el_rol_de_autor_del_estado_anterior() {
        let key = pr_key(REPO_WEB, 1);
        let mut pr = tracked(REPO_WEB, 1, 0);
        pr.is_author = true;
        pr.is_reviewer = false;
        let state = state_with(vec![pr]);

        let result = run_with_lookup(
            &state,
            &obs(),
            &key,
            LookupResult::Found(Box::new(with_state(
                api_pr(REPO_WEB, 1, 9),
                PullRequestState::Merged,
            ))),
        );

        assert_eq!(
            result.events,
            vec![TrackerEvent::Merged {
                key,
                title: "PR 1".into(),
                is_author: true,
            }]
        );
    }
}
