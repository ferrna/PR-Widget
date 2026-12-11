# PR Widget

Widget de escritorio para **Windows** y **macOS** que mantiene a la vista, en la esquina superior derecha de la pantalla, los pull requests de **Bitbucket Cloud** que creaste o en los que sos revisor, hasta que se mergean.

> **Estado:** v0.1.0 — funcional para Windows (x64). macOS está en **beta** hasta validarlo en hardware real (ver `docs/pruebas-manuales.md`). Descargar desde [Releases](https://github.com/ferrna/PR-Widget/releases/latest) o compilar desde el código.

## Qué hará

- Una tarjeta por PR con su estado: aprobaciones, cambios pedidos, build, borrador o rechazado.
- Cada tarjeta se puede colapsar o quitar (con confirmación) de forma individual.
- Los PRs mergeados desaparecen solos. Uno quitado reaparece si te piden cambios.
- Ventana detrás de las demás (capa de escritorio) o siempre encima, a elección.
- Repos a seguir configurables. Polling liviano dentro del límite de la API.
- Notificaciones del sistema cuando te piden revisar, cuando piden cambios en tu PR y cuando tu PR se mergea o se rechaza (se pueden apagar por tipo).

## Cómo se usa

> Las capturas usan datos inventados (workspace `acme`).

<img src="docs/img/widget.png" alt="Widget con cinco PRs: cada tarjeta tiene un chip de estado de color, el repo, el título, el autor y las aprobaciones" width="360" align="right">

1. **Configurar el token.** La primera vez, abrí **Configuración** (engranaje del widget o menú del ícono en la bandeja). Pegá un API token de Bitbucket con permisos de solo lectura y elegí los repositorios en los que sos revisor. Los PRs que creaste aparecen solos, sin elegir repos.
2. **Leer las tarjetas.** Cada PR muestra un chip con su estado:
   - 🟠 **Te toca revisar**: sos revisor y todavía no aprobaste.
   - 🟢 **Aprobaste**: ya hiciste tu parte (como revisor).
   - 🟡 **Esperando aprobación** / 🟢 **Aprobado**: tus PRs, según si ya aprobaron todos los revisores.
   - 🔴 **Piden cambios**: alguien pidió cambios en tu PR.
   - Gris: borrador, rechazado o cuando pediste cambios.
3. **Abrir un PR.** Clic en el título: se abre en el navegador.
4. **Colapsar o quitar.** La flecha oculta los detalles de una tarjeta. La cruz la quita del escritorio, con confirmación: un PR abierto vuelve a aparecer si piden cambios. Los mergeados desaparecen solos.
5. **Mover el widget.** Arrastralo desde el header. Recuerda dónde lo dejaste; "Volver a la esquina" (menú de la bandeja) lo ancla de nuevo arriba a la derecha.

<br clear="right">

**Modo compacto.** El botón de la derecha del header deja solo una barra con el total y un contador por color. Los colores en cero no se muestran.

<img src="docs/img/widget-compacto.png" alt="Widget compacto: logo, total de 5 PRs y contadores verde, amarillo, naranja y rojo" width="360">

**Capa de la ventana.** Los dos íconos del panel **Capa** eligen entre **Fondo** (el widget queda en el escritorio, detrás de las ventanas; un clic lo trae al frente hasta que usás otra ventana) y **Siempre encima**. La flecha muestra las opciones con su descripción.

<img src="docs/img/widget-capa.png" alt="Panel de capa expandido con las opciones Fondo y Siempre encima" width="360">

**Quitar un PR** pide confirmación:

<img src="docs/img/widget-quitar.png" alt="Diálogo: ¿Quitar este PR del escritorio? Vuelve a aparecer si piden cambios." width="360">

**Ícono en la bandeja** (iconos ocultos en Windows, barra de menús en macOS). La app no aparece en la barra de tareas y el widget no se cierra con la X ni con Alt+F4.

- **Clic:** trae el widget al frente.
- **Clic derecho:** Mostrar widget · Actualizar ahora · Configuración · Volver a la esquina · **Salir**.

**Configuración:** token (con aviso antes de que venza), repositorios seguidos con la cuota de la API estimada, intervalo de sincronización, inicio con el sistema y notificaciones.

<img src="docs/img/configuracion.png" alt="Ventana de configuración: token de Bitbucket, repositorios seguidos con la cuota estimada, general y notificaciones" width="420">

## Descargar

Ir a [**Releases**](https://github.com/ferrna/PR-Widget/releases/latest) y descargar el instalador:

| SO                | Archivo                             | Notas                                                                        |
| ----------------- | ----------------------------------- | ---------------------------------------------------------------------------- |
| Windows (x64)     | `PR.Widget_<versión>_x64-setup.exe` | [Advertencia de SmartScreen](docs/instalacion-windows.md) la primera vez     |
| macOS (universal) | `PR.Widget_<versión>_universal.dmg` | [Advertencia de Gatekeeper](docs/instalacion-macos.md) la primera vez (beta) |

Las actualizaciones se instalan automáticamente.

También se puede [compilar desde el código](#requisitos-para-compilar) para evitar las advertencias del SO.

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
