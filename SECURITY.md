# Seguridad

## Reportar una vulnerabilidad

Usar **Security → Report a vulnerability** en este repositorio de GitHub (reporte privado). No abrir issues públicos para problemas de seguridad y **no pegar nunca tokens** en issues, PRs ni capturas.

## Modelo de seguridad

| Riesgo                                 | Mitigación                                                                                                                                                                                  |
| -------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Robo del token desde el disco          | Se guarda solo en el llavero del sistema (Windows Credential Manager / macOS Keychain).                                                                                                     |
| Robo del token desde la interfaz (XSS) | El token nunca sale de Rust. El contenido de Bitbucket se muestra siempre como texto (ESLint prohíbe `dangerouslySetInnerHTML`). CSP estricta sin contenido remoto.                         |
| Envío del token a otro host            | Base URL fija `https://api.bitbucket.org/2.0`. Los links de paginación se validan antes de seguirlos. Solo HTTPS.                                                                           |
| Permisos excesivos                     | Token con 4 scopes de solo lectura y vencimiento máximo de 1 año, con aviso previo.                                                                                                         |
| Comandos sensibles desde una ventana   | Cada comando requiere un permiso explícito por ventana (capabilities de Tauri).                                                                                                             |
| Apertura de URLs arbitrarias           | El frontend no puede abrir URLs. Rust abre solo links de PR ya validados (`https://bitbucket.org/`).                                                                                        |
| Datos de PRs fuera de la app           | Las notificaciones del sistema muestran títulos de PRs, que quedan en el centro de notificaciones (se pueden apagar en Configuración). Los logs nunca incluyen títulos ni nombres de repos. |
| Actualización o binario alterado       | Compilar desde el código, o descargar releases con `SHA256SUMS` y updater firmado (Hito 9).                                                                                                 |
| Dependencias vulnerables               | Lockfiles versionados, Dependabot y auditorías en CI.                                                                                                                                       |

## Scopes del token

`read:user:bitbucket`, `read:workspace:bitbucket`, `read:repository:bitbucket`, `read:pullrequest:bitbucket`.
