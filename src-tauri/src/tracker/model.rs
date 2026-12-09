//! Estado del tracker: lo que se persiste en `tracker.json`.
//!
//! Es un modelo propio (no los tipos de la API) para que un cambio en la API no rompa el
//! archivo guardado.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::bitbucket::validate_uuid;
use crate::error::{AppError, AppResult};

/// Nombre del archivo dentro del directorio de datos de la app.
pub const TRACKER_FILE: &str = "tracker.json";
/// Versión actual del esquema.
pub const TRACKER_VERSION: u32 = 1;
/// Máximo de tarjetas cerradas (rechazadas) que se conservan; se descartan las más viejas.
pub const MAX_CLOSED_CARDS: usize = 50;
/// Máximo de PRs en el archivo (cota de seguridad al cargarlo).
pub const MAX_TRACKED_PRS: usize = 10_000;

/// Clave estable de un PR: `"{repository.uuid}#{id}"` (no cambia si se renombra el repo).
pub type PrKey = String;

/// Arma la clave de un PR.
pub fn pr_key(repo_uuid: &str, id: u64) -> PrKey {
    format!("{repo_uuid}#{id}")
}

/// Estado de una tarjeta. Los mergeados no tienen tarjeta: se eliminan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[ts(export)]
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
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[ts(export)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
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

/// Evento de dominio que produce la reconciliación. Alimenta las notificaciones
/// (`notify::plan`): por eso los eventos que pueden notificar llevan el rol del usuario,
/// calculado **antes** de que el PR salga del estado.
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
        /// Si soy el autor.
        is_author: bool,
        /// Si soy revisor.
        is_reviewer: bool,
        /// Si es borrador (todavía no pide revisión).
        draft: bool,
        /// Última actualización (reloj de Bitbucket): distingue un PR que se acaba de
        /// asignar de uno viejo que aparece porque se empezó a seguir su repo.
        updated_on: DateTime<Utc>,
    },
    /// Un PR seguido dejó de ser borrador.
    ReadyForReview {
        /// Clave.
        key: PrKey,
        /// Título.
        title: String,
        /// Repositorio.
        repo_full_name: String,
        /// Si soy el autor.
        is_author: bool,
        /// Si soy revisor.
        is_reviewer: bool,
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
        /// Si soy el autor.
        is_author: bool,
        /// Si soy revisor.
        is_reviewer: bool,
    },
    /// Un PR quitado volvió porque pidieron cambios (R6).
    Reappeared {
        /// Clave.
        key: PrKey,
        /// Título.
        title: String,
        /// Nombres de quienes pidieron cambios.
        by: Vec<String>,
        /// Si soy el autor.
        is_author: bool,
        /// Si soy revisor.
        is_reviewer: bool,
    },
    /// Se mergeó (la tarjeta desaparece).
    Merged {
        /// Clave.
        key: PrKey,
        /// Título.
        title: String,
        /// Si era el autor.
        is_author: bool,
    },
    /// Se rechazó (la tarjeta queda cerrada).
    Declined {
        /// Clave.
        key: PrKey,
        /// Título.
        title: String,
        /// Si soy el autor.
        is_author: bool,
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
