#Requires -Version 5.1
<#
.SYNOPSIS
  Packs the compiled pgvector 0.8.7 of this machine, so the server needs no compiler.
#>
[CmdletBinding()]
param(
    [string]$PostgresDir = "$env:ProgramFiles\PostgreSQL\18",
    [string]$OutFile = 'pgvector-0.8.7-pg18-x64.zip'
)

$ErrorActionPreference = 'Stop'
$control = Join-Path $PostgresDir 'share\extension\vector.control'
$library = Join-Path $PostgresDir 'lib\vector.dll'
foreach ($path in @($control, $library)) {
    if (-not (Test-Path -LiteralPath $path)) { throw "pgvector is not installed here. Missing: $path" }
}
if ((Get-Content -LiteralPath $control -Raw) -notmatch "default_version\s*=\s*'0\.8\.7'") {
    throw 'The installed pgvector is not version 0.8.7.'
}

$stage = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid().ToString())
try {
    New-Item -ItemType Directory -Path (Join-Path $stage 'lib'), (Join-Path $stage 'share\extension') | Out-Null
    Copy-Item -LiteralPath $library -Destination (Join-Path $stage 'lib')
    Copy-Item -Path (Join-Path $PostgresDir 'share\extension\vector*') -Destination (Join-Path $stage 'share\extension')
    Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $OutFile -Force
}
finally {
    Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
}
Write-Host "Created $OutFile"
