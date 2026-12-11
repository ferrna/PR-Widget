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

| Ventana       | Capability      | Qué puede hacer                                                                                | Qué NO puede hacer                                                |
| ------------- | --------------- | ---------------------------------------------------------------------------------------------- | ----------------------------------------------------------------- |
| Widget        | `widget.json`   | Leer snapshot, cambiar capa/compacto, colapsar/quitar/abrir PR, abrir configuración, arrastrar | Tocar credenciales, buscar repos, cambiar el intervalo, autostart |
| Configuración | `settings.json` | Todo lo del widget (menos arrastrar) + credenciales + repos + autostart                        | Arrastrar la ventana                                              |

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

| Dato              | Función                     | Reglas                                                      |
| ----------------- | --------------------------- | ----------------------------------------------------------- |
| Token             | `credentials::parse_token`  | No vacío, solo ASCII visible, máximo 1024 caracteres        |
| Slug              | `bitbucket::validate_slug`  | `[a-zA-Z0-9._-]`, no `.` ni `..`, máximo 100                |
| UUID              | `bitbucket::validate_uuid`  | Formato `{xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx}` exacto     |
| URL de PR         | `commands::validate_pr_url` | Solo `https://bitbucket.org`, sin usuario/contraseña/puerto |
| URL de paginación | `client::validate_next`     | Mismo origen y path base que la API                         |
| Texto (nombres)   | `settings::validate_text`   | Máximo 300 caracteres, sin caracteres de control            |
| Settings completo | `Settings::validate`        | Todos los campos, repos no duplicados, máximo 50            |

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
