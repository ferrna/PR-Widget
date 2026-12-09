# Revisión: estructura y arquitectura — PR Widget (Bitbucket Cloud)

> Fase 1 del protocolo `/implement` · tarea `estructura-arquitectura` · 2026-12-08
> Proyecto nuevo (carpeta vacía): esta revisión no audita código existente, sino que **verifica contra documentación oficial** todo lo que la arquitectura va a usar, define la arquitectura completa y lista los gaps a resolver antes y durante la implementación.

---

## Contexto

App de escritorio para **Windows y macOS**, para ~10 desarrolladores internos, desarrollada en tiempo libre (sin presupuesto). Muestra como **widget fijo en la esquina superior derecha** las tarjetas de los pull requests de **Bitbucket Cloud** en los que el usuario es **autor** o **revisor**, hasta que se mergean.

### Requisitos confirmados por el usuario

| # | Requisito |
|---|---|
| R1 | Windows + macOS. |
| R2 | Mostrar PRs creados por el usuario y PRs donde es revisor. |
| R3 | Una tarjeta por PR con su estado (aprobaciones, cambios pedidos, build, borrador, rechazado). |
| R4 | Cada tarjeta se puede **colapsar individualmente** (sin acciones masivas). |
| R5 | Cada tarjeta se puede **quitar individualmente con modal de confirmación**. |
| R6 | Un PR quitado **reaparece si se piden cambios**. |
| R7 | PR **mergeado → desaparece automáticamente**. PR **rechazado → se queda** (marcado) hasta que el usuario lo quite. |
| R8 | Ventana en la **esquina superior derecha**, por defecto en la **capa de escritorio (detrás de las ventanas)**, configurable a **siempre encima**. |
| R9 | **Repos a escuchar configurables** por cada usuario (para los PRs como revisor). |
| R10 | Sin sockets/webhooks: **polling**. |
| R11 | Sin certificados de firma pagos. Código en **GitHub personal**. |
| R12 | Notificaciones nativas → **segunda versión** (la arquitectura debe dejar el punto de extensión listo). |

### Alcance de esta tarea

Esta revisión define la **arquitectura completa** de la app y un **roadmap por hitos** (sección "Plan por hitos"). Propuesta de alcance para el proxy y la implementación de *esta* tarea: **Hito 0 (validaciones) + Hito 1 (estructura del proyecto)**. Cada hito siguiente sería su propio ciclo `/implement`, para que ninguno quede a medias. *(A confirmar por el usuario.)*

---

## Archivos analizados

Al ser un proyecto nuevo, lo "analizado" es el entorno local y las fuentes oficiales.

| Fuente | Qué se verificó | Estado |
|---|---|---|
| Carpeta del proyecto | Carpeta vacía, no es repo git | Vacía |
| Entorno local | Node v22.11.0, npm 10.9.0, pnpm 10.33.0, git 2.47.0 | ✅ |
| Entorno local | `rustc` / `cargo` | ❌ No instalados |
| Spec oficial `https://api.bitbucket.org/swagger.json` | Endpoints, scopes por endpoint, modelos `pullrequest`, `participant`, `commitstatus`, paginación, BBQL, partial responses | ✅ leído |
| support.atlassian.com/bitbucket-cloud/docs/create-an-api-token/ · using-api-tokens/ · api-token-permissions/ · api-request-limits/ | Tokens con scopes, uso HTTP, límites | ✅ leído |
| atlassian.com/blog (deprecación app passwords) · developer.atlassian.com changelog | Fechas de deprecación, soporte Bearer | ✅ leído |
| community.atlassian.com (remoción `/2.0/pullrequests/{user}`, fin de APIs cross-workspace) | Endpoints eliminados | ⚠️ parcialmente (resúmenes) |
| v2.tauri.app: create-project, prerequisites, reference/config, security/capabilities, security/csp, develop/calling-rust, state-management, calling-frontend, tests/mocking | Scaffolding, config de ventana, seguridad, IPC, tests | ✅ leído |
| v2.tauri.app/plugin: positioner, store, autostart, single-instance, opener, notification, updater, window-state, stronghold, http-client · learn/system-tray | Plugins | ✅ leído |
| v2.tauri.app/distribute: sign/windows, sign/macos, pipelines/github | Distribución sin certificado, CI | ✅ leído |
| docs.rs: `tauri` 2.13.0 (`Window`, `Monitor`, `WindowEvent`), `tao` 0.38.0, `keyring` 4.2.0 | Firmas de API, notas de plataforma | ✅ leído |
| github.com/tauri-apps/tauri/issues/9597 · tao/issues/890 · releases 2.12.1 | Limitaciones de `always_on_bottom`, `macOSPrivateApi` | ✅ leído |

---

## Estado actual detallado

### Entorno
- Hay Node 22 + pnpm 10 → suficiente para el frontend.
- **Falta toolchain Rust** (rustup, `stable-msvc`) y hay que verificar **MSVC Build Tools ("Desktop development with C++")**. WebView2 viene con Windows 11. Los plugins actuales de Tauri piden **Rust ≥ 1.94**.
- Para compilar y probar en macOS hace falta **una Mac** con Xcode Command Line Tools (no se puede compilar macOS desde Windows; GitHub Actions sí puede compilarlo, pero la UI hay que probarla en una Mac real).

### Bitbucket Cloud API (verificado)

**Autenticación**
- App passwords: deprecadas; creación deshabilitada 2025-09-09, dejaron de funcionar 2026-06-09.
- **API token con scopes**: se crea en Atlassian Account → Security → "Create API token with scopes" → app Bitbucket. **Expiración obligatoria, máximo 1 año.** El token se muestra una sola vez.
- Uso: `Authorization: Basic base64(email:token)` o **`Authorization: Bearer <token>`** (soportado desde 2026-08-18, no requiere email).
- **Scopes mínimos** (los de API token no se implican entre sí):

| Necesidad | Endpoint | Scope |
|---|---|---|
| Usuario actual (uuid, nombre) | `GET /2.0/user` | `read:user:bitbucket` |
| Workspaces del usuario | `GET /2.0/user/workspaces` | `read:workspace:bitbucket` |
| Repos del workspace (selector) | `GET /2.0/repositories/{ws}?role=member&q=...` | `read:repository:bitbucket` |
| PRs, detalle, statuses | `.../pullrequests*` | `read:pullrequest:bitbucket` |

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

### Validaciones contra la API real (2026-12-09, token con los 4 scopes)

> Sin nombres de workspace/repos/usuarios: el repo será público.

| Prueba | Resultado | Consecuencia en el diseño |
|---|---|---|
| `GET /2.0/user` con **Bearer** | ✅ 200 | **Bearer por defecto; no se pide email** (D4 cerrada). |
| `GET /2.0/user` con Basic (email + token) | ✅ 200 | No hace falta; no se implementa. |
| Cabecera de respuesta `x-oauth-scopes` | ✅ Lista los scopes concedidos al token | Al guardar el token, la app verifica que estén los 4 scopes y dice cuál falta. |
| Cabeceras `X-RateLimit-*` | ❌ No llegan con token personal | Confirmado: la cuota se estima en la app. |
| `GET /2.0/user/workspaces` | ✅ 200 | Selector de workspace. |
| `GET /2.0/repositories/{ws}?role=member&sort=-updated_on` | ✅ 200; un workspace real tiene **~170 repos** | El selector necesita búsqueda y paginación (no una lista plana). |
| `GET /2.0/workspaces/{ws}/pullrequests/{uuid}` | ✅ 200, filtra por autor (verificado `author.uuid`); `state` repetible funciona en este endpoint | "Mis PRs" confirmado. |
| `q=reviewers.uuid="{uuid}"` | ✅ Funciona | G3 cerrado. |
| ⚠️ Parámetro `state=OPEN` **junto con `q`** en el listado por repo | **Se ignora**: devolvió también un PR `MERGED` | **El estado va dentro del BBQL**: `q=state="OPEN" AND reviewers.uuid="{uuid}"` (verificado ✅). |
| `fields=%2Bvalues.participants...` en listados (repo y workspace) | ✅ Devuelve `participants[]` con `role`, `state`, `user.uuid`, `participated_on` | G9 cerrado: **se elimina el paso de "detalle por PR"** del poller. |
| Revisores sin acción | Aparecen en `participants` con `role: REVIEWER`, `state: null`, `participated_on: null` | Total de revisores y aprobaciones se calculan desde `participants`. |
| `changes_requested` también en `role: PARTICIPANT` | ✅ Observado | "Cambios pedidos" cuenta a cualquier participante, no solo revisores. |
| `participated_on` de un participante con `changes_requested` | Igual al `updated_on` del PR (mismo instante) | Evidencia de que `participated_on` = momento de su última acción y que pedir cambios actualiza `updated_on`. Regla de reaparición (G4) respaldada. |
| `GET .../pullrequests/{id}` con `fields` | ✅ `state`, `draft`, `comment_count`, `task_count`, `links.html.href`, ramas, `destination.repository.uuid` | Modelo confirmado. |
| `GET .../pullrequests/{id}/statuses` | ✅ 200 (paginado) | Builds confirmado. |
| `If-None-Match` con el `ETag` previo | ✅ **304 sin cuerpo** | El cliente cachea por URL y reenvía el ETag. Si el 304 consume cuota: no medible (no hay cabeceras). |
| Token de Atlassian sin scopes de Bitbucket | 401 con `error.message` explicativo | La app muestra `error.message`. |

### Tauri 2 (verificado)

- Versiones estables: `tauri` **2.13.0**, `@tauri-apps/cli` **2.13.0**, `@tauri-apps/api` **2.13.0**. Scaffolding: `pnpm create tauri-app` (React + TypeScript).
- **Ventana** (`WindowConfig`): `alwaysOnBottom`, `alwaysOnTop`, `decorations`, `transparent`, `skipTaskbar` (**no soportado en macOS**), `resizable`, `shadow`, `visibleOnAllWorkspaces` (**no soportado en Windows**), `focus`. Runtime: `Window::set_always_on_bottom(bool)`, `Window::set_always_on_top(bool)`.
- **`always_on_bottom` en Windows**: "no hay garantía de que quede al fondo, pero lo intenta". Issue **#9597**: al crearse, la ventana enfocada queda arriba; workaround `focus: false` / re-aplicar tras mostrar. Comportamiento con **Win+D** y **Mission Control**: **no documentado → validar**.
- Transparencia en macOS: desde **2.12.1** ya no hace falta `macOSPrivateApi`.
- **Monitores**: `primary_monitor()`, `available_monitors()`, `Monitor::work_area()` (excluye barra de tareas / menú), `scale_factor()`, evento `WindowEvent::ScaleFactorChanged`. No hay evento de "monitor conectado/desconectado".
- `tauri-plugin-positioner` `TopRight` usa el **monitor actual y el área completa** (sin work area) → **no sirve tal cual**; se calcula a mano con `primary_monitor().work_area()`.
- **Seguridad**: capabilities en `src-tauri/capabilities/*.json` por ventana; CSP solo activa si se define en `app.security.csp`.
- **Secretos**: crate `keyring` **4.2.0**; features por defecto ya usan Keychain (macOS) y Credential Manager (Windows). `tauri-plugin-stronghold` descartado (archivo cifrado cuya contraseña habría que custodiar aparte).
- **HTTP**: `reqwest` directo desde Rust (no hace falta `tauri-plugin-http` si el frontend no hace requests).
- **IPC**: comandos `#[tauri::command]` async, estado con `app.manage(...)` + `State<'_, T>`, eventos con `Emitter::emit`.
- **Plugins**: `single-instance` (registrar primero), `store`, `autostart`, `opener`, `updater` (firma propia gratuita con `tauri signer generate`, `latest.json`, compatible con GitHub Releases), `notification` (v2), `log`. `window-state` **descartado** (restauraría una posición distinta a la esquina fija).
- **Tray**: feature `tray-icon`, `TrayIconBuilder` con menú.
- **Distribución sin certificado**: Windows → SmartScreen avisa en descargas por navegador; **Smart App Control puede bloquear** apps sin firma. macOS → firma ad-hoc `signingIdentity: "-"`; el usuario habilita en Privacidad y Seguridad. GitHub Action oficial `tauri-apps/tauri-action@v1`.
- **Tests**: Rust `cargo test` (+ módulo `tauri::test` con feature `test`); frontend Vitest + `mockIPC` de `@tauri-apps/api/mocks`.
- **Suspensión / red**: sin API nativa en Tauri → detección por salto de reloj monotónico + errores de red.

---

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

**Principio rector**: el frontend es solo presentación. Toda la red, los secretos, la persistencia y las reglas de negocio viven en Rust. El frontend recibe un *snapshot* ya calculado y solo envía intenciones (colapsar, quitar, refrescar, guardar configuración).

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
│  │     ├─ SettingsApp.tsx
│  │     ├─ CredentialsForm.tsx
│  │     ├─ RepoSelector.tsx  # workspace + búsqueda + checkboxes + estimación de cuota
│  │     └─ GeneralSettings.tsx # capa (fondo/encima), intervalo, inicio con el sistema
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
│     ├─ bitbucket/
│     │  ├─ mod.rs
│     │  ├─ client.rs         # reqwest, auth, paginación segura, mapeo de errores
│     │  ├─ endpoints.rs      # user, workspaces, repos, PRs, detalle, statuses
│     │  └─ models.rs         # structs serde (subset de la API)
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

| Ventana | Config | Notas |
|---|---|---|
| `widget` | `decorations:false`, `transparent:true`, `resizable:false`, `shadow:false`, `skipTaskbar:true`, `focus:false`, `alwaysOnBottom:true`, `visible:false`, ancho 360 px | Se muestra recién después de posicionarse (evita parpadeo). Alto = alto del contenido, recortado al `work_area`; si no entra, scroll interno. |
| `settings` | Ventana normal con decoraciones, creada bajo demanda desde el engranaje o el tray; instancia única | Formulario de token, selector de repos, preferencias. |

- **Posición**: `x = wa.x + wa.width − ancho − margen`, `y = wa.y + margen` usando `primary_monitor().work_area()` en píxeles físicos. Se recalcula en `ScaleFactorChanged`, cuando cambia el alto del contenido y con un chequeo periódico liviano (cada 30 s) para cambios de monitor/resolución.
- **Capa**: modo `Fondo` → `set_always_on_top(false)` + `set_always_on_bottom(true)` y se re-aplica al perder el foco (workaround #9597). Modo `Encima` → `set_always_on_bottom(false)` + `set_always_on_top(true)`.
- **macOS**: sin ícono en el Dock (activation policy `Accessory`, a verificar en el Hito 0), `visibleOnAllWorkspaces:true` para que aparezca en todos los Spaces; el acceso a la app es por el ícono de la barra de menús.
- **Tray / barra de menús**: Mostrar/ocultar widget · Actualizar ahora · Configuración · Salir.

### Flujo de sincronización (poller)

Cada ciclo (intervalo configurable: 1, 2 (por defecto), 5 o 10 min; también al pulsar "Actualizar" o al guardar configuración):

1. **Mis PRs**: por cada workspace del usuario → `GET /2.0/workspaces/{ws}/pullrequests/{uuid}?state=OPEN&fields=<campos>,%2Bvalues.participants...` (paginado).
2. **Soy revisor**: por cada repo configurado → `GET /2.0/repositories/{ws}/{repo}/pullrequests?q=state="OPEN" AND reviewers.uuid="{uuid}"&fields=<campos>,%2Bvalues.participants...` (paginado). **El estado va dentro de `q`**: el parámetro `state` se ignora cuando hay `q` (validado).
3. *(Eliminado: los participantes ya vienen en los listados — validado.)*
4. **Builds**: `GET .../statuses` solo para PRs nuevos, con `updated_on` cambiado o con algún status `INPROGRESS`.
   Todas las requests reenvían el `ETag` guardado (`If-None-Match`); un `304` reutiliza la respuesta cacheada (validado).
5. **Desaparecidos**: un PR seguido que ya no aparece como `OPEN` → `GET .../pullrequests/{id}` una vez:
   - `MERGED` → se elimina del estado (R7).
   - `DECLINED` / `SUPERSEDED` → queda como tarjeta cerrada "Rechazado", sin volver a consultarse (R7).
   - `OPEN` pero ya no soy revisor → se elimina.
   - `404/403` (repo borrado o sin acceso) → se elimina.
6. **Reconciliar** (función pura) → nuevo `TrackerState` + lista de eventos de dominio (`Added`, `Updated`, `ChangesRequested`, `Reappeared`, `Merged`, `Declined`, `Removed`). **Los eventos son el punto de extensión para las notificaciones de la v2 (R12).**
7. Persistir (escritura atómica) y emitir `snapshot://updated` al frontend.

**Presupuesto de cuota** (ejemplo: 2 workspaces + 10 repos, cada 2 min): (2 + 10) × 30 = **360 req/h** + detalles ocasionales, contra 1.000/h. El selector de repos mostrará la **estimación en vivo** y advertirá por encima de ~600 req/h (la cuota es por usuario y la comparten otras herramientas que use la misma cuenta).

**Errores y backoff**:
- `401` → estado `unauthorized` ("token inválido o vencido"), se detiene el polling hasta que se guarde un token nuevo.
- `429` → backoff exponencial (2×, máx. 30 min), respetando `Retry-After` si llegara.
- Error de red → estado `offline`, reintento con backoff; al volver la red, ciclo inmediato.
- Suspensión detectada (salto del reloj monotónico mayor que 2× el intervalo) → ciclo inmediato al despertar.
- Ciclos **nunca concurrentes** (un único loop; el refresco manual solo "despierta" el loop mediante `tokio::sync::Notify`).

### Reglas de las tarjetas (dominio)

Clave de un PR: `"{repository.uuid}#{id}"` (estable ante renombres de repo).

| Situación | Resultado |
|---|---|
| PR abierto, soy autor y/o revisor | Tarjeta visible (rol: Autor / Revisor / ambos) |
| Usuario colapsa | `collapsed=true` persistido; tarjeta en una línea |
| Usuario quita (tras confirmar) | `hidden = { at, changesRequestedBy: [uuids con changes_requested en ese momento] }` |
| PR oculto y aparece un participante con `changes_requested` que **no estaba** en `changesRequestedBy`, **o** cuyo `participated_on` es **posterior** a `hidden.at` | Se borra `hidden` → **reaparece** (R6), evento `Reappeared` |
| `MERGED` | Se elimina del estado (aunque estuviera oculto) |
| `DECLINED` / `SUPERSEDED` | Tarjeta cerrada "Rechazado"; al quitarla se elimina definitivamente |
| Dejo de ser revisor y no soy autor | Se elimina |
| Repo des-configurado (y no soy autor) | Se elimina |

Orden de tarjetas: abiertas por `updated_on` descendente; cerradas (rechazadas) al final.

### Contrato frontend ↔ backend

**Comandos** (todos validan su entrada en Rust):

| Comando | Ventana | Descripción |
|---|---|---|
| `get_snapshot` | widget | Snapshot actual (cards + estado de sync) |
| `refresh_now` | widget, settings | Despierta el poller |
| `set_collapsed(key, collapsed)` | widget | Persiste colapso |
| `remove_pr(key)` | widget | Oculta/elimina (la confirmación es UI) |
| `open_pr(key)` | widget | Abre en el navegador la URL **guardada en Rust** (nunca una URL enviada por el frontend); se valida que empiece con `https://bitbucket.org/` |
| `report_content_height(px)` | widget | Rust ajusta y recorta el alto de la ventana |
| `open_settings` | widget | Crea/enfoca la ventana settings |
| `get_settings` / `update_settings(patch)` | settings | Config no secreta |
| `get_account` | settings | `{ configured, displayName, tokenExpiresOn? }` (nunca el token) |
| `save_credentials(token, expiresOn?)` | settings | Valida con `GET /2.0/user` antes de guardar en el llavero |
| `clear_credentials` | settings | Borra el token del llavero y el estado |
| `list_workspaces` | settings | Para el selector |
| `search_repositories(ws, query, page)` | settings | `role=member` + `q=name~"..."` |

**Eventos**: `snapshot://updated` (payload `Snapshot`), `settings://updated`.

**Tipos compartidos** generados desde Rust con **`ts-rs`** a `src/ipc/bindings/` (evita desalineación de tipos entre front y back).

```ts
// forma orientativa del DTO (el definitivo lo generará ts-rs)
type Snapshot = {
  cards: PrCard[];
  sync: { phase: 'unconfigured' | 'syncing' | 'idle' | 'offline' | 'rate_limited' | 'unauthorized' | 'error';
          lastSyncAt: string | null; nextSyncAt: string | null; message: string | null };
  tokenExpiresInDays: number | null;
};
type PrCard = {
  key: string; id: number; repoFullName: string; title: string;
  authorName: string; authorInitials: string; roles: ('author' | 'reviewer')[];
  sourceBranch: string; destinationBranch: string; draft: boolean;
  state: 'OPEN' | 'DECLINED' | 'SUPERSEDED';
  approvals: { approved: number; reviewers: number }; changesRequestedBy: string[];
  build: 'SUCCESSFUL' | 'FAILED' | 'INPROGRESS' | 'STOPPED' | 'NONE';
  commentCount: number; taskCount: number; updatedOn: string; collapsed: boolean;
};
```

### Persistencia

| Dato | Dónde | Formato |
|---|---|---|
| Token | Llavero del SO (`keyring`), servicio = identificador de la app | Secreto |
| Configuración (repos, intervalo, capa, autostart, fecha de vencimiento del token) | `settings.json` en el directorio de config de la app | JSON con `version` |
| Estado del tracker (colapsados, ocultos, rechazados, cache `updated_on`) | `tracker.json` en el directorio de datos de la app | JSON con `version`, escritura atómica (tmp + rename) |

Se usa `tauri-plugin-store` **solo desde Rust** (o serde_json directo); el frontend **no recibe permisos de store**: todo cambio pasa por comandos que validan.

### Seguridad (modelo)

| Amenaza | Mitigación |
|---|---|
| Robo del token desde disco | Solo en el llavero del SO; nunca en archivos, logs, ni `localStorage` |
| Robo del token vía la interfaz (XSS) | El token nunca cruza al frontend; React escapa texto; regla ESLint que prohíbe `dangerouslySetInnerHTML`; CSP estricta sin contenido remoto (avatares → iniciales) |
| Fuga del token a otro host | Base URL fija `https://api.bitbucket.org/2.0`; cada `next` de paginación se valida contra ese host antes de seguirlo; política de redirects restringida; solo HTTPS (rustls) |
| Abuso de privilegios del token | 4 scopes de **solo lectura**; expiración ≤ 1 año con aviso 14 días antes |
| Frontend comprometido llamando comandos sensibles | Capabilities por ventana + manifiesto de permisos por comando en `build.rs` (el widget no puede llamar `save_credentials`, etc.) |
| Abrir URLs arbitrarias | `opener` sin permiso para el frontend; Rust abre solo URLs guardadas y validadas |
| Actualización maliciosa | Updater con firma propia (clave privada fuera del repo, en GitHub Secrets) |
| Binario alterado | Opción principal: compilar desde el código fuente; releases con `SHA256SUMS` |
| Dependencias vulnerables | Lockfiles versionados, Dependabot, `cargo audit` y `pnpm audit` en CI |
| Datos de la empresa en el repo público | Nada hardcodeado (workspaces, repos, emails); todo se configura en runtime; `.gitignore` estricto |

CSP inicial propuesta: `default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; connect-src ipc: http://ipc.localhost; object-src 'none'; base-uri 'none'; frame-ancestors 'none'` (se ajusta si Vite/React necesitan algo más en dev).

### Publicación desde GitHub personal

| Vía | Para quién | Cómo |
|---|---|---|
| **Compilar desde el código** (principal) | Devs que quieren cero advertencias y auditar el código | `git clone` → `pnpm install` → `pnpm tauri build` → instalar el binario generado localmente (sin Mark-of-the-Web → sin SmartScreen/Gatekeeper) |
| **GitHub Releases** (secundaria) | Devs que prefieren descargar | Tag `v*` → `release.yml` con `tauri-action` compila Windows (x64) y macOS (Apple Silicon + Intel), publica instaladores + `SHA256SUMS` + `latest.json`. Primera instalación con la advertencia (una vez); luego el updater actualiza solo |

Repo **público** recomendado: GitHub Actions es gratis e ilimitado en repos públicos (en privados, los runners de macOS consumen el cupo gratuito 10× más rápido), y el updater puede leer `latest.json` sin credenciales. Requiere que no haya nada de la empresa en el código (ver tabla de seguridad).

### Calidad y tests

- Rust: `cargo fmt`, `cargo clippy -D warnings`, `cargo test`. Tests unitarios de `tracker::reconcile` (todas las filas de la tabla de reglas), `bitbucket::client` contra servidor HTTP simulado (`wiremock`): paginación, validación de host en `next`, mapeo 401/403/404/429, y `settings` (validación).
- Frontend: ESLint + Prettier + `tsc --noEmit`; Vitest + Testing Library con `mockIPC` para `PrCard`, `ConfirmRemoveDialog` (foco, Esc, confirmar/cancelar), `RepoSelector` (estimación de cuota).
- CI en Windows y macOS en cada push/PR.
- Checklist manual por SO al cerrar cada hito de UI/ventana (capa, Win+D, Spaces, multi-monitor, escalado 125/150 %).

---

## Gaps identificados

| # | Gap | Archivo(s) / área | Severidad | Notas |
|---|---|---|---|---|
| G1 | Toolchain Rust no instalado; verificar MSVC Build Tools | Entorno | **Critical** | Sin esto no compila nada. Rust ≥ 1.94. |
| G2 | ~~No hay token de Bitbucket de prueba~~ **Resuelto 2026-12-09** | Entorno | **Critical** | Token con los 4 scopes en la variable de usuario `BITBUCKET_API_TOKEN` (el `JIRA_API_TOKEN` existente no servía: sin scopes de Bitbucket). |
| G3 | ~~`q=reviewers.uuid` sin ejemplo oficial~~ **Resuelto: funciona** | `bitbucket/endpoints.rs` | **High** | Hallazgo asociado: con `q`, el parámetro `state` se ignora → el estado va dentro del BBQL. |
| G4 | Detección de "reaparece si piden cambios" depende de la semántica de `participated_on` | `tracker/reconcile.rs` | **High** | **Respaldado por observación**: `participated_on` de quien pidió cambios coincide con el `updated_on` del PR. Se mantiene la regla combinada ("uuid nuevo en changes_requested" **o** `participated_on > hidden.at`). Prueba end-to-end con un PR real pendiente para el Hito 3 (requiere que alguien pida cambios sobre un PR de prueba). |
| G5 | `always_on_bottom` en Windows: no garantizado, issue #9597, Win+D no documentado | `window.rs` | **High** | Si falla, el widget queda encima de otras ventanas o desaparece con Win+D. Validar con prototipo en el Hito 0. |
| G6 | macOS: nivel de ventana de `always_on_bottom`, Spaces, Mission Control, ocultar Dock | `window.rs`, `lib.rs` | **High** | Mismo riesgo que G5 en macOS. Requiere una Mac para validar. |
| G7 | **Confirmado: no hay acceso a una Mac** | Entorno | **High** | Decisión: macOS se compila, pasa clippy y tests en CI (runners macOS de GitHub Actions); la validación visual (capa, Spaces, Dock, llavero) la hace **un compañero con Mac** sobre un build de CI. Hasta entonces, macOS se marca como **beta** en el README. |
| G8 | Interacción (clic, teclado, modal) en una ventana `always_on_bottom` sin foco inicial | `window.rs`, widget | **Medium** | Validar que el modal de confirmación recibe foco y que clicar no sube la ventana por encima. |
| G9 | ~~`fields=+values.participants` no confirmado~~ **Resuelto: funciona** en listados de repo y de workspace | `bitbucket/endpoints.rs` | **Medium** | Se elimina el paso de detalle por PR. |
| G10 | ~~Bearer vs Basic~~ **Resuelto: Bearer** | `bitbucket/client.rs`, `CredentialsForm` | **Medium** | No se pide email. Se valida el token y sus scopes (`x-oauth-scopes`) antes de guardarlo. |
| G11 | La API no informa el vencimiento del token | `settings.rs`, `CredentialsForm` | **Medium** | Pedir la fecha de vencimiento (opcional) al guardar el token y avisar 14 días antes; además, 401 → estado "token inválido o vencido". |
| G12 | 429 / `Retry-After` / cabeceras de cuota no documentadas para token personal | `poller.rs`, `client.rs` | **Medium** | Backoff propio sin depender de cabeceras; estimación de cuota calculada por la app. |
| G13 | Smart App Control puede bloquear binarios sin firma en Windows 11 | Distribución | **Medium** | Compilar desde fuente evita SmartScreen, pero SAC puede bloquear igual si está activo. Validar en una máquina con SAC. |
| G14 | ~~Repo público vs privado~~ **Resuelto: repo público** | Distribución / repo | **Medium** | Actions gratis y updater sin credenciales. Obligación derivada: cero datos de la empresa en el código, fixtures de tests con datos inventados, revisión antes de cada push. |
| G15 | Manifiesto de permisos por comando (`AppManifest` en `build.rs`) y `ActivationPolicy::Accessory` en macOS: API no verificada en esta revisión | `build.rs`, `lib.rs` | **Medium** | Verificar en docs al escribir el proxy; si no existiera, separar por capability y validar la ventana de origen en cada comando (`WebviewWindow` label). |
| G16 | Llavero de macOS con firma ad-hoc: puede volver a pedir permiso tras cada actualización | `credentials.rs`, distribución | **Low** | Documentar "Permitir siempre"; opcional: certificado autofirmado estable en la Mac de build. |
| G17 | ~~ETag / 304 no confirmado~~ **Resuelto: 304 funciona** | `bitbucket/client.rs` | **Low** | Se implementa caché por URL con `If-None-Match`. Si el 304 descuenta cuota sigue sin poder medirse; la estimación de cuota asume que sí. |
| G18 | Sin API de suspensión/red en Tauri | `poller.rs` | **Low** | Salto de reloj monotónico + errores de red. |
| G19 | Semántica exacta de 401 vs 403 (token vencido / falta de scope) | `bitbucket/client.rs` | **Low** | **Parcialmente observado (2026-12-08)** con un token de Atlassian sin scopes de Bitbucket: Basic → `401 {"type":"error","error":{"message":"API Token provided has no Bitbucket scopes."}}`; Bearer → `401 {"type":"error","error":{"message":"Token is invalid, expired, or not supported for this endpoint."}}`. ⇒ El cliente debe mostrar `error.message` de la API en el estado `unauthorized`. Falta: token válido al que le falte **un** scope. |
| G20 | Sin evento de cambio de monitor | `window.rs` | **Low** | `ScaleFactorChanged` + chequeo periódico cada 30 s. |
| G21 | Varios workspaces → una request por workspace para "mis PRs" | `poller.rs` | **Low** | Incluido en la estimación de cuota. |
| G22 | **Node 22.11 es demasiado viejo** (detectado en Fase 2): Vite 8 y Vitest 5 requieren Node ≥ 22.12, y jsdom 31 requiere ≥ 22.22.2 / 24.15 / 26 | Entorno | **Critical** | Sin esto no corre ni el dev server ni los tests. Se instala Node 26 LTS con `fnm` (ya instalado) y se fija con `.node-version`, sin cambiar el Node por defecto de otros proyectos. |

**Critical + High: 7** (G1–G7). Qué pasa si no se resuelven:
- **G1/G2**: no se puede empezar ni validar nada.
- **G3**: no se podrían listar los PRs como revisor de forma filtrada (hay alternativa, más pesada).
- **G4**: R6 incumplido.
- **G5/G6**: R8 incumplido (el requisito central del widget).
- **G7**: la mitad de la app sin probar.

---

## Patrones de referencia

No hay código previo en el proyecto; los patrones a seguir son los de la documentación oficial (fragmentos verificados):

**Estado compartido** (v2.tauri.app/develop/state-management):
```rust
app.manage(Mutex::new(AppState::default()));
#[tauri::command]
fn increase_counter(state: State<'_, Mutex<AppState>>) -> u32 { /* ... */ }
```
Regla: `std::sync::Mutex` salvo que el guard cruce un `.await` (entonces `tokio::sync::Mutex`).

**Eventos al frontend** (v2.tauri.app/develop/calling-frontend):
```rust
use tauri::{AppHandle, Emitter};
app.emit("download-progress", progress).unwrap();
```

**Capability por ventana** (v2.tauri.app/security/capabilities):
```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "main-capability",
  "windows": ["main"],
  "permissions": ["core:window:default"]
}
```

**Tray** (v2.tauri.app/learn/system-tray):
```rust
let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
let menu = Menu::with_items(app, &[&quit_i])?;
TrayIconBuilder::new().menu(&menu).show_menu_on_left_click(true)
  .on_menu_event(|app, e| match e.id.as_ref() { "quit" => app.exit(0), _ => {} })
  .build(app)?;
```

**Single instance** (registrar primero): `app.handle().plugin(tauri_plugin_single_instance::init(|app, args, cwd| {}))`.

**Mock de IPC en tests** (v2.tauri.app/develop/tests/mocking):
```ts
import { mockIPC, clearMocks } from '@tauri-apps/api/mocks';
mockIPC((cmd, args) => { if (cmd === 'get_snapshot') return fixture; });
afterEach(() => clearMocks());
```

**Updater**: clave con `tauri signer generate -w ~/.tauri/pr-widget.key`; `TAURI_SIGNING_PRIVATE_KEY` como secret de GitHub; `plugins.updater.pubkey` (contenido) y `endpoints: ["https://github.com/<user>/<repo>/releases/latest/download/latest.json"]`.

---

## Decisiones de diseño

| # | Decisión | Alternativas descartadas y por qué |
|---|---|---|
| D1 | **Tauri 2 + React + TypeScript + Vite** | Electron: 10× más pesado, sin `alwaysOnBottom` nativo. Extensión de Cursor o de navegador: no pueden fijar UI en el escritorio. |
| D2 | **Toda la lógica en Rust; frontend solo presentación** | HTTP desde el frontend (`tauri-plugin-http`): el token tendría que estar en JS → mayor superficie de ataque. |
| D3 | **Token en el llavero del SO con `keyring` 4.x** | Stronghold: requiere custodiar una contraseña maestra. Archivo o store: texto plano. |
| D4 | **Solo Bearer** (validado contra la API real) | Basic: funciona pero obliga a pedir y guardar el email; sin beneficio. |
| D5 | **Polling con un único loop y refresco manual por `Notify`** | Webhooks + relay: requiere servidor y admin de repos. Timers múltiples: riesgo de ciclos concurrentes. |
| D6 | **Participantes dentro del listado (`fields=+values.participants`), builds solo cuando cambia `updated_on` o hay build en curso, y caché ETag/304** | Pedir el detalle y los builds de cada PR en cada ciclo: multiplica la cuota. |
| D7 | **Reconciliación como función pura que devuelve eventos** | Lógica dentro del poller: difícil de testear; los eventos alimentan las notificaciones de la v2. |
| D8 | **Clave de PR = `repository.uuid#id`** | `workspace/slug#id`: cambia si se renombra el repo. |
| D9 | **Posición calculada a mano con `primary_monitor().work_area()`** | `tauri-plugin-positioner`: usa el monitor actual y no respeta barra de tareas/menú. `window-state`: restauraría otra posición. |
| D10 | **Dos ventanas (widget y settings) con capabilities separadas** | Configuración dentro del widget: ventana diminuta, sin foco, y mezcla permisos sensibles con la vista siempre visible. |
| D11 | **Tipos compartidos generados con `ts-rs`** | Tipos duplicados a mano: desalineación silenciosa front/back. `tauri-specta`: sigue en RC. |
| D12 | **Sin avatares remotos (iniciales)** | Cargar avatares: obliga a abrir `img-src` a hosts de Atlassian y filtra la IP del usuario a terceros. |
| D13 | **Autostart desactivado por defecto**, interruptor en configuración | Activarlo sin preguntar. |
| D14 | **UI solo en español**, fechas relativas con `Intl.RelativeTimeFormat('es')`, tema según el sistema | i18n completo: innecesario para 10 usuarios. |
| D15 | **pnpm** como gestor de paquetes | Ya instalado; lockfile determinista. |
| D16 | **Distribución principal: compilar desde fuente; secundaria: GitHub Releases + updater firmado** | Solo binarios: advertencias del SO y menos confianza auditable. |
| D17 | **Sin `tauri-plugin-window-state` ni positioner** | Ver D9. |
| D18 | **rustls** para TLS | native-tls: comportamiento distinto por SO. |

---

## Plan por hitos

| Hito | Contenido | Resultado verificable |
|---|---|---|
| **0. Prerrequisitos y validaciones** | ~~Validaciones de API (G2, G3, G9, G10, G17)~~ **hechas el 2026-12-09**. Pendiente: instalar Rust + MSVC (G1); prototipo mínimo de ventana en Windows para G5, G8; verificar APIs de G15; preparar checklist de macOS (G6) para el compañero con Mac | Documento `plans/hito0-resultados.md` con cada validación ✅/❌ y la decisión tomada |
| **1. Estructura** | Scaffold Tauri+React+TS con pnpm; árbol de carpetas; lint/format/typecheck; Vitest; `cargo fmt/clippy/test`; CI en Windows y macOS; `.gitignore`, README, LICENSE, SECURITY.md; CSP y capabilities base; ventana widget posicionada en la esquina con capa configurable vía config | `pnpm tauri dev` abre una ventana vacía en la esquina superior derecha; CI verde |
| **2. Núcleo Rust** | `error`, `credentials`, `settings`, `bitbucket/*` con tests (wiremock) | `cargo test` cubre paginación segura, errores y auth |
| **3. Tracker** | `tracker/*` (modelo, reconcile, view, store) con tests de todas las reglas | Tests de cada fila de la tabla de reglas |
| **4. Poller + IPC** | `poller`, `commands`, eventos, `ts-rs` | Snapshot real llega al frontend |
| **5. Ventanas y sistema** | `window` (capa, alto, reposicionamiento), tray, single-instance, autostart, Dock en macOS | Checklist manual Windows/macOS |
| **6. UI widget** | Header, tarjetas, colapsar, modal de quitar, banners, estados vacíos | Tests Vitest + revisión visual |
| **7. UI configuración** | Credenciales, selector de repos con estimación de cuota, preferencias | Tests Vitest + flujo completo manual |
| **8. Endurecimiento** | Manifiesto de permisos por comando, CSP final, revisión de seguridad, `cargo audit` / `pnpm audit` | `/security-review` sin hallazgos altos |
| **9. Distribución** | `release.yml`, claves del updater, `SHA256SUMS`, guías de instalación | Release de prueba instalable en ambos SO |

---

## Dependencias y riesgos

- **Bloqueantes inmediatos**: G1 (Rust) y G2 (token). Sin ellos el Hito 0 no puede empezar.
- **Riesgo principal de producto**: G5/G6 (capa de escritorio). Si `always_on_bottom` no se comporta bien en algún SO, alternativas en orden: (a) re-aplicar la capa en eventos de foco/visibilidad; (b) modo "Encima" como único modo fiable en ese SO; (c) incrustar en la capa del escritorio (WorkerW en Windows) con código nativo, que es más frágil. Se decide con evidencia del Hito 0.
- **API de Bitbucket cambiante**: Atlassian eliminó varios endpoints en 2025–2026. Mitigación: todos los endpoints en `bitbucket/endpoints.rs`, tests con wiremock y errores 404/410 mostrados con un mensaje claro ("la API cambió, actualizá la app").
- **Cuota compartida**: el límite de 1.000 req/h es por usuario; otras integraciones de la misma cuenta lo consumen. Mitigación: estimación visible, backoff y detalle solo por cambio.
- **Vencimiento del token (≤ 1 año)**: sin aviso, la app dejaría de funcionar en silencio. Mitigación: G11.
- **macOS**: sin una Mac no se puede cerrar ningún hito de ventanas/UI para ese SO (G7).
- **Repo público**: cualquier dato de la empresa que se cuele en el código queda expuesto. Mitigación: nada hardcodeado y revisión antes de cada push.
- **Versiones**: Tauri 2.13 / plugins requieren Rust ≥ 1.94; se fija con `rust-toolchain.toml` y lockfiles.
