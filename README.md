# PR Widget

Widget de escritorio para **Windows** y **macOS** que mantiene a la vista, en la esquina superior derecha de la pantalla, los pull requests de **Bitbucket Cloud** que creaste o en los que sos revisor, hasta que se mergean.

> **Estado:** en desarrollo, Hitos 5 y 6 de 9 (widget movible con tarjetas y modo compacto, ícono en la bandeja, notificaciones y ventana de configuración provisoria). Pendientes: inicio con el sistema y la ventana de configuración definitiva. macOS está en **beta** hasta validarlo en hardware real (ver `docs/pruebas-manuales.md`).

## Qué hará

- Una tarjeta por PR con su estado: aprobaciones, cambios pedidos, build, borrador o rechazado.
- Cada tarjeta se puede colapsar o quitar (con confirmación) de forma individual.
- Los PRs mergeados desaparecen solos. Uno quitado reaparece si te piden cambios.
- Ventana detrás de las demás (capa de escritorio) o siempre encima, a elección.
- Repos a seguir configurables. Polling liviano dentro del límite de la API.
- Notificaciones del sistema cuando te piden revisar, cuando piden cambios en tu PR y cuando tu PR se mergea o se rechaza (se pueden apagar por tipo).

## Seguridad en pocas palabras

- El token de Bitbucket se guarda en el llavero del sistema (Credential Manager / Keychain) y nunca llega a la interfaz.
- Token con permisos de **solo lectura**.
- Sin servidor propio: la app habla directo con `api.bitbucket.org`.

Detalles en [SECURITY.md](SECURITY.md) y [docs/arquitectura.md](docs/arquitectura.md).

## Requisitos para compilar

|                       | Windows                                                          | macOS                       |
| --------------------- | ---------------------------------------------------------------- | --------------------------- |
| Rust (stable, ≥ 1.94) | [rustup](https://rustup.rs), toolchain `stable-msvc`             | [rustup](https://rustup.rs) |
| Compilador nativo     | Visual Studio Build Tools con "Desarrollo de escritorio con C++" | `xcode-select --install`    |
| WebView               | WebView2 (incluido en Windows 10/11)                             | Incluido                    |
| Node                  | 26 LTS (ver `.node-version`; con `fnm` o `nvm`)                  | Igual                       |
| pnpm                  | 10 (`npm i -g pnpm@10`)                                          | Igual                       |

## Desarrollo

```bash
pnpm install
pnpm tauri dev        # abre la app con recarga en caliente
pnpm check            # tipos + lint + formato + tests del frontend
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

> `cargo` necesita que exista `dist/`: correr `pnpm build` una vez antes de `cargo clippy` o `cargo test`.

En Windows, usar PowerShell o la terminal de VS Code, no Git Bash: el `link.exe` de Git puede tapar al linker de MSVC.

## Compilar e instalar

```bash
pnpm tauri build
```

El instalador queda en `src-tauri/target/release/bundle/`. Al compilarlo en tu propia máquina, Windows y macOS no muestran advertencias de "editor desconocido".

## Estructura

```
src/            Frontend (React + TypeScript): solo presentación
src-tauri/      Backend (Rust): red, token, reglas, ventana
docs/           Arquitectura y pruebas manuales
scripts/spike/  Validaciones de la API de Bitbucket
plans/          Documentos de planificación por hito
```

## Licencia

[MIT](LICENSE)
