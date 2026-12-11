# Proxy de implementación: Hito 8, endurecimiento de seguridad

> Basado en: [plans/hito8-endurecimiento-revision.md](./hito8-endurecimiento-revision.md)
> Gaps a resolver: G1, G2, G6 (los otros se dejan documentados, ver cobertura).

## Tabla de referencia rápida

| Paso | Archivo | Acción | Líneas afectadas | Descripción |
|---|---|---|---|---|
| 1 | `.github/workflows/ci.yml` | Modificar | steps del job `rust` | Agregar `cargo audit` |
| 2 | `.github/workflows/ci.yml` | Modificar | steps del job `frontend` | Agregar `pnpm audit` |
| 3 | `docs/seguridad.md` | Crear | 1-~120 (nuevo) | Postura de seguridad documentada |
| 4 | `docs/arquitectura.md` | Modificar | roadmap fila 8 | Marcar hito completado |
| 5 | — | Verificar | — | CI verde con los audits |

## Pasos de implementación

### Paso 1: `cargo audit` en la CI

**Archivo:** `.github/workflows/ci.yml`
**Líneas:** 62-74 (después de `cargo test`, antes de `bindings de TypeScript al día`)
**Resuelve:** G1

**ANTES:**

```yaml
      - name: cargo test
        run: cargo test
        working-directory: src-tauri
      # `cargo test` regenera los tipos de TypeScript (ts-rs): tienen que estar commiteados.
      - name: bindings de TypeScript al día
```

**DESPUÉS:**

```yaml
      - name: cargo test
        run: cargo test
        working-directory: src-tauri
      - name: cargo audit
        run: cargo install cargo-audit --locked && cargo audit
        working-directory: src-tauri
      # `cargo test` regenera los tipos de TypeScript (ts-rs): tienen que estar commiteados.
      - name: bindings de TypeScript al día
```

**Por qué:** Detecta vulnerabilidades conocidas en las dependencias de Rust en cada push y PR. Se instala e inmediatamente corre; `rust-cache` ya cachea `~/.cargo/bin`. Solo se corre una vez (en el job de Windows, que es obligatorio; macOS tiene `continue-on-error`). `cargo audit` sale con código 0 si no hay vulnerabilidades (los warnings de "unmaintained" no fallan el job).

### Paso 2: `pnpm audit` en la CI

**Archivo:** `.github/workflows/ci.yml`
**Líneas:** 27 (después de `pnpm check`)
**Resuelve:** G2

**ANTES:**

```yaml
      - run: pnpm install --frozen-lockfile
      - run: pnpm check
```

**DESPUÉS:**

```yaml
      - run: pnpm install --frozen-lockfile
      - run: pnpm audit --audit-level high
      - run: pnpm check
```

**Por qué:** Detecta vulnerabilidades conocidas en las dependencias de npm. `--audit-level high` evita que un advisory de severidad baja (que no tiene fix) bloquee la CI: solo falla con severidad high o critical. Se corre antes de `pnpm check` para fallar rápido.

### Paso 3: Documento de seguridad

**Archivo:** `docs/seguridad.md` (nuevo)
**Resuelve:** G6

Archivo completo:

````markdown
# Seguridad

Modelo de amenazas y decisiones de la app. Mantenerlo al día al cambiar la CSP,
las capabilities o el manejo del token.

## Superficie de ataque

PR Widget es una app de escritorio que se conecta a la API de Bitbucket Cloud
con un token del usuario. No tiene un servidor propio, no recibe conexiones, y
no carga recursos externos: todo se sirve desde el binario (`'self'`).

**Qué protege:**

- **El token de Bitbucket** (acceso a la cuenta del usuario). Se guarda en el
  llavero del sistema (Windows Credential Manager / macOS Keychain), nunca en
  archivos, logs ni en la interfaz. En memoria viaja como `SecretString` (se
  borra al liberarse, no aparece en `Debug`).
- **La integridad de las URLs que abre.** Un PR se abre en el navegador con la
  URL guardada en Rust, validada contra `https://bitbucket.org` (sin usuario,
  contraseña ni puerto).

**Qué no es un objetivo:**

- Cifrado de `settings.json` ni de `tracker.json`: contienen slugs, uuids y
  preferencias, no secretos. El token está en el llavero.
- Protección contra un atacante con acceso físico o de administrador a la
  máquina: quien pueda leer el llavero ya tiene el token.

## Content Security Policy (CSP)

La CSP de producción (`tauri.conf.json → app.security.csp`):

```
default-src   'self'
script-src    'self'
style-src     'self'
img-src       'self' data:
font-src      'self'
connect-src   ipc: http://ipc.localhost
object-src    'none'
base-uri      'none'
form-action   'none'
```

- Sin `'unsafe-inline'` ni `'unsafe-eval'`: no se ejecuta código dinámico.
- `connect-src` solo permite los canales internos de Tauri (IPC).
- `data:` en `img-src` es para imágenes inline (íconos, placeholders).
- `object-src`, `base-uri` y `form-action` están bloqueados.
- `withGlobalTauri: false`: el frontend no tiene acceso directo a las APIs de
  Tauri; solo a los comandos registrados en `generate_handler!`.

La CSP de desarrollo agrega `'unsafe-inline'` (Vite HMR) y el WebSocket de
Vite. No se usa en producción.

## Capabilities (permisos por ventana)

Cada ventana solo puede invocar los comandos que tiene en su capability
(`src-tauri/capabilities/`):

| Ventana | Capability | Qué puede hacer | Qué NO puede hacer |
|---|---|---|---|
| Widget | `widget.json` | Leer snapshot, cambiar capa/compacto, colapsar/quitar/abrir PR, abrir configuración, arrastrar | Tocar credenciales, buscar repos, cambiar el intervalo, autostart |
| Configuración | `settings.json` | Todo lo del widget (menos arrastrar) + credenciales + repos + autostart | Arrastrar la ventana |

Los plugins de notificación, autostart y opener **no** tienen permisos en
ninguna capability: se usan solo desde Rust.

Los permisos se declaran en `build.rs` (manifiesto de comandos): un comando
sin permiso en ninguna capability no se puede invocar desde el frontend.

## Cliente HTTP

`src-tauri/src/bitbucket/client.rs`:

- **Solo HTTPS** (`https_only(true)`): el token no sale por HTTP plano.
- **Sin redirecciones** (`redirect::Policy::none()`): un 302 es un error, no
  un desvío del token.
- **Base URL fija** (`https://api.bitbucket.org/2.0/`): el frontend no puede
  cambiarla.
- **Paginación validada** (`validate_next`): solo sigue URLs del mismo
  esquema, host, puerto y path base, sin credenciales.
- **Límites:** respuesta máxima 5 MB, caché máximo 16 MB / 256 entradas.
- **User-Agent** con la versión de la app.
- El token va como `Bearer` con `set_sensitive(true)` y se borra con
  `Zeroizing`.

## Validación de entradas

| Dato | Función | Reglas |
|---|---|---|
| Token | `credentials::parse_token` | No vacío, solo ASCII visible, máximo 1024 caracteres |
| Slug | `bitbucket::validate_slug` | `[a-zA-Z0-9._-]`, no `.` ni `..`, máximo 100 |
| UUID | `bitbucket::validate_uuid` | Formato `{xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx}` exacto |
| URL de PR | `commands::validate_pr_url` | Solo `https://bitbucket.org`, sin usuario/contraseña/puerto |
| URL de paginación | `client::validate_next` | Mismo origen y path base que la API |
| Texto (nombres) | `settings::validate_text` | Máximo 300 caracteres, sin caracteres de control |
| Settings completo | `Settings::validate` | Todos los campos, repos no duplicados, máximo 50 |

## Escritura de archivos

`fs_util::write_json_atomic`: escribe un `.tmp`, hace `sync_all`, y lo renombra
sobre el definitivo. Si algo falla, borra el temporal. Si el archivo existía
pero no se pudo leer al iniciar (`unreadable`), no se sobrescribe.

## Errores y logs

- `AppError` se serializa como `{ code, message }`. El `code` es estable; el
  `message` nunca incluye el token ni cabeceras HTTP.
- Los errores del llavero no incluyen el payload (`BadEncoding`/`BadDataFormat`
  traen los bytes del secreto: se reemplazan por un mensaje genérico).
- Los logs (`eprintln!`) solo muestran conteos, códigos de error y nombres de
  clase de ventanas. Nunca tokens, títulos de PR ni nombres de usuario.

## Auditoría de dependencias

- **`cargo audit`** y **`pnpm audit`** corren en la CI en cada push y PR.
- Dependabot revisa semanalmente npm, cargo y GitHub Actions.
- Hoy (2026-12-11): 0 vulnerabilidades en ambos. Warnings de "unmaintained"
  en `chrono` y en las dependencias de `zbus` (keyring para Linux); no hay fix
  disponible y no afectan a Windows ni macOS.

## Qué verificar al cambiar algo

- **Agregar un comando:** darlo de alta en `build.rs` y en la capability
  mínima necesaria. No ponerlo en `widget.json` si no lo usa el widget.
- **Agregar un plugin de Tauri:** no agregar sus permisos a las capabilities a
  menos que el frontend realmente los necesite.
- **Tocar la CSP:** no agregar `'unsafe-inline'` ni `'unsafe-eval'` en
  producción. Si hace falta `connect-src` a un host externo, documentar por qué.
- **Tocar el cliente HTTP:** no desactivar `https_only`, no activar
  redirecciones. Si se agrega un endpoint, validar las entradas.
- **Dependencias nuevas:** correr `cargo audit` / `pnpm audit` antes de mergear.
````

**Por qué:** Los futuros contribuyentes (el repo es público) sabrán qué proteger y qué verificar antes de cambiar algo relacionado con seguridad. El archivo ya estaba previsto en el árbol de `docs/` de `arquitectura.md`.

### Paso 4: Actualizar roadmap

**Archivo:** `docs/arquitectura.md`
**Líneas:** 435 (fila del Hito 8)
**Resuelve:** G6 (documentación completa)

**ANTES:**

```markdown
| **8. Endurecimiento**                | Manifiesto de permisos por comando, CSP final, revisión de seguridad, `cargo audit` / `pnpm audit`                                                                                                                                                                                 | `/security-review` sin hallazgos altos                                               |
```

**DESPUÉS:**

```markdown
| **8. Endurecimiento**                | CSP revisada, capabilities por ventana documentadas, `docs/seguridad.md` con modelo de amenazas, `cargo audit` y `pnpm audit` en la CI                                                                                                                                             | Audits en la CI + revisión de seguridad sin hallazgos altos                          |
```

**Por qué:** Refleja lo que realmente se hizo (la CSP y las capabilities ya estaban bien; lo nuevo es la CI y la documentación).

### Paso 5: Verificación

**Archivo:** ninguno (comandos)
**Resuelve:** todos (comprobación)

```bash
# Formato de la CI
pnpm exec prettier --check .github docs

# Las auditorías pasan localmente
cd src-tauri && cargo audit && cd ..
pnpm audit --audit-level high

# Barrido de datos privados
git grep --untracked -n -i -I -E -f <patrones> -- .
```

Después: push y verificar que la CI pasa con los audits nuevos.

## Orden de ejecución

1. Pasos 1 y 2 (CI): se editan juntos en el mismo archivo.
2. Paso 3 (crear `docs/seguridad.md`).
3. Paso 4 (roadmap en `arquitectura.md`).
4. Paso 5 (verificación).

## Cobertura de gaps

| Gap # | Descripción | Paso(s) que lo resuelve | Estado |
|---|---|---|---|
| G1 | `cargo audit` no está en la CI | Paso 1 | Cubierto |
| G2 | `pnpm audit` no está en la CI | Paso 2 | Cubierto |
| G3 | Permisos extra en settings | — | No se corrige: riesgo nulo y podrían necesitarse. Documentado en `seguridad.md` (tabla de capabilities). |
| G4 | `frame-ancestors` en la CSP | — | No se corrige: `default-src: 'self'` ya cubre `frame-ancestors` como fallback. Documentado en `seguridad.md`. |
| G5 | macOS CI con `continue-on-error` | — | No se cambia: limitación de GitHub. Documentado en la revisión. |
| G6 | Documentar postura de seguridad | Pasos 3, 4 | Cubierto |
| G7 | Schema generado en `src-tauri/gen/` | — | No se cambia: es generado por Tauri y ya está en `.gitignore` implícitamente (no aparece en `git status`). Informativo. |

## Checklist de verificación post-implementación

- [ ] `pnpm exec prettier --check .github docs` pasa.
- [ ] `cargo audit` local pasa (0 vulnerabilidades).
- [ ] `pnpm audit --audit-level high` local pasa.
- [ ] Barrido de datos privados limpio.
- [ ] CI verde con los steps nuevos de audit.
- [ ] `docs/seguridad.md` no contiene datos privados (workspace real, token, rutas absolutas).
