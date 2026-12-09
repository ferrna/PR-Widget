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
