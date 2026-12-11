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
