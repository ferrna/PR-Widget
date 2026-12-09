//! `tracker.json` en el directorio de datos de la app: carga tolerante (si está dañado se
//! respalda en `tracker.json.bak`), escritura atómica y nunca se sobrescribe un archivo
//! que existía pero no se pudo leer.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::model::{BuildSummary, PrKey, TrackerEvent, TrackerState};
use super::reconcile::{self, LookupResult, Observation};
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
                "no se pudo leer el estado guardado al iniciar; hay que reiniciar la app para no sobrescribirlo"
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

    /// Aplica un ciclo del poller ([`reconcile::reconcile`]) **sobre el estado actual**,
    /// dentro del lock, y lo guarda; solo si `still_valid()` es verdadero **con el lock
    /// tomado** (si no, devuelve `None` sin tocar nada).
    ///
    /// - Reconciliar sobre una copia tomada antes de las requests y después reemplazar el
    ///   estado pisaría lo que el usuario colapsó o quitó mientras tanto.
    /// - El poller usa `still_valid` para descartar un ciclo cuyas credenciales cambiaron
    ///   mientras corría: el chequeo y la escritura no se pueden intercalar con el vaciado
    ///   del tracker que hace `save_credentials`.
    /// - Si el guardado falla no cambia nada y el ciclo siguiente vuelve a producir los
    ///   mismos eventos.
    pub fn reconcile_if(
        &self,
        still_valid: impl FnOnce() -> bool,
        obs: &Observation,
        lookups: &HashMap<PrKey, LookupResult>,
        builds: &HashMap<PrKey, BuildSummary>,
    ) -> AppResult<Option<Vec<TrackerEvent>>> {
        self.update(|state| {
            if !still_valid() {
                return Ok(None);
            }
            let reconciled = reconcile::reconcile(state, obs, lookups, builds);
            *state = reconciled.state;
            Ok(Some(reconciled.events))
        })
    }

    fn lock(&self) -> MutexGuard<'_, TrackerState> {
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::tracker::model::test_support::{ME, REPO_WEB, at, state_with, tracked};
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
    fn reconcile_se_aplica_sobre_el_estado_actual() {
        let (_dir, path) = tracker_path();
        let key = pr_key(REPO_WEB, 1);
        let store = TrackerStore::load(path.clone());
        store
            .update(|state| {
                *state = state_with(vec![tracked(REPO_WEB, 1, 0)]);
                Ok(())
            })
            .unwrap();
        // El poller tomó una copia antes de sus requests...
        let before_requests = store.snapshot();
        // ...y mientras tanto el usuario quitó la tarjeta.
        store.update(|state| state.remove(&key, at(5))).unwrap();
        let obs = Observation {
            me: ME.into(),
            watched_repos: [REPO_WEB.to_owned()].into(),
            failed_repos: [REPO_WEB.to_owned()].into(),
            ..Observation::default()
        };

        let events = store
            .reconcile_if(|| true, &obs, &HashMap::new(), &HashMap::new())
            .unwrap();

        assert_eq!(events, Some(Vec::new()));
        assert!(before_requests.prs[&key].hidden.is_none());
        let reloaded = TrackerStore::load(path).snapshot();
        assert!(
            reloaded.prs[&key].hidden.is_some(),
            "no se pisa la acción del usuario"
        );
        assert!(reloaded.synced_once);
    }

    #[test]
    fn reconcile_if_no_toca_nada_si_ya_no_es_valido() {
        let (_dir, path) = tracker_path();
        let store = TrackerStore::load(path.clone());

        let result = store
            .reconcile_if(
                || false,
                &Observation::default(),
                &HashMap::new(),
                &HashMap::new(),
            )
            .unwrap();

        assert_eq!(result, None);
        assert!(!store.snapshot().synced_once);
        assert!(!path.exists());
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
