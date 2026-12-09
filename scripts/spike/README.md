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
