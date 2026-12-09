# Revisión: Hito 7, UI de configuración

## Contexto

El roadmap (`docs/arquitectura.md`, tabla de hitos, fila 7) pide la ventana de configuración definitiva: "Credenciales, selector de repos con estimación de cuota, preferencias", con "Tests Vitest + flujo completo manual". La ventana actual es la provisoria del Hito 4 (`SettingsApp.tsx:21-25`): sirve para cargar el token y elegir repos, pero no estima la cuota, no avisa el vencimiento del token y tiene huecos de uso (sin paginación, resultados de otro workspace, no se puede cambiar el vencimiento sin volver a pegar el token).

También quedaron para este hito: el aviso de vencimiento del token (pendiente del Hito 6 y de `hito4-poller-ipc-revision.md:27`), el aviso de scopes de escritura (`hito2-nucleo-rust-bughunt.md`, B11) y la estimación de cuota en vivo (`hito2-nucleo-rust-revision.md`, H14).

## Archivos analizados

| Archivo | Líneas clave | Qué hace | Estado |
|---|---|---|---|
| `src/windows/settings/SettingsApp.tsx` | 21-97, 104-230, 237-384, 386-426, 428-506 | Toda la ventana: carga, credenciales, repos, intervalo, notificaciones | Provisoria |
| `src/windows/settings/SettingsApp.test.tsx` | 16-26, 27-263 | 7 tests de la ventana (token, error, buscar y seguir, guardado concurrente, notificaciones, scopes, sonido) | Funciona |
| `src-tauri/src/commands.rs` | 150-169, 171-263, 272-276 | `get_settings`, `update_settings`, credenciales, workspaces, búsqueda, `emit_settings` | Funciona |
| `src-tauri/src/dto.rs` | 82-106, 108-138, 140-170, 172-255 | `AccountInfo`, `SettingsView`, `SettingsPatch`, `WorkspaceOption`, `RepoOption`, `RepoSearchPage` | Funciona |
| `src-tauri/src/settings.rs` | 22-33, 100-141, 143-185, 249-260 | Constantes, `Settings`, validación, `update` (mensaje con voseo en 254) | Funciona |
| `src-tauri/src/poller.rs` | 54-56, 64-142, 256-272, 489-529 | `PollerState`, ciclo (`workspaces()` en 264), `snapshot`, `token_expires_in_days` | Funciona |
| `src-tauri/src/bitbucket/endpoints.rs` | 16-28, 61-78, 80-104, 250-264 | Scopes obligatorios, `verify_token`, `workspaces`, `search_repositories`, `missing_scopes` | Funciona |
| `src-tauri/src/error.rs` | 13-80 | Mensajes de error que ve el usuario (voseo en 53) | Funciona |
| `src-tauri/src/tracker/store.rs` | 53 | Mensaje con voseo | Funciona |
| `src-tauri/src/window.rs` | 415-429 | `open_settings_window` (520×680, mínimo 420×480) | Funciona |
| `src-tauri/tauri.conf.json` | 16-20 | Solo declara el widget; la de configuración se crea en Rust | Funciona |
| `src-tauri/build.rs`, `src-tauri/capabilities/settings.json` | todo | Manifiesto de comandos y permisos de la ventana de configuración | Funciona |
| `src/ipc/commands.ts`, `src/ipc/events.ts` | todo | Envoltorios de comandos y eventos | Funciona |
| `src/main.tsx`, `src/windows/AppForWindow.tsx` | todo | Enrutamiento por etiqueta de ventana | Funciona |
| `src/windows/widget/WidgetApp.tsx` | 35 | Textos de estado; **no usa** `tokenExpiresInDays` | Gap |
| `src/styles/global.css` | 452-523 | Estilos de la ventana "provisoria (Hito 4)" | Provisoria |
| `docs/arquitectura.md` | 142, 222, 325, 341, 352, 375, 397, 418 | Árbol (`RepoSelector.tsx`), presupuesto de cuota, capa, autostart, aviso de 14 días, tests esperados | Referencia |

## Estado actual detallado

### Ventana (`SettingsApp.tsx`)

- Título `Configuración (provisoria)` (línea 77) y comentario que anuncia el reemplazo (21-25). Todo en un archivo de 506 líneas con cuatro secciones.
- Carga: escucha `settings://updated` antes de pedir cuenta y configuración (39-66), y un evento que llega antes gana. Correcto, se conserva.

### Credenciales (104-230)

- Formulario token + vencimiento opcional (`type="date"`, sin `min`/`max`), botones Guardar y Borrar con confirmación. Ayuda con los 4 scopes (179-189).
- Estado: `Cuenta: Ana Pérez · vence el 2027-06-30` (159-165): la fecha en ISO, sin días restantes ni aviso.
- **No se puede cambiar el vencimiento sin volver a pegar el token**: `expiresOn` solo viaja en `save_credentials` (`commands.rs:181-224`).
- `save_credentials` valida los scopes que **faltan** (`endpoints.rs:69-76`); si el token además tiene scopes de escritura, se acepta sin aviso (B11).

### Repositorios (237-384)

- Lista de seguidos con "Dejar de seguir" y contador `n/50` en el título.
- Buscador: workspace + texto + botón, **solo la página 1** (`searchRepositories(workspace, query, 1)`, línea 278): `RepoSearchPage.hasNext` (`dto.rs:235`) se ignora, así que con más de 25 repos no hay forma de ver el resto sin filtrar.
- Al cambiar de workspace, los resultados del anterior quedan en pantalla (no se limpian en 337).
- Con 50 seguidos, los checkboxes siguen habilitados: Rust rechaza el 51 (`settings.rs:161-165`) y se ve el error genérico.
- **Sin estimación de cuota.** `docs/arquitectura.md:222`: "(workspaces + repos) × ciclos por hora … advertirá por encima de ~600 req/h" (límite 1.000/h, compartido con otras herramientas de la cuenta). El número de workspaces solo lo conoce el ciclo (`poller.rs:264`) y `list_workspaces` (`commands.rs:246-250`); ninguno lo guarda.

### Sincronización (386-426)

- Selector de intervalo. No muestra el efecto en la cuota.

### Notificaciones (428-506)

- Completa (Hito 4b + sonido). Sin cambios de comportamiento.

### Widget

- `Snapshot.tokenExpiresInDays` se calcula (`poller.rs:504-510`) pero el widget no lo muestra: un token vencido solo se ve como "Token inválido o vencido" cuando ya falla.

### Textos con voseo que ve el usuario

- `settings.rs:254` "reiniciá la app", `tracker/store.rs:53` "reiniciá la app", `error.rs:53` "no tenés acceso". La UI va en español neutro.

### Lo que no está en la UI

- `Settings.autostart` existe (`settings.rs:110-111`) pero nada lo aplica ni lo muestra (D13: "interruptor en configuración"; pendiente del Hito 5).
- La capa (`get_layer_mode`/`set_layer_mode` en la capability de configuración, `arquitectura.md:325`: "el selector se muda a configuración en el Hito 7"). Desde los Hitos 5/6 el usuario la cambia en el widget (`LayerControl`, panel colapsable que pidió así).

## Gaps identificados

| # | Gap | Archivo(s) | Severidad | Notas |
|---|---|---|---|---|
| G1 | Sin estimación de cuota en vivo ni advertencia >600 req/h | `dto.rs`, `commands.rs`, `poller.rs`, UI repos/intervalo | **High** | Sin esto, con muchos repos e intervalo de 1 min se agota la cuota compartida (429 para la app y para otras herramientas de la cuenta) sin aviso previo. |
| G2 | Aviso de vencimiento del token: días restantes, aviso a 14 días o menos, vencido | UI credenciales, `WidgetApp.tsx` | **High** | Hoy el token vence y el widget deja de actualizar con un estado genérico; el modelo de seguridad promete "aviso 14 días antes" (`arquitectura.md:352`). |
| G3 | Cambiar el vencimiento sin volver a pegar el token | `commands.rs`, `build.rs`, capability, UI | Medium | Obliga a crear otro token o a buscar el anterior para corregir una fecha. |
| G4 | Buscador solo muestra la página 1 | UI repos | Medium | Workspaces con más de 25 repos. |
| G5 | Resultados del workspace anterior quedan al cambiar | UI repos | Low | Confuso, no rompe datos. |
| G6 | Con 50 seguidos se puede intentar seguir otro | UI repos | Low | Rust lo rechaza; falta deshabilitar y explicar. |
| G7 | Aviso si el token tiene scopes de escritura (B11) | `endpoints.rs`, `commands.rs`, `dto.rs`, UI | Low | Mínimo privilegio: avisar, no bloquear. |
| G8 | Voseo en mensajes que ve el usuario | `settings.rs:254`, `tracker/store.rs:53`, `error.rs:53` | Low | Regla de textos en español neutro. |
| G9 | Ventana con aspecto provisorio: título, un archivo de 506 líneas, estilos "provisoria (Hito 4)" | `SettingsApp.tsx`, `global.css` | Medium | Separar en componentes (`arquitectura.md:142` ya nombra `RepoSelector.tsx`) y tests por componente (`arquitectura.md:375`). |
| G10 | Interruptor "Iniciar con el sistema" | `Cargo.toml`, `lib.rs`, `commands`/`dto`, capability, UI | Medium | **Pendiente de decisión** (D-3). Suma `tauri-plugin-autostart`. |
| G11 | Documentación y pruebas manuales de la ventana | `docs/arquitectura.md`, `docs/pruebas-manuales.md`, README (captura) | Low | Flujo completo manual es el criterio de cierre del hito. |

Gaps High: G1 y G2 (explicados en la tabla).

## Patrones de referencia

- **Regla de negocio en Rust, pura y con tests, y la UI solo presenta:** `view::summary` (`tracker/view.rs`) → `Snapshot.summary`; el frontend elige texto y color. La estimación de cuota sigue el mismo patrón: función pura en Rust, resultado en `SettingsView`.
- **Toda vista de configuración sale de un solo lugar:** `SettingsView::from(&Settings)` usado por `get_settings`, `update_settings` y `emit_settings` (`commands.rs:153,168,273`). La estimación necesita además el número de workspaces: se cambia por un helper `settings_view(app, &settings)` en `commands.rs`.
- **Estado compartido en `PollerState` con `Mutex` y `lock`** (`poller.rs:64-142`): ahí se guarda el último número de workspaces conocido.
- **Comando nuevo = nombre en `build.rs` + permiso en la capability de la ventana + envoltorio en `commands.ts`** (ej.: `get_compact`/`set_compact`, Hitos 5/6).
- **Guardado sin carreras en la UI:** `saving` deshabilita controles mientras se guarda (`SettingsApp.tsx:249-251, 438-440`).
- **Tests de UI con `mockIPC` y `findByRole`** (`SettingsApp.test.tsx`); fixtures en `src/test/fixtures.ts` (`settingsView`).
- **Fechas:** `token_expires_in_days` (`poller.rs:523-529`) ya resuelve días restantes con fecha local; se reutiliza.

## Decisiones de diseño

- **D-1. Estimación de cuota en Rust.** `quota::estimate(workspaces, repos, interval) -> QuotaEstimate { requestsPerHour, level }`, con `level`: `ok` (≤600), `high` (601-1000), `over` (>1000). Fórmula de `arquitectura.md:222`: `(workspaces + repos) × 60 / intervalo`; la UI aclara "más consultas ocasionales de builds". Workspaces: el último número conocido (`list_workspaces` o un ciclo); si todavía no se conoce, se asume 1 y la UI lo dice ("aprox."). Va en `SettingsView.quota`, así se recalcula con cada guardado (seguir un repo, cambiar el intervalo) y con cada evento. Alternativa descartada: calcular en el frontend con la lista de workspaces → la regla queda fuera de Rust y la ventana de configuración tendría que pedir workspaces aunque no haya abierto el selector.
- **D-2. Vencimiento:** `AccountInfo` suma `tokenExpiresInDays` (mismo cálculo que el snapshot). Credenciales muestra "vence el 30/06/2027 (en 203 días)", aviso a ≤14 días y "venció" en rojo. Widget: una línea de aviso arriba de las tarjetas a ≤14 días o vencido, con botón que abre Configuración. Comando nuevo `set_token_expiry(expiresOn | null)` para cambiar la fecha sola. El `input date` limita a hoy…hoy + 1 año (máximo de Atlassian).
- **D-3. Autostart: pendiente de decisión del usuario.** Opción recomendada: sí, con `tauri-plugin-autostart`, apagado por defecto (D13), estado leído del sistema (no del JSON, para no mentir si el usuario lo cambia desde el Administrador de tareas). Si no, queda para el Hito 9 (distribución), donde el instalador conoce la ruta definitiva del ejecutable.
- **D-4. Capa:** se queda en el widget (`LayerControl`), como lo pidió el usuario en los Hitos 5/6; no se duplica en Configuración. Se actualiza `arquitectura.md:325`.
- **D-5. Título:** "Configuración", sin "(provisoria)": este hito la vuelve definitiva. **Confirmar con el usuario** (antes pidió mantener "provisoria" mientras la ventana lo era).
- **D-6. Componentes:** `SettingsApp.tsx` queda como contenedor (carga y eventos); `CredentialsSection.tsx`, `RepoSelector.tsx` (con `QuotaEstimateView`), `SyncSection.tsx`, `NotificationsSection.tsx`, cada uno con su test. Se mudan los 7 tests actuales al componente que corresponde.
- **D-7. Buscador:** al elegir workspace se listan sus repos (página 1, una consulta); "Buscar" filtra; "Cargar más" agrega páginas mientras `hasNext`. Cambiar de workspace limpia los resultados. Con 50 seguidos, los no seguidos quedan deshabilitados con el motivo visible.
- **D-8. Scopes de escritura (B11):** `verify_token` devuelve también los scopes que sobran que no son de lectura (`write:`/`admin:`/`delete:`); `save_credentials` devuelve `{ account, extraScopes }` y la UI muestra un aviso no bloqueante ("el token tiene permisos de escritura que la app no usa; conviene crear uno solo de lectura"). No se guardan.
- **D-9. Textos:** español neutro; se corrigen los tres mensajes con voseo.

## Dependencias y riesgos

- **Contrato IPC:** cambian `SettingsView` (+`quota`), `AccountInfo` (+`tokenExpiresInDays`) y la respuesta de `save_credentials`. Bindings regenerados; fixtures y tests del frontend se actualizan. La CI falla si los bindings quedan viejos.
- **Permisos:** `set_token_expiry` (y los de autostart si D-3) entran en `build.rs` y **solo** en `capabilities/settings.json` (el widget no los necesita). El botón del aviso en el widget usa `open_settings`, que ya tiene.
- **Concurrencia:** el número de workspaces se escribe desde el ciclo y desde `list_workspaces` (un `Mutex<Option<u32>>`; último valor gana, sin estado compartido más complejo).
- **Autostart (si D-3):** en `tauri dev` registra la ruta del ejecutable de desarrollo; probarlo con la app compilada. macOS: LaunchAgent, sin verificar en hardware.
- **Fechas:** la fecha local de la PC define "hoy" (igual que el snapshot). Un vencimiento sin fecha → sin aviso.
- **Captura del README** (`docs/img/configuracion.png`) queda desactualizada: se regenera al final con datos inventados.
- Archivos que se tocan: `dto.rs`, `commands.rs`, `poller.rs`, `quota.rs` (nuevo), `lib.rs`, `build.rs`, `capabilities/settings.json`, `endpoints.rs`, `settings.rs`, `tracker/store.rs`, `error.rs`, `src/ipc/commands.ts`, bindings, `src/test/fixtures.ts`, `SettingsApp.tsx` + 4 componentes nuevos + tests, `WidgetApp.tsx` + test, `global.css`, `docs/arquitectura.md`, `docs/pruebas-manuales.md`, `README.md`/captura; con D-3, además `Cargo.toml`, `Cargo.lock` y `package.json` (si hace falta el paquete JS del plugin; se evita usando comandos propios).
