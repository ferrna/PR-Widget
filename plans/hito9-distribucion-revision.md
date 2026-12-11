# Revisión: Hito 9, distribución

## Contexto

Último hito del roadmap. El objetivo es que alguien pueda instalar PR Widget descargando un instalador desde GitHub Releases, sin compilar nada. Incluye:

1. Un workflow de GitHub Actions (`release.yml`) que al crear un tag `v*` compila para Windows (x64) y macOS (Apple Silicon + Intel), publica los instaladores como GitHub Release con `SHA256SUMS`.
2. El updater de Tauri (`tauri-plugin-updater`) con firma, para que la app se actualice sola.
3. Guías de instalación para cada SO.
4. README actualizado.

## Archivos analizados

| Archivo | Líneas clave | Qué hace | Estado |
|---|---|---|---|
| `src-tauri/tauri.conf.json` | 1-72 | Config de Tauri: build, windows, security, bundle | Revisado |
| `src-tauri/Cargo.toml` | 1-78 | Dependencias (sin updater), profile release | Revisado |
| `src-tauri/src/lib.rs` | 1-178 | Plugins, setup, handlers | Revisado |
| `.github/workflows/ci.yml` | 1-79 | CI actual (referencia para el release) | Revisado |
| `.github/dependabot.yml` | — | Dependabot | Revisado |
| `README.md` | 1-110 | Estado, instalación, compilar | Revisado |
| `SECURITY.md` | 1-24 | Menciona SHA256SUMS y updater firmado como pendientes | Revisado |
| `docs/arquitectura.md` | 370-395, 435 | Distribución, roadmap | Revisado |
| `docs/seguridad.md` | 1-130 | Postura de seguridad | Revisado |

## Estado actual detallado

### Bundle (`tauri.conf.json`)

```json
"bundle": {
    "active": true,
    "targets": "all",
    "category": "DeveloperTool",
    "shortDescription": "Tus pull requests de Bitbucket Cloud, fijos en el escritorio",
    "icon": [...]
}
```

`"targets": "all"` genera NSIS + MSI en Windows y .dmg + .app en macOS. Para el release solo necesitamos NSIS (Windows) y .dmg (macOS); el MSI no suma y el `.app` va dentro del `.dmg`. Se puede limitar en el workflow con `--bundles`.

No hay configuración de updater: ni el plugin, ni las claves, ni `latest.json`.

### Versión

`0.1.0` en `tauri.conf.json`, `Cargo.toml` y `package.json`. La versión la usa Tauri para los nombres de los instaladores y para el updater.

### CI actual

Ya tiene la infraestructura: checkout, pnpm, node, Rust, build del frontend. El workflow de release sigue el mismo patrón pero con `tauri-action` en lugar de los steps individuales.

### Updater de Tauri 2

Tauri 2 usa `tauri-plugin-updater`. Requiere:
- El plugin en `Cargo.toml` y registrado en `lib.rs`.
- En `tauri.conf.json`: `bundle.createUpdaterArtifacts: "v2Compatible"` y la sección `plugins.updater` con `endpoints` (URL de `latest.json` en GitHub Releases) y `pubkey` (clave pública de firma).
- Par de claves generado con `tauri signer generate -w ~/.tauri/pr-widget.key`. La privada va en un GitHub Secret `TAURI_SIGNING_PRIVATE_KEY` (y opcionalmente un password en `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`).
- `tauri-action` genera automáticamente `latest.json` y los archivos `.sig` con la clave.

### Guías de instalación

El árbol en `docs/arquitectura.md` lista `docs/instalacion-windows.md` y `docs/instalacion-macos.md` pero no existen. El README dice "Compilar e instalar" con `pnpm tauri build`.

## Gaps identificados

| # | Gap | Archivo(s) | Severidad | Notas |
|---|---|---|---|---|
| G1 | No existe `release.yml` | `.github/workflows/` | Critical | Sin workflow no hay releases automáticos. Es el entregable principal del hito. |
| G2 | No está configurado el updater | `tauri.conf.json`, `Cargo.toml`, `lib.rs` | High | La app no se puede actualizar sola. Sin updater, cada usuario tiene que descargar e instalar manualmente cada versión. |
| G3 | No hay guías de instalación | `docs/` | Medium | Un usuario que descargue el release no sabe qué hacer con la advertencia de SmartScreen/Gatekeeper. |
| G4 | El README dice "Hitos 5, 6 y 7 de 9" | `README.md` | Medium | Desactualizado: falta reflejar los hitos 8 y 9, y agregar la sección de descarga desde releases. |
| G5 | SECURITY.md dice "updater firmado (Hito 9)" como pendiente | `SECURITY.md` | Low | Cuando se implemente, dejar de marcarlo como pendiente. |
| G6 | Falta generar el par de claves del updater | — | High | Sin las claves no se puede firmar. Es un paso manual (`tauri signer generate`) que el dueño del repo tiene que hacer una vez, y luego poner la privada en un GitHub Secret. La pública va en `tauri.conf.json` (versionada). |
| G7 | El roadmap marca el Hito 9 como pendiente | `docs/arquitectura.md` | Low | Actualizar al completar. |

## Patrones de referencia

**CI workflow** (`.github/workflows/ci.yml`): setup de pnpm, node, rust-toolchain, rust-cache. El release sigue la misma estructura pero con `tauri-apps/tauri-action@v0` en lugar de cargo clippy/test/audit.

**Tauri Action en repos públicos:** `tauri-apps/tauri-action@v0` maneja todo: compila, genera los instaladores, el `.sig` firmado, `latest.json` y los publica como GitHub Release. Se le pasa `tagName`, `releaseName`, `releaseBody`, `tauriScript` (pnpm).

## Decisiones de diseño

**D1: Solo NSIS en Windows (no MSI).** El MSI no ofrece ventajas para un usuario final; el NSIS es más familiar ("siguiente, siguiente, instalar"). Reduce el tiempo de compilación y el tamaño del release.

**D2: macOS universal (Apple Silicon + Intel).** `tauri-action` puede compilar como `universal-apple-darwin`, pero requiere un runner macOS. Dada la experiencia con runners macOS en la CI (a veces no hay disponibles), compilamos en `macos-latest` con `--target universal-apple-darwin`. Si el runner no está disponible, el release sale solo para Windows. Para macOS se puede compilar desde fuente.

**D3: El updater se activa solo si las claves existen.** El workflow usa `if: env.TAURI_SIGNING_PRIVATE_KEY != ''` en el step que necesita firmar. Así, un fork sin las claves puede compilar releases sin updater, y la app funciona igual sin la firma: simplemente no busca actualizaciones.

**D4: La clave privada NUNCA entra al repo.** Va en `Settings > Secrets and variables > Actions > TAURI_SIGNING_PRIVATE_KEY`. La pública sí se versiona (en `tauri.conf.json`), porque no es secreta.

**D5: `SHA256SUMS` generado en el workflow.** Un step calcula el SHA-256 de cada artefacto y sube `SHA256SUMS` como artefacto del release. Permite verificar la integridad de la descarga.

**D6: Versión 0.1.0 → no cambiar ahora.** La primera release será `v0.1.0`. El bump de versión se hará manualmente antes de crear el tag (hay herramientas para eso, pero están fuera de este hito).

**D7: Las guías de instalación asumen la descarga desde GitHub Releases.** SmartScreen se pasa con "Más información > Ejecutar de todas formas". Gatekeeper con `xcode-select --allow` o clic derecho > Abrir. Ambas se documentan con capturas textuales (no imágenes: sería difícil mantenerlas).

## Dependencias y riesgos

- **Runner de macOS:** puede no estar disponible. El workflow no falla: macOS tiene `continue-on-error: true`. El release sale sin los artefactos de macOS, con una nota.
- **Claves del updater:** hay que generarlas una vez y ponerlas en GitHub Secrets. Sin ellas, el release sale sin updater. El hito documenta el procedimiento.
- **`tauri-apps/tauri-action@v0`:** third-party action mantenida por el equipo de Tauri. Se fija a la última versión estable con hash de commit para evitar supply-chain attacks.
- **SmartScreen y Gatekeeper:** sin firma de código (certificados cuestan dinero), la primera instalación siempre muestra la advertencia. Las guías explican cómo pasarla. No es un riesgo técnico, pero lo es de adopción.
- Ningún cambio funcional a la app: solo infra de distribución.
