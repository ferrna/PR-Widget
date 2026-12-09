# Bug hunt: Hito 4, poller + IPC

> Implementación: commit `475ebc2` (proxy aplicado tal cual, 54 archivos con `Cargo.lock`).
> Revisados completos: los archivos de lógica (`poller.rs`, `commands.rs`, `dto.rs`, `lib.rs`, `window.rs`, `tracker/store.rs`, `useSnapshot.ts`, `events.ts`, `commands.ts`, `SnapshotPanel.tsx`, `SettingsApp.tsx`, `AppForWindow.tsx`, `main.tsx`), las capabilities, `build.rs`, `tauri.conf.json` y `ci.yml`. El resto (tests, bindings generados, CSS y docs) se revisó contra los cambios.

## Resumen

| Severidad | Encontrados | Corregidos |
| --------- | ----------- | ---------- |
| Critical  | 0           | —          |
| High      | 0           | —          |
| Medium    | 2           | 2          |
| Low       | 4           | 3          |
| Info      | 2           | 0          |

## Bugs

**[MEDIUM] B1** `poller.rs` (`sync_once`) y `commands.rs` (`save_credentials`): carrera al cambiar de cuenta.

- **Qué pasa:** `sync_once` leía la cuenta y **después** pedía el cliente. Si el timer del poller disparaba entre el `invalidate_client` y el guardado de la cuenta nueva, el ciclo consultaba con el token nuevo y la cuenta anterior, y su generación seguía vigente: escribía en el tracker PRs de la otra cuenta.
- **Por qué es problema:** se mostraban tarjetas de otra persona hasta el ciclo siguiente.
- **Fix:** `sync_once` toma el cliente (y su generación) **antes** de leer la cuenta, y `save_credentials` invalida el cliente otra vez **después** de guardar la cuenta. Un ciclo que leyó la cuenta anterior siempre tiene una generación vieja y se descarta en `reconcile_if`.

**[MEDIUM] B2** `SettingsApp.tsx` (`ReposSection`): dos cambios seguidos en la lista de repos.

- **Qué pasa:** cada checkbox calcula la lista nueva sobre `settings.watchedRepos`. Si se marcaba otro antes de que respondiera el primero, el segundo se calculaba sobre la lista vieja y pisaba al primero.
- **Fix:** los checkboxes y "Dejar de seguir" se deshabilitan mientras se guarda. Test `no deja cambiar la lista de repos mientras se guarda`.

**[LOW] B3** `SettingsApp.tsx`: la respuesta inicial podía pisar un `settings://updated` más nuevo (el mismo caso que `useSnapshot` ya cubría). **Fix:** se ignora la configuración inicial si ya llegó un evento.

**[LOW] B4** `SettingsApp.tsx`: al guardar el token de otra cuenta, la sección de repos seguía mostrando los workspaces de la anterior. **Fix:** se vuelve a montar (`key`) con cada token guardado o borrado.

**[LOW] B5** `SnapshotPanel.tsx`: el modal de **Quitar** decía "Vuelve a aparecer si piden cambios" también para un PR cerrado, que se elimina. **Fix:** texto según el estado.

**[LOW] B6** `poller.rs` (`PollerState::client`): el mutex del cliente se mantiene mientras se lee el llavero. **No se corrige:** la lectura es local y corta; solo la esperan `list_workspaces` y `search_repositories`.

**[INFO] B7** `poller.rs`, `tracker/store.rs`: el llavero y `tracker.json` se leen y escriben con E/S bloqueante dentro de tareas `async`. **No se corrige:** son operaciones locales y chicas, y el runtime de Tauri es multihilo. Si hiciera falta, pasar a `spawn_blocking`.

**[INFO] B8** `commands.rs` (`update_settings`): cambiar solo el intervalo dispara un ciclo completo enseguida. **No se corrige:** es el comportamiento documentado ("al guardar configuración") y cuesta un ciclo.

## Revisado sin hallazgos

- **Seguridad:** el widget no tiene permisos de credenciales ni de configuración; los comandos del plugin opener no están habilitados para el frontend; `open_pr` usa la URL guardada en Rust y valida el host parseado; el token llega como `SecretBox` y no se devuelve ni se emite; los logs solo muestran conteos y códigos.
- **Entradas:** `search_repositories` valida workspace, texto y página en el cliente; `update_settings` valida la configuración entera antes de guardar; `SettingsPatch` rechaza campos desconocidos.
- **Concurrencia:** no hay locks anidados en orden opuesto (`reconcile_if` toma el del tracker y dentro el del cliente; nadie los toma al revés). `Notify` guarda el permiso si se pide actualizar durante un ciclo, y el ciclo siguiente corre al terminar.
- **Ventanas:** el bloqueo de cierre solo aplica al widget, así que la configuración se puede cerrar.
- **Integración:** los tipos del frontend salen de los bindings y los nombres de argumentos tienen test.

## Pendiente para la prueba manual

S1–S13 de `docs/pruebas-manuales.md`, incluida S12 (reaparición) con la observación de B5 del Hito 3.
