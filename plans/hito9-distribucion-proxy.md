# Proxy de implementación: Hito 9, distribución

> Basado en: [plans/hito9-distribucion-revision.md](./hito9-distribucion-revision.md)
> Gaps a resolver: G1, G2, G3, G4, G5, G7 (G6 ya resuelto: claves generadas y secret subido).

## Tabla de referencia rápida

| Paso | Archivo | Acción | Descripción |
|---|---|---|---|
| 1 | `src-tauri/Cargo.toml` | Modificar | Dependencia `tauri-plugin-updater` |
| 2 | `src-tauri/src/lib.rs` | Modificar | Registrar plugin del updater |
| 3 | `src-tauri/tauri.conf.json` | Modificar | Updater config + bundle targets |
| 4 | `.github/workflows/release.yml` | Crear | Workflow de release con `tauri-action` |
| 5 | `docs/instalacion-windows.md` | Crear | Guía de instalación en Windows |
| 6 | `docs/instalacion-macos.md` | Crear | Guía de instalación en macOS |
| 7 | `README.md` | Modificar | Estado, sección de descarga |
| 8 | `SECURITY.md` | Modificar | Quitar "(Hito 9)" pendiente |
| 9 | `docs/arquitectura.md` | Modificar | Roadmap fila 9 |
| 10 | — | Verificar | Compilación, audit, barrido |

## Pasos de implementación

### Paso 1: Dependencia del updater

**Archivo:** `src-tauri/Cargo.toml`
**Líneas:** después de `tauri-plugin-autostart`
**Resuelve:** G2

**ANTES:**

```toml
# Iniciar con el sistema (interruptor en Configuración). Solo desde Rust: el frontend no
# tiene los permisos del plugin, usa los comandos `get_autostart` / `set_autostart`.
tauri-plugin-autostart = "2.7"
```

**DESPUÉS:**

```toml
# Iniciar con el sistema (interruptor en Configuración). Solo desde Rust: el frontend no
# tiene los permisos del plugin, usa los comandos `get_autostart` / `set_autostart`.
tauri-plugin-autostart = "2.7"
# Actualización automática firmada. Solo desde Rust: el frontend no tiene el permiso.
# La clave pública está en `tauri.conf.json`; la privada en GitHub Secrets.
tauri-plugin-updater = "2.14"
```

**Por qué:** Plugin oficial de Tauri para buscar e instalar actualizaciones. Se usa solo desde Rust.

### Paso 2: Registrar el plugin

**Archivo:** `src-tauri/src/lib.rs`
**Líneas:** después de `.plugin(tauri_plugin_autostart::init(...))`
**Resuelve:** G2

**ANTES:**

```rust
        // Ídem: solo `commands::get_autostart` / `set_autostart`. Sin argumentos extra.
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .setup(|app| {
```

**DESPUÉS:**

```rust
        // Ídem: solo `commands::get_autostart` / `set_autostart`. Sin argumentos extra.
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        // Actualización automática: busca `latest.json` en GitHub Releases y lo verifica
        // con la clave pública de `tauri.conf.json`. Sin la clave, el plugin no arranca
        // (un build sin firma funciona igual, solo no se actualiza).
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
```

**Por qué:** `Builder::new().build()` usa la configuración de `tauri.conf.json` (endpoint y clave pública). No necesita permisos en las capabilities.

### Paso 3: Configuración del updater y bundle

**Archivo:** `src-tauri/tauri.conf.json`
**Resuelve:** G2

**ANTES:**

```json
  "bundle": {
    "active": true,
    "targets": "all",
    "category": "DeveloperTool",
    "shortDescription": "Tus pull requests de Bitbucket Cloud, fijos en el escritorio",
    "icon": [
      "icons/32x32.png",
      "icons/128x128.png",
      "icons/128x128@2x.png",
      "icons/icon.icns",
      "icons/icon.ico"
    ]
  }
}
```

**DESPUÉS:**

```json
  "bundle": {
    "active": true,
    "targets": ["nsis", "dmg"],
    "createUpdaterArtifacts": "v2Compatible",
    "category": "DeveloperTool",
    "shortDescription": "Tus pull requests de Bitbucket Cloud, fijos en el escritorio",
    "icon": [
      "icons/32x32.png",
      "icons/128x128.png",
      "icons/128x128@2x.png",
      "icons/icon.icns",
      "icons/icon.ico"
    ]
  },
  "plugins": {
    "updater": {
      "pubkey": "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEJFOTczNjJEMDI0RUJFNzIKUldSeXZrNENMVGFYdmloTDJ4R2lvWUIrMS81WTJseUg5TU95OVdEeGY0S1hMd2NsdjhJeldzYkgK",
      "endpoints": [
        "https://github.com/ferrna/PR-Widget/releases/latest/download/latest.json"
      ]
    }
  }
}
```

**Por qué:**
- `"targets": ["nsis", "dmg"]`: solo los instaladores que necesitamos (D1).
- `"createUpdaterArtifacts": "v2Compatible"`: genera los `.sig` y `latest.json` que necesita el updater.
- `plugins.updater.pubkey`: la clave pública real generada para este repo.
- `plugins.updater.endpoints`: apunta al `latest.json` del último release en GitHub.

### Paso 4: Workflow de release

**Archivo:** `.github/workflows/release.yml` (nuevo)
**Resuelve:** G1

```yaml
name: Release

on:
  push:
    tags:
      - "v*"

permissions:
  contents: write

concurrency:
  group: release-${{ github.ref }}
  cancel-in-progress: true

jobs:
  release:
    name: Release (${{ matrix.platform }})
    strategy:
      fail-fast: false
      matrix:
        include:
          - platform: windows-latest
            args: --bundles nsis
          - platform: macos-15
            args: --target universal-apple-darwin --bundles dmg
    runs-on: ${{ matrix.platform }}
    # macOS puede no conseguir runner: el release sale solo para Windows.
    continue-on-error: ${{ startsWith(matrix.platform, 'macos') }}
    steps:
      - uses: actions/checkout@v7

      - uses: pnpm/action-setup@v6
      - uses: actions/setup-node@v7
        with:
          node-version-file: .node-version
          cache: pnpm
      - run: pnpm install --frozen-lockfile

      - uses: dtolnay/rust-toolchain@stable
        with:
          targets: ${{ startsWith(matrix.platform, 'macos') && 'aarch64-apple-darwin,x86_64-apple-darwin' || '' }}
      - uses: Swatinem/rust-cache@v2
        with:
          workspaces: src-tauri

      - name: Build and publish
        uses: tauri-apps/tauri-action@1deb371b0cd8bd54025b384f1cd735e725c4060f # action-v1.0.0
        env:
          GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}
          TAURI_SIGNING_PRIVATE_KEY: ${{ secrets.TAURI_SIGNING_PRIVATE_KEY }}
        with:
          tagName: ${{ github.ref_name }}
          releaseName: "PR Widget ${{ github.ref_name }}"
          releaseBody: |
            Descargar el instalador del sistema operativo correspondiente.

            En Windows, SmartScreen puede mostrar una advertencia: ver [guía de instalación](https://github.com/ferrna/PR-Widget/blob/main/docs/instalacion-windows.md).
            En macOS, Gatekeeper puede bloquear la app: ver [guía de instalación](https://github.com/ferrna/PR-Widget/blob/main/docs/instalacion-macos.md).

            Las actualizaciones posteriores se instalan automáticamente.
          releaseDraft: false
          prerelease: false
          tauriScript: pnpm tauri
          args: ${{ matrix.args }}

  checksums:
    name: SHA256SUMS
    needs: release
    runs-on: ubuntu-latest
    if: always()
    steps:
      - name: Download release assets
        env:
          GH_TOKEN: ${{ secrets.GITHUB_TOKEN }}
        run: |
          tag="${GITHUB_REF_NAME}"
          mkdir -p assets
          gh release download "$tag" --repo "${{ github.repository }}" --dir assets --pattern '*.exe' --pattern '*.dmg' --pattern '*.sig' --pattern '*.json' || true
      - name: Generate SHA256SUMS
        run: |
          cd assets
          if ls *.exe *.dmg 2>/dev/null | head -1 > /dev/null; then
            sha256sum *.exe *.dmg 2>/dev/null | sort > SHA256SUMS
            cat SHA256SUMS
          else
            echo "No installers found" > SHA256SUMS
          fi
      - name: Upload SHA256SUMS
        env:
          GH_TOKEN: ${{ secrets.GITHUB_TOKEN }}
        run: |
          tag="${GITHUB_REF_NAME}"
          gh release upload "$tag" assets/SHA256SUMS --repo "${{ github.repository }}" --clobber
```

**Por qué:**
- Se dispara con tags `v*`.
- `permissions: contents: write`: necesario para crear el release.
- `tauri-action` pinneado por hash de commit (supply-chain).
- `TAURI_SIGNING_PRIVATE_KEY` del secret: firma los artefactos.
- macOS con `continue-on-error`: si no hay runner, el release sale solo para Windows.
- macOS compila universal (Apple Silicon + Intel) con `--target universal-apple-darwin`.
- Job `checksums` corre después para generar `SHA256SUMS`.

### Paso 5: Guía de instalación Windows

**Archivo:** `docs/instalacion-windows.md` (nuevo)
**Resuelve:** G3

Archivo completo:

````markdown
# Instalación en Windows

## Desde GitHub Releases (recomendado)

1. Ir a [Releases](https://github.com/ferrna/PR-Widget/releases/latest).
2. Descargar `PR.Widget_<versión>_x64-setup.exe`.
3. Ejecutar el instalador.

### Advertencia de SmartScreen

La app no tiene firma de código (certificado de Authenticode), así que
Windows muestra una advertencia la primera vez:

> **Windows protegió tu PC** — Microsoft Defender SmartScreen impidió que se
> iniciara una aplicación no reconocida.

Para continuar: **Más información** → **Ejecutar de todas formas**.

Esto pasa solo la primera vez que se instala. Las actualizaciones
posteriores se verifican con la firma del updater (clave Ed25519 propia del
proyecto) y se instalan sin la advertencia.

### Verificar la descarga (opcional)

Cada release incluye un archivo `SHA256SUMS`. Para verificar:

```powershell
(Get-FileHash '.\PR Widget_<versión>_x64-setup.exe' -Algorithm SHA256).Hash
```

Comparar con la línea correspondiente de `SHA256SUMS`.

## Compilar desde el código fuente

Compilar en la propia máquina evita la advertencia de SmartScreen (el
binario no tiene la marca "descargado de internet").

```bash
git clone https://github.com/ferrna/PR-Widget.git
cd PR-Widget
pnpm install
pnpm tauri build
```

El instalador queda en `src-tauri/target/release/bundle/nsis/`.

Ver los requisitos de compilación en el [README](../README.md#requisitos-para-compilar).
````

### Paso 6: Guía de instalación macOS

**Archivo:** `docs/instalacion-macos.md` (nuevo)
**Resuelve:** G3

Archivo completo:

````markdown
# Instalación en macOS

## Desde GitHub Releases

1. Ir a [Releases](https://github.com/ferrna/PR-Widget/releases/latest).
2. Descargar `PR.Widget_<versión>_universal.dmg`.
3. Abrir el `.dmg` y arrastrar la app a Aplicaciones.

### Advertencia de Gatekeeper

La app no tiene firma de Apple Developer ID, así que macOS la bloquea la
primera vez:

> **"PR Widget" no se puede abrir porque Apple no puede comprobar que no
> contenga software malicioso.**

Para continuar: **clic derecho sobre la app → Abrir** (o bien desde
Preferencias del Sistema → Seguridad y Privacidad → "Abrir de todas formas").

Esto pasa solo la primera vez. Las actualizaciones posteriores se verifican
con la firma del updater y se instalan sin la advertencia.

### Verificar la descarga (opcional)

Cada release incluye un archivo `SHA256SUMS`. Para verificar:

```bash
shasum -a 256 'PR Widget_<versión>_universal.dmg'
```

Comparar con la línea correspondiente de `SHA256SUMS`.

## Compilar desde el código fuente

Compilar en la propia máquina evita la advertencia de Gatekeeper.

```bash
git clone https://github.com/ferrna/PR-Widget.git
cd PR-Widget
pnpm install
pnpm tauri build
```

El `.dmg` queda en `src-tauri/target/release/bundle/dmg/` (o
`target/universal-apple-darwin/release/bundle/dmg/` si se compila universal).

Ver los requisitos de compilación en el [README](../README.md#requisitos-para-compilar).

> **Nota:** macOS está en **beta** hasta validarlo en hardware real. Si
> encontrás un problema, reportalo en
> [Issues](https://github.com/ferrna/PR-Widget/issues).
````

### Paso 7: README actualizado

**Archivo:** `README.md`
**Resuelve:** G4

Cambios:

1. La línea de **Estado** (línea 5): reemplazar el texto actual por:

**ANTES:**
```
> **Estado:** en desarrollo, Hitos 5, 6 y 7 de 9 (widget movible con tarjetas y modo compacto, ícono en la bandeja, notificaciones con sonido, configuración con la cuota estimada y el aviso de vencimiento del token, inicio con el sistema). Pendientes: endurecimiento de seguridad y distribución (instaladores). macOS está en **beta** hasta validarlo en hardware real (ver `docs/pruebas-manuales.md`).
```

**DESPUÉS:**
```
> **Estado:** v0.1.0 — funcional para Windows (x64). macOS está en **beta** hasta validarlo en hardware real (ver `docs/pruebas-manuales.md`). Descargar desde [Releases](https://github.com/ferrna/PR-Widget/releases/latest) o compilar desde el código.
```

2. Después de "## Seguridad en pocas palabras" (línea 56), agregar una sección **Descargar** antes:

**ANTES:**
```markdown
## Seguridad en pocas palabras
```

**DESPUÉS:**
```markdown
## Descargar

Ir a [**Releases**](https://github.com/ferrna/PR-Widget/releases/latest) y descargar el instalador:

| SO | Archivo | Notas |
|---|---|---|
| Windows (x64) | `PR.Widget_<versión>_x64-setup.exe` | [Advertencia de SmartScreen](docs/instalacion-windows.md) la primera vez |
| macOS (universal) | `PR.Widget_<versión>_universal.dmg` | [Advertencia de Gatekeeper](docs/instalacion-macos.md) la primera vez (beta) |

Las actualizaciones se instalan automáticamente.

También se puede [compilar desde el código](#requisitos-para-compilar) para evitar las advertencias del SO.

## Seguridad en pocas palabras
```

### Paso 8: SECURITY.md

**Archivo:** `SECURITY.md`
**Resuelve:** G5

**ANTES:**
```markdown
| Actualización o binario alterado       | Compilar desde el código, o descargar releases con `SHA256SUMS` y updater firmado (Hito 9).                                                                                                 |
```

**DESPUÉS:**
```markdown
| Actualización o binario alterado       | Compilar desde el código, o descargar releases con `SHA256SUMS`. El updater verifica la firma Ed25519 antes de aplicar una actualización.                                                   |
```

### Paso 9: Roadmap

**Archivo:** `docs/arquitectura.md`
**Resuelve:** G7

**ANTES:**
```markdown
| **9. Distribución**                  | `release.yml`, claves del updater, `SHA256SUMS`, guías de instalación                                                                                                                                                                                                              | Release de prueba instalable en ambos SO                                             |
```

**DESPUÉS:**
```markdown
| **9. Distribución**                  | `release.yml` con `tauri-action`, updater firmado (Ed25519), `SHA256SUMS`, guías de instalación para Windows y macOS                                                                                                                                                               | Release `v0.1.0` publicado con instaladores                                         |
```

### Paso 10: Verificación

```bash
# Compilación (Rust + frontend)
cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && cd ..
pnpm check

# Audits
cargo audit
pnpm audit --audit-level high

# Formato
pnpm exec prettier --check .github docs README.md SECURITY.md

# Barrido
git grep --untracked -n -i -I -E -f <patrones> -- .
```

No se crea el tag `v0.1.0` todavía: eso se hace después del push, como último paso manual.

## Orden de ejecución

1. Pasos 1-3 (Rust: dependencia, plugin, config). `cargo clippy` y `cargo test` para verificar.
2. Paso 4 (workflow de release).
3. Pasos 5-6 (guías de instalación).
4. Pasos 7-9 (docs: README, SECURITY, roadmap).
5. Paso 10 (verificación).
6. Push. Después: crear tag `v0.1.0` y verificar que el release se publique.

## Cobertura de gaps

| Gap # | Descripción | Paso(s) | Estado |
|---|---|---|---|
| G1 | No existe `release.yml` | 4 | Cubierto |
| G2 | No está configurado el updater | 1, 2, 3 | Cubierto |
| G3 | No hay guías de instalación | 5, 6 | Cubierto |
| G4 | README desactualizado | 7 | Cubierto |
| G5 | SECURITY.md pendiente | 8 | Cubierto |
| G6 | Claves del updater | — | Ya resuelto (generadas y secret subido) |
| G7 | Roadmap pendiente | 9 | Cubierto |

## Checklist de verificación post-implementación

- [ ] `cargo clippy` y `cargo test` pasan (el plugin compila).
- [ ] `pnpm check` pasa.
- [ ] `cargo audit` y `pnpm audit` limpios.
- [ ] Formato OK (`prettier`).
- [ ] Barrido de datos privados limpio.
- [ ] `docs/seguridad.md` menciona el updater (ya lo hace: "Auditoría de dependencias").
- [ ] La clave pública en `tauri.conf.json` coincide con `~/.tauri/pr-widget.key.pub`.
- [ ] `TAURI_SIGNING_PRIVATE_KEY` existe en GitHub Secrets.
- [ ] Después del push: crear tag `v0.1.0`, verificar que el workflow corra y publique el release.
