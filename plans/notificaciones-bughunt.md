# Bug hunt: notificaciones (Hito 4b)

> Implementación: commit `4077b9d` (proxy aplicado tal cual, 20 archivos con `Cargo.lock`).
> Revisados completos: `notify.rs`, `poller.rs`, `commands.rs`, `lib.rs`, `settings.rs`, `dto.rs`, `tracker/model.rs`, `tracker/reconcile.rs` (eventos), `SettingsApp.tsx`. El resto (tests, bindings, fixtures y docs) se revisó contra los cambios.

## Resumen

| Severidad | Encontrados | Corregidos |
| --------- | ----------- | ---------- |
| Critical  | 0           | —          |
| High      | 1           | 1          |
| Medium    | 0           | —          |
| Low       | 1           | 1          |
| Info      | 2           | 0          |

## Bugs

**[HIGH] B1** `notify.rs` (`plan`), `poller.rs`: el aviso principal dependía de una suposición sin verificar.

- **Qué pasa:** "Nuevo PR para revisar" solo salía si el `updated_on` del PR era posterior al ciclo anterior. Eso supone que Bitbucket actualiza `updated_on` al agregar un revisor, y nadie lo verificó.
- **Por qué es problema:** si no lo actualiza, al agregarte como revisor a un PR existente no sale **nunca** el aviso, que es el caso más común.
- **Fix:** se cambió por una regla que no depende de Bitbucket ni de los relojes. Un `Added` avisa si su repo se listó bien en el ciclo exitoso anterior (`CycleReport.covered_repos` → `PollerState::record_success`). Cubre los mismos casos que el filtro anterior (repo recién seguido, fuente que se recupera, primer ciclo y cambio de cuenta).
- `Added` lleva `repo_uuid` en lugar de `updated_on`. Tests: `no_avisa_pr_nuevo_de_un_repo_que_no_se_listaba_antes` y `los_repos_cubiertos_excluyen_los_que_fallaron`.
- **Cambio respecto de la revisión:** reemplaza la decisión 2 (filtro por `updated_on`).

**[LOW] B2** `notify.rs` (`short`): un título con saltos de línea o tabs se mostraba partido en el aviso. **Fix:** los caracteres de control se cambian por espacios (test `limpia_caracteres_de_control`).

**[INFO] B3** `tracker/reconcile.rs`: un PR propio que quitaste avisa "Tu PR se mergeó" al mergearse, pero no "se rechazó" al rechazarse (un oculto rechazado se elimina sin `Declined`, regla T6 del Hito 3). **No se corrige:** el merge es la noticia relevante, y cambiar T6 está fuera del alcance.

**[INFO] B4** `poller.rs`: el aviso aparece un instante antes de que el widget reciba el snapshot nuevo, porque se emite al volver de `sync_once`. **No se corrige:** el clic usa el tracker, que ya está reconciliado.

## Revisado sin hallazgos

- **Inyección en el aviso:** en Windows, `tauri-winrt-notification` 0.8.1 arma el XML con `SetInnerText`, que escapa el texto; un título no puede agregar botones ni links. En macOS los textos van como strings planos.
- **Clic:** solo se resuelve un id guardado en Rust; la URL sale del tracker y pasa por `validate_pr_url`. Sin URLs en el texto del aviso.
- **Permisos:** ninguna capability incluye `notification:*`, así que el frontend no puede mostrar avisos.
- **Logs:** `deliver` y `handle_click` solo registran el error del plugin o el código, nunca títulos.
- **Concurrencia:** `NotifyState` y `last_success` toman locks cortos y sin anidar. El manejador del clic corre en un hilo del plugin y solo lee estado.
- **Preferencias:** se leen al final del ciclo, así que un cambio durante el ciclo se respeta. La UI se deshabilita mientras guarda.

## Pendiente para la prueba manual

N1–N9 de `docs/pruebas-manuales.md`; en particular N2 (agregarte como revisor a un PR que ya existe) y N8 (clic, con la app instalada y en desarrollo).
