# Bug hunt: Hito 3, tracker

**Archivos revisados (12):**
- `src-tauri/src/`:
  - `tracker/mod.rs`, `tracker/model.rs`, `tracker/reconcile.rs`, `tracker/view.rs`, `tracker/store.rs`
  - `fs_util.rs`, `settings.rs`, `error.rs`
  - `bitbucket/mod.rs`, `bitbucket/models.rs`
  - `lib.rs`
- `docs/arquitectura.md`

**Categorías revisadas (todas):**
- Lógica
- Edge cases
- Seguridad
- Race conditions
- Queries: cobertura de los listados y consultas de detalle; no hay base de datos.
- UI: sin cambios de frontend; se revisó el contrato `PrCard`.
- Integración: tipos y JSON contra el contrato de `docs/arquitectura.md`.

| # | Severidad | Archivo:línea | Problema | Decisión |
|---|---|---|---|---|
| B1 | **Medium** | `store.rs` (`update`), `reconcile.rs` (`reconcile`) | **Carrera entre el poller y el usuario.** La API invita a hacer `let r = reconcile(&store.snapshot(), ...)` y después `store.update(\|s\| { *s = r.state; ... })`. Si durante el ciclo (que tarda varios segundos de red) el usuario colapsa o quita una tarjeta, ese reemplazo **pisa la acción del usuario**: la tarjeta quitada vuelve a aparecer. | **Corregido.** `TrackerStore::reconcile(obs, lookups, builds)` aplica la reconciliación **dentro** del lock, sobre el estado actual. Es la única forma documentada de usarla desde el poller. Si falla el guardado, no cambia nada y el ciclo siguiente regenera los mismos eventos. Test: `reconcile_se_aplica_sobre_el_estado_actual`. |
| B2 | Low | `model.rs` (`MAX_TRACKED_PRS`) | El tope de carga (1000) es menor que lo que la reconciliación puede producir: los PRs abiertos no tienen tope, y cada fuente puede traer hasta 50 páginas × 50. Si alguna vez se superara, el archivo guardado no pasaría `validate()` al reiniciar: se respaldaría y se perderían los ocultos y colapsados, **en cada reinicio**. | **Corregido.** Tope de carga en 10.000 (unos 10 MB de JSON). Es solo una cota de seguridad para un archivo local. |
| B3 | Low | `fs_util.rs` (`read_json`) | Mensaje con concordancia rota: "la configuración es inválido". | **Corregido.** "no se pudo interpretar {label} (...)". |
| B4 | Low | `reconcile.rs` (`Reconciled::events`) | El comentario dice "en orden de clave", pero el orden real es: observados, desaparecidos y tope de cerradas (cada grupo por clave). | **Corregido** el comentario. |
| B5 | Low | `reconcile.rs` (`is_reappear_trigger`) | Si Bitbucket actualiza `participated_on` también cuando alguien que ya pedía cambios **solo comenta**, un PR oculto reaparecería sin un pedido nuevo. Lo validado es que pedir cambios actualiza `participated_on`; no se validó si comentar también lo hace. | **No se corrige ahora.** Falla del lado seguro (muestra de más, nunca de menos). Se valida en la prueba de punta a punta del Hito 4, que ya estaba pendiente (G4 heredado). Si se confirma, se cambia la regla de tiempo por "el uuid volvió a `changes_requested` después de haberlo dejado". |
| B6 | Info | `view.rs` (`initials`) | `to_uppercase` puede devolver dos letras para un solo carácter ("ß" → "SS"), así que las iniciales podrían tener 3 letras. | Cosmético e improbable. |
| B7 | Info | `store.rs` (`update`) | El lock se mantiene durante la escritura con `sync_all`, que tarda unos milisegundos. | Intencional: así la memoria y el disco nunca divergen y las escrituras no se pisan. |
| B8 | Info | `model.rs` (`TrackedPr.url`) | La URL viene de la API y no se valida al guardarla. | No cruza al frontend (test `se_serializa_segun_el_contrato`). `open_pr` (Hito 4) valida el prefijo `https://bitbucket.org/` antes de abrirla, como dice el contrato. |
| B9 | Info | `reconcile.rs` (`synced_once`) | En el primer ciclo todo PR llega como `Added`. | Lo decide el poller o las notificaciones de la v2 (G18). |

## Sin hallazgos

- **Tabla de reglas:** las 8 filas tienen su test, más:
  - cobertura parcial (repo y workspace);
  - consulta fallida o 403/404;
  - `full_name` inválido;
  - oculto + rechazado;
  - tope de cerradas;
  - reaparición con reloj desfasado y con un pedido propio;
  - `ChangesRequested` una sola vez;
  - builds.
- **Fuentes:** una fuente que falla nunca elimina PRs. Las cerradas no se vuelven a consultar.
- **Integración:**
  - `PrCard` serializa los nombres y valores del contrato: `OPEN`, `DECLINED`, `SUPERSEDED`, `INPROGRESS`, `NONE`, `author`/`reviewer`, `approvals{approved,reviewers}` y `updatedOn` en RFC 3339.
  - La URL queda fuera de `PrCard`.
- **Refactor de `settings.rs`:**
  - Los mismos tests pasan sin cambios en sus asserts.
  - Se conservan las firmas públicas y la protección contra sobrescribir un archivo ilegible (fix B1 del Hito 2).
- **Seguridad:**
  - Los textos de la API se guardan y se envían como datos, sin interpretarlos.
  - El `full_name` se valida antes de armar una consulta.
  - El token no pasa por el tracker.
