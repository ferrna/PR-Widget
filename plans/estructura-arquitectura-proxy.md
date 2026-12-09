# Proxy de implementación: estructura y arquitectura (Hito 0 + Hito 1)

> Basado en: [estructura-arquitectura-revision.md](./estructura-arquitectura-revision.md)
> Alcance confirmado por el usuario: **terminar el Hito 0** (prerrequisitos y validación de la ventana) y **Hito 1** (estructura del proyecto). Los hitos 2–9 tienen su propio ciclo `/implement`.
> Gaps a resolver en este alcance: **G1, G5, G7, G8, G13, G14, G15, G20 (parcial), G22**. El resto se mapea a su hito en "Cobertura de gaps".

## Datos fijos de esta tarea

| Dato | Valor |
|---|---|
| Nombre visible | `PR Widget` |
| Identificador | `io.github.ferrna.prwidget` (no cambia nunca: define el llavero y las carpetas de datos) |
| Repo | `https://github.com/ferrna/PR-Widget` (público) |
| Nombre del paquete npm y del crate | `pr-widget` (lib Rust: `pr_widget_lib`) |
| Licencia | MIT, titular `ferrna` |
| Node | 26 LTS (`.node-version`), vía `fnm` |
| pnpm | 10.33.0 (`packageManager`) |
| Rust | `stable` (mínimo 1.94, por los plugins de Tauri) |

### Versiones verificadas (2026-12-09)

| Paquete | Versión | Notas |
|---|---|---|
| `tauri` / `tauri-build` | 2.13.0 / 2.8.0 | `AppManifest` y `set_activation_policy` verificados en el código fuente |
| `@tauri-apps/api` / `@tauri-apps/cli` | 2.13.0 | |
| `react` / `react-dom` | 19.3.1 | |
| `vite` / `@vitejs/plugin-react` | 8.4.2 / 6.3.1 | Vite 8 requiere Node ≥ 22.12 |
| `typescript` | ~6.0.3 | **No 7.x**: `typescript-eslint` 8.75 soporta `<6.1.0` |
| `vitest` | 5.1.2 | Node ≥ 22.12 |
| `jsdom` | 31.0.1 | Node ≥ 22.22.2 / 24.15 / 26 |
| `@testing-library/react` / `jest-dom` / `user-event` / `dom` | 16.3.3 / 8.0.0 / 14.6.14 / 10.4.2 | `jest-dom` 8 exige `vitest >=5 <6` |
| `eslint` / `@eslint/js` | **9.39.5** | **No 10.x**: `eslint-plugin-jsx-a11y` solo soporta hasta ESLint 9 |
| `typescript-eslint` | 8.75.0 | |
| `eslint-plugin-react-hooks` | 7.1.1 | Config: `reactHooks.configs.flat.recommended` (verificado) |
| `eslint-plugin-jsx-a11y` | 6.10.2 | Config: `jsxA11y.flatConfigs.recommended` (verificado) |
| `globals` / `prettier` / `@types/node` | 17.15.0 / 3.10.2 / 26.6.11 | |
| `serde` / `thiserror` / `serde_json` | 1 / 2 / 1 | |
| GitHub Actions | `actions/checkout@v7`, `actions/setup-node@v7`, `pnpm/action-setup@v6`, `Swatinem/rust-cache@v2`, `dtolnay/rust-toolchain@stable` | |

### Referencia del scaffold

Los archivos marcados "del scaffold" salen de `pnpm create tauri-app pr-widget --manager pnpm --template react-ts --identifier io.github.ferrna.prwidget --tauri-version 2 -y` (create-tauri-app 4.8.0), ya generado y revisado en `<scratchpad>\scaffold\pr-widget`. El contenido "ANTES" de cada archivo del scaffold está copiado de ahí.

---

## Tabla de referencia rápida

| # | Archivo | Acción | Descripción breve |
|---|---|---|---|
| 1 | (entorno) Node 26 | Instalar | `fnm install 26` (G22) |
| 2 | (entorno) Rust | Instalar | rustup + `stable-msvc` (G1) |
| 3 | (entorno) git | Inicializar | `git init`, rama `main`, remote, identidad |
| 4 | Scaffold → raíz del proyecto | Copiar | Copia del scaffold sin `node_modules` |
| 5 | `public/`, `src/App.tsx`, `src/App.css`, `src/assets/`, `src-tauri/capabilities/default.json` | Borrar | Restos de la plantilla |
| 6 | `.gitignore` | Reemplazar | + secretos, coverage, Thumbs.db |
| 7 | `src-tauri/.gitignore` | Reemplazar | + permisos autogenerados |
| 8 | `.gitattributes` | Crear | Fin de línea LF (CRLF en `.ps1`) |
| 9 | `.editorconfig` | Crear | |
| 10 | `.node-version` | Crear | `26` |
| 11 | `rust-toolchain.toml` | Crear | `stable` + rustfmt + clippy |
| 12 | `.prettierrc.json`, `.prettierignore` | Crear | |
| 13 | `package.json` | Reemplazar | Scripts, versiones, `packageManager` |
| 14 | `tsconfig.json` | Reemplazar | Sin `references`, más estricto |
| 15 | `tsconfig.node.json` | Reemplazar | Standalone, tipos de Node |
| 16 | `vite.config.ts` | Reemplazar | Sin `@ts-expect-error`, `build.target` |
| 17 | `vitest.config.ts` | Crear | jsdom + setup |
| 18 | `eslint.config.js` | Crear | TS + hooks + a11y + prohibición de `dangerouslySetInnerHTML` |
| 19 | `index.html` | Reemplazar | `lang="es"`, título, sin favicon de Vite |
| 20 | `src/main.tsx` | Reemplazar | Monta `WidgetApp` + CSS global |
| 21 | `src/styles/global.css` | Crear | Fondo transparente, tema claro/oscuro |
| 22 | `src/ipc/types.ts` | Crear | `LayerMode` |
| 23 | `src/ipc/commands.ts` | Crear | `getLayerMode`, `setLayerMode` |
| 24 | `src/components/ConfirmDialog.tsx` | Crear | Modal accesible con `<dialog>` |
| 25 | `src/windows/widget/WidgetApp.tsx` | Crear | Vista provisoria del Hito 1 |
| 26 | `src/test/setup.ts` | Crear | jest-dom, cleanup, polyfills |
| 27 | `src/ipc/commands.test.ts` | Crear | Tests de IPC |
| 28 | `src/components/ConfirmDialog.test.tsx` | Crear | Tests del modal |
| 29 | `src/windows/widget/WidgetApp.test.tsx` | Crear | Tests de la vista |
| 30 | `src-tauri/Cargo.toml` | Reemplazar | Metadatos, deps, sin opener |
| 31 | `src-tauri/build.rs` | Reemplazar | `AppManifest` con permisos por comando |
| 32 | `src-tauri/tauri.conf.json` | Reemplazar | Ventana `widget`, CSP, capabilities |
| 33 | `src-tauri/capabilities/widget.json` | Crear | Solo `allow-get-layer-mode` y `allow-set-layer-mode` |
| 34 | `src-tauri/src/error.rs` | Crear | `AppError` serializable |
| 35 | `src-tauri/src/window.rs` | Crear | Posición, capa, estado + tests |
| 36 | `src-tauri/src/commands.rs` | Crear | `get_layer_mode`, `set_layer_mode` |
| 37 | `src-tauri/src/lib.rs` | Reemplazar | Builder, setup, eventos de ventana |
| 38 | `.github/workflows/ci.yml` | Crear | Frontend + Rust en Windows y macOS |
| 39 | `.github/dependabot.yml` | Crear | |
| 40 | `scripts/spike/bb-get.ps1` | Crear | Script de validación de la API (sin datos de la empresa) |
| 41 | `scripts/spike/README.md` | Crear | |
| 42 | `docs/arquitectura.md` | Crear | Secciones de arquitectura de la revisión |
| 43 | `docs/pruebas-manuales.md` | Crear | Checklists Windows y macOS (G5, G6, G8, G13) |
| 44 | `README.md` | Reemplazar | |
| 45 | `SECURITY.md` | Crear | |
| 46 | `LICENSE` | Crear | MIT |
| 47 | `plans/hito0-resultados.md` | Crear | Resultados del Hito 0 |
| 48 | Verificación y commits | Ejecutar | |

Archivos del scaffold que **no cambian**: `src/vite-env.d.ts`, `src-tauri/src/main.rs`, `src-tauri/icons/*`, `.vscode/extensions.json`. El ícono propio queda para el Hito 9.

---

## Pasos de implementación

> Todos los comandos se corren en **PowerShell** desde la raíz del proyecto, no en Git Bash: el `link.exe` de Git puede tapar al linker de MSVC. Como cada llamada abre una sesión nueva, los comandos que usan Node empiezan con `fnm use --silent-if-unchanged` (lee `.node-version`) y los que usan Rust agregan `$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"`.

### Paso 1: Node 26 LTS
**Resuelve:** G22

```powershell
fnm install 26
```

No se ejecuta `fnm default`, para no cambiar el Node de otros proyectos. La versión del proyecto la fija `.node-version` (Paso 10).

**Verificación:** `fnm exec --using=26 node -v` → `v26.x`.

### Paso 2: Rust
**Resuelve:** G1

```powershell
winget install --id Rustlang.Rustup -e --accept-source-agreements --accept-package-agreements
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
rustup default stable-msvc
rustup component add rustfmt clippy
rustc --version
```

Requisitos ya presentes: Visual Studio Build Tools 2019 con VC Tools y WebView2 158.

**Si falla la compilación por el Windows SDK:** agregar el componente "Windows 10/11 SDK" con el Visual Studio Installer. Requiere al usuario, porque pide permisos de administrador.

### Paso 3: git
**Resuelve:** G14 (base)

```powershell
git init -b main
git remote add origin https://github.com/ferrna/PR-Widget.git
git ls-remote origin
```

- Si `git ls-remote` devuelve refs (el repo remoto ya tiene commits, por ejemplo un README de GitHub): `git fetch origin` y `git reset --soft origin/main` antes del primer commit, para continuar su historia sin reescribirla.
- Si no devuelve nada: se sigue normal.
- **Identidad:** configurarla **local al repo** (`git config user.name` / `git config user.email`) con el valor que confirme el usuario. Recomendado: el email *noreply* de GitHub, para no publicar un email personal o de la empresa en un repo público.
- **No se hace `push`** sin confirmación explícita del usuario.

### Paso 4: Copiar el scaffold a la raíz
**Resuelve:** base del Hito 1

```powershell
$src = "<scratchpad>\scaffold\pr-widget"
robocopy $src . /E /XD node_modules /NFL /NDL /NJH /NJS
```

`robocopy` devuelve un código 1 cuando copió archivos; no es un error. Si el scratchpad se borró, se regenera con:

```powershell
pnpm create tauri-app pr-widget --manager pnpm --template react-ts --identifier io.github.ferrna.prwidget --tauri-version 2 -y
```

Se ejecuta en una carpeta temporal y después se copia su contenido. Las carpetas `plans/` ya existentes no se tocan.

### Paso 5: Borrar restos de la plantilla
**Resuelve:** limpieza (sin código muerto)

```powershell
Remove-Item -Recurse -Force public, src\assets
Remove-Item -Force src\App.tsx, src\App.css, src-tauri\capabilities\default.json
```

`README.md` del scaffold se reemplaza en el Paso 44.

### Paso 6: `.gitignore`
**Archivo:** `.gitignore`

**ANTES (del scaffold):**
```gitignore
# Logs
logs
*.log
npm-debug.log*
yarn-debug.log*
yarn-error.log*
pnpm-debug.log*
lerna-debug.log*

node_modules
dist
dist-ssr
*.local

# Editor directories and files
.vscode/*
!.vscode/extensions.json
.idea
.DS_Store
*.suo
*.ntvs*
*.njsproj
*.sln
*.sw?
```

**DESPUÉS:**
```gitignore
# Dependencias y builds
node_modules/
dist/
dist-ssr/
coverage/
*.local

# Logs
logs/
*.log
npm-debug.log*
pnpm-debug.log*

# Editor y sistema operativo
.vscode/*
!.vscode/extensions.json
.idea/
.DS_Store
Thumbs.db
*.suo
*.sw?

# Secretos: nunca se versionan (tokens, claves de firma del updater, certificados)
.env
.env.*
*.key
*.pem
*.p12
*.pfx
```

**Por qué:** el repo es público. Se ignoran explícitamente archivos de secretos, incluida la clave privada del updater del Hito 9.

### Paso 7: `src-tauri/.gitignore`
**ANTES (del scaffold):**
```gitignore
# Generated by Cargo
# will have compiled files and executables
/target/

# Generated by Tauri
# will have schema files for capabilities auto-completion
/gen/schemas
```

**DESPUÉS:**
```gitignore
# Generado por Cargo
/target/

# Generado por Tauri: esquemas de capabilities y permisos de comandos de la app
/gen/schemas
/permissions/autogenerated
```

**Por qué:** `tauri_build` con `AppManifest` escribe `permissions/autogenerated/` en cada build. Verificado en `tauri-build-2.8.0/src/acl.rs:281`.

### Paso 8: `.gitattributes` (nuevo)
```gitattributes
* text=auto eol=lf
*.ps1 text eol=crlf
*.png binary
*.ico binary
*.icns binary
```

**Por qué:** se desarrolla en Windows y CI corre en macOS. LF evita que `cargo fmt --check` y `prettier --check` fallen por finales de línea. Los `.ps1` usan CRLF.

### Paso 9: `.editorconfig` (nuevo)
```editorconfig
root = true

[*]
charset = utf-8
end_of_line = lf
indent_style = space
indent_size = 2
insert_final_newline = true
trim_trailing_whitespace = true

[*.rs]
indent_size = 4

[*.md]
trim_trailing_whitespace = false

[*.ps1]
end_of_line = crlf
```

### Paso 10: `.node-version` (nuevo)
**Resuelve:** G22
```
26
```

### Paso 11: `rust-toolchain.toml` (nuevo, raíz)
```toml
[toolchain]
channel = "stable"
components = ["rustfmt", "clippy"]
profile = "minimal"
```

### Paso 12: Prettier (nuevos)
**`.prettierrc.json`:**
```json
{
  "semi": true,
  "singleQuote": true,
  "trailingComma": "all",
  "printWidth": 100
}
```

**`.prettierignore`:**
```
dist
coverage
pnpm-lock.yaml
src-tauri/target
src-tauri/gen
src-tauri/permissions
plans
```

### Paso 13: `package.json`
**ANTES (del scaffold):**
```json
{
  "name": "pr-widget",
  "private": true,
  "version": "0.1.0",
  "type": "module",
  "scripts": {
    "dev": "vite",
    "build": "tsc && vite build",
    "preview": "vite preview",
    "tauri": "tauri"
  },
  "dependencies": {
    "react": "^19.1.0",
    "react-dom": "^19.1.0",
    "@tauri-apps/api": "^2",
    "@tauri-apps/plugin-opener": "^2"
  },
  "devDependencies": {
    "@types/react": "^19.1.8",
    "@types/react-dom": "^19.1.6",
    "@vitejs/plugin-react": "^6.0.2",
    "typescript": "~6.0.3",
    "vite": "^8.0.16",
    "@tauri-apps/cli": "^2"
  }
}
```

**DESPUÉS:**
```json
{
  "name": "pr-widget",
  "private": true,
  "version": "0.1.0",
  "description": "Widget de escritorio para seguir tus pull requests de Bitbucket Cloud",
  "license": "MIT",
  "type": "module",
  "packageManager": "pnpm@10.33.0",
  "engines": {
    "node": ">=26"
  },
  "scripts": {
    "dev": "vite",
    "build": "tsc && vite build",
    "preview": "vite preview",
    "tauri": "tauri",
    "typecheck": "tsc --noEmit && tsc --noEmit -p tsconfig.node.json",
    "lint": "eslint .",
    "format": "prettier --write .",
    "format:check": "prettier --check .",
    "test": "vitest run",
    "test:watch": "vitest",
    "check": "pnpm typecheck && pnpm lint && pnpm format:check && pnpm test"
  },
  "dependencies": {
    "@tauri-apps/api": "^2.13.0",
    "react": "^19.3.1",
    "react-dom": "^19.3.1"
  },
  "devDependencies": {
    "@eslint/js": "^9.39.5",
    "@tauri-apps/cli": "^2.13.0",
    "@testing-library/dom": "^10.4.2",
    "@testing-library/jest-dom": "^8.0.0",
    "@testing-library/react": "^16.3.3",
    "@testing-library/user-event": "^14.6.14",
    "@types/node": "^26.6.11",
    "@types/react": "^19.3.3",
    "@types/react-dom": "^19.3.0",
    "@vitejs/plugin-react": "^6.3.1",
    "eslint": "^9.39.5",
    "eslint-plugin-jsx-a11y": "^6.10.2",
    "eslint-plugin-react-hooks": "^7.1.1",
    "globals": "^17.15.0",
    "jsdom": "^31.0.1",
    "prettier": "^3.10.2",
    "typescript": "~6.0.3",
    "typescript-eslint": "^8.75.0",
    "vite": "^8.4.2",
    "vitest": "^5.1.2"
  }
}
```

**Por qué:**
- Se quita `@tauri-apps/plugin-opener`: el frontend nunca abre URLs (decisión de seguridad; Rust las abrirá en el Hito 6).
- `typescript` queda en 6.0 y `eslint` en 9.x por compatibilidad de peers (ver tabla de versiones).

**Después del archivo:** `fnm use --silent-if-unchanged; pnpm install`. Esto genera `pnpm-lock.yaml`, que se versiona.

### Paso 14: `tsconfig.json`
**ANTES (del scaffold):**
```json
{
  "compilerOptions": {
    "target": "ES2020",
    "useDefineForClassFields": true,
    "lib": ["ES2020", "DOM"],
    "module": "ESNext",
    "skipLibCheck": true,

    /* Bundler mode */
    "moduleResolution": "bundler",
    "allowImportingTsExtensions": true,
    "resolveJsonModule": true,
    "isolatedModules": true,
    "noEmit": true,
    "jsx": "react-jsx",

    /* Linting */
    "strict": true,
    "noUnusedLocals": true,
    "noUnusedParameters": true,
    "noFallthroughCasesInSwitch": true
  },
  "include": ["src"],
  "references": [{ "path": "./tsconfig.node.json" }]
}
```

**DESPUÉS:**
```json
{
  "compilerOptions": {
    "target": "ES2022",
    "useDefineForClassFields": true,
    "lib": ["ES2022", "DOM", "DOM.Iterable"],
    "module": "ESNext",
    "skipLibCheck": true,
    "moduleResolution": "bundler",
    "allowImportingTsExtensions": true,
    "resolveJsonModule": true,
    "isolatedModules": true,
    "noEmit": true,
    "jsx": "react-jsx",
    "strict": true,
    "noUnusedLocals": true,
    "noUnusedParameters": true,
    "noFallthroughCasesInSwitch": true,
    "noUncheckedIndexedAccess": true
  },
  "include": ["src"]
}
```

**Por qué:**
- Se quita `references`, porque un proyecto `composite` referenciado no se chequea con `tsc --noEmit` simple. `tsconfig.node.json` se chequea aparte (script `typecheck`).
- `noUncheckedIndexedAccess` previene accesos a índices inexistentes. Importa en el Hito 3, con mapas de PRs.

### Paso 15: `tsconfig.node.json`
**ANTES (del scaffold):**
```json
{
  "compilerOptions": {
    "composite": true,
    "skipLibCheck": true,
    "module": "ESNext",
    "moduleResolution": "bundler",
    "allowSyntheticDefaultImports": true
  },
  "include": ["vite.config.ts"]
}
```

**DESPUÉS:**
```json
{
  "compilerOptions": {
    "target": "ES2022",
    "lib": ["ES2023"],
    "module": "ESNext",
    "moduleResolution": "bundler",
    "skipLibCheck": true,
    "noEmit": true,
    "strict": true,
    "types": ["node"]
  },
  "include": ["vite.config.ts", "vitest.config.ts"]
}
```

### Paso 16: `vite.config.ts`
**ANTES (del scaffold):**
```ts
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
// @ts-expect-error type error without @types/node package
import process from "node:process";
const host = process.env.TAURI_DEV_HOST;

// https://vite.dev/config/
export default defineConfig(() => ({
  plugins: [react()],

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },
}));
```

**DESPUÉS:**
```ts
import process from 'node:process';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

const host = process.env.TAURI_DEV_HOST;

// Configuración recomendada por Tauri: https://v2.tauri.app/start/frontend/vite/
export default defineConfig({
  plugins: [react()],
  // No ocultar los errores de Rust en la terminal.
  clearScreen: false,
  server: {
    // Tauri espera un puerto fijo: falla si está ocupado.
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: 'ws', host, port: 1421 } : undefined,
    watch: {
      ignored: ['**/src-tauri/**'],
    },
  },
  build: {
    // WebView2 en Windows (Chromium) y WKWebView en macOS.
    target: process.env.TAURI_ENV_PLATFORM === 'windows' ? 'chrome105' : 'safari13',
    sourcemap: Boolean(process.env.TAURI_ENV_DEBUG),
  },
});
```

**Por qué:**
- Con `@types/node` instalado, el `@ts-expect-error` del scaffold se vuelve un error ("directiva sin uso"), así que hay que quitarlo.
- `build.target` sigue la guía de Tauri.
- `defineConfig` con objeto, en vez de función, para poder hacer `mergeConfig` en Vitest.

### Paso 17: `vitest.config.ts` (nuevo)
```ts
import { defineConfig, mergeConfig } from 'vitest/config';
import viteConfig from './vite.config';

export default mergeConfig(
  viteConfig,
  defineConfig({
    test: {
      environment: 'jsdom',
      setupFiles: ['./src/test/setup.ts'],
      include: ['src/**/*.test.{ts,tsx}'],
      restoreMocks: true,
    },
  }),
);
```

### Paso 18: `eslint.config.js` (nuevo)
```js
import js from '@eslint/js';
import { defineConfig, globalIgnores } from 'eslint/config';
import jsxA11y from 'eslint-plugin-jsx-a11y';
import reactHooks from 'eslint-plugin-react-hooks';
import globals from 'globals';
import tseslint from 'typescript-eslint';

export default defineConfig([
  globalIgnores(['dist', 'coverage', 'src-tauri/target', 'src-tauri/gen', 'src/ipc/bindings']),
  {
    files: ['**/*.{ts,tsx}'],
    extends: [
      js.configs.recommended,
      tseslint.configs.recommended,
      reactHooks.configs.flat.recommended,
      jsxA11y.flatConfigs.recommended,
    ],
    languageOptions: {
      globals: globals.browser,
    },
    rules: {
      'no-restricted-syntax': [
        'error',
        {
          selector: "JSXAttribute[name.name='dangerouslySetInnerHTML']",
          message:
            'Prohibido por seguridad: el contenido de Bitbucket se muestra siempre como texto (ver SECURITY.md).',
        },
      ],
    },
  },
]);
```

**Por qué:** la regla `no-restricted-syntax` evita XSS con títulos o descripciones de PRs sin sumar `eslint-plugin-react` (que no soporta ESLint 10 y sería una dependencia más).

### Paso 19: `index.html`
**ANTES (del scaffold):**
```html
<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <link rel="icon" type="image/svg+xml" href="/vite.svg" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>Tauri + React + Typescript</title>
  </head>

  <body>
    <div id="root"></div>
    <script type="module" src="/src/main.tsx"></script>
  </body>
</html>
```

**DESPUÉS:**
```html
<!doctype html>
<html lang="es">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>PR Widget</title>
  </head>
  <body>
    <div id="root"></div>
    <script type="module" src="/src/main.tsx"></script>
  </body>
</html>
```

### Paso 20: `src/main.tsx`
**ANTES (del scaffold):**
```tsx
import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
```

**DESPUÉS:**
```tsx
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { WidgetApp } from './windows/widget/WidgetApp';
import './styles/global.css';

const root = document.getElementById('root');
if (!root) {
  throw new Error('No se encontró el elemento #root en index.html');
}

createRoot(root).render(
  <StrictMode>
    <WidgetApp />
  </StrictMode>,
);
```

**Por qué:** sin cast `as HTMLElement`, el error queda explícito. El enrutamiento por ventana (widget o configuración) llega en el Hito 7, cuando exista la segunda ventana.

### Paso 21: `src/styles/global.css` (nuevo)
```css
:root {
  color-scheme: light dark;
  --bg-panel: rgb(255 255 255 / 0.95);
  --fg: #1f2328;
  --fg-muted: #59636e;
  --border: rgb(31 35 40 / 0.15);
  --accent: #0c66e4;
  --danger: #c9372c;
  --danger-fg: #ffffff;
  --radius: 10px;
  --shadow: 0 4px 16px rgb(0 0 0 / 0.18);
  font-family: system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif;
  font-size: 13px;
  line-height: 1.4;
  color: var(--fg);
}

@media (prefers-color-scheme: dark) {
  :root {
    --bg-panel: rgb(34 39 43 / 0.95);
    --fg: #dee4ea;
    --fg-muted: #9fadbc;
    --border: rgb(222 228 234 / 0.16);
    --accent: #579dff;
    --danger: #f87168;
    --danger-fg: #1d2125;
  }
}

*,
*::before,
*::after {
  box-sizing: border-box;
}

/* La ventana es transparente: solo se ven los paneles. */
html,
body {
  margin: 0;
  background: transparent;
  overflow: hidden;
}

.widget {
  display: flex;
  flex-direction: column;
  gap: 8px;
  height: 100vh;
  padding: 12px;
  overflow-y: auto;
}

.widget__header,
.panel {
  padding: 10px 12px;
  background: var(--bg-panel);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  box-shadow: var(--shadow);
}

.widget__title {
  margin: 0;
  font-size: 14px;
  font-weight: 600;
}

.panel__title {
  margin: 0 0 8px;
  font-size: 12px;
  font-weight: 600;
  color: var(--fg-muted);
  text-transform: uppercase;
  letter-spacing: 0.04em;
}

.panel__error {
  margin: 8px 0 0;
  color: var(--danger);
}

.panel__hint {
  margin: 8px 0 0;
  color: var(--fg-muted);
}

.segmented {
  display: flex;
  flex-direction: column;
  gap: 6px;
  margin: 0;
  padding: 0;
  border: 0;
}

.segmented__option {
  display: flex;
  align-items: center;
  gap: 8px;
  cursor: pointer;
}

.segmented:disabled .segmented__option {
  cursor: progress;
  opacity: 0.6;
}

.button {
  padding: 6px 12px;
  font: inherit;
  color: var(--fg);
  background: transparent;
  border: 1px solid var(--border);
  border-radius: 6px;
  cursor: pointer;
}

.button:hover {
  border-color: var(--accent);
}

.button:focus-visible,
.segmented__option:focus-within {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}

.button--danger {
  color: var(--danger-fg);
  background: var(--danger);
  border-color: var(--danger);
}

.confirm-dialog {
  width: min(320px, calc(100vw - 24px));
  padding: 16px;
  color: var(--fg);
  background: var(--bg-panel);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  box-shadow: var(--shadow);
}

.confirm-dialog::backdrop {
  background: rgb(0 0 0 / 0.35);
}

.confirm-dialog__title {
  margin: 0 0 6px;
  font-size: 14px;
}

.confirm-dialog__description {
  margin: 0 0 14px;
  color: var(--fg-muted);
}

.confirm-dialog__actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}

.visually-hidden {
  position: absolute;
  width: 1px;
  height: 1px;
  margin: -1px;
  padding: 0;
  overflow: hidden;
  clip: rect(0 0 0 0);
  white-space: nowrap;
  border: 0;
}
```

### Paso 22: `src/ipc/types.ts` (nuevo)
```ts
/**
 * Capa de la ventana del widget.
 * - `bottom`: detrás de todas las ventanas (capa de escritorio).
 * - `top`: siempre encima.
 *
 * Debe coincidir con `LayerMode` en `src-tauri/src/window.rs` (serde `rename_all = "lowercase"`).
 * Desde el Hito 4 estos tipos se generan con ts-rs en `src/ipc/bindings/`.
 */
export type LayerMode = 'bottom' | 'top';

/** Error que devuelven los comandos de Rust (`AppError` en `src-tauri/src/error.rs`). */
export type AppError = {
  code: string;
  message: string;
};
```

### Paso 23: `src/ipc/commands.ts` (nuevo)
```ts
import { invoke } from '@tauri-apps/api/core';
import type { AppError, LayerMode } from './types';

/** Devuelve la capa actual de la ventana del widget. */
export function getLayerMode(): Promise<LayerMode> {
  return invoke<LayerMode>('get_layer_mode');
}

/** Cambia la capa de la ventana del widget (fondo o siempre encima). */
export function setLayerMode(mode: LayerMode): Promise<void> {
  return invoke<void>('set_layer_mode', { mode });
}

/** Convierte cualquier error de `invoke` en un mensaje para el usuario. */
export function errorMessage(error: unknown, fallback: string): string {
  if (isAppError(error)) {
    return error.message;
  }
  return fallback;
}

function isAppError(error: unknown): error is AppError {
  return (
    typeof error === 'object' &&
    error !== null &&
    'message' in error &&
    typeof error.message === 'string' &&
    'code' in error &&
    typeof error.code === 'string'
  );
}
```

### Paso 24: `src/components/ConfirmDialog.tsx` (nuevo)
**Resuelve:** G8 (base reutilizable para "quitar PR" en el Hito 6)
```tsx
import { useEffect, useId, useRef } from 'react';

type ConfirmDialogProps = {
  open: boolean;
  title: string;
  description: string;
  confirmLabel: string;
  cancelLabel?: string;
  onConfirm: () => void;
  onCancel: () => void;
};

/**
 * Diálogo de confirmación modal y accesible, basado en `<dialog>`:
 * - el foco inicial va a "Cancelar" (la acción segura),
 * - Esc cancela,
 * - el resto de la ventana queda inerte mientras está abierto.
 *
 * Es controlado: el padre decide con `open` si se muestra.
 */
export function ConfirmDialog({
  open,
  title,
  description,
  confirmLabel,
  cancelLabel = 'Cancelar',
  onConfirm,
  onCancel,
}: ConfirmDialogProps) {
  const dialogRef = useRef<HTMLDialogElement>(null);
  const cancelRef = useRef<HTMLButtonElement>(null);
  const titleId = useId();
  const descriptionId = useId();

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) {
      return;
    }
    if (open && !dialog.open) {
      dialog.showModal();
      cancelRef.current?.focus();
    } else if (!open && dialog.open) {
      dialog.close();
    }
  }, [open]);

  return (
    <dialog
      ref={dialogRef}
      className="confirm-dialog"
      aria-labelledby={titleId}
      aria-describedby={descriptionId}
      onCancel={(event) => {
        // Esc: no se cierra por su cuenta; lo decide el padre con `open`.
        event.preventDefault();
        onCancel();
      }}
      onClose={() => {
        // Si el navegador lo cerró sin pasar por el padre (Esc no cancelable),
        // se avisa para que el estado no quede desincronizado.
        if (open) {
          onCancel();
        }
      }}
    >
      <h2 id={titleId} className="confirm-dialog__title">
        {title}
      </h2>
      <p id={descriptionId} className="confirm-dialog__description">
        {description}
      </p>
      <div className="confirm-dialog__actions">
        <button ref={cancelRef} type="button" className="button" onClick={onCancel}>
          {cancelLabel}
        </button>
        <button type="button" className="button button--danger" onClick={onConfirm}>
          {confirmLabel}
        </button>
      </div>
    </dialog>
  );
}
```

**Por qué:** `<dialog>` con `showModal()` da gratis el foco atrapado, Esc y el fondo inerte en WebView2 y WKWebView. `onClose` cubre el caso en que Chromium cierra el diálogo con Esc sin permitir `preventDefault`. En ese caso `onCancel` puede llamarse dos veces, lo cual es inocuo porque es idempotente.

### Paso 25: `src/windows/widget/WidgetApp.tsx` (nuevo)
**Resuelve:** G5 y G8 (vista para validar capa y modal)
```tsx
import { useEffect, useState } from 'react';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { errorMessage, getLayerMode, setLayerMode } from '../../ipc/commands';
import type { LayerMode } from '../../ipc/types';

const LAYER_OPTIONS: ReadonlyArray<{ mode: LayerMode; label: string }> = [
  { mode: 'bottom', label: 'Fondo (detrás de las ventanas)' },
  { mode: 'top', label: 'Siempre encima' },
];

/**
 * Vista provisoria del Hito 1: sirve para validar la ventana (posición, capa y modal).
 * Las tarjetas de PRs reemplazan este contenido en el Hito 6 y el selector de capa
 * se muda a la ventana de configuración en el Hito 7.
 */
export function WidgetApp() {
  const [layer, setLayer] = useState<LayerMode | null>(null);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [dialogOpen, setDialogOpen] = useState(false);
  const [lastAction, setLastAction] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    getLayerMode()
      .then((mode) => {
        if (!cancelled) {
          setLayer(mode);
        }
      })
      .catch((err: unknown) => {
        if (!cancelled) {
          setError(errorMessage(err, 'No se pudo leer la capa de la ventana.'));
        }
      });
    return () => {
      cancelled = true;
    };
  }, []);

  async function changeLayer(next: LayerMode) {
    if (next === layer || pending) {
      return;
    }
    setPending(true);
    setError(null);
    try {
      await setLayerMode(next);
      setLayer(next);
    } catch (err) {
      setError(errorMessage(err, 'No se pudo cambiar la capa de la ventana.'));
    } finally {
      setPending(false);
    }
  }

  return (
    <main className="widget">
      <header className="widget__header">
        <h1 className="widget__title">PR Widget</h1>
      </header>

      <section className="panel" aria-labelledby="layer-title">
        <h2 id="layer-title" className="panel__title">
          Capa de la ventana
        </h2>
        <fieldset className="segmented" disabled={layer === null || pending}>
          <legend className="visually-hidden">Capa de la ventana</legend>
          {LAYER_OPTIONS.map(({ mode, label }) => (
            <label key={mode} className="segmented__option">
              <input
                type="radio"
                name="layer"
                value={mode}
                checked={layer === mode}
                onChange={() => void changeLayer(mode)}
              />
              {label}
            </label>
          ))}
        </fieldset>
        {error && (
          <p role="alert" className="panel__error">
            {error}
          </p>
        )}
      </section>

      <section className="panel" aria-labelledby="dialog-test-title">
        <h2 id="dialog-test-title" className="panel__title">
          Prueba del modal
        </h2>
        <button type="button" className="button" onClick={() => setDialogOpen(true)}>
          Abrir modal de prueba
        </button>
        {lastAction && (
          <p className="panel__hint" aria-live="polite">
            Última acción: {lastAction}
          </p>
        )}
      </section>

      <ConfirmDialog
        open={dialogOpen}
        title="¿Quitar este PR del escritorio?"
        description="Es solo una prueba: no se quita nada."
        confirmLabel="Quitar"
        onConfirm={() => {
          setDialogOpen(false);
          setLastAction('confirmado');
        }}
        onCancel={() => {
          setDialogOpen(false);
          setLastAction('cancelado');
        }}
      />
    </main>
  );
}
```

**Por qué:**
- La capa inicial se **lee de Rust** (`get_layer_mode`) en vez de suponerla. Así la interfaz no se desincroniza tras un recargado de la vista (HMR) con la capa en "encima".
- El `fieldset` queda deshabilitado mientras no se conoce la capa o hay un cambio en curso, lo que evita cambios concurrentes.

### Paso 26: `src/test/setup.ts` (nuevo)
```ts
import '@testing-library/jest-dom/vitest';
import { cleanup } from '@testing-library/react';
import { afterEach } from 'vitest';

afterEach(() => {
  cleanup();
});

// jsdom no implementa showModal/close de <dialog>: polyfill mínimo para los tests.
if (typeof HTMLDialogElement !== 'undefined') {
  if (typeof HTMLDialogElement.prototype.showModal !== 'function') {
    HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement) {
      this.open = true;
    };
  }
  if (typeof HTMLDialogElement.prototype.close !== 'function') {
    HTMLDialogElement.prototype.close = function close(this: HTMLDialogElement) {
      if (!this.open) {
        return;
      }
      this.open = false;
      this.dispatchEvent(new Event('close'));
    };
  }
}

// mockIPC de Tauri necesita crypto.getRandomValues.
if (typeof window.crypto?.getRandomValues !== 'function') {
  Object.defineProperty(window, 'crypto', { value: globalThis.crypto, configurable: true });
}
```

### Paso 27: `src/ipc/commands.test.ts` (nuevo)
```ts
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, describe, expect, it } from 'vitest';
import { errorMessage, getLayerMode, setLayerMode } from './commands';

afterEach(() => {
  clearMocks();
});

describe('getLayerMode', () => {
  it('devuelve la capa que informa Rust', async () => {
    mockIPC((cmd) => (cmd === 'get_layer_mode' ? 'top' : null));

    await expect(getLayerMode()).resolves.toBe('top');
  });
});

describe('setLayerMode', () => {
  it('invoca set_layer_mode con el modo indicado', async () => {
    const calls: Array<{ cmd: string; args: unknown }> = [];
    mockIPC((cmd, args) => {
      calls.push({ cmd, args });
      return null;
    });

    await setLayerMode('top');

    expect(calls).toEqual([{ cmd: 'set_layer_mode', args: { mode: 'top' } }]);
  });

  it('propaga el error que devuelve Rust', async () => {
    mockIPC(() => {
      throw { code: 'window', message: 'fallo de ventana' };
    });

    await expect(setLayerMode('bottom')).rejects.toEqual({
      code: 'window',
      message: 'fallo de ventana',
    });
  });
});

describe('errorMessage', () => {
  it('usa el message de un AppError', () => {
    expect(errorMessage({ code: 'window', message: 'detalle' }, 'genérico')).toBe('detalle');
  });

  it('usa el texto genérico para cualquier otra cosa', () => {
    expect(errorMessage(new Error('interno'), 'genérico')).toBe('genérico');
    expect(errorMessage('texto', 'genérico')).toBe('genérico');
    expect(errorMessage(null, 'genérico')).toBe('genérico');
  });
});
```

**Por qué el caso `new Error('interno')`:** un `Error` tiene `message` pero no `code`. Así se evita mostrar al usuario mensajes internos de JS.

### Paso 28: `src/components/ConfirmDialog.test.tsx` (nuevo)
```tsx
import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { ConfirmDialog } from './ConfirmDialog';

function renderDialog(open: boolean) {
  const onConfirm = vi.fn();
  const onCancel = vi.fn();
  const view = render(
    <ConfirmDialog
      open={open}
      title="¿Quitar este PR?"
      description="Dejará de verse en el escritorio."
      confirmLabel="Quitar"
      onConfirm={onConfirm}
      onCancel={onCancel}
    />,
  );
  const dialog = view.container.querySelector('dialog');
  if (!dialog) {
    throw new Error('No se renderizó el <dialog>');
  }
  return { ...view, dialog, onConfirm, onCancel };
}

describe('ConfirmDialog', () => {
  it('cerrado no está abierto', () => {
    const { dialog } = renderDialog(false);

    expect(dialog.open).toBe(false);
  });

  it('abierto muestra título y descripción y enfoca Cancelar', () => {
    renderDialog(true);

    const dialog = screen.getByRole('dialog', { name: '¿Quitar este PR?' });
    expect(dialog).toHaveAccessibleDescription('Dejará de verse en el escritorio.');
    expect(screen.getByRole('button', { name: 'Cancelar' })).toHaveFocus();
  });

  it('Quitar llama a onConfirm', async () => {
    const user = userEvent.setup();
    const { onConfirm, onCancel } = renderDialog(true);

    await user.click(screen.getByRole('button', { name: 'Quitar' }));

    expect(onConfirm).toHaveBeenCalledTimes(1);
    expect(onCancel).not.toHaveBeenCalled();
  });

  it('Cancelar llama a onCancel', async () => {
    const user = userEvent.setup();
    const { onConfirm, onCancel } = renderDialog(true);

    await user.click(screen.getByRole('button', { name: 'Cancelar' }));

    expect(onCancel).toHaveBeenCalledTimes(1);
    expect(onConfirm).not.toHaveBeenCalled();
  });

  it('Esc (evento cancel) llama a onCancel y deja que el padre cierre', () => {
    const { dialog, onCancel } = renderDialog(true);

    const notPrevented = fireEvent(dialog, new Event('cancel', { cancelable: true }));

    expect(notPrevented).toBe(false);
    expect(onCancel).toHaveBeenCalledTimes(1);
    expect(dialog.open).toBe(true);
  });

  it('al pasar open a false se cierra sin llamar a onCancel', () => {
    const { dialog, rerender, onConfirm, onCancel } = renderDialog(true);

    rerender(
      <ConfirmDialog
        open={false}
        title="¿Quitar este PR?"
        description="Dejará de verse en el escritorio."
        confirmLabel="Quitar"
        onConfirm={onConfirm}
        onCancel={onCancel}
      />,
    );

    expect(dialog.open).toBe(false);
    expect(onCancel).not.toHaveBeenCalled();
  });
});
```

### Paso 29: `src/windows/widget/WidgetApp.test.tsx` (nuevo)
```tsx
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { WidgetApp } from './WidgetApp';

afterEach(() => {
  clearMocks();
});

describe('WidgetApp (Hito 1)', () => {
  it('muestra la capa actual que informa Rust', async () => {
    mockIPC((cmd) => (cmd === 'get_layer_mode' ? 'top' : null));

    render(<WidgetApp />);

    await waitFor(() => {
      expect(screen.getByRole('radio', { name: 'Siempre encima' })).toBeChecked();
    });
  });

  it('cambia la capa invocando set_layer_mode', async () => {
    const user = userEvent.setup();
    const setCalls: unknown[] = [];
    mockIPC((cmd, args) => {
      if (cmd === 'get_layer_mode') {
        return 'bottom';
      }
      if (cmd === 'set_layer_mode') {
        setCalls.push(args);
      }
      return null;
    });
    render(<WidgetApp />);
    await waitFor(() => {
      expect(screen.getByRole('radio', { name: 'Fondo (detrás de las ventanas)' })).toBeChecked();
    });

    await user.click(screen.getByRole('radio', { name: 'Siempre encima' }));

    await waitFor(() => {
      expect(screen.getByRole('radio', { name: 'Siempre encima' })).toBeChecked();
    });
    expect(setCalls).toEqual([{ mode: 'top' }]);
  });

  it('si Rust falla, muestra el error y mantiene la capa', async () => {
    const user = userEvent.setup();
    mockIPC((cmd) => {
      if (cmd === 'get_layer_mode') {
        return 'bottom';
      }
      throw { code: 'window', message: 'No se pudo aplicar la capa.' };
    });
    render(<WidgetApp />);
    await waitFor(() => {
      expect(screen.getByRole('radio', { name: 'Fondo (detrás de las ventanas)' })).toBeChecked();
    });

    await user.click(screen.getByRole('radio', { name: 'Siempre encima' }));

    expect(await screen.findByRole('alert')).toHaveTextContent('No se pudo aplicar la capa.');
    expect(screen.getByRole('radio', { name: 'Fondo (detrás de las ventanas)' })).toBeChecked();
  });

  it('abre el modal de prueba y registra la cancelación', async () => {
    const user = userEvent.setup();
    mockIPC((cmd) => (cmd === 'get_layer_mode' ? 'bottom' : null));
    render(<WidgetApp />);

    await user.click(screen.getByRole('button', { name: 'Abrir modal de prueba' }));
    expect(screen.getByRole('dialog', { name: '¿Quitar este PR del escritorio?' })).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'Cancelar' }));

    expect(await screen.findByText('Última acción: cancelado')).toBeInTheDocument();
  });
});
```

### Paso 30: `src-tauri/Cargo.toml`
**ANTES (del scaffold):**
```toml
[package]
name = "pr-widget"
version = "0.1.0"
description = "A Tauri App"
authors = ["you"]
edition = "2024"

# See more keys and their definitions at https://doc.rust-lang.org/cargo/reference/manifest.html

[lib]
# The `_lib` suffix may seem redundant but it is necessary
# to make the lib name unique and wouldn't conflict with the bin name.
# This seems to be only an issue on Windows, see https://github.com/rust-lang/cargo/issues/8519
name = "pr_widget_lib"
crate-type = ["staticlib", "cdylib", "rlib"]

[build-dependencies]
tauri-build = { version = "2", features = [] }

[dependencies]
tauri = { version = "2", features = [] }
tauri-plugin-opener = "2"
serde = { version = "1", features = ["derive"] }
serde_json = "1"


# Read the optimization guideline for more details: https://tauri.app/concept/size/#cargo-configuration
[profile.release]
codegen-units = 1
lto = true
opt-level = 3
panic = "abort"
strip = true
```

**DESPUÉS:**
```toml
[package]
name = "pr-widget"
version = "0.1.0"
description = "Widget de escritorio para seguir tus pull requests de Bitbucket Cloud"
authors = ["ferrna"]
license = "MIT"
repository = "https://github.com/ferrna/PR-Widget"
edition = "2024"
rust-version = "1.94"
publish = false

[lib]
# El sufijo `_lib` evita un conflicto de nombres con el binario en Windows
# (https://github.com/rust-lang/cargo/issues/8519).
name = "pr_widget_lib"
crate-type = ["staticlib", "cdylib", "rlib"]

[build-dependencies]
tauri-build = { version = "2.8", features = [] }

[dependencies]
tauri = { version = "2.13", features = [] }
serde = { version = "1", features = ["derive"] }
thiserror = "2"

[dev-dependencies]
serde_json = "1"

[lints.clippy]
all = { level = "warn", priority = -1 }

# Guía de tamaño: https://v2.tauri.app/concept/size/
[profile.release]
codegen-units = 1
lto = true
opt-level = 3
panic = "abort"
strip = true
```

**Por qué:**
- Sin `tauri-plugin-opener` (ver Paso 13). `serde_json` pasa a dev-dependency, porque solo lo usan los tests.
- En CI, `clippy -D warnings` convierte los warnings en errores.

### Paso 31: `src-tauri/build.rs`
**Resuelve:** G15 (permisos por comando)

**ANTES (del scaffold):**
```rust
fn main() {
    tauri_build::build()
}
```

**DESPUÉS:**
```rust
fn main() {
    // Cada comando de la app necesita un permiso explícito (`allow-<comando>`) en una
    // capability: así cada ventana solo puede invocar lo que se le concede.
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(
            tauri_build::AppManifest::new().commands(&["get_layer_mode", "set_layer_mode"]),
        ),
    )
    .expect("falló tauri_build");
}
```

**Verificado en el código fuente:** `tauri_build::AppManifest` (`tauri-build-2.8.0/src/lib.rs:122`), `Attributes::app_manifest(AppManifest)` (`lib.rs:565`), y los permisos generados como `allow-<comando-con-guiones>` (`tauri-utils-2.11.0/src/acl/build.rs:308`).

### Paso 32: `src-tauri/tauri.conf.json`
**ANTES (del scaffold):**
```json
{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "pr-widget",
  "version": "0.1.0",
  "identifier": "io.github.ferrna.prwidget",
  "build": {
    "beforeDevCommand": "pnpm dev",
    "devUrl": "http://localhost:1420",
    "beforeBuildCommand": "pnpm build",
    "frontendDist": "../dist"
  },
  "app": {
    "windows": [
      {
        "title": "pr-widget",
        "width": 800,
        "height": 600
      }
    ],
    "security": {
      "csp": null
    }
  },
  "bundle": {
    "active": true,
    "targets": "all",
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
{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "PR Widget",
  "version": "0.1.0",
  "identifier": "io.github.ferrna.prwidget",
  "build": {
    "beforeDevCommand": "pnpm dev",
    "devUrl": "http://localhost:1420",
    "beforeBuildCommand": "pnpm build",
    "frontendDist": "../dist"
  },
  "app": {
    "withGlobalTauri": false,
    "windows": [
      {
        "label": "widget",
        "title": "PR Widget",
        "width": 360,
        "height": 480,
        "resizable": false,
        "maximizable": false,
        "minimizable": false,
        "decorations": false,
        "transparent": true,
        "shadow": false,
        "focus": false,
        "alwaysOnBottom": true,
        "visible": false,
        "skipTaskbar": false,
        "visibleOnAllWorkspaces": true
      }
    ],
    "security": {
      "capabilities": ["widget"],
      "csp": {
        "default-src": "'self'",
        "script-src": "'self'",
        "style-src": "'self'",
        "img-src": "'self' data:",
        "font-src": "'self'",
        "connect-src": "ipc: http://ipc.localhost",
        "object-src": "'none'",
        "base-uri": "'none'",
        "form-action": "'none'"
      },
      "devCsp": {
        "default-src": "'self'",
        "script-src": "'self' 'unsafe-inline'",
        "style-src": "'self' 'unsafe-inline'",
        "img-src": "'self' data:",
        "font-src": "'self'",
        "connect-src": "ipc: http://ipc.localhost ws://localhost:1420",
        "object-src": "'none'",
        "base-uri": "'none'",
        "form-action": "'none'"
      }
    }
  },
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

**Por qué:**
- `visible: false` + `focus: false` + `alwaysOnBottom: true`: la ventana se muestra recién después de posicionarse y no arranca con foco, que es el workaround de tauri#9597.
- `visibleOnAllWorkspaces` solo tiene efecto en macOS (Spaces). En Windows se ignora.
- `skipTaskbar: false` **a propósito en el Hito 1**: sin bandeja del sistema (Hito 5), la barra de tareas es la única forma de encontrar y cerrar la app. En el Hito 5 pasa a `true`.
- `devCsp` permite `'unsafe-inline'` para scripts y estilos porque Vite inyecta el preámbulo de React Refresh y estilos en desarrollo. **La CSP de producción no lo permite.**
- `capabilities: ["widget"]`: solo se activa esa capability.

### Paso 33: `src-tauri/capabilities/widget.json` (nuevo)
**Resuelve:** G15
```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "widget",
  "description": "Permisos de la ventana del widget: solo los comandos que usa.",
  "windows": ["widget"],
  "permissions": ["allow-get-layer-mode", "allow-set-layer-mode"]
}
```

**Por qué:** sin `core:default`, la vista no usa APIs de Tauri más allá de los comandos propios. Cada permiso nuevo se agrega a medida que un hito lo necesite.

### Paso 34: `src-tauri/src/error.rs` (nuevo)
```rust
//! Errores que los comandos devuelven al frontend.

use serde::ser::{Serialize, SerializeStruct, Serializer};

/// Error de la app.
///
/// Se serializa como `{ "code": "...", "message": "..." }`. El `code` es estable para
/// que la interfaz decida qué mostrar; el `message` es para el usuario y **nunca debe
/// incluir secretos** (tokens, cabeceras HTTP).
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// Falla de la API de ventanas de Tauri (posición, capa, visibilidad).
    #[error("error de ventana: {0}")]
    Window(#[from] tauri::Error),
    /// No existe la ventana esperada (configuración inconsistente).
    #[error("no se encontró la ventana '{0}'")]
    WindowNotFound(&'static str),
}

impl AppError {
    /// Código estable del error, para el frontend.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Window(_) => "window",
            Self::WindowNotFound(_) => "window_not_found",
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("AppError", 2)?;
        state.serialize_field("code", self.code())?;
        state.serialize_field("message", &self.to_string())?;
        state.end()
    }
}

/// Resultado de las operaciones de la app.
pub type AppResult<T> = Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn se_serializa_con_code_y_message() {
        let json = serde_json::to_value(AppError::WindowNotFound("widget")).unwrap();

        assert_eq!(
            json,
            serde_json::json!({
                "code": "window_not_found",
                "message": "no se encontró la ventana 'widget'"
            })
        );
    }
}
```

### Paso 35: `src-tauri/src/window.rs` (nuevo)
**Resuelve:** G5 (capa), G20 (reposicionamiento por cambio de escala)
```rust
//! Ventana del widget: posición fija en la esquina superior derecha del monitor
//! principal y capa (detrás de todas las ventanas o siempre encima).

use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use tauri::{Manager, PhysicalPosition, PhysicalSize, Runtime, Webview, Window};

use crate::error::{AppError, AppResult};

/// Label de la ventana del widget (debe coincidir con `tauri.conf.json`).
pub const WIDGET_LABEL: &str = "widget";

/// Margen entre la ventana y los bordes del área de trabajo, en píxeles lógicos.
const MARGIN_LOGICAL: f64 = 12.0;

/// Capa de la ventana. Debe coincidir con `LayerMode` en `src/ipc/types.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LayerMode {
    /// Detrás de todas las ventanas (capa de escritorio).
    #[default]
    Bottom,
    /// Siempre encima de las demás ventanas.
    Top,
}

/// Capa actual, compartida entre comandos y eventos de ventana.
///
/// En el Hito 1 vive solo en memoria (arranca en `Bottom`); se persiste en la
/// configuración a partir del Hito 2.
#[derive(Debug, Default)]
pub struct LayerState(Mutex<LayerMode>);

impl LayerState {
    /// Capa actual.
    pub fn get(&self) -> LayerMode {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Guarda la capa actual.
    pub fn set(&self, mode: LayerMode) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = mode;
    }
}

/// Posición (esquina superior izquierda de la ventana) para que quede pegada arriba a
/// la derecha del área de trabajo, con `margin` de separación. Todo en píxeles físicos.
///
/// Si la ventana no entra a lo ancho, se alinea con el borde izquierdo del área.
pub fn top_right_position(
    work_area_position: PhysicalPosition<i32>,
    work_area_size: PhysicalSize<u32>,
    window_size: PhysicalSize<u32>,
    margin: u32,
) -> PhysicalPosition<i32> {
    let free_width =
        i64::from(work_area_size.width) - i64::from(window_size.width) - i64::from(margin);
    let x = i64::from(work_area_position.x) + free_width.max(0);
    let y = i64::from(work_area_position.y) + i64::from(margin);
    PhysicalPosition::new(saturate_i32(x), saturate_i32(y))
}

fn saturate_i32(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(if value < 0 { i32::MIN } else { i32::MAX })
}

/// Mueve la ventana a la esquina superior derecha del monitor principal (o del monitor
/// actual si el sistema no informa uno principal). Sin información de monitores, no la mueve.
pub fn position_top_right<R: Runtime>(window: &Window<R>) -> AppResult<()> {
    let monitor = match window.primary_monitor()? {
        Some(monitor) => monitor,
        None => match window.current_monitor()? {
            Some(monitor) => monitor,
            None => return Ok(()),
        },
    };
    let work_area = monitor.work_area();
    let margin = (MARGIN_LOGICAL * monitor.scale_factor()).round() as u32;
    let position = top_right_position(
        work_area.position,
        work_area.size,
        window.outer_size()?,
        margin,
    );
    window.set_position(position)?;
    Ok(())
}

/// Aplica la capa a la ventana. Primero se desactiva la capa contraria para que nunca
/// queden las dos activas a la vez.
pub fn apply_layer<R: Runtime>(window: &Window<R>, mode: LayerMode) -> AppResult<()> {
    match mode {
        LayerMode::Bottom => {
            window.set_always_on_top(false)?;
            window.set_always_on_bottom(true)?;
        }
        LayerMode::Top => {
            window.set_always_on_bottom(false)?;
            window.set_always_on_top(true)?;
        }
    }
    Ok(())
}

/// Ventana (nativa) del widget.
pub fn widget_window<R: Runtime, M: Manager<R>>(manager: &M) -> AppResult<Window<R>> {
    let webview_window = manager
        .get_webview_window(WIDGET_LABEL)
        .ok_or(AppError::WindowNotFound(WIDGET_LABEL))?;
    let webview: &Webview<R> = webview_window.as_ref();
    Ok(webview.window())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos(x: i32, y: i32) -> PhysicalPosition<i32> {
        PhysicalPosition::new(x, y)
    }

    fn size(width: u32, height: u32) -> PhysicalSize<u32> {
        PhysicalSize::new(width, height)
    }

    #[test]
    fn esquina_superior_derecha_del_monitor_principal() {
        // Área de trabajo 1920x1040 (barra de tareas abajo), ventana de 360 px, margen 12.
        let position = top_right_position(pos(0, 0), size(1920, 1040), size(360, 480), 12);

        assert_eq!(position, pos(1548, 12));
    }

    #[test]
    fn respeta_el_origen_del_area_de_trabajo() {
        // Monitor principal a la derecha de otro, con barra de tareas arriba (40 px), escala 150 %.
        let position = top_right_position(pos(1920, 40), size(2560, 1400), size(540, 720), 18);

        assert_eq!(position, pos(3922, 58));
    }

    #[test]
    fn soporta_coordenadas_negativas() {
        // Monitor principal a la izquierda del origen.
        let position = top_right_position(pos(-1280, 0), size(1280, 984), size(360, 480), 12);

        assert_eq!(position, pos(-372, 12));
    }

    #[test]
    fn ventana_mas_ancha_que_el_area_se_alinea_a_la_izquierda() {
        let position = top_right_position(pos(100, 0), size(300, 800), size(360, 480), 12);

        assert_eq!(position, pos(100, 12));
    }

    #[test]
    fn satura_en_lugar_de_desbordar() {
        let position = top_right_position(pos(i32::MAX, i32::MAX), size(u32::MAX, 10), size(0, 0), 10);

        assert_eq!(position, pos(i32::MAX, i32::MAX));
    }

    #[test]
    fn layer_mode_se_serializa_en_minusculas() {
        assert_eq!(serde_json::to_string(&LayerMode::Bottom).unwrap(), "\"bottom\"");
        assert_eq!(serde_json::to_string(&LayerMode::Top).unwrap(), "\"top\"");
        assert_eq!(serde_json::from_str::<LayerMode>("\"top\"").unwrap(), LayerMode::Top);
        assert!(serde_json::from_str::<LayerMode>("\"encima\"").is_err());
    }

    #[test]
    fn layer_state_arranca_en_bottom_y_guarda_cambios() {
        let state = LayerState::default();
        assert_eq!(state.get(), LayerMode::Bottom);

        state.set(LayerMode::Top);

        assert_eq!(state.get(), LayerMode::Top);
    }
}
```

**Verificado en el código fuente de tauri 2.13.0:**
- `Window::primary_monitor`, `current_monitor`, `outer_size`, `set_position`, `set_always_on_bottom`, `set_always_on_top`, `show` (`src/window/mod.rs`).
- `Monitor::work_area() -> &PhysicalRect<i32, u32>` con campos `position` y `size` (`tauri-runtime-2.13.0/src/dpi.rs:28`).
- `impl AsRef<Webview<R>> for WebviewWindow<R>` y `Webview::window()` (`src/webview/*.rs`).
- `Window` implementa `Manager` (`src/window/mod.rs:1073`).

**Nota de `cargo fmt`:** el test `satura_en_lugar_de_desbordar` puede quedar en varias líneas al formatear; se acepta lo que produzca `cargo fmt`.

### Paso 36: `src-tauri/src/commands.rs` (nuevo)
```rust
//! Comandos IPC. Cada uno necesita su permiso `allow-<comando>` en la capability de
//! la ventana que lo usa (ver `build.rs` y `capabilities/`).

use tauri::{AppHandle, State};

use crate::error::AppResult;
use crate::window::{self, LayerMode, LayerState};

/// Devuelve la capa actual de la ventana del widget.
#[tauri::command]
pub fn get_layer_mode(state: State<'_, LayerState>) -> LayerMode {
    state.get()
}

/// Cambia la capa de la ventana del widget. El estado solo se actualiza si la
/// ventana aceptó el cambio.
#[tauri::command]
pub fn set_layer_mode(
    app: AppHandle,
    state: State<'_, LayerState>,
    mode: LayerMode,
) -> AppResult<()> {
    let widget = window::widget_window(&app)?;
    window::apply_layer(&widget, mode)?;
    state.set(mode);
    Ok(())
}
```

**Por qué comandos síncronos:** corren en el hilo principal, que es el mismo de los eventos de ventana. Así no hay carrera entre `set_layer_mode` y la reaplicación de la capa en `Focused(false)`.

### Paso 37: `src-tauri/src/lib.rs`
**ANTES (del scaffold):**
```rust
// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![greet])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

**DESPUÉS:**
```rust
//! PR Widget: widget de escritorio para seguir pull requests de Bitbucket Cloud.

mod commands;
mod error;
mod window;

use tauri::{Manager, WindowEvent};

use crate::window::{LayerState, WIDGET_LABEL};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(LayerState::default())
        .setup(|app| {
            let widget = window::widget_window(app.handle())?;
            window::position_top_right(&widget)?;
            widget.show()?;
            // Se aplica después de mostrarla: en Windows, una ventana recién mostrada
            // puede quedar arriba aunque tenga `alwaysOnBottom` (tauri#9597).
            window::apply_layer(&widget, app.state::<LayerState>().get())?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != WIDGET_LABEL {
                return;
            }
            let result = match event {
                // Al perder el foco se reafirma la capa (tauri#9597).
                WindowEvent::Focused(false) => {
                    window::apply_layer(window, window.state::<LayerState>().get())
                }
                // Cambio de resolución, de escala o de monitor: se recalcula la esquina.
                WindowEvent::ScaleFactorChanged { .. } => window::position_top_right(window),
                _ => Ok(()),
            };
            if let Err(err) = result {
                eprintln!("[pr-widget] ventana: {err}");
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_layer_mode,
            commands::set_layer_mode
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar PR Widget");
}
```

**Por qué `eprintln!`:** el logging a archivo (`tauri-plugin-log`, con redacción de secretos) entra en el Hito 2. Por ahora un error de ventana se informa por stderr y no tumba la app.

### Paso 38: `.github/workflows/ci.yml` (nuevo)
**Resuelve:** G7 (macOS compilado y testeado en CI)
```yaml
name: CI

on:
  push:
    branches: [main]
  pull_request:

permissions:
  contents: read

concurrency:
  group: ci-${{ github.ref }}
  cancel-in-progress: true

jobs:
  frontend:
    name: Frontend (tipos, lint, formato, tests)
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: pnpm/action-setup@v6
      - uses: actions/setup-node@v7
        with:
          node-version-file: .node-version
          cache: pnpm
      - run: pnpm install --frozen-lockfile
      - run: pnpm check

  rust:
    name: Rust (${{ matrix.platform }})
    strategy:
      fail-fast: false
      matrix:
        platform: [windows-latest, macos-latest]
    runs-on: ${{ matrix.platform }}
    steps:
      - uses: actions/checkout@v7
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: rustfmt, clippy
      - uses: Swatinem/rust-cache@v2
        with:
          workspaces: src-tauri
      - uses: pnpm/action-setup@v6
      - uses: actions/setup-node@v7
        with:
          node-version-file: .node-version
          cache: pnpm
      - run: pnpm install --frozen-lockfile
      # tauri::generate_context! embebe ../dist al compilar: hay que construir el frontend antes.
      - run: pnpm build
      - name: cargo fmt
        run: cargo fmt --check
        working-directory: src-tauri
      - name: cargo clippy
        run: cargo clippy --all-targets -- -D warnings
        working-directory: src-tauri
      - name: cargo test
        run: cargo test
        working-directory: src-tauri
```

### Paso 39: `.github/dependabot.yml` (nuevo)
```yaml
version: 2
updates:
  - package-ecosystem: npm
    directory: /
    schedule:
      interval: weekly
    groups:
      npm-minor-patch:
        update-types: [minor, patch]
  - package-ecosystem: cargo
    directory: /src-tauri
    schedule:
      interval: weekly
    groups:
      cargo-minor-patch:
        update-types: [minor, patch]
  - package-ecosystem: github-actions
    directory: /
    schedule:
      interval: weekly
```

### Paso 40: `scripts/spike/bb-get.ps1` (nuevo, solo ASCII)
```powershell
<#
.SYNOPSIS
  GET de solo lectura a la API de Bitbucket Cloud, para validar endpoints y filtros.

.DESCRIPTION
  Lee el token de la variable de entorno de usuario BITBUCKET_API_TOKEN (nunca lo imprime)
  y solo permite URLs de https://api.bitbucket.org/. Muestra el status, algunas cabeceras
  utiles (ETag, scopes, rate limit) y el cuerpo (recortado salvo -Raw).

.EXAMPLE
  .\scripts\spike\bb-get.ps1 -Path 'user?fields=uuid,display_name'

.EXAMPLE
  .\scripts\spike\bb-get.ps1 -Path 'repositories/WORKSPACE/REPO/pullrequests?q=state%3D%22OPEN%22' -IfNoneMatch '"etag"'
#>
param(
  [Parameter(Mandatory)][string]$Path,
  [string]$IfNoneMatch,
  [switch]$Raw
)

$ErrorActionPreference = 'Stop'

$token = [Environment]::GetEnvironmentVariable('BITBUCKET_API_TOKEN', 'User')
if (-not $token) {
  Write-Error 'Falta la variable de entorno de usuario BITBUCKET_API_TOKEN.'
}

$url = if ($Path -like 'https://*') { $Path } else { 'https://api.bitbucket.org/2.0/' + $Path.TrimStart('/') }
if (-not $url.StartsWith('https://api.bitbucket.org/')) {
  Write-Error 'Solo se permiten URLs de https://api.bitbucket.org/ (el token no se envia a otros hosts).'
}

Add-Type -AssemblyName System.Net.Http
$client = New-Object System.Net.Http.HttpClient
try {
  $request = New-Object System.Net.Http.HttpRequestMessage([System.Net.Http.HttpMethod]::Get, $url)
  $request.Headers.Authorization = New-Object System.Net.Http.Headers.AuthenticationHeaderValue('Bearer', $token)
  if ($IfNoneMatch) {
    [void]$request.Headers.TryAddWithoutValidation('If-None-Match', $IfNoneMatch)
  }

  $response = $client.SendAsync($request).GetAwaiter().GetResult()
  $body = $response.Content.ReadAsStringAsync().GetAwaiter().GetResult()

  Write-Output ('STATUS {0}' -f [int]$response.StatusCode)
  foreach ($header in $response.Headers) {
    if ($header.Key -match '^(ETag|X-RateLimit|Retry-After|X-OAuth-Scopes|X-Accepted-OAuth-Scopes)') {
      Write-Output ('{0}: {1}' -f $header.Key, ($header.Value -join ','))
    }
  }
  if ($Raw -or $body.Length -le 2000) {
    Write-Output $body
  } else {
    Write-Output ($body.Substring(0, 2000) + ' ...[recortado]')
  }
} finally {
  $client.Dispose()
}
```

### Paso 41: `scripts/spike/README.md` (nuevo)
````markdown
# Validaciones de la API de Bitbucket Cloud

`bb-get.ps1` hace GET de solo lectura a `https://api.bitbucket.org/2.0/` con el token de la variable de entorno de usuario `BITBUCKET_API_TOKEN`. El script nunca imprime el token y se niega a enviarlo a otro host.

## Crear el token

Cuenta de Atlassian → **Security** → **Create and manage API tokens** → **Create API token with scopes** → app **Bitbucket**, con estos scopes:

- `read:user:bitbucket`
- `read:workspace:bitbucket`
- `read:repository:bitbucket`
- `read:pullrequest:bitbucket`

Guardarlo sin que quede en el historial de PowerShell:

```powershell
[Environment]::SetEnvironmentVariable("BITBUCKET_API_TOKEN", (Read-Host "Token de Bitbucket").Trim(), "User")
```

## Ejemplos

```powershell
.\scripts\spike\bb-get.ps1 -Path 'user?fields=uuid,display_name'
.\scripts\spike\bb-get.ps1 -Path 'user/workspaces?fields=values.workspace.slug'
.\scripts\spike\bb-get.ps1 -Path 'repositories/WORKSPACE/REPO/pullrequests?q=state%3D%22OPEN%22%20AND%20reviewers.uuid%3D%22%7BUUID%7D%22&fields=values.id,%2Bvalues.participants.state'
```

Los resultados de las validaciones están en `docs/arquitectura.md`, sección "Validaciones contra la API real".
````

### Paso 42: `docs/arquitectura.md` (nuevo)
Contenido: encabezado más **copia textual** de estas secciones de `plans/estructura-arquitectura-revision.md`, en este orden:

1. `### Bitbucket Cloud API (verificado)` (de "Estado actual detallado") con su contenido completo.
2. `### Validaciones contra la API real (2026-12-09, token con los 4 scopes)` completo.
3. `## Arquitectura propuesta` completo, hasta antes de `## Gaps identificados`.
4. `## Decisiones de diseño` completo.
5. `## Plan por hitos` completo.

Encabezado:
```markdown
# Arquitectura de PR Widget

> Documento vivo. Origen: revisión de arquitectura del 2026-12-08/09 (`plans/estructura-arquitectura-revision.md`).
> Si este documento y el código difieren, manda el código; actualizar este documento en el mismo PR.
```

Ajuste único al copiar: los títulos `###` y `##` se reordenan para que el documento tenga un solo nivel `#`. Se respetan los niveles relativos y no se cambia ningún texto.

### Paso 43: `docs/pruebas-manuales.md` (nuevo)
**Resuelve:** G5, G6, G8 y G13 (procedimiento de validación)
```markdown
# Pruebas manuales de la ventana

Estas pruebas cubren lo que no se puede automatizar: cómo se comporta la ventana del widget con el sistema operativo. Anotar el resultado de cada punto (✅ / ❌ + observación) en el PR o issue correspondiente.

## Preparación

- Windows: `pnpm tauri dev`, o el instalador generado con `pnpm tauri build` en `src-tauri/target/release/bundle/`.
- macOS: lo mismo, desde una Mac con Xcode Command Line Tools y Rust instalados (ver README).

## Windows

| # | Prueba | Esperado |
|---|---|---|
| W1 | Iniciar la app | El widget aparece arriba a la derecha del monitor principal, con margen, sin tapar la barra de tareas. No roba el foco a la ventana activa. |
| W2 | Modo **Fondo**: abrir otra ventana (p. ej. el Explorador) y moverla encima del widget | La otra ventana tapa al widget. |
| W3 | Modo **Fondo**: hacer clic en una parte visible del widget y después en otra ventana | El widget no queda por encima de las demás ventanas tras perder el foco. |
| W4 | Modo **Fondo**: Win+D ("Mostrar escritorio") | Anotar si el widget queda visible o se oculta (comportamiento a documentar, no bloqueante). |
| W5 | Cambiar a **Siempre encima** | El widget queda sobre todas las ventanas, aun al hacer clic en otra. |
| W6 | Volver a **Fondo** | Vuelve a quedar detrás (repetir W2). |
| W7 | Modal de prueba (en ambos modos) | Recibe foco ("Cancelar" enfocado); Tab alterna entre botones; Esc cancela; "Quitar" muestra "Última acción: confirmado". |
| W8 | Escala 125 % y 150 % (Configuración → Pantalla), con la app abierta | El widget sigue pegado a la esquina superior derecha. |
| W9 | Dos monitores: cambiar cuál es el principal con la app abierta | Anotar si se reubica. El reposicionamiento periódico llega en el Hito 5; hoy solo reacciona a cambios de escala. |
| W10 | Barra de tareas arriba o a la derecha | El widget respeta el área de trabajo. |
| W11 | Smart App Control (Seguridad de Windows → Control de aplicaciones y navegador) | Anotar si está activado y si el instalador compilado localmente se ejecuta. |

## macOS (requiere un compañero con Mac)

| # | Prueba | Esperado |
|---|---|---|
| M1 | Iniciar la app | El widget aparece arriba a la derecha del monitor principal, debajo de la barra de menús. Fondo transparente fuera de los paneles. |
| M2 | Modo **Fondo**: mover otra ventana encima | La otra ventana tapa al widget. |
| M3 | Modo **Fondo**: hacer clic en el widget y después en otra ventana | El widget no queda por encima. |
| M4 | Cambiar de escritorio (Spaces) | El widget aparece en todos los escritorios. |
| M5 | Mission Control y "Mostrar escritorio" (gesto o F11) | Anotar el comportamiento. |
| M6 | Cambiar a **Siempre encima** y volver a **Fondo** | Igual que W5 y W6. |
| M7 | Modal de prueba | Igual que W7. |
| M8 | Pantalla externa con distinta escala | El widget queda en la esquina del monitor principal. |
| M9 | Ícono en el Dock | En el Hito 1 **sí** aparece (se oculta en el Hito 5, junto con el ícono en la barra de menús). |
```

### Paso 44: `README.md`
**ANTES (del scaffold):** README genérico de la plantilla de Tauri + React + TypeScript (recomendaciones de IDE).

**DESPUÉS:**
````markdown
# PR Widget

Widget de escritorio para **Windows** y **macOS** que mantiene a la vista, en la esquina superior derecha de la pantalla, los pull requests de **Bitbucket Cloud** que creaste o en los que sos revisor, hasta que se mergean.

> **Estado:** en desarrollo, Hito 1 de 9 (estructura del proyecto). Todavía no muestra PRs. macOS está en **beta** hasta validarlo en hardware real (ver `docs/pruebas-manuales.md`).

## Qué hará

- Una tarjeta por PR con su estado: aprobaciones, cambios pedidos, build, borrador o rechazado.
- Cada tarjeta se puede colapsar o quitar (con confirmación) de forma individual.
- Los PRs mergeados desaparecen solos. Uno quitado reaparece si te piden cambios.
- Ventana detrás de las demás (capa de escritorio) o siempre encima, a elección.
- Repos a seguir configurables. Polling liviano dentro del límite de la API.

## Seguridad en pocas palabras

- El token de Bitbucket se guarda en el llavero del sistema (Credential Manager / Keychain) y nunca llega a la interfaz.
- Token con permisos de **solo lectura**.
- Sin servidor propio: la app habla directo con `api.bitbucket.org`.

Detalles en [SECURITY.md](SECURITY.md) y [docs/arquitectura.md](docs/arquitectura.md).

## Requisitos para compilar

| | Windows | macOS |
|---|---|---|
| Rust (stable, ≥ 1.94) | [rustup](https://rustup.rs), toolchain `stable-msvc` | [rustup](https://rustup.rs) |
| Compilador nativo | Visual Studio Build Tools con "Desarrollo de escritorio con C++" | `xcode-select --install` |
| WebView | WebView2 (incluido en Windows 10/11) | Incluido |
| Node | 26 LTS (ver `.node-version`; con `fnm` o `nvm`) | Igual |
| pnpm | 10 (`corepack enable` o `npm i -g pnpm`) | Igual |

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
````

### Paso 45: `SECURITY.md` (nuevo)
```markdown
# Seguridad

## Reportar una vulnerabilidad

Usar **Security → Report a vulnerability** en este repositorio de GitHub (reporte privado). No abrir issues públicos para problemas de seguridad y **no pegar nunca tokens** en issues, PRs ni capturas.

## Modelo de seguridad

| Riesgo | Mitigación |
|---|---|
| Robo del token desde el disco | Se guarda solo en el llavero del sistema (Windows Credential Manager / macOS Keychain). |
| Robo del token desde la interfaz (XSS) | El token nunca sale de Rust. El contenido de Bitbucket se muestra siempre como texto (ESLint prohíbe `dangerouslySetInnerHTML`). CSP estricta sin contenido remoto. |
| Envío del token a otro host | Base URL fija `https://api.bitbucket.org/2.0`. Los links de paginación se validan antes de seguirlos. Solo HTTPS. |
| Permisos excesivos | Token con 4 scopes de solo lectura y vencimiento máximo de 1 año, con aviso previo. |
| Comandos sensibles desde una ventana | Cada comando requiere un permiso explícito por ventana (capabilities de Tauri). |
| Apertura de URLs arbitrarias | El frontend no puede abrir URLs. Rust abre solo links de PR ya validados (`https://bitbucket.org/`). |
| Actualización o binario alterado | Compilar desde el código, o descargar releases con `SHA256SUMS` y updater firmado (Hito 9). |
| Dependencias vulnerables | Lockfiles versionados, Dependabot y auditorías en CI. |

## Scopes del token

`read:user:bitbucket`, `read:workspace:bitbucket`, `read:repository:bitbucket`, `read:pullrequest:bitbucket`.
```

### Paso 46: `LICENSE` (nuevo)
```
MIT License

Copyright (c) 2026 ferrna

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

### Paso 47: `plans/hito0-resultados.md` (nuevo)
```markdown
# Hito 0: resultados

## Prerrequisitos

| Item | Resultado |
|---|---|
| Node 26 LTS (fnm) | <completar en el Paso 1: versión instalada> |
| Rust stable-msvc | <completar en el Paso 2: `rustc --version`> |
| VS Build Tools 2019 + VC Tools | ✅ presente |
| WebView2 | ✅ 158 |
| Token de Bitbucket con 4 scopes | ✅ (`BITBUCKET_API_TOKEN`, variable de usuario) |

## API de Bitbucket

Ver la tabla "Validaciones contra la API real" en `docs/arquitectura.md`. Resumen:

- ✅ G3: `reviewers.uuid` funciona. ⚠️ Con `q`, el parámetro `state` se ignora: el estado va dentro del BBQL.
- ✅ G9: los participantes vienen en el listado con `fields=+values.participants`.
- ✅ G10: Bearer.
- ✅ G17: ETag / 304.
- G4: respaldado por observación. Prueba end-to-end en el Hito 3.
- G19: parcial. 401 con `error.message` explicativo.

## Ventana (Windows)

| Prueba (`docs/pruebas-manuales.md`) | Resultado | Decisión |
|---|---|---|
| W1–W11 | <completar con la prueba manual del usuario> | |

## Ventana (macOS)

Pendiente de un compañero con Mac (checklist M1–M9). Hasta entonces, macOS = beta.
```

### Paso 48: Verificación y commits

**48.1 Formato e instalación:**
```powershell
fnm use --silent-if-unchanged; pnpm install; pnpm format
```

**48.2 Frontend:**
```powershell
fnm use --silent-if-unchanged; pnpm check
```

**48.3 Rust** (necesita `dist/`):
```powershell
fnm use --silent-if-unchanged; $env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"; pnpm build; cd src-tauri; cargo fmt; cargo clippy --all-targets -- -D warnings; cargo test
```

`cargo fmt` (sin `--check`) se corre una vez para normalizar. En CI se usa `--check`.

**48.4 App en desarrollo:** `pnpm tauri dev` en segundo plano. Se verifica:
- Que la ventana exista y quede arriba a la derecha, con una captura de pantalla vía PowerShell (`System.Windows.Forms.Screen` + `Graphics.CopyFromScreen`) en el scratchpad.
- Que la vista renderice, es decir, que la CSP de desarrollo no bloquee nada.

**48.5 Build de producción:**
```powershell
pnpm tauri build
```

Ejecutar el `.exe` de `src-tauri/target/release/` y verificar con una captura que la vista renderiza con la CSP de producción.

**48.6 Prueba manual del usuario:** checklist Windows W1–W11. El resultado se anota en `plans/hito0-resultados.md`.

**48.7 Barrido de datos privados antes de cada commit:**
```powershell
git grep -n -i -E -f "<scratchpad>\private-patterns.txt"
```

`private-patterns.txt` vive **fuera del repo** (en el scratchpad de la sesión): tiene un patrón por línea con el nombre de la empresa, del workspace, el usuario de Windows, los emails y el prefijo de los tokens de Atlassian. Así los datos privados no quedan escritos en el propio repo. No debe haber coincidencias. `<scratchpad>` es la carpeta temporal de la sesión de Claude Code; ninguna ruta absoluta de la máquina se versiona.

**48.8 Commits** (en este orden; cada uno con el trailer `Co-Authored-By`):
1. `docs: plan de arquitectura y resultados del hito 0`: `plans/`, `docs/`, `scripts/spike/`.
2. `chore: estructura inicial con Tauri 2, React y TypeScript`: scaffold, configuración, frontend y Rust (pasos 4–37 y 44–46).
3. `ci: workflow de CI en Windows y macOS y Dependabot`: pasos 38–39.

---

## Orden de ejecución

1. **Paso 1 → 2 → 3** (entorno; sin dependencias entre sí, pero 2 tarda y se corre antes).
2. **Paso 4 → 5** (scaffold y limpieza; 5 depende de 4).
3. **Pasos 6–19** (configuración raíz; el Paso 13 incluye `pnpm install` y depende del Paso 1).
4. **Pasos 20–29** (frontend; dependen de 13–18).
5. **Pasos 30–37** (Rust; dependen del Paso 2. El 31 y el 33 deben coincidir en los nombres de comandos del 36).
6. **Pasos 38–47** (CI y documentación; independientes).
7. **Paso 48** (verificación y commits; depende de todo lo anterior).

---

## Cobertura de gaps

| Gap | Descripción | Paso(s) | Estado en esta tarea |
|---|---|---|---|
| G1 | Rust no instalado | 2 | ✅ Se resuelve |
| G2 | Token de prueba | — | ✅ Resuelto en Fase 1 |
| G3 | `reviewers.uuid` | 41, 42 (documentado) | ✅ Resuelto en Fase 1. Se implementa en el Hito 2 |
| G4 | Reaparición por cambios pedidos | — | ⏭️ Hito 3 (regla de dominio + prueba end-to-end) |
| G5 | `always_on_bottom` en Windows | 25, 32, 35, 37, 43, 48.6 | ✅ Se implementa y se valida manualmente. Si W2–W4 fallan, se decide con evidencia (ver riesgos de la revisión) |
| G6 | macOS: capa, Spaces, Dock | 32 (`visibleOnAllWorkspaces`), 38, 43 | 🟡 Parcial: compila y testea en CI. La validación visual queda para un compañero con Mac (M1–M9). El Dock se oculta en el Hito 5 (API `set_activation_policy` verificada) |
| G7 | Sin Mac | 38, 43, 44 | 🟡 Mitigado: CI en macOS, checklist, macOS marcado como beta |
| G8 | Interacción con ventana al fondo | 24, 25, 43 (W3, W7) | ✅ Se implementa y se valida manualmente |
| G9 | Participantes en el listado | — | ✅ Resuelto en Fase 1. Se implementa en el Hito 2 |
| G10 | Bearer | — | ✅ Resuelto en Fase 1. Se implementa en el Hito 2 |
| G11 | Vencimiento del token | — | ⏭️ Hitos 2 y 7 |
| G12 | 429 y cuota sin cabeceras | — | ⏭️ Hito 4 |
| G13 | Smart App Control | 43 (W11), 44 | 🟡 Se mide en la prueba manual. La mitigación definitiva depende del resultado |
| G14 | Repo público | 3, 6, 18, 45, 48.7 | ✅ `.gitignore` de secretos, identidad noreply, barrido de datos privados |
| G15 | `AppManifest` / `ActivationPolicy` | 31, 33 | ✅ `AppManifest` implementado. `ActivationPolicy` verificada, se usa en el Hito 5 |
| G16 | Llavero de macOS con firma ad-hoc | — | ⏭️ Hito 9 |
| G17 | ETag / 304 | — | ✅ Resuelto en Fase 1. Se implementa en el Hito 2 |
| G18 | Suspensión / red | — | ⏭️ Hito 4 |
| G19 | 401 vs 403 | — | ⏭️ Hito 2 |
| G20 | Cambio de monitor | 37 (`ScaleFactorChanged`) | 🟡 Parcial: cambios de escala ahora; chequeo periódico en el Hito 5 |
| G21 | Una request por workspace | — | ⏭️ Hito 4 |
| G22 | Node 22.11 demasiado viejo | 1, 10, 13 (`engines`), 38 | ✅ Se resuelve |

---

## Checklist de verificación post-implementación

- [ ] `node -v` (con `fnm use`) → v26.x; `rustc --version` → stable ≥ 1.94
- [ ] `pnpm check` pasa (typecheck de `src` y de configs, ESLint, Prettier, Vitest)
- [ ] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` y `cargo test` pasan
- [ ] `pnpm tauri dev`: la ventana aparece arriba a la derecha, transparente, con la vista provisoria; la captura lo confirma
- [ ] `pnpm tauri build` genera los instaladores; el `.exe` de release renderiza con la CSP de producción
- [ ] Prueba manual W1–W11 hecha por el usuario y anotada en `plans/hito0-resultados.md`
- [ ] Cada archivo modificado fue leído completo antes de editarlo
- [ ] Sin imports sin uso; sin `TODO`/`FIXME` sin documentar
- [ ] No hay `tauri-plugin-opener` ni `greet` del scaffold
- [ ] `git grep` de datos privados sin coincidencias; rutas del scratchpad reemplazadas en `plans/`
- [ ] Identidad de git local configurada con el valor confirmado por el usuario
- [ ] Commits hechos en el orden del Paso 48.8; **sin push** hasta que el usuario lo confirme

## Riesgos de implementación

| Riesgo | Plan |
|---|---|
| `devCsp` bloquea algo en desarrollo (Tauri agrega nonces y `'unsafe-inline'` deja de aplicar) | Si la vista queda en blanco en `tauri dev`, agregar `"dangerousDisableAssetCspModification": ["style-src"]` solo si el bloqueo es de estilos, y documentarlo. Producción no cambia. |
| Falta el Windows SDK en VS Build Tools 2019 | Paso 2: el usuario lo agrega con el Visual Studio Installer. |
| jsdom ya implementa `<dialog>` de forma parcial | El polyfill del Paso 26 solo actúa si falta el método. Si un test falla por comportamiento nativo distinto, se ajusta el test. |
| `mockIPC` pasa los argumentos con otra forma | Ajustar las aserciones de los Pasos 27 y 29 a la forma real, sin cambiar la lógica. |
| `safari13` como target de Vite 8 genera un error de sintaxis no soportada | Subir el target a `safari14` y documentar el mínimo de macOS (11). |
