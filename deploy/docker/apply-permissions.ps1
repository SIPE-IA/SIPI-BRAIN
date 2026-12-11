# Makes SIPI Brain's permissions match config\whitelist.json. Run it after every edit of that file.
# Nexus reads the file on its own; Brain needs this step. Nothing changes if the file is not valid.
$ErrorActionPreference = 'Stop'
$file = Join-Path $PSScriptRoot 'config\whitelist.json'
$compose = Join-Path $PSScriptRoot 'compose.yaml'

try { $doc = Get-Content -Raw -LiteralPath $file | ConvertFrom-Json }
catch { throw "config\whitelist.json is not valid JSON: $($_.Exception.Message)" }
if ($null -eq $doc.authorizations) { throw 'config\whitelist.json needs an "authorizations" list.' }

docker compose -f $compose cp $file postgres:/tmp/whitelist.json
if ($LASTEXITCODE -ne 0) { throw 'Could not copy the file into the postgres container. Is SIPI running?' }
Get-Content -Raw -LiteralPath (Join-Path $PSScriptRoot 'apply-permissions.sql') |
    docker compose -f $compose exec -T postgres psql -q -U postgres -d sipibrain
if ($LASTEXITCODE -ne 0) { throw 'SIPI Brain was not changed: see the message above.' }
Write-Host 'SIPI Brain now matches config\whitelist.json.'
