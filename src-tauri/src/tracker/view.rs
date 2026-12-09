//! Tarjetas que ve el frontend (`PrCard` del contrato). El frontend solo las presenta:
//! filtrado y orden se deciden acá.

use chrono::{DateTime, Utc};
use serde::Serialize;
use ts_rs::TS;

use super::model::{BuildSummary, CardState, PrKey, Role, TrackedPr, TrackerState};
use super::reconcile::display_name_or_default;

/// Aprobaciones de una tarjeta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Approvals {
    /// Revisores que aprobaron.
    pub approved: u32,
    /// Revisores asignados.
    pub reviewers: u32,
}

/// Estado de la tarjeta desde el punto de vista del usuario: define el color del chip y
/// en qué contador del modo compacto suma (ver [`summary`]). Si el usuario es autor y
/// revisor, cuenta como autor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CardStatus {
    /// Rechazado o reemplazado.
    Closed,
    /// Borrador.
    Draft,
    /// Autor: alguien pide cambios.
    ChangesRequested,
    /// Autor: aprobaron todos los revisores asignados (ver [`author_approved`]).
    Approved,
    /// Autor: falta aprobación.
    AwaitingApproval,
    /// Revisor: ya lo aprobé.
    ApprovedByMe,
    /// Revisor: pedí cambios.
    ChangesRequestedByMe,
    /// Revisor: me toca revisar.
    NeedsMyReview,
}

/// Contadores del modo compacto. Un PR suma al total y, según su [`CardStatus`], a uno
/// de los colores (o a ninguno: cerrado, borrador, o ya revisado por mí).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SnapshotSummary {
    /// Tarjetas visibles.
    pub total: u32,
    /// Verde: mis PRs aprobados.
    pub approved: u32,
    /// Amarillo: mis PRs esperando aprobación.
    pub awaiting_approval: u32,
    /// Naranja: PRs que me toca revisar.
    pub to_review: u32,
    /// Rojo: piden cambios en mis PRs.
    pub changes_requested: u32,
}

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
    /// Estado desde el punto de vista del usuario.
    pub status: CardStatus,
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
/// final, también por `updated_on` descendente; la clave desempata. `me` es el UUID de la
/// cuenta configurada (para saber si ya aprobé un PR que reviso).
pub fn cards(state: &TrackerState, me: Option<&str>) -> Vec<PrCard> {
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
    visible.into_iter().map(|pr| card(pr, me)).collect()
}

/// Contadores del modo compacto para las tarjetas visibles.
pub fn summary(cards: &[PrCard]) -> SnapshotSummary {
    let mut summary = SnapshotSummary {
        total: count(cards.iter()),
        ..SnapshotSummary::default()
    };
    for card in cards {
        let counter = match card.status {
            CardStatus::Approved => &mut summary.approved,
            CardStatus::AwaitingApproval => &mut summary.awaiting_approval,
            CardStatus::NeedsMyReview => &mut summary.to_review,
            CardStatus::ChangesRequested => &mut summary.changes_requested,
            CardStatus::Closed
            | CardStatus::Draft
            | CardStatus::ApprovedByMe
            | CardStatus::ChangesRequestedByMe => continue,
        };
        *counter = counter.saturating_add(1);
    }
    summary
}

/// Estado de la tarjeta (ver [`CardStatus`]).
fn status(pr: &TrackedPr, approvals: Approvals, me: Option<&str>) -> CardStatus {
    if pr.state.is_closed() {
        return CardStatus::Closed;
    }
    if pr.draft {
        return CardStatus::Draft;
    }
    if pr.is_author {
        return if pr.participants.iter().any(|p| p.changes_requested) {
            CardStatus::ChangesRequested
        } else if author_approved(approvals) {
            CardStatus::Approved
        } else {
            CardStatus::AwaitingApproval
        };
    }
    let mine = me.and_then(|me| {
        pr.participants
            .iter()
            .find(|p| p.uuid.as_deref() == Some(me))
    });
    match mine {
        Some(p) if p.approved => CardStatus::ApprovedByMe,
        Some(p) if p.changes_requested => CardStatus::ChangesRequestedByMe,
        _ => CardStatus::NeedsMyReview,
    }
}

/// Cuándo un PR propio cuenta como aprobado: lo aprobaron **todos** los revisores
/// asignados (y hay al menos uno). Si el equipo trabaja con "una aprobación alcanza", es
/// cambiar esta condición por `approvals.approved > 0`.
fn author_approved(approvals: Approvals) -> bool {
    approvals.reviewers > 0 && approvals.approved >= approvals.reviewers
}

fn card(pr: &TrackedPr, me: Option<&str>) -> PrCard {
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
        status: status(pr, approvals, me),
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
    use crate::tracker::model::test_support::{CARLA, ME, REPO_WEB, at, state_with, tracked};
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

        let keys: Vec<PrKey> = cards(&state, None)
            .into_iter()
            .map(|card| card.key)
            .collect();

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

        let keys: Vec<PrKey> = cards(&state, None)
            .into_iter()
            .map(|card| card.key)
            .collect();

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

        let card = cards(&state, None).remove(0);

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

    fn mine(approved: bool, changes: bool) -> ParticipantInfo {
        ParticipantInfo {
            uuid: Some(ME.into()),
            ..participant("Yo", true, approved, changes)
        }
    }

    fn status_of(pr: TrackedPr) -> CardStatus {
        cards(&state_with(vec![pr]), Some(ME)).remove(0).status
    }

    #[test]
    fn estado_como_autor() {
        let author = |participants: Vec<ParticipantInfo>| {
            let mut pr = tracked(REPO_WEB, 1, 0);
            pr.is_author = true;
            pr.is_reviewer = false;
            pr.participants = participants;
            pr
        };

        assert_eq!(status_of(author(vec![])), CardStatus::AwaitingApproval);
        assert_eq!(
            status_of(author(vec![
                participant("Ana", true, true, false),
                participant("Carla", true, false, false),
            ])),
            CardStatus::AwaitingApproval
        );
        assert_eq!(
            status_of(author(vec![
                participant("Ana", true, true, false),
                participant("Carla", true, true, false),
                // No es revisor asignado: no hace falta su aprobación.
                participant("Dani", false, false, false),
            ])),
            CardStatus::Approved
        );
        // Un pedido de cambios gana aunque el resto haya aprobado.
        assert_eq!(
            status_of(author(vec![
                participant("Ana", true, true, false),
                participant("Carla", true, false, true),
            ])),
            CardStatus::ChangesRequested
        );
    }

    #[test]
    fn estado_como_revisor() {
        let reviewer = |participants: Vec<ParticipantInfo>| {
            let mut pr = tracked(REPO_WEB, 1, 0);
            pr.participants = participants;
            pr
        };

        assert_eq!(status_of(reviewer(vec![])), CardStatus::NeedsMyReview);
        assert_eq!(
            status_of(reviewer(vec![mine(false, false)])),
            CardStatus::NeedsMyReview
        );
        assert_eq!(
            status_of(reviewer(vec![mine(true, false)])),
            CardStatus::ApprovedByMe
        );
        assert_eq!(
            status_of(reviewer(vec![mine(false, true)])),
            CardStatus::ChangesRequestedByMe
        );
        // La aprobación de otro no cuenta como mía.
        assert_eq!(
            status_of(reviewer(vec![participant("Carla", true, true, false)])),
            CardStatus::NeedsMyReview
        );
        // Sin cuenta configurada no se puede saber: me toca revisar.
        let pr = reviewer(vec![mine(true, false)]);
        assert_eq!(
            cards(&state_with(vec![pr]), None).remove(0).status,
            CardStatus::NeedsMyReview
        );
    }

    #[test]
    fn cerrado_y_borrador_ganan_a_los_roles() {
        let mut closed = tracked(REPO_WEB, 1, 0);
        closed.is_author = true;
        closed.state = CardState::Superseded;
        let mut draft = tracked(REPO_WEB, 2, 0);
        draft.draft = true;
        draft.participants = vec![mine(true, false)];

        assert_eq!(status_of(closed), CardStatus::Closed);
        assert_eq!(status_of(draft), CardStatus::Draft);
    }

    #[test]
    fn autor_y_revisor_cuenta_como_autor() {
        let mut pr = tracked(REPO_WEB, 1, 0);
        pr.is_author = true;
        pr.is_reviewer = true;
        pr.participants = vec![mine(true, false)];

        assert_eq!(status_of(pr), CardStatus::Approved);
    }

    #[test]
    fn el_resumen_cuenta_cada_color_y_el_total() {
        let mut prs = Vec::new();
        // Dos para revisar, uno ya aprobado por mí.
        prs.push(tracked(REPO_WEB, 1, 0));
        prs.push(tracked(REPO_WEB, 2, 0));
        let mut approved_by_me = tracked(REPO_WEB, 3, 0);
        approved_by_me.participants = vec![mine(true, false)];
        prs.push(approved_by_me);
        // Míos: uno aprobado, uno esperando, uno con cambios, un borrador y uno cerrado.
        let mut ids = 10..;
        let mut author = |participants: Vec<ParticipantInfo>| {
            let mut pr = tracked(REPO_WEB, ids.next().unwrap(), 0);
            pr.is_author = true;
            pr.is_reviewer = false;
            pr.participants = participants;
            pr
        };
        prs.push(author(vec![participant("Ana", true, true, false)]));
        prs.push(author(vec![participant("Ana", true, false, false)]));
        prs.push(author(vec![participant("Ana", true, false, true)]));
        let mut draft = author(vec![]);
        draft.draft = true;
        prs.push(draft);
        let mut closed = author(vec![]);
        closed.state = CardState::Declined;
        prs.push(closed);

        let cards = cards(&state_with(prs), Some(ME));

        assert_eq!(
            summary(&cards),
            SnapshotSummary {
                total: 8,
                approved: 1,
                awaiting_approval: 1,
                to_review: 2,
                changes_requested: 1,
            }
        );
        assert_eq!(summary(&[]), SnapshotSummary::default());
    }

    #[test]
    fn se_serializa_segun_el_contrato() {
        let mut pr = tracked(REPO_WEB, 1, 0);
        pr.author_name = String::new();
        let state = state_with(vec![pr]);

        let json = serde_json::to_value(cards(&state, None)).unwrap();

        let card = &json[0];
        assert_eq!(card["key"], pr_key(REPO_WEB, 1));
        assert_eq!(card["repoFullName"], "acme/web");
        assert_eq!(card["authorName"], "Usuario desconocido");
        assert_eq!(card["authorInitials"], "?");
        assert_eq!(card["roles"], serde_json::json!(["reviewer"]));
        assert_eq!(card["state"], "OPEN");
        assert_eq!(card["status"], "needs_my_review");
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
