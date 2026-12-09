# Revisión: Hito 3, tracker (modelo, reconcile, view, store)

## Contexto

El plan define el Hito 3 como: **`tracker/*` (modelo, reconcile, view, store) con tests de todas las reglas. Resultado verificable: tests de cada fila de la tabla de reglas.**

El tracker es el **dominio puro** de la app. Recibe lo que el poller trajo de Bitbucket y el estado anterior, y decide:

- qué tarjetas existen,
- cuáles están colapsadas u ocultas,
- cuándo reaparece un PR quitado (R6),
- cuándo desaparece un mergeado o queda un rechazado (R7),
- qué eventos se emiten (punto de extensión para las notificaciones de la v2, R12).

También persiste ese estado (`tracker.json`) y lo convierte en las tarjetas que ve el frontend.

Alcance:

- **Incluido:** `src-tauri/src/tracker/{mod,model,reconcile,view,store}.rs` y sus tests.
- **Fuera de alcance:**
  - el poller (que llama a Bitbucket y después al tracker),
  - los comandos IPC (`get_snapshot`, `set_collapsed`, `remove_pr`),
  - los eventos al frontend y `ts-rs` (todo eso es el Hito 4),
  - la UI de las tarjetas (Hito 6).

## Archivos analizados

| Archivo | Líneas clave | Qué hace | Estado |
|---|---|---|---|
| `docs/arquitectura.md` | 193-218 (flujo del poller), 220-235 (reglas), 237-294 (contrato y DTO `PrCard`), 296-304 (persistencia), 332-336 (tests) | Especificación del dominio | Referencia; hay que precisar la regla de reaparición (G4) y la cobertura parcial (G3) |
| `plans/estructura-arquitectura-revision.md` | 21-27 (R6, R7, R12), 276-280, 301, 404 (G4 heredado) | Requisitos y la regla combinada de reaparición | Referencia |
| `plans/hito2-nucleo-rust-bughunt.md` | B3, B6 | Pendientes para el poller | Sin impacto en el tracker (B3: tolerancia por elemento → poller) |
| `src-tauri/src/bitbucket/models.rs` | `PullRequest`, `Participant`, `ParticipantRole`, `ParticipantState`, `PullRequestState`, `BuildState`, `CommitStatus`, `RepositoryRef::workspace_and_slug` | Entrada del tracker (solo `Deserialize`) | Existe y alcanza. El tracker necesita sus propios tipos serializables. |
| `src-tauri/src/bitbucket/endpoints.rs` | `my_pull_requests`, `review_requests`, `pull_request`, `pull_request_statuses` | Lo que el poller va a llamar para alimentar al tracker | Define la forma de la entrada (por workspace y por repo) |
| `src-tauri/src/bitbucket/client.rs` | `AppError` por fuente | Errores por request | Una fuente puede fallar y otra no (G3) |
| `src-tauri/src/settings.rs` | 140-205 (`load_or_default`, `save`, `backup_path`), 212-245 (`SettingsState`), `WatchedRepo.uuid` | Patrón de carga tolerante, escritura atómica y respaldo `.bak` | El tracker necesita lo mismo: hay que **extraerlo** para no duplicarlo (G7) |
| `src-tauri/src/error.rs` | `InvalidInput`, `SettingsIo` | Códigos de error | Hace falta un código para el I/O del tracker (G7) |
| `src-tauri/src/lib.rs` | 8-13 | `#[allow(dead_code)]` para módulos que se conectan en el Hito 4 | `tracker` sigue el mismo patrón (G16) |
| `src-tauri/Cargo.toml` | dependencias | `chrono` (serde), `serde_json`, dev: `tempfile` | Alcanza: no hacen falta dependencias nuevas |
| `src/windows/widget/WidgetApp.tsx` | 11-15 | Vista provisoria | Sin cambios (las tarjetas llegan en el Hito 6) |

## Estado actual detallado

**No existe nada del tracker.** Lo relevante que ya hay:

- `bitbucket::models::PullRequest` tiene todo lo necesario para una tarjeta:
  - `id`, `title`, `state`, `draft`, `author`;
  - ramas, `destination.repository.{uuid, full_name, name}`;
  - `comment_count`, `task_count`, `updated_on`, `links.html.href`;
  - `participants[]` con `role`, `approved`, `state` y `participated_on`.

  Sus tipos solo derivan `Deserialize` y tienen variantes `Unknown`. Para persistir conviene un modelo propio y estable: si un día cambia el modelo de la API, no se rompe `tracker.json`.
- El patrón de persistencia de `settings.rs` (leer tolerante → respaldar si está dañado → escritura atómica con `sync_all` + `rename`, y no sobrescribir si no se pudo leer, fix B1 del Hito 2) es exactamente lo que pide `tracker.json`.
- **Validación previa (G4 heredado):**
  - El `participated_on` de quien pide cambios coincide con el `updated_on` del PR.
  - Pedir cambios **actualiza** `updated_on`.

  Esto permite comparar contra **tiempos del servidor**, sin usar el reloj local (G4 de esta revisión).

## Gaps identificados

| # | Gap | Archivo(s) | Severidad | Notas |
|---|---|---|---|---|
| G1 | No hay modelo de estado del tracker (tarjetas, colapsadas, ocultas, cerradas, build) | `tracker/model.rs` | **High** | Sin esto no hay nada que mostrar ni persistir. |
| G2 | No hay reconciliación: las 8 filas de la tabla de reglas más el orden de las tarjetas | `tracker/reconcile.rs` | **High** | Es el corazón de R6 y R7. Cada fila necesita su test. |
| G3 | **Cobertura parcial**: si falla el listado de un repo o de un workspace, sus PRs "faltan" sin haber desaparecido. Sin distinguir "no vino" de "no se pudo traer", el tracker los buscaría en detalle. Si el detalle responde `OPEN`, aplicaría "ya no soy revisor → se elimina" y la tarjeta desaparecería, para reaparecer al ciclo siguiente: parpadeo, eventos `Removed` + `Added` falsos (notificaciones falsas en la v2) y cuota gastada. | `tracker/reconcile.rs`, `tracker/model.rs` (entrada) | **High** | La entrada debe decir qué fuentes fallaron. Un PR solo se considera "faltante" si **todas** sus fuentes respondieron. |
| G4 | **Reaparición con reloj local**: la regla `participated_on > hidden.at`, con `hidden.at` tomado del reloj de la PC, falla si el reloj está desfasado. Con el reloj **atrasado** N minutos, un pedido de cambios que ya existía al quitar el PR (y que el usuario vio) queda "posterior" y el PR **reaparece solo en el ciclo siguiente**. Con el reloj **adelantado**, un pedido nuevo dentro de esa ventana se pierde. | `tracker/reconcile.rs` | **High** | Guardar al ocultar el **`updated_on` del PR** (reloj del servidor) y comparar `participated_on` contra ese valor (ver decisión T3). |
| G5 | Los PRs que dejan de aparecer necesitan una consulta de detalle **antes** de reconciliar, y el tracker es puro (no hace red) | `tracker/reconcile.rs` | Medium | Dos pasos: `pending_lookups(state, obs)` devuelve qué PRs consultar y `reconcile(state, obs, lookups, builds, now)` usa los resultados. Si un lookup falla, el PR queda como estaba y se reintenta en el ciclo siguiente. |
| G6 | Builds: cuándo refrescarlos y cómo resumirlos (varios statuses → un estado de tarjeta) | `tracker/reconcile.rs` | Medium | `needs_build_refresh`: PR nuevo, `updated_on` cambiado o build previo `INPROGRESS` (D6). Resumen por prioridad: FAILED > INPROGRESS > STOPPED > SUCCESSFUL > NONE. Si no hubo refresh, se conserva el anterior. |
| G7 | `tracker.json` necesita carga tolerante, versión, escritura atómica y respaldo, como `settings.json`. Duplicar el código sería frágil. | `tracker/store.rs`, nuevo `fs_util.rs`, `settings.rs`, `error.rs` | Medium | Extraer `write_atomic` y `read_with_backup` a `fs_util.rs` y usarlos en los dos. Agregar `AppError::StateIo` (`state_io`). |
| G8 | No hay vista: ocultas excluidas, orden (abiertas por `updated_on` desc, cerradas al final), conteo de aprobaciones, quién pidió cambios, iniciales, roles | `tracker/view.rs` | Medium | DTO `PrCard` según el contrato (`docs/arquitectura.md`). `serde` en camelCase; `ts-rs` llega en el Hito 4. |
| G9 | Eventos de dominio (`Added`, `Updated`, `ChangesRequested`, `Reappeared`, `Merged`, `Declined`, `Removed`) sin definir ni testear | `tracker/model.rs`, `tracker/reconcile.rs` | Medium | Son el punto de extensión de la v2. Tienen que ser exactos: sin `Updated` si nada cambió y sin `ChangesRequested` repetidos. |
| G10 | Acciones del usuario como funciones puras: colapsar y quitar (ocultar un abierto, borrar un rechazado); clave inexistente → error | `tracker/model.rs` | Medium | Los comandos del Hito 4 solo las llaman. Al ocultar se guarda quién tenía `changes_requested` y el `updated_on` (G4). |
| G11 | Roles: un PR puede venir de las dos fuentes (soy autor y revisor), y un repo puede dejar de seguirse | `tracker/reconcile.rs` | Medium | Deduplicar por clave y unir roles. Rol revisor = viene del listado de un repo **seguido** o aparezco como `REVIEWER` en `participants`. Si el repo dejó de seguirse y no soy autor → se elimina sin consultar detalle (regla de la tabla). |
| G12 | Detalle con estado `Unknown`, `full_name` inválido para armar la consulta (`workspace_and_slug` → `None`) o 403/404 | `tracker/reconcile.rs` | Low | `Unknown` → queda como está. `full_name` inválido → no se puede consultar: se elimina. 403/404 (`Gone`) → se elimina (regla del flujo). |
| G13 | Un PR oculto que se rechaza: la regla no lo define | `tracker/reconcile.rs` | Low | Decisión T6: se elimina sin mostrarse (el usuario ya lo había quitado). |
| G14 | Las tarjetas rechazadas se acumulan si el usuario nunca las quita | `tracker/reconcile.rs` | Low | Tope de 50 cerradas: se descartan las más viejas por `updated_on`. |
| G15 | Un PR que reaparece colapsado puede pasar desapercibido | `tracker/reconcile.rs` | Low | Al reaparecer, `collapsed = false`. |
| G16 | `dead_code` hasta el Hito 4 | `lib.rs` | Low | `#[allow(dead_code)] mod tracker;` con el mismo comentario que `bitbucket` y `credentials`. |
| G17 | La documentación describe `hidden.at` (reloj local) y no la cobertura parcial | `docs/arquitectura.md` | Low | Actualizar la tabla de reglas y el paso 5 del flujo. |
| G18 | Primer ciclo: todo PR es `Added` (en la v2 serían N notificaciones juntas) | `tracker/model.rs` | Low | El estado guarda `synced_once`. El poller (Hito 4) o las notificaciones (v2) deciden si silenciar el primer ciclo. |

Total: **18 gaps**. 0 Critical, 4 High (G1–G4), 7 Medium (G5–G11), 7 Low (G12–G18).

## Patrones de referencia

**Carga tolerante y escritura atómica** (`settings.rs:137-205`). Se extrae tal cual a `fs_util.rs`:

```rust
let temp = path.with_extension("json.tmp");
let written = fs::File::create(&temp).and_then(|mut file| {
    file.write_all(&json)?;
    file.sync_all()
});
if let Err(err) = written.and_then(|()| fs::rename(&temp, path)) {
    let _ = fs::remove_file(&temp);
    return Err(io_error(err));
}
```

**No sobrescribir lo que no se pudo leer** (fix B1, `settings.rs` `SettingsState::update`). `TrackerStore` usa el mismo flag.

**Función pura testeable** (`window::top_right_position`, `endpoints::missing_scopes`). `reconcile` recibe `now` y no lee ningún reloj.

**Tests con datos inventados** (`endpoints.rs` `pr_json`, `ME = {00000000-…-000000000001}`).

**Enums con `Unknown`** (`models.rs`). El tracker los traduce a sus propios tipos, sin `Unknown` persistido donde no corresponde.

## Decisiones de diseño

| # | Decisión | Alternativas y por qué no |
|---|---|---|
| T1 | **Modelo propio y serializable** (`TrackedPr`, `ParticipantInfo`, `BuildSummary`, `HiddenInfo`, `TrackerState { version, synced_once, prs: BTreeMap<key, TrackedPr> }`). `BTreeMap` da un JSON estable y diffs legibles. | Persistir `bitbucket::models::PullRequest`: acopla el archivo a la API y obliga a derivar `Serialize` en los modelos de red. |
| T2 | **Entrada explícita con cobertura:** `Observation { me, authored: Vec<PullRequest>, reviewing: Vec<(repo_uuid, PullRequest)>, watched_repos: HashSet<uuid>, failed_workspaces: HashSet<slug>, failed_repos: HashSet<uuid> }`. Lo que no está en `failed_*` se considera cubierto: un workspace al que ya no tengo acceso cuenta como cubierto, el PR "falta", se consulta y el 403/404 lo elimina. | `covered_*` (lista positiva): un workspace que el usuario perdió nunca quedaría cubierto y sus PRs no se irían nunca. |
| T3 | **Reaparición con el reloj del servidor:** `HiddenInfo { pr_updated_on, changes_requested_by }`. Reaparece si algún participante tiene `changes_requested` y (su uuid no estaba en `changes_requested_by` **o** su `participated_on > pr_updated_on`). Se guarda también `hidden_at` (reloj local) solo como dato informativo. | Comparar contra `now` local: falla con el reloj desfasado (G4). |
| T4 | **Dos pasos para los desaparecidos:** `pending_lookups(&state, &obs) -> Vec<Lookup>` (clave, workspace, slug, id) y `reconcile(&state, &obs, &HashMap<key, LookupResult>, &HashMap<key, BuildSummary>, now) -> Reconciled { state, events }`. `LookupResult = State(PullRequestState) \| Gone`; sin entrada para la clave = falló la consulta → el PR queda como estaba. | Que el tracker llame a la API: deja de ser puro y testeable. |
| T5 | **Builds:** `needs_build_refresh(&state, &pr)` y `summarize_builds(&[CommitStatus])` son públicos para el poller. `reconcile` usa el build nuevo si lo recibe; si no, conserva el anterior. | Refrescar siempre: multiplica la cuota (D6). |
| T6 | **Oculto + rechazado → se elimina** (evento `Removed`, no `Declined`). Oculto + mergeado → se elimina (`Merged`). | Resucitar como "Rechazado" un PR que el usuario ya quitó: ruido. |
| T7 | **Eventos** (`TrackerEvent`, con la clave y un payload mínimo: título, repo y, en `ChangesRequested`/`Reappeared`, nombres). Cuándo se emite cada uno: <br>• `Added`: clave nueva visible.<br>• `Updated`: cambió el título, el estado de borrador, los participantes, comentarios/tareas, el build o `updated_on`.<br>• `ChangesRequested`: aparece un pedido nuevo sobre una tarjeta visible (uuid nuevo o `participated_on` más reciente que el visto).<br>• `Reappeared`: un oculto vuelve.<br>• `Merged`, `Declined`, `Removed`: según el caso.<br>Los ocultos no emiten `Updated` ni `ChangesRequested`, salvo el `Reappeared`. | Calcular las notificaciones a partir de diffs del snapshot en la v2: frágil y duplicaría la lógica. |
| T8 | **Persistencia** en `app_data_dir()/tracker.json` (lo conecta el Hito 4), con `version: 1`, escritura atómica y respaldo `.bak`. `fs_util.rs` se comparte con `settings.rs` (refactor sin cambio de comportamiento: los tests existentes de configuración siguen pasando). | `tauri-plugin-store`: descartado en H5. |
| T9 | **Vista:** `cards(&state) -> Vec<PrCard>`, sin ocultos. Orden: abiertas por `updated_on` desc, cerradas al final por `updated_on` desc, y como desempate la clave (orden estable). Contenido de cada tarjeta:<br>• `approvals = { approved: revisores con approved, reviewers: participantes con rol REVIEWER }`;<br>• `changesRequestedBy` = nombres;<br>• `authorInitials` = hasta 2 iniciales en mayúscula ("?" si no hay nombre);<br>• `roles` = `["author"]`, `["reviewer"]` o ambos, en ese orden. | Ordenar en el frontend: el contrato dice que el frontend solo presenta. |
| T10 | **Acciones del usuario:** `TrackerState::set_collapsed(key, bool)` y `TrackerState::remove(key, now)`. `remove` oculta un abierto (guarda T3) o borra un cerrado. Clave inexistente → `invalid_input`. | — |
| T11 | **Tope de 50 tarjetas cerradas** (G14). | Sin tope: crece sin límite. |

## Dependencias y riesgos

- **Sin dependencias nuevas:** `chrono`, `serde`, `serde_json` y `tempfile` ya están.
- **Refactor de `settings.rs` a `fs_util.rs`:** el riesgo de regresión lo cubren los 11 tests de configuración existentes, que tienen que seguir pasando sin cambios en sus asserts.
- **El Hito 4 depende de esta API** (`Observation`, `pending_lookups`, `reconcile`, `needs_build_refresh`, `summarize_builds`, `cards`, `TrackerStore`). Se documenta en `docs/arquitectura.md`.
- **La prueba end-to-end de G4 heredado** (que alguien pida cambios sobre un PR real oculto) sigue pendiente hasta tener el poller (Hito 4). Por ahora la regla queda cubierta por los tests unitarios, con tiempos del servidor.
- **Datos privados:** los tests usan uuids `{00000000-…}`, workspace `acme` y nombres inventados.
- **Archivos afectados:**
  - Nuevos: `tracker/{mod,model,reconcile,view,store}.rs` y `fs_util.rs`.
  - Modificados: `settings.rs` (usa `fs_util`), `error.rs` (`StateIo`), `lib.rs` (módulos) y `docs/arquitectura.md`.
