# Hito 0: resultados

## Prerrequisitos

| Item | Resultado |
|---|---|
| Node 26 LTS (fnm) | ✅ v26.15.0 (`.node-version`; el Node por defecto del sistema no se cambió) |
| pnpm para Node 26 | ✅ 10.33.0 (instalado con `npm i -g`, porque Node ≥ 25 ya no incluye corepack) |
| Rust stable-msvc | ✅ rustc 1.100.1 / cargo 1.100.1 (rustup vía winget) |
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
