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
