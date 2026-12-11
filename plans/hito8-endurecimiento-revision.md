# Revisión: Hito 8, endurecimiento de seguridad

## Contexto

Último hito antes de publicar instaladores (Hito 9). Revisa la postura de seguridad de la app y cierra los huecos que puedan quedar: permisos mínimos por ventana, CSP de producción, auditoría de dependencias, y una revisión general del código que toca datos sensibles (token, llavero, red, URLs, IPC).

## Archivos analizados

| Archivo | Líneas clave | Qué hace | Estado |
|---|---|---|---|
| `src-tauri/tauri.conf.json` | 33-56 | CSP de producción y desarrollo, ventanas, identifiers | Revisado |
| `src-tauri/capabilities/widget.json` | 1-23 | Permisos de la ventana del widget | Revisado |
| `src-tauri/capabilities/settings.json` | 1-24 | Permisos de la ventana de configuración | Revisado |
| `src-tauri/build.rs` | 1-30 | Manifiesto de comandos (genera los permisos `allow-*`) | Revisado |
| `src-tauri/Cargo.toml` | 1-78 | Dependencias y profile de release | Revisado |
| `src-tauri/src/lib.rs` | 1-178 | Plugins, setup, event handlers, generate_handler! | Revisado |
| `src-tauri/src/commands.rs` | 1-361 | Todos los comandos IPC (21) | Revisado |
| `src-tauri/src/credentials.rs` | 1-224 | Token en el llavero, parse_token, SecretString | Revisado |
| `src-tauri/src/bitbucket/client.rs` | 1-763 | HTTP: auth Bearer, HTTPS-only, sin redireccionamientos, límites, paginación segura, caché | Revisado |
| `src-tauri/src/bitbucket/mod.rs` | 1-105 | validate_slug, validate_uuid, split_full_name | Revisado |
| `src-tauri/src/bitbucket/endpoints.rs` | — | verify_token, write_scopes | Revisado (en sesiones previas) |
| `src-tauri/src/error.rs` | 1-168 | Errores serializados (code+message), nunca secretos | Revisado |
| `src-tauri/src/settings.rs` | 1-513 | Settings: validate, escritura atómica, unreadable | Revisado |
| `src-tauri/src/fs_util.rs` | 1-160 | read_json (tolerante), write_json_atomic (rename) | Revisado |
| `src-tauri/src/window.rs` | 1-566 | Ventanas: posición, capa, open_settings_window | Revisado |
| `src-tauri/src/desktop.rs` | 1-342 | Vigilante de Win+D (solo clases, nunca títulos) | Revisado |
| `src-tauri/src/sound.rs` | 1-85 | MessageBeep, SHQueryUserNotificationState | Revisado |
| `src-tauri/src/notify.rs` | 1-574 | Notificaciones, clic → URL guardada en Rust | Revisado |
| `src-tauri/src/tray.rs` | 1-85 | Bandeja del sistema | Revisado |
| `src-tauri/src/poller.rs` | 1-80+ | Loop de sincronización, backoff, cliente | Revisado (parcial, ya conocido) |
| `src/main.tsx` | 1-16 | Punto de entrada React | Revisado |
| `src/ipc/commands.ts` | 1-145 | Wrapper de invoke con tipos | Revisado |
| `index.html` | 1-12 | HTML mínimo, sin scripts externos | Revisado |
| `.github/workflows/ci.yml` | 1-75 | CI: fmt, clippy, test, bindings al día | Revisado |
| `.github/dependabot.yml` | — | Actualizaciones semanales de npm, cargo, github-actions | Revisado |
| `src-tauri/gen/schemas/desktop-schema.json` | — | Schema generado de capabilities | Verificado que existe |

## Estado actual detallado

### Capabilities (permisos por ventana)

**Widget** (`widget.json`): 11 permisos — `core:event:{allow-listen,allow-unlisten}`, `core:window:allow-start-dragging`, y 8 comandos propios de lectura/acción (get/set layer, snapshot, refresh, collapsed, remove_pr, open_pr, open_settings, compact, report_content_height). **No tiene** permisos de credenciales, configuración, repos ni autostart. Correcto.

**Configuración** (`settings.json`): 14 permisos — `core:event:{allow-listen,allow-unlisten}`, y 12 comandos propios. Incluye `allow-get-layer-mode`, `allow-set-layer-mode`, `allow-get-snapshot` y `allow-refresh-now`, además de los de credenciales, repos y autostart. Correcto: necesita la capa y el snapshot para la vista.

**Plugins** (notification, autostart, opener): sus permisos **no** están en ninguna capability del frontend. Se usan solo desde Rust. Correcto.

**Hallazgo:** La configuración tiene `allow-get-snapshot` y `allow-refresh-now`, que solo los usa el widget. No daña la seguridad (son de solo lectura), pero violan el principio de mínimo privilegio.

### CSP (Content Security Policy)

Producción (`csp`):
```
default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:;
font-src 'self'; connect-src ipc: http://ipc.localhost; object-src 'none';
base-uri 'none'; form-action 'none'
```

Desarrollo (`devCsp`): agrega `'unsafe-inline'` a scripts y estilos (Vite HMR), y `ws://localhost:1420` a connect-src (WebSocket de Vite).

**Estado:** la CSP de producción es estricta. No tiene `'unsafe-inline'` ni `'unsafe-eval'`. `data:` en `img-src` es necesario para los avatares (si los hubiera) y el tray icon — es aceptable. `connect-src` limita a `ipc:` y `http://ipc.localhost` (internos de Tauri). **No se detecta ningún gap** en la CSP.

### Cliente HTTP (`client.rs`)

- Autenticación: Bearer con `HeaderValue::set_sensitive(true)`, token envuelto en `Zeroizing`.
- `https_only(true)` en producción (el token no sale por HTTP plano).
- `redirect::Policy::none()`: no sigue redirecciones (evita SSRF).
- `MAX_BODY_BYTES` = 5 MB, `MAX_CACHED_BODY_BYTES` = 1 MB, caché ETag con tope.
- `validate_next`: la paginación no sigue URLs fuera de la base.
- `API_BASE` fijo (`https://api.bitbucket.org/2.0/`).
- Timeouts: connect 10 s, request 30 s.
- User-Agent con la versión de la app.
- Tests exhaustivos: host malicioso, path traversal, credenciales en URL, redirecciones, respuestas grandes, paginación circular, 304 sin caché.

### Validación de entradas

- `validate_slug`: solo `[a-zA-Z0-9._-]`, no `.` ni `..`.
- `validate_uuid`: formato exacto `{xxxxxxxx-...}`.
- `validate_pr_url`: solo `https://bitbucket.org`, sin usuario, contraseña ni puerto.
- `parse_token`: no vacío, solo ASCII visible, máximo 1024 caracteres.
- `validate_text`: longitud máxima 300, sin caracteres de control.
- `Settings::validate`: versión, intervalo, slugs, uuids, textos, repos no duplicados, máximo 50.
- `SettingsPatch::apply` (en `dto.rs`): pasa por `validate` antes de guardar.

### Token y secretos

- El token nunca vuelve al frontend: `save_credentials` devuelve `SavedCredentials` (cuenta + scopes, sin token), `get_account` devuelve `AccountInfo` (sin token).
- `SecretString`: `Debug` no lo muestra, se borra al liberarse.
- `map_keyring_error`: los errores del llavero no incluyen el payload (`BadEncoding`/`BadDataFormat` traen los bytes).
- Errors: `AppError` nunca incluye el token en su `Display`.
- El token no se escribe en archivos, logs ni en `settings.json`.
- `parse_token` recorta y valida antes de guardar.

### Escritura de archivos

- `write_json_atomic`: escribe `.tmp`, `sync_all`, `rename` (atómico en el mismo FS). Si falla, borra el `.tmp`.
- `load_or_default`: archivo dañado → backup en `.bak` → valores por defecto.
- `unreadable`: si el archivo existe pero no se puede leer, no se sobrescribe.

### CI

- `permissions: contents: read` en el workflow (mínimo).
- Dependabot semanal para npm, cargo y acciones.
- Clippy con `-D warnings`, fmt, test, bindings al día.
- **No corre `cargo audit` ni `pnpm audit`.**

### Auditoría de dependencias

- **`pnpm audit`**: 0 vulnerabilidades (corrido ahora).
- **`cargo audit`**: pendiente de instalar `cargo-audit` en esta máquina. Se agregará a la CI en este hito.

### Otros

- `open_settings_window`: la URL es `WebviewUrl::App("index.html")`, no configurable desde fuera.
- `withGlobalTauri: false`: el frontend no tiene acceso directo a las APIs de Tauri; solo a las que expone `invoke`.
- `app.windows` en `tauri.conf.json`: solo el widget (settings se crea bajo demanda). Sin `fileDropEnabled`, sin `devtools` explícito.
- Release profile: `strip = true`, `panic = "abort"`, `lto = true`. Correcto para producción.
- Logs (`eprintln!`): solo contadores, códigos de error y nombres de clase de ventanas. Nunca tokens, títulos de PR ni nombres de usuario.

## Gaps identificados

| # | Gap | Archivo(s) | Severidad | Notas |
|---|---|---|---|---|
| G1 | `cargo audit` no está en la CI | `.github/workflows/ci.yml` | High | Sin auditoría automática, una dependencia vulnerable pasaría desapercibida. Hay que instalar y correr `cargo audit` en la CI, y verificar que pase hoy. |
| G2 | `pnpm audit` no está en la CI | `.github/workflows/ci.yml` | High | Mismo riesgo del lado de npm. `pnpm audit` salió limpio hoy, pero no se comprueba en cada push. |
| G3 | `allow-get-snapshot` y `allow-refresh-now` en settings.json | `src-tauri/capabilities/settings.json` | Low | No es un riesgo de seguridad real (son de solo lectura), pero la ventana de configuración no los usa. Quitarlos reduce la superficie. |
| G4 | Falta `frame-ancestors 'none'` en la CSP | `src-tauri/tauri.conf.json` | Low | Tauri ya impide embeber la webview en un iframe externo, pero la directiva refuerza la defensa en profundidad. |
| G5 | La CI no corre en macOS cuando no consigue runner | `.github/workflows/ci.yml` | Info | `continue-on-error: true` para macOS: documentado, pero un fallo silencioso podría dejar pasar un error específico de macOS. No se cambia ahora (es una limitación de GitHub). |
| G6 | Documentar la postura de seguridad | `docs/arquitectura.md` | Medium | No hay una sección que documente las decisiones de seguridad (CSP, capabilities, token, validación). Los futuros contribuyentes (es público) no saben qué proteger. Si alguien relaja la CSP o agrega un permiso sin saber por qué estaba así, se abre un hueco. |
| G7 | El schema generado no está en `.gitignore` ni en la CI | `src-tauri/gen/` | Info | Es generado por `tauri build`/`tauri dev`. No es un riesgo, pero podría divergir. |

## Patrones de referencia

**Agregar un step a la CI:** ya tiene steps de `cargo` (fmt, clippy, test) y de `pnpm` (check). Se sigue el mismo patrón: `run:` con `working-directory`.

**Capability:** la estructura del JSON con `$schema`, `identifier`, `description`, `windows`, `permissions`.

**CSP:** el objeto en `app.security.csp` con una directiva por clave.

## Decisiones de diseño

**D1: `cargo audit` en la CI.** Se agrega como un step en el job de Rust de Windows (corre una sola vez, no en cada plataforma). Se instala con `cargo install cargo-audit --locked` y se cachea con `rust-cache`. Alternativa: usar `actions-rs/audit-check`, pero depende de un third-party; `cargo audit` es oficial.

**D2: `pnpm audit` en la CI.** Se agrega al job de frontend, después de `pnpm install`. Sale con error en `--audit-level high` (no bloquear por advisories de baja severidad).

**D3: No quitar los permisos extra de settings (G3).** Aunque no los usa, podrían necesitarse en el futuro (mostrar el snapshot en la vista de configuración). El riesgo es nulo. Se documenta la decisión.

**D4: No agregar `frame-ancestors` (G4).** Tauri ya lo impide por diseño. La directiva `default-src: 'self'` ya cubre `frame-ancestors` como fallback en CSP Level 3.

**D5: Sección de seguridad en `docs/arquitectura.md` (G6).** Resume las medidas: CSP, capabilities, token, validaciones, cliente HTTP, escritura atómica, CI.

## Dependencias y riesgos

- Agregar `cargo audit` a la CI puede fallar si alguna dependencia indirecta tiene un advisory abierto sin fix. En ese caso: documentar y agregar `--ignore RUSTSEC-XXXX` temporalmente.
- `pnpm audit --audit-level high` puede fallar si hay un advisory alto sin fix en una dependencia de Tauri. En ese caso: `--ignore-cves` o subir a la versión que lo corrige.
- Ningún cambio funcional: no se toca el comportamiento de la app.
