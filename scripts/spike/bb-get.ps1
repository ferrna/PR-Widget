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
