# Arquitectura de PR Widget

> Documento vivo. Origen: revisión de arquitectura del 2026-12-08/09 (`plans/estructura-arquitectura-revision.md`).
> Si este documento y el código difieren, manda el código; actualizar este documento en el mismo PR.

## Bitbucket Cloud API (verificado)

**Autenticación**

- App passwords: deprecadas; creación deshabilitada 2025-09-09, dejaron de funcionar 2026-06-09.
- **API token con scopes**: se crea en Atlassian Account → Security → "Create API token with scopes" → app Bitbucket. **Expiración obligatoria, máximo 1 año.** El token se muestra una sola vez.
- Uso: `Authorization: Basic base64(email:token)` o **`Authorization: Bearer <token>`** (soportado desde 2026-08-18, no requiere email).
- **Scopes mínimos** (los de API token no se implican entre sí):

| Necesidad                      | Endpoint                                       | Scope                        |
| ------------------------------ | ---------------------------------------------- | ---------------------------- |
| Usuario actual (uuid, nombre)  | `GET /2.0/user`                                | `read:user:bitbucket`        |
| Workspaces del usuario         | `GET /2.0/user/workspaces`                     | `read:workspace:bitbucket`   |
| Repos del workspace (selector) | `GET /2.0/repositories/{ws}?role=member&q=...` | `read:repository:bitbucket`  |
| PRs, detalle, statuses         | `.../pullrequests*`                            | `read:pullrequest:bitbucket` |

**PRs creados por el usuario**

- `GET /2.0/pullrequests/{selected_user}` **fue eliminado** (404 desde 2025-02-20).
- Vigente: `GET /2.0/workspaces/{workspace}/pullrequests/{selected_user}` → PRs creados por el usuario **en ese workspace**, por defecto solo `OPEN`, acepta `state` repetible, `q`, `sort`. `selected_user` acepta UUID entre llaves. ⇒ **una request por workspace**.

**PRs donde el usuario es revisor**

- `GET /2.0/repositories/{ws}/{repo}/pullrequests?state=OPEN&q=<BBQL>`. BBQL soporta `=, !=, ~, IN, AND, OR`; filtrar por `reviewers.nickname` está deprecado (GDPR). **`reviewers.uuid` no tiene ejemplo oficial → validar.**
- **El listado no incluye `participants` ni `reviewers`** (solo el detalle del PR). Partial responses `fields=%2Bvalues.participants` es un mecanismo documentado, **pero no está confirmado que funcione en este listado → validar.** Plan B: `GET .../pullrequests/{id}` por PR.

**Modelo `pullrequest` (campos que usaremos)**: `id`, `title`, `state` (`OPEN | MERGED | DECLINED | SUPERSEDED`), `draft`, `author`, `source.branch.name`, `destination.branch.name`, `destination.repository` (`uuid`, `full_name`, `name`), `participants[]`, `comment_count`, `task_count`, `created_on`, `updated_on`, `links.html.href`, `closed_on`.

**Modelo `participant`**: `user` (uuid, display_name), `role` (`PARTICIPANT | REVIEWER`), `approved` (bool), **`state` (`approved | changes_requested | null`)**, `participated_on`.

**Builds**: `GET .../pullrequests/{id}/statuses` (scope `read:pullrequest`), `state`: `SUCCESSFUL | FAILED | INPROGRESS | STOPPED`. Paginado.

**Workspaces**: `GET /2.0/workspaces` y `GET /2.0/user/permissions/workspaces` **eliminados** (abril 2026). Usar `GET /2.0/user/workspaces`.

**Paginación**: `{ values, next, pagelen, size?, page?, previous? }`; `pagelen` 10–100; seguir `next` tal cual (no construirlo); sin `next` = fin.

**Rate limits**: autenticado se cuenta **por usuario**; `/2.0/repositories/*` **1.000 req/h** (escalable). Las cabeceras `X-RateLimit-*` **probablemente no llegan con token personal**; la respuesta 429 / `Retry-After` **no está documentada** → diseñar backoff sin depender de cabeceras.

**Push/tiempo real**: no existe API pública de notificaciones/websocket/SSE. Webhooks requieren URL pública. ⇒ **polling**.

**CORS / ETag**: `Access-Control-Allow-Origin: *`; respuestas con `ETag` y `cache-control: max-age=900`. **304 con `If-None-Match` y si consume cuota: no confirmado.**

**Errores**: cuerpo `{"type":"error","error":{"message","detail","data"}}`; sin credenciales `401` con cuerpo vacío. Semántica exacta de token vencido / scope faltante: **no confirmada**.

## Validaciones contra la API real (2026-12-09, token con los 4 scopes)

> Sin nombres de workspace/repos/usuarios: el repo será público.

| Prueba                                                             | Resultado                                                                                                   | Consecuencia en el diseño                                                                                                                          |
| ------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------- |
| `GET /2.0/user` con **Bearer**                                     | ✅ 200                                                                                                      | **Bearer por defecto; no se pide email** (D4 cerrada).                                                                                             |
| `GET /2.0/user` con Basic (email + token)                          | ✅ 200                                                                                                      | No hace falta; no se implementa.                                                                                                                   |
| Cabecera de respuesta `x-oauth-scopes`                             | ✅ Lista los scopes concedidos al token                                                                     | Al guardar el token, la app verifica que estén los 4 scopes y dice cuál falta.                                                                     |
| Cabeceras `X-RateLimit-*`                                          | ❌ No llegan con token personal                                                                             | Confirmado: la cuota se estima en la app.                                                                                                          |
| `GET /2.0/user/workspaces`                                         | ✅ 200                                                                                                      | Selector de workspace.                                                                                                                             |
| `GET /2.0/repositories/{ws}?role=member&sort=-updated_on`          | ✅ 200; un workspace real tiene **~170 repos**                                                              | El selector necesita búsqueda y paginación (no una lista plana).                                                                                   |
| `GET /2.0/workspaces/{ws}/pullrequests/{uuid}`                     | ✅ 200, filtra por autor (verificado `author.uuid`); `state` repetible funciona en este endpoint            | "Mis PRs" confirmado.                                                                                                                              |
| `q=reviewers.uuid="{uuid}"`                                        | ✅ Funciona                                                                                                 | G3 cerrado.                                                                                                                                        |
| ⚠️ Parámetro `state=OPEN` **junto con `q`** en el listado por repo | **Se ignora**: devolvió también un PR `MERGED`                                                              | **El estado va dentro del BBQL**: `q=state="OPEN" AND reviewers.uuid="{uuid}"` (verificado ✅).                                                    |
| `fields=%2Bvalues.participants...` en listados (repo y workspace)  | ✅ Devuelve `participants[]` con `role`, `state`, `user.uuid`, `participated_on`                            | G9 cerrado: **se elimina el paso de "detalle por PR"** del poller.                                                                                 |
| Revisores sin acción                                               | Aparecen en `participants` con `role: REVIEWER`, `state: null`, `participated_on: null`                     | Total de revisores y aprobaciones se calculan desde `participants`.                                                                                |
| `changes_requested` también en `role: PARTICIPANT`                 | ✅ Observado                                                                                                | "Cambios pedidos" cuenta a cualquier participante, no solo revisores.                                                                              |
| `participated_on` de un participante con `changes_requested`       | Igual al `updated_on` del PR (mismo instante)                                                               | Evidencia de que `participated_on` = momento de su última acción y que pedir cambios actualiza `updated_on`. Regla de reaparición (G4) respaldada. |
| `GET .../pullrequests/{id}` con `fields`                           | ✅ `state`, `draft`, `comment_count`, `task_count`, `links.html.href`, ramas, `destination.repository.uuid` | Modelo confirmado.                                                                                                                                 |
| `GET .../pullrequests/{id}/statuses`                               | ✅ 200 (paginado)                                                                                           | Builds confirmado.                                                                                                                                 |
| `If-None-Match` con el `ETag` previo                               | ✅ **304 sin cuerpo**                                                                                       | El cliente cachea por URL y reenvía el ETag. Si el 304 consume cuota: no medible (no hay cabeceras).                                               |
| Token de Atlassian sin scopes de Bitbucket                         | 401 con `error.message` explicativo                                                                         | La app muestra `error.message`.                                                                                                                    |
| `pagelen=100` en listados de PRs (Hito 2)                          | ❌ **400 "Invalid pagelen"**; 50 funciona                                                                   | PRs con `pagelen=50`; repos y statuses con 100.                                                                                                    |
| BBQL con `\"` dentro de un literal (Hito 2)                        | ✅ 200                                                                                                      | El texto de búsqueda se escapa (`\` y `"`).                                                                                                        |
| `GET /user/workspaces` con `fields` de nombre (Hito 2)             | Sin `name`                                                                                                  | El selector muestra el slug del workspace.                                                                                                         |
| Sin cabecera `Authorization` (Hito 2)                              | 401 con cuerpo vacío                                                                                        | Mensaje por defecto cuando no hay `error.message`.                                                                                                 |
| `fields` explícitos sin `+` en listados de PRs (Hito 2)            | ✅ Devuelve `participants`                                                                                  | Lista de campos mínima.                                                                                                                            |
| `destination.repository.full_name` (Hito 2)                        | Siempre `"{workspace}/{slug}"`                                                                              | De ahí salen workspace y slug para el detalle y los builds.                                                                                        |

## Arquitectura propuesta

### Vista general

```
┌──────────────────────────── App Tauri ────────────────────────────┐
│                                                                    │
│  Frontend (WebView, React+TS)          Backend (Rust)              │
│  ┌──────────────────────┐   invoke    ┌─────────────────────────┐  │
│  │ Ventana "widget"     │ ──────────▶ │ commands.rs (API IPC)   │  │
│  │  tarjetas, modal     │ ◀────────── │                         │  │
│  ├──────────────────────┤   eventos   │ poller.rs (loop tokio)  │  │
│  │ Ventana "settings"   │             │   │                     │  │
│  │  token, repos, modo  │             │   ▼                     │  │
│  └──────────────────────┘             │ tracker/ (dominio puro) │  │
│   · sin acceso a red                  │   reconcile + estado    │  │
│   · nunca ve el token                 │   │                     │  │
│                                       │   ▼                     │  │
│                                       │ bitbucket/ (cliente)  ──┼──┼──▶ api.bitbucket.org (HTTPS)
│                                       │ credentials.rs ─────────┼──┼──▶ Keychain / Credential Manager
│                                       │ settings + persistencia ┼──┼──▶ JSON en app data dir
│                                       │ window.rs (posición,    │  │
│                                       │   capa, tamaño)         │  │
│                                       │ tray.rs                 │  │
│                                       └─────────────────────────┘  │
└────────────────────────────────────────────────────────────────────┘
```

**Principio rector**: el frontend es solo presentación. Toda la red, los secretos, la persistencia y las reglas de negocio viven en Rust. El frontend recibe un _snapshot_ ya calculado y solo envía intenciones (colapsar, quitar, refrescar, guardar configuración).

### Estructura de carpetas

```
pr-widget/
├─ .github/
│  ├─ workflows/
│  │  ├─ ci.yml               # lint + typecheck + tests (Windows y macOS) en cada PR/push
│  │  └─ release.yml          # tauri-action en tags v*: instaladores + latest.json + SHA256SUMS
│  └─ dependabot.yml
├─ docs/
│  ├─ arquitectura.md         # versión mantenida de este documento
│  ├─ instalacion-windows.md  # compilar desde fuente / instalar release (SmartScreen)
│  ├─ instalacion-macos.md    # compilar desde fuente / instalar release (Gatekeeper)
│  ├─ token-bitbucket.md      # cómo crear el API token con los 4 scopes
│  └─ seguridad.md            # modelo de amenazas y decisiones
├─ plans/                     # documentos del protocolo /implement
├─ scripts/
│  └─ spike/                  # validaciones de API del Hito 0 (curl / PowerShell)
├─ src/                       # Frontend React + TS
│  ├─ main.tsx                # router mínimo por label de ventana
│  ├─ windows/
│  │  ├─ widget/
│  │  │  ├─ WidgetApp.tsx
│  │  │  ├─ Header.tsx        # contador, estado de sync, refrescar, engranaje
│  │  │  ├─ PrCard.tsx        # tarjeta expandida/colapsada
│  │  │  ├─ PrBadges.tsx      # aprobaciones, cambios pedidos, build, draft, rechazado
│  │  │  ├─ ConfirmRemoveDialog.tsx
│  │  │  ├─ StatusBanner.tsx  # sin configurar / token inválido / sin red / límite API
│  │  │  └─ EmptyState.tsx
│  │  └─ settings/
│  │     ├─ SettingsApp.tsx   # carga y evento `settings://updated`; arma las secciones
│  │     ├─ CredentialsSection.tsx # token, cuenta, vencimiento (aviso), scopes de más
│  │     ├─ RepoSelector.tsx  # workspace + búsqueda paginada + checkboxes + tope
│  │     ├─ QuotaSummary.tsx  # consultas por hora estimadas (las calcula Rust)
│  │     ├─ GeneralSection.tsx # intervalo, inicio con el sistema
│  │     └─ NotificationsSection.tsx
│  ├─ ipc/
│  │  ├─ commands.ts          # wrappers tipados de invoke
│  │  ├─ events.ts            # listeners tipados
│  │  └─ bindings/            # tipos generados desde Rust con ts-rs (no editar a mano)
│  ├─ hooks/                  # useSnapshot, useSettings
│  ├─ lib/                    # formato de fechas relativas (Intl, es), iniciales, etc.
│  ├─ styles/                 # CSS con variables, tema claro/oscuro del sistema
│  └─ test/                   # setup de Vitest (mockIPC, polyfill crypto)
├─ src-tauri/
│  ├─ Cargo.toml
│  ├─ build.rs                # tauri_build + manifiesto de permisos por comando
│  ├─ tauri.conf.json
│  ├─ capabilities/
│  │  ├─ widget.json          # solo lo que necesita la ventana widget
│  │  └─ settings.json        # solo lo que necesita la ventana settings
│  ├─ icons/
│  └─ src/
│     ├─ main.rs              # entrypoint (llama a lib::run)
│     ├─ lib.rs               # builder: plugins, estado, ventanas, tray, setup
│     ├─ error.rs             # AppError serializable con códigos estables
│     ├─ commands.rs          # comandos IPC (validan entrada, delegan)
│     ├─ credentials.rs       # keyring: guardar/leer/borrar token
│     ├─ settings.rs          # configuración no secreta + validación + persistencia
│     ├─ window.rs            # posición top-right, capa, alto, reposicionamiento
│     ├─ tray.rs              # icono de bandeja/menú
│     ├─ poller.rs            # loop de sincronización, backoff, refresco manual
│     ├─ quota.rs             # estimación de consultas por hora (función pura)
│     ├─ notify.rs            # notificaciones: qué avisar (puro), entrega y clic
│     ├─ bitbucket/
│     │  ├─ mod.rs            # validación de slugs y uuids antes de armar URLs
│     │  ├─ client.rs         # reqwest + rustls, Bearer, paginación segura, ETag, límites, errores
│     │  ├─ endpoints.rs      # user + scopes, workspaces, repos, PRs, detalle, statuses
│     │  └─ models.rs         # structs serde (subset de la API, enums con `Unknown`)
│     └─ tracker/
│        ├─ mod.rs
│        ├─ model.rs          # TrackedPr, HiddenInfo, TrackerState (versionado)
│        ├─ reconcile.rs      # función pura: estado previo + datos → estado nuevo + eventos
│        ├─ view.rs           # TrackerState → Snapshot para el frontend (DTO ts-rs)
│        └─ store.rs          # persistencia atómica del estado (tmp + rename)
├─ .editorconfig · .gitignore · .nvmrc · rust-toolchain.toml
├─ package.json · pnpm-lock.yaml · tsconfig.json · vite.config.ts · vitest.config.ts · eslint.config.js · .prettierrc
├─ LICENSE · README.md · SECURITY.md
```

### Ventanas

| Ventana    | Config                                                                                                                                                              | Notas                                                                                                                                         |
| ---------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------- |
| `widget`   | `decorations:false`, `transparent:true`, `resizable:false`, `shadow:false`, `skipTaskbar:true`, `focus:false`, `alwaysOnBottom:true`, `visible:false`, ancho 360 px | Se muestra recién después de posicionarse (evita parpadeo). Alto = alto del contenido, recortado al `work_area`; si no entra, scroll interno. |
| `settings` | Ventana normal con decoraciones, creada bajo demanda desde el engranaje o el tray; instancia única                                                                  | Formulario de token, selector de repos, preferencias.                                                                                         |

- **Posición**: por defecto, anclado a la esquina: `x = wa.x + wa.width − ancho − margen`, `y = wa.y + margen` usando `primary_monitor().work_area()` en píxeles físicos, recalculado en `ScaleFactorChanged`.
- **Mover con el mouse** (Hitos 5 y 6): el header lleva `data-tauri-drag-region="deep"` (sus botones siguen siendo clicables) y la capability del widget tiene `core:window:allow-start-dragging`. Cada `Moved` programa el guardado 500 ms después del último movimiento (`window::PositionSaver`): si quedó en la esquina se guarda "anclado" (`widgetPosition: null`), si no, la posición en píxeles físicos; si quedó donde no se puede agarrar (minimizado, fuera de los monitores) no se guarda. Al iniciar se usa la posición guardada solo si el header se puede agarrar en algún monitor (`window::is_reachable`); si no, la esquina. En `ScaleFactorChanged` con una posición elegida, o durante un arrastre (`PositionSaver::moving`: el primero desde la esquina todavía no guardó nada), se deja donde está mientras se pueda agarrar. Al terminar cada movimiento se reajusta el alto con el último que informó el frontend. "Volver a la esquina" (bandeja) borra la posición.
- **Alto**: el frontend mide su contenido (`useContentHeight`, `ResizeObserver`) y llama a `report_content_height`; Rust ajusta el alto (ancho fijo de 360 px lógicos) sin pasarse del borde inferior del área de trabajo (`window::fit_height`); si no entra, scroll interno. Así la parte transparente no tapa el escritorio. Con el diálogo de quitar abierto se reserva un mínimo de 260 px.
- **Capa**: modo `Fondo` → `set_always_on_top(false)` + `set_always_on_bottom(true)` y se re-aplica al perder el foco (workaround #9597). Modo `Encima` → `set_always_on_bottom(false)` + `set_always_on_top(true)`.
- **Traer al frente en modo Fondo**: mientras la ventana tiene `always_on_bottom`, Windows la mantiene abajo aunque reciba el foco (tao fuerza `HWND_BOTTOM` en cada `WM_WINDOWPOSCHANGING`). Al recibir el foco (`Focused(true)`) se sube con `window::raise_above_normal`: quitar el flag no alcanza, porque tao usa `HWND_NOTOPMOST`, que no mueve una ventana que no estaba "siempre encima"; por eso se activa y desactiva "siempre encima", que la deja arriba de las ventanas normales sin robar el foco. Al perderlo, vuelve a su capa. El clic en la bandeja, una segunda instancia y el clic en una notificación usan `window::bring_to_front` (mostrar, subir, enfocar).
- **"Mostrar escritorio" (Win+D) en modo Fondo** (`desktop.rs`, solo Windows): Win+D no minimiza ni oculta el widget, sube la ventana del escritorio (`Progman`) por encima de él (verificado con un registro en Windows 11). Un hilo revisa cada 250 ms el orden de las ventanas: si una ventana visible `Progman`/`WorkerW` quedó encima del widget y el escritorio o la shell están en primer plano, lo sube sin robar el foco; cuando pasa a primer plano una ventana de otra app (se salió de "Mostrar escritorio"), vuelve al fondo, y no se vuelve a subir antes de 1 s. La barra de tareas, la bandeja, la vista de tareas y los menús emergentes no cuentan como "otra app"; las ventanas de la propia app (el menú de la bandeja, Configuración) no cambian nada, para que abrir el menú de la bandeja no haga parpadear el widget. Solo se leen nombres de clase, nunca títulos. Dueño = `Progman` (la solución que circula para Windows 10) se probó y no funcionó en Windows 11.
- **Sin barra de tareas**: `skipTaskbar: true`; la app vive en la bandeja. **macOS**: sin ícono en el Dock (activation policy `Accessory`, sin verificar en hardware), `visibleOnAllWorkspaces:true` para que aparezca en todos los Spaces.
- **Instancia única** (`tauri-plugin-single-instance`, el primer plugin): abrir la app de nuevo trae el widget al frente en vez de crear otro widget y otro poller.
- **Siempre presente**: el widget no se puede cerrar ni ocultar (se ignora `CloseRequested`: Alt+F4). La idea es que los PRs pendientes de revisión estén siempre a la vista. La única salida es "Salir" en la bandeja.
- **Bandeja / barra de menús** (`tray.rs`): clic izquierdo → trae el widget al frente. Menú: Mostrar widget · Actualizar ahora · Configuración · Volver a la esquina · Salir (sin opción de ocultar el widget). Si no se puede crear la bandeja, la app no arranca (sin ella no habría forma de salir).

### Flujo de sincronización (poller)

Cada ciclo (intervalo configurable: 1, 2 (por defecto), 5 o 10 min; también al pulsar "Actualizar" o al guardar configuración):

1. **Mis PRs**: por cada workspace del usuario → `GET /2.0/workspaces/{ws}/pullrequests/{uuid}?state=OPEN&fields=<campos>,%2Bvalues.participants...` (paginado).
2. **Soy revisor**: por cada repo configurado → `GET /2.0/repositories/{ws}/{repo}/pullrequests?q=state="OPEN" AND reviewers.uuid="{uuid}"&fields=<campos>,%2Bvalues.participants...` (paginado). **El estado va dentro de `q`**: el parámetro `state` se ignora cuando hay `q` (validado).
3. _(Eliminado: los participantes ya vienen en los listados — validado.)_
4. **Builds**: `GET .../statuses` solo para PRs nuevos, con `updated_on` cambiado o con algún status `INPROGRESS`.
   Todas las requests reenvían el `ETag` guardado (`If-None-Match`); un `304` reutiliza la respuesta cacheada (validado).
5. **Desaparecidos**: un PR seguido que ya no aparece como `OPEN` → `GET .../pullrequests/{id}` una vez. Solo cuenta como desaparecido si respondieron **todas** las fuentes que podían traerlo (el listado de su workspace si soy autor, el de su repo si soy revisor): si alguna falló, queda como estaba y no se consulta. Si la consulta falla (red, 5xx, 429), también queda como estaba y se reintenta en el ciclo siguiente. Si no se pudo obtener la lista de workspaces, el ciclo no reconcilia.
   - `MERGED` → se elimina del estado (R7).
   - `DECLINED` / `SUPERSEDED` → queda como tarjeta cerrada "Rechazado", sin volver a consultarse (R7).
   - `OPEN` pero ya no soy revisor → se elimina.
   - `404/403` (repo borrado o sin acceso) → se elimina.
6. **Reconciliar** (función pura) → nuevo `TrackerState` + lista de eventos de dominio (`Added`, `ReadyForReview`, `Updated`, `ChangesRequested`, `Reappeared`, `Merged`, `Declined`, `Removed`). Los que pueden notificar llevan el rol del usuario (autor/revisor). **Alimentan las notificaciones (R12, ver más abajo).**
7. Persistir (escritura atómica) y emitir `snapshot://updated` al frontend.

**Presupuesto de cuota** (ejemplo: 2 workspaces + 10 repos, cada 2 min): (2 + 10) × 30 = **360 req/h** + detalles ocasionales, contra 1.000/h. Configuración muestra la **estimación en vivo** (`quota::estimate`, en `SettingsView.quota`): se recalcula con cada repo seguido y cada cambio de intervalo, advierte por encima de 600 req/h y marca en rojo por encima de 1.000 (la cuota es por usuario y la comparten otras herramientas que use la misma cuenta). Los workspaces salen del último ciclo o de `list_workspaces`; antes de conocerlos se asume 1 y la UI dice "aprox.".

**Errores y espera** (`poller.rs`; un solo loop, nunca ciclos concurrentes: "Actualizar" y los cambios de configuración solo lo despiertan con `tokio::sync::Notify`):

| Resultado del ciclo                                   | Fase           | Próximo ciclo                                                             |
| ----------------------------------------------------- | -------------- | ------------------------------------------------------------------------- |
| Bien (aunque alguna fuente haya fallado)              | `idle`         | Después del intervalo                                                     |
| Sin token                                             | `unconfigured` | Cuando se guarde un token                                                 |
| `401`, o al token le faltan scopes                    | `unauthorized` | Cuando se guarde un token nuevo (no se reintenta solo)                    |
| `429`                                                 | `rate_limited` | `max(60 s × 2^(n-1), Retry-After)`, con tope de 30 min                    |
| Sin red o timeout                                     | `offline`      | `30 s × 2^(n-1)`, con tope en el intervalo                                |
| Otro error que impide reconciliar (p. ej. workspaces) | `error`        | Igual que sin red                                                         |
| Las credenciales cambiaron mientras corría            | —              | Se descarta sin tocar el tracker y se repite enseguida con el token nuevo |

- Cortan el ciclo sin tocar el tracker: `401`, scopes faltantes, `429`, red y timeout (todas las fuentes fallarían igual).
- Un `403`/`404` en el listado de un repo cuenta como "respondió sin PRs" (repo borrado o sin acceso). Cualquier otro error marca solo esa fuente como fallida: sus PRs quedan como estaban.
- La espera se hace en tramos de 30 s contra la hora del sistema: después de una suspensión, el ciclo atrasado corre apenas la PC despierta.
- Los logs solo muestran conteos y códigos de error: nunca títulos, nombres de repos ni el token.

### Estado de las tarjetas y modo compacto (Hito 6)

`view::cards(state, me)` calcula `PrCard.status` (`CardStatus`) con el UUID de la cuenta; `view::summary` arma `Snapshot.summary` para el modo compacto. El frontend solo elige texto y color. Si el usuario es autor y revisor, cuenta como autor.

| Rol     | Condición                                                  | `status`                  | Color    | Contador del modo compacto |
| ------- | ---------------------------------------------------------- | ------------------------- | -------- | -------------------------- |
| —       | Rechazado o reemplazado                                    | `closed`                  | gris     | solo total                 |
| —       | Borrador                                                   | `draft`                   | gris     | solo total                 |
| Autor   | Alguien pide cambios                                       | `changes_requested`       | rojo     | rojo                       |
| Autor   | Aprobaron **todos** los revisores asignados (al menos uno) | `approved`                | verde    | verde                      |
| Autor   | Si no                                                      | `awaiting_approval`       | amarillo | amarillo                   |
| Revisor | Aprobé                                                     | `approved_by_me`          | verde    | solo total                 |
| Revisor | Pedí cambios                                               | `changes_requested_by_me` | gris     | solo total                 |
| Revisor | Si no (o sin cuenta configurada)                           | `needs_my_review`         | naranja  | naranja                    |

"Aprobado" con todos los revisores es la lectura más estricta de "listo para mergear"; si el equipo usa "una aprobación alcanza", se cambia en `view::author_approved`. Los colores siempre van con texto (chip) o con su descripción accesible (contadores).

### Ventana de configuración (Hito 7)

Secciones (un componente cada una, `src/windows/settings/`):

- **Token de Bitbucket:** cuenta, vencimiento y carga de un token nuevo (con los 4 scopes listados). El vencimiento lo indica el usuario (la API no lo informa): días restantes con aviso desde 14 días antes y en rojo el día del vencimiento o después. Se puede cambiar la fecha sin volver a pegar el token (`set_token_expiry`). Si el token tiene scopes que no son de lectura, se avisa (no se bloquea).
- **Repositorios seguidos como revisor:** al elegir un workspace se listan sus repos; "Buscar" filtra por nombre; "Cargar más" pagina (25 por página). Cambiar de workspace limpia los resultados y solo cuenta la respuesta de la última búsqueda. Con 50 seguidos, los demás quedan deshabilitados con el motivo. Muestra la cuota estimada.
- **General:** intervalo de sincronización e **Iniciar con el sistema** (apagado por defecto, D13). El estado se lee del sistema (registro de Windows, LaunchAgent en macOS), no de `settings.json` (su campo `autostart` quedó sin uso): el usuario puede cambiarlo desde el Administrador de tareas. En `tauri dev` registra el ejecutable de desarrollo: se prueba con la app compilada.
- **Notificaciones:** general, tipos y sonido.

El widget muestra el mismo aviso de vencimiento (desde 14 días antes, también en modo compacto) con un botón que abre Configuración.

### Notificaciones (R12, Hito 4b)

Después de cada ciclo exitoso, `notify::plan` (función pura) decide qué avisar a partir de los eventos, y `notify::deliver` lo muestra con `tauri-plugin-notification` (solo desde Rust: ninguna capability lo habilita al frontend).

| Aviso                             | Evento                           | Condición                      |
| --------------------------------- | -------------------------------- | ------------------------------ |
| "Nuevo PR para revisar"           | `Added`                          | Revisor, no autor, no borrador |
| "PR listo para revisar"           | `ReadyForReview`                 | Revisor, no autor              |
| "Volvió un PR que habías quitado" | `Reappeared`                     | Revisor, no autor              |
| "Piden cambios en tu PR"          | `ChangesRequested`, `Reappeared` | Autor                          |
| "Tu PR se mergeó / se rechazó"    | `Merged`, `Declined`             | Autor                          |

- **Sin ráfagas:** el primer ciclo de la ejecución y el primero después de cambiar de cuenta no avisan. Un `Added` solo avisa si su repo ya se había listado bien en el ciclo exitoso anterior: así no avisan los PRs viejos que aparecen al seguir un repo o cuando una fuente que fallaba vuelve a responder. No depende de relojes ni de que Bitbucket actualice `updated_on` al agregar un revisor.
- **Agrupado:** con más de 3 avisos en un ciclo, uno solo: "5 novedades en tus PRs" + desglose.
- **Preferencias:** interruptor general, uno por tipo y uno de sonido (`Settings.notifications`), todos encendidos por defecto.
- **Sonido** (`sound.rs`): uno por ciclo, aunque se muestren varios avisos. En Windows, el aviso queda mudo (sin `sound`, el plugin arma el toast con `<audio silent="true"/>`) y la app reproduce "Detención crítica" del esquema de sonidos del sistema con `MessageBeep(MB_ICONHAND)`, el mismo que `SystemSounds.Hand`: los toasts solo admiten sonidos `ms-winsoundevent:Notification.*`. No suena si `SHQueryUserNotificationState` informa que Windows no acepta notificaciones (presentación, pantalla completa, horas silenciosas); si la consulta falla, suena. En macOS suena el primer aviso del ciclo con el sonido del sistema "Basso" (sin verificar en hardware).
- **Clic:** el aviso solo lleva un número; Rust lo resuelve (`NotifyState`, últimos 50) y abre la URL **guardada** del PR con la misma validación que `open_pr`, o trae el widget al frente (resumen, PR mergeado). En Windows el clic se reporta solo mientras el aviso está en pantalla, no desde el centro de notificaciones.
- **Desarrollo en Windows:** sin instalar, los avisos salen con el nombre y el ícono de PowerShell.
- **Privacidad:** los títulos de los PRs quedan en el centro de notificaciones del sistema (los mismos datos que muestra el widget). Los logs no los incluyen.

### Reglas de las tarjetas (dominio)

Clave de un PR: `"{repository.uuid}#{id}"` (estable ante renombres de repo).

| Situación                                                                                                                                                                                   | Resultado                                                                                                                                                   |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------- |
| PR abierto, soy autor y/o revisor                                                                                                                                                           | Tarjeta visible (rol: Autor / Revisor / ambos)                                                                                                              |
| Usuario colapsa                                                                                                                                                                             | `collapsed=true` persistido; tarjeta en una línea                                                                                                           |
| Usuario quita (tras confirmar)                                                                                                                                                              | `hidden = { prUpdatedOn, changesRequestedBy: [uuids con changes_requested en ese momento], hiddenAt }`                                                      |
| PR oculto y aparece un participante (que no soy yo) con `changes_requested` que **no estaba** en `changesRequestedBy`, **o** cuyo `participated_on` es **posterior** a `hidden.prUpdatedOn` | Se borra `hidden` → **reaparece** expandido (R6), evento `Reappeared`                                                                                       |
| `MERGED`                                                                                                                                                                                    | Se elimina del estado (aunque estuviera oculto)                                                                                                             |
| `DECLINED` / `SUPERSEDED`                                                                                                                                                                   | Tarjeta cerrada "Rechazado"; al quitarla se elimina definitivamente. Si estaba oculto, se elimina sin mostrarse. Se conservan las 50 cerradas más recientes |
| Dejo de ser revisor y no soy autor                                                                                                                                                          | Se elimina                                                                                                                                                  |
| Repo des-configurado (y no soy autor)                                                                                                                                                       | Se elimina                                                                                                                                                  |

Orden de tarjetas: abiertas por `updated_on` descendente; cerradas (rechazadas) al final.

La reaparición compara contra el `updated_on` que tenía el PR al quitarlo, que es **reloj de Bitbucket** (validado: pedir cambios actualiza `updated_on` y el `participated_on` de quien los pidió coincide con él). Así no depende del reloj de la PC: con el reloj atrasado, un pedido que ya existía al quitar no lo hace reaparecer, y con el reloj adelantado no se pierde uno nuevo. `hiddenAt` (reloj local) es solo informativo.

**API del tracker para el poller** (`src-tauri/src/tracker/`, todo puro salvo `store`):

1. `pending_lookups(&estado, &observación)` → PRs a consultar en detalle. La observación lleva los listados, los repos seguidos y qué fuentes fallaron (`failed_workspaces`, `failed_repos`).
2. `needs_build_refresh(&estado, &pr)` y `summarize_builds(&statuses)` → builds a refrescar y su resumen.
3. `reconcile(&estado, &observación, &consultas, &builds)` → estado nuevo + eventos (`Added`, `Updated`, `ChangesRequested`, `Reappeared`, `Merged`, `Declined`, `Removed`). `synced_once` indica si ya hubo un primer ciclo (el primero trae todo como `Added`).
4. El poller aplica el paso 3 con `TrackerStore::reconcile(&observación, &consultas, &builds)`, que reconcilia **sobre el estado actual dentro del lock** (así no pisa lo que el usuario colapsó o quitó durante el ciclo) y persiste solo si cambió algo. Los comandos usan `TrackerStore::update` y `view::cards(&estado)` arma las tarjetas.

### Contrato frontend ↔ backend

**Comandos** (todos validan su entrada en Rust):

| Comando                                    | Ventana          | Descripción                                                                                                                                                            |
| ------------------------------------------ | ---------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `get_snapshot`                             | widget, settings | Snapshot actual (cards + estado de sync)                                                                                                                               |
| `refresh_now`                              | widget, settings | Despierta el poller                                                                                                                                                    |
| `set_collapsed(key, collapsed)`            | widget           | Persiste colapso                                                                                                                                                       |
| `remove_pr(key)`                           | widget           | Oculta/elimina (la confirmación es UI)                                                                                                                                 |
| `open_pr(key)`                             | widget           | Abre en el navegador la URL **guardada en Rust** (nunca una URL enviada por el frontend); se valida el host parseado (`https`, `bitbucket.org`, sin usuario ni puerto) |
| `report_content_height(px)`                | widget           | Rust ajusta y recorta el alto de la ventana                                                                                                                            |
| `get_compact` / `set_compact(compact)`     | widget           | Modo compacto del widget (se guarda en la configuración)                                                                                                               |
| `open_settings`                            | widget           | Crea/enfoca la ventana settings                                                                                                                                        |
| `get_settings` / `update_settings(patch)`  | settings         | Config no secreta                                                                                                                                                      |
| `get_account`                              | settings         | `{ configured, displayName, tokenExpiresOn?, tokenExpiresInDays? }` (nunca el token)                                                                                   |
| `save_credentials(token, expiresOn?)`      | settings         | Valida con `GET /2.0/user` antes de guardar en el llavero; devuelve `{ account, writeScopes }` (scopes que no son de lectura, para avisar)                             |
| `set_token_expiry(expiresOn?)`             | settings         | Cambia el vencimiento sin volver a pedir el token                                                                                                                      |
| `get_autostart` / `set_autostart(enabled)` | settings         | Inicio con el sistema (`tauri-plugin-autostart`; el estado lo informa el sistema)                                                                                      |
| `clear_credentials`                        | settings         | Borra el token del llavero y el estado                                                                                                                                 |
| `list_workspaces`                          | settings         | Para el selector                                                                                                                                                       |
| `search_repositories(ws, query, page)`     | settings         | `role=member` + `q=name~"..."`                                                                                                                                         |

Cada comando necesita su permiso `allow-<comando>` en la capability de la ventana (`src-tauri/capabilities/widget.json` y `settings.json`): el widget no puede invocar los de credenciales ni los de configuración. `get_layer_mode` y `set_layer_mode` están en las dos; el selector de capa queda en el widget (`LayerControl`), como lo pidió el usuario en los Hitos 5/6. Los plugins de notificación y autostart no dan permisos al frontend: se usan solo desde Rust.

**Eventos**: `snapshot://updated` (payload `Snapshot`), `settings://updated` (payload `SettingsView`).

**Tipos compartidos** generados desde Rust con **`ts-rs`** a `src/ipc/bindings/` (evita desalineación de tipos entre front y back):

- Se regeneran al correr `cargo test` (`TS_RS_EXPORT_DIR` en `src-tauri/.cargo/config.toml`) y se commitean; la CI falla si quedaron desactualizados.
- No se editan a mano (ESLint y Prettier los ignoran).
- Los ids de PR se exportan como `number` (`#[ts(type = "number")]`): son chicos y un `bigint` no se puede serializar a JSON.
- Las fechas llegan como texto ISO 8601 (`chrono` serializa así).

### Persistencia

| Dato                                                                                           | Dónde                                                          | Formato                                                                                                                                                      |
| ---------------------------------------------------------------------------------------------- | -------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Token                                                                                          | Llavero del SO (`keyring`), servicio = identificador de la app | Secreto                                                                                                                                                      |
| Configuración (repos, intervalo, capa, fecha de vencimiento del token, cuenta, notificaciones) | `settings.json` en el directorio de config de la app           | JSON con `version`, escritura atómica (tmp + rename); si está dañado → `settings.json.bak` y valores por defecto                                             |
| Estado del tracker (colapsados, ocultos, rechazados, cache `updated_on`)                       | `tracker.json` en el directorio de datos de la app             | JSON con `version`, escritura atómica (tmp + rename); si está dañado → `tracker.json.bak` y estado vacío; si existe pero no se puede leer, no se sobrescribe |

Se usa `serde_json` directo desde Rust (sin `tauri-plugin-store`); el frontend **no tiene acceso a archivos**: todo cambio pasa por comandos que validan. El token se guarda en el llavero con servicio `io.github.ferrna.prwidget` y cuenta `bitbucket-api-token`.

### Seguridad (modelo)

| Amenaza                                           | Mitigación                                                                                                                                                                   |
| ------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Robo del token desde disco                        | Solo en el llavero del SO; nunca en archivos, logs, ni `localStorage`                                                                                                        |
| Robo del token vía la interfaz (XSS)              | El token nunca cruza al frontend; React escapa texto; regla ESLint que prohíbe `dangerouslySetInnerHTML`; CSP estricta sin contenido remoto (avatares → iniciales)           |
| Fuga del token a otro host                        | Base URL fija `https://api.bitbucket.org/2.0`; cada `next` de paginación se valida contra ese host antes de seguirlo; política de redirects restringida; solo HTTPS (rustls) |
| Abuso de privilegios del token                    | 4 scopes de **solo lectura**; expiración ≤ 1 año con aviso 14 días antes                                                                                                     |
| Frontend comprometido llamando comandos sensibles | Capabilities por ventana + manifiesto de permisos por comando en `build.rs` (el widget no puede llamar `save_credentials`, etc.)                                             |
| Abrir URLs arbitrarias                            | `opener` sin permiso para el frontend; Rust abre solo URLs guardadas y validadas                                                                                             |
| Actualización maliciosa                           | Updater con firma propia (clave privada fuera del repo, en GitHub Secrets)                                                                                                   |
| Binario alterado                                  | Opción principal: compilar desde el código fuente; releases con `SHA256SUMS`                                                                                                 |
| Dependencias vulnerables                          | Lockfiles versionados, Dependabot, `cargo audit` y `pnpm audit` en CI                                                                                                        |
| Datos de la empresa en el repo público            | Nada hardcodeado (workspaces, repos, emails); todo se configura en runtime; `.gitignore` estricto                                                                            |

CSP inicial propuesta: `default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; connect-src ipc: http://ipc.localhost; object-src 'none'; base-uri 'none'; frame-ancestors 'none'` (se ajusta si Vite/React necesitan algo más en dev).

### Publicación desde GitHub personal

| Vía                                      | Para quién                                             | Cómo                                                                                                                                                                                                                                      |
| ---------------------------------------- | ------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Compilar desde el código** (principal) | Devs que quieren cero advertencias y auditar el código | `git clone` → `pnpm install` → `pnpm tauri build` → instalar el binario generado localmente (sin Mark-of-the-Web → sin SmartScreen/Gatekeeper)                                                                                            |
| **GitHub Releases** (secundaria)         | Devs que prefieren descargar                           | Tag `v*` → `release.yml` con `tauri-action` compila Windows (x64) y macOS (Apple Silicon + Intel), publica instaladores + `SHA256SUMS` + `latest.json`. Primera instalación con la advertencia (una vez); luego el updater actualiza solo |

Repo **público** recomendado: GitHub Actions es gratis e ilimitado en repos públicos (en privados, los runners de macOS consumen el cupo gratuito 10× más rápido), y el updater puede leer `latest.json` sin credenciales. Requiere que no haya nada de la empresa en el código (ver tabla de seguridad).

### Calidad y tests

- Rust: `cargo fmt`, `cargo clippy -D warnings`, `cargo test`. Tests unitarios de `tracker::reconcile` (todas las filas de la tabla de reglas), `bitbucket::client` contra servidor HTTP simulado (`wiremock`): paginación, validación de host en `next`, mapeo 401/403/404/429, y `settings` (validación). El test contra el llavero real está marcado `#[ignore]` (en CI no hay llavero utilizable) y se corre a mano: `cargo test -- --ignored keyring_real`.
- Frontend: ESLint + Prettier + `tsc --noEmit`; Vitest + Testing Library con `mockIPC` para `PrCard`, `ConfirmRemoveDialog` (foco, Esc, confirmar/cancelar), `RepoSelector` (estimación de cuota).
- CI en Windows y macOS en cada push/PR.
- Checklist manual por SO al cerrar cada hito de UI/ventana (capa, Win+D, Spaces, multi-monitor, escalado 125/150 %).

---

## Decisiones de diseño

| #   | Decisión                                                                                                                                            | Alternativas descartadas y por qué                                                                                              |
| --- | --------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| D1  | **Tauri 2 + React + TypeScript + Vite**                                                                                                             | Electron: 10× más pesado, sin `alwaysOnBottom` nativo. Extensión de Cursor o de navegador: no pueden fijar UI en el escritorio. |
| D2  | **Toda la lógica en Rust; frontend solo presentación**                                                                                              | HTTP desde el frontend (`tauri-plugin-http`): el token tendría que estar en JS → mayor superficie de ataque.                    |
| D3  | **Token en el llavero del SO con `keyring` 4.x**                                                                                                    | Stronghold: requiere custodiar una contraseña maestra. Archivo o store: texto plano.                                            |
| D4  | **Solo Bearer** (validado contra la API real)                                                                                                       | Basic: funciona pero obliga a pedir y guardar el email; sin beneficio.                                                          |
| D5  | **Polling con un único loop y refresco manual por `Notify`**                                                                                        | Webhooks + relay: requiere servidor y admin de repos. Timers múltiples: riesgo de ciclos concurrentes.                          |
| D6  | **Participantes dentro del listado (`fields=+values.participants`), builds solo cuando cambia `updated_on` o hay build en curso, y caché ETag/304** | Pedir el detalle y los builds de cada PR en cada ciclo: multiplica la cuota.                                                    |
| D7  | **Reconciliación como función pura que devuelve eventos**                                                                                           | Lógica dentro del poller: difícil de testear; los eventos alimentan las notificaciones (R12).                                   |
| D8  | **Clave de PR = `repository.uuid#id`**                                                                                                              | `workspace/slug#id`: cambia si se renombra el repo.                                                                             |
| D9  | **Posición calculada a mano con `primary_monitor().work_area()`**                                                                                   | `tauri-plugin-positioner`: usa el monitor actual y no respeta barra de tareas/menú. `window-state`: restauraría otra posición.  |
| D10 | **Dos ventanas (widget y settings) con capabilities separadas**                                                                                     | Configuración dentro del widget: ventana diminuta, sin foco, y mezcla permisos sensibles con la vista siempre visible.          |
| D11 | **Tipos compartidos generados con `ts-rs`**                                                                                                         | Tipos duplicados a mano: desalineación silenciosa front/back. `tauri-specta`: sigue en RC.                                      |
| D12 | **Sin avatares remotos (iniciales)**                                                                                                                | Cargar avatares: obliga a abrir `img-src` a hosts de Atlassian y filtra la IP del usuario a terceros.                           |
| D13 | **Autostart desactivado por defecto**, interruptor en configuración                                                                                 | Activarlo sin preguntar.                                                                                                        |
| D14 | **UI solo en español**, fechas relativas con `Intl.RelativeTimeFormat('es')`, tema según el sistema                                                 | i18n completo: innecesario para 10 usuarios.                                                                                    |
| D15 | **pnpm** como gestor de paquetes                                                                                                                    | Ya instalado; lockfile determinista.                                                                                            |
| D16 | **Distribución principal: compilar desde fuente; secundaria: GitHub Releases + updater firmado**                                                    | Solo binarios: advertencias del SO y menos confianza auditable.                                                                 |
| D17 | **Sin `tauri-plugin-window-state` ni positioner**                                                                                                   | Ver D9.                                                                                                                         |
| D18 | **rustls** para TLS                                                                                                                                 | native-tls: comportamiento distinto por SO.                                                                                     |

---

## Plan por hitos

| Hito                                 | Contenido                                                                                                                                                                                                                                                                          | Resultado verificable                                                                |
| ------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------ |
| **0. Prerrequisitos y validaciones** | ~~Validaciones de API (G2, G3, G9, G10, G17)~~ **hechas el 2026-12-09**. Pendiente: instalar Rust + MSVC (G1); prototipo mínimo de ventana en Windows para G5, G8; verificar APIs de G15; preparar checklist de macOS (G6) para el compañero con Mac                               | Documento `plans/hito0-resultados.md` con cada validación ✅/❌ y la decisión tomada |
| **1. Estructura**                    | Scaffold Tauri+React+TS con pnpm; árbol de carpetas; lint/format/typecheck; Vitest; `cargo fmt/clippy/test`; CI en Windows y macOS; `.gitignore`, README, LICENSE, SECURITY.md; CSP y capabilities base; ventana widget posicionada en la esquina con capa configurable vía config | `pnpm tauri dev` abre una ventana vacía en la esquina superior derecha; CI verde     |
| **2. Núcleo Rust**                   | `error`, `credentials`, `settings`, `bitbucket/*` con tests (wiremock)                                                                                                                                                                                                             | `cargo test` cubre paginación segura, errores y auth                                 |
| **3. Tracker**                       | `tracker/*` (modelo, reconcile, view, store) con tests de todas las reglas                                                                                                                                                                                                         | Tests de cada fila de la tabla de reglas                                             |
| **4. Poller + IPC**                  | `poller`, `commands`, eventos, `ts-rs`                                                                                                                                                                                                                                             | Snapshot real llega al frontend                                                      |
| **4b. Notificaciones**               | Eventos con rol, `notify` (plan puro + entrega con `tauri-plugin-notification`), preferencias, clic que abre el PR                                                                                                                                                                 | Tests del plan de avisos + pruebas manuales N1–N9                                    |
| **5. Ventanas y sistema**            | `window` (capa, alto, mover con el mouse y recordar la posición, traer al frente), tray, single-instance, Dock en macOS                                                                                                                                                            | Checklist manual Windows/macOS                                                       |
| **6. UI widget**                     | Header arrastrable, tarjetas con estado por rol, colapsar, modal de quitar, modo compacto con contadores, capa colapsable, estados vacíos, aviso de vencimiento del token                                                                                                          | Tests Vitest + revisión visual                                                       |
| **7. UI configuración**              | Credenciales (vencimiento con aviso, scopes de más), selector de repos paginado con estimación de cuota, preferencias, inicio con el sistema                                                                                                                                       | Tests Vitest + flujo completo manual                                                 |
| **8. Endurecimiento**                | CSP revisada, capabilities por ventana documentadas, `docs/seguridad.md` con modelo de amenazas, `cargo audit` y `pnpm audit` en la CI                                                                                                                                             | Audits en la CI + revisión de seguridad sin hallazgos altos                          |
| **9. Distribución**                  | `release.yml` con `tauri-action`, updater firmado (Ed25519), `SHA256SUMS`, guías de instalación para Windows y macOS                                                                                                                                                               | Release `v0.1.0` publicado con instaladores                                          |

---
