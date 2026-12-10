#Requires -Version 5.1
#Requires -RunAsAdministrator
<#
.SYNOPSIS
  Installs or updates SIPI Brain and its HTTPS proxy as Windows services. Safe to run again.
  With -PostgresInstaller and -PgVectorZip it also installs PostgreSQL 18 and pgvector when missing.
.NOTES
  Build first: cargo build --release --manifest-path backend/Cargo.toml; npm --prefix frontend run build
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidatePattern('^[A-Za-z0-9.-]+$')][string]$HostName,
    [Parameter(Mandatory)][string]$CertificatePath,
    [Parameter(Mandatory)][string]$KeyPath,
    [Parameter(Mandatory)][string]$CaddyZip,
    [Parameter(Mandatory)][string]$WinSWExe,
    [string]$NexusExchangeConfig,
    [string]$PostgresInstaller,
    [string]$PgVectorZip,
    [string]$InstallDir = "$env:ProgramData\SIPIBrain",
    [string]$PostgresBin = "$env:ProgramFiles\PostgreSQL\18\bin",
    [string]$Database = 'sipibrain'
)

$ErrorActionPreference = 'Stop'
$CaddySha256 = 'ad93112d335ee687100c4c9f11bced16ca590377976b7fe7883882b9e797e472'
$WinSWSha256 = '77bc980a0ad882ada588d7682ad4281fcdf4a540e6dd599e35d3a28d1f622448'
$PostgresSha256 = '9ee23b8c189ea41d04c7b65d71cdaead1ed09255ebf038cc6b36e0d1d40b5980'

$repo = Split-Path -Parent $PSScriptRoot
$binary = Join-Path $repo 'backend\target\release\sipibrain.exe'
$dist = Join-Path $repo 'frontend\dist'
$app = Join-Path $InstallDir 'app'
$proxy = Join-Path $InstallDir 'proxy'
$logs = Join-Path $InstallDir 'logs'
$backups = Join-Path $InstallDir 'backups'
$psql = Join-Path $PostgresBin 'psql.exe'
$pgDump = Join-Path $PostgresBin 'pg_dump.exe'

function Assert-Native([string]$What) {
    if ($LASTEXITCODE -ne 0) { throw "$What failed (exit code $LASTEXITCODE)." }
}

# SQL goes through stdin so that passwords never appear on a command line.
function Invoke-Sql([string]$Sql, [string]$Db = 'postgres') {
    $result = $Sql | & $psql -X -q -t -A -v ON_ERROR_STOP=1 -h 127.0.0.1 -U postgres -d $Db
    Assert-Native 'Database command'
    return ($result | Out-String).Trim()
}

function New-Password {
    $bytes = New-Object byte[] 32
    $rng = [Security.Cryptography.RandomNumberGenerator]::Create()
    $rng.GetBytes($bytes)
    $rng.Dispose()
    return -join ($bytes | ForEach-Object { $_.ToString('x2') })
}

function Read-Secret([string]$Prompt) {
    $secure = Read-Host $Prompt -AsSecureString
    return (New-Object Net.NetworkCredential('', $secure)).Password
}

# The password goes in a temporary option file, never on the command line.
function Install-Postgres([string]$Password) {
    $options = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid().ToString())
    try {
        $lines = @(
            'mode=unattended',
            'unattendedmodeui=none',
            "prefix=$(Split-Path -Parent $PostgresBin)",
            'serverport=5432',
            'disable-components=pgAdmin,stackbuilder',
            "superpassword=$Password"
        )
        [IO.File]::WriteAllLines($options, [string[]]$lines)
        $process = Start-Process -FilePath $PostgresInstaller -ArgumentList '--optionfile', "`"$options`"" -Wait -PassThru
        if ($process.ExitCode -ne 0) { throw "Installing PostgreSQL failed (exit code $($process.ExitCode))." }
    }
    finally {
        Remove-Item -LiteralPath $options -Force -ErrorAction SilentlyContinue
    }
}

function Stop-IfPresent([string]$Name) {
    $service = Get-Service -Name $Name -ErrorAction SilentlyContinue
    if ($service -and $service.Status -ne 'Stopped') { Stop-Service -Name $Name -Force }
}

Write-Host '1/7 Checking inputs...'
$needsPostgres = -not (Test-Path -LiteralPath $psql)
$required = @($binary, (Join-Path $dist 'index.html'), $CertificatePath, $KeyPath, $CaddyZip, $WinSWExe)
if ($needsPostgres) {
    if (-not $PostgresInstaller -or -not $PgVectorZip) {
        throw "PostgreSQL 18 was not found in $PostgresBin. Pass -PostgresInstaller and -PgVectorZip to install it."
    }
} else {
    $required += $psql, $pgDump
}
if ($PostgresInstaller) { $required += $PostgresInstaller }
if ($PgVectorZip) { $required += $PgVectorZip }
foreach ($path in $required) {
    if (-not (Test-Path -LiteralPath $path)) { throw "Missing required file: $path" }
}
if ($NexusExchangeConfig -and -not (Test-Path -LiteralPath $NexusExchangeConfig)) {
    throw "Missing Nexus exchange configuration: $NexusExchangeConfig"
}
if ((Get-FileHash -LiteralPath $CaddyZip -Algorithm SHA256).Hash -ne $CaddySha256) { throw 'Caddy archive does not match the pinned SHA-256.' }
if ((Get-FileHash -LiteralPath $WinSWExe -Algorithm SHA256).Hash -ne $WinSWSha256) { throw 'WinSW does not match the pinned SHA-256.' }

if ($PostgresInstaller -and (Get-FileHash -LiteralPath $PostgresInstaller -Algorithm SHA256).Hash -ne $PostgresSha256) {
    throw 'PostgreSQL installer does not match the pinned SHA-256.'
}

if ($needsPostgres) {
    $env:PGPASSWORD = Read-Secret 'Choose a password for the new PostgreSQL "postgres" user'
    if (-not $env:PGPASSWORD -or $env:PGPASSWORD -cne (Read-Secret 'Repeat it')) { throw 'The passwords are empty or do not match.' }
} else {
    $env:PGPASSWORD = Read-Secret 'Password of the PostgreSQL "postgres" user'
}
try {
    Write-Host '2/7 Checking PostgreSQL and pgvector...'
    if ($needsPostgres) {
        Write-Host '    Installing PostgreSQL 18 (takes a few minutes)...'
        Install-Postgres $env:PGPASSWORD
        # The installer listens on every interface; only this machine needs the database.
        Invoke-Sql "ALTER SYSTEM SET listen_addresses = 'localhost';" | Out-Null
        Restart-Service -Name 'postgresql-x64-18'
    }
    if ([int](Invoke-Sql 'SHOW server_version_num;') -lt 180000) { throw 'PostgreSQL 18 is required.' }
    $vectorQuery = "SELECT default_version FROM pg_available_extensions WHERE name = 'vector';"
    if ((Invoke-Sql $vectorQuery) -ne '0.8.7' -and $PgVectorZip) {
        Write-Host '    Installing pgvector 0.8.7...'
        Expand-Archive -LiteralPath $PgVectorZip -DestinationPath (Split-Path -Parent $PostgresBin) -Force
    }
    if ((Invoke-Sql $vectorQuery) -ne '0.8.7') { throw 'pgvector 0.8.7 is required. Pass -PgVectorZip.' }

    Write-Host '3/7 Preparing database and roles...'
    $migratorPassword = New-Password
    $runtimePassword = New-Password
    foreach ($role in @(@('sipibrain_migrator', $migratorPassword), @('sipibrain_runtime', $runtimePassword))) {
        if ((Invoke-Sql "SELECT 1 FROM pg_roles WHERE rolname = '$($role[0])';") -ne '1') {
            Invoke-Sql "CREATE ROLE $($role[0]) LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE;" | Out-Null
        }
        Invoke-Sql "ALTER ROLE $($role[0]) PASSWORD '$($role[1])';" | Out-Null
    }
    if ((Invoke-Sql "SELECT 1 FROM pg_database WHERE datname = '$Database';") -ne '1') {
        Invoke-Sql "CREATE DATABASE $Database;" | Out-Null
    }

    Stop-IfPresent 'SIPIBrainProxy'
    Stop-IfPresent 'SIPIBrain'
    New-Item -ItemType Directory -Force -Path $app, $proxy, $logs, $backups | Out-Null
    # Administrators and SYSTEM: full. LocalService: read, plus write on logs only.
    & icacls $InstallDir /inheritance:r /grant:r '*S-1-5-32-544:(OI)(CI)F' '*S-1-5-18:(OI)(CI)F' '*S-1-5-19:(OI)(CI)RX' | Out-Null
    Assert-Native 'Restricting the install directory'
    & icacls $logs /grant '*S-1-5-19:(OI)(CI)M' | Out-Null
    Assert-Native 'Granting log access'
    & icacls $backups /inheritance:r /grant:r '*S-1-5-32-544:(OI)(CI)F' '*S-1-5-18:(OI)(CI)F' | Out-Null
    Assert-Native 'Restricting backups'

    if ((Invoke-Sql "SELECT to_regclass('public.users') IS NOT NULL;" $Database) -eq 't') {
        $backup = Join-Path $backups ("{0}-{1}.dump" -f $Database, (Get-Date -Format 'yyyyMMdd-HHmmss'))
        Write-Host "    Existing data found. Backing up to $backup"
        & $pgDump -h 127.0.0.1 -U postgres -Fc -f $backup $Database
        Assert-Native 'Backup'
    }

    Invoke-Sql @"
CREATE EXTENSION IF NOT EXISTS vector;
REVOKE ALL ON DATABASE $Database FROM PUBLIC;
GRANT CONNECT ON DATABASE $Database TO sipibrain_migrator, sipibrain_runtime;
REVOKE ALL ON SCHEMA public FROM PUBLIC;
GRANT USAGE, CREATE ON SCHEMA public TO sipibrain_migrator;
GRANT USAGE ON SCHEMA public TO sipibrain_runtime;
ALTER DEFAULT PRIVILEGES FOR ROLE sipibrain_migrator IN SCHEMA public GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO sipibrain_runtime;
ALTER DEFAULT PRIVILEGES FOR ROLE sipibrain_migrator IN SCHEMA public GRANT USAGE, SELECT ON SEQUENCES TO sipibrain_runtime;
"@ $Database | Out-Null

    Write-Host '4/7 Copying files...'
    Copy-Item -LiteralPath $binary -Destination $app -Force
    $installedDist = Join-Path $app 'dist'
    if (Test-Path -LiteralPath $installedDist) { Remove-Item -LiteralPath $installedDist -Recurse -Force }
    Copy-Item -LiteralPath $dist -Destination $installedDist -Recurse
    Expand-Archive -LiteralPath $CaddyZip -DestinationPath $proxy -Force
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'Caddyfile') -Destination $proxy -Force
    Copy-Item -LiteralPath $CertificatePath -Destination (Join-Path $proxy 'tls.crt') -Force
    Copy-Item -LiteralPath $KeyPath -Destination (Join-Path $proxy 'tls.key') -Force

    Write-Host '5/7 Applying database migrations...'
    $env:SIPIBRAIN_DATABASE_URL = "postgres://sipibrain_migrator:$migratorPassword@127.0.0.1:5432/$Database"
    & (Join-Path $app 'sipibrain.exe') init-db
    Assert-Native 'Migration'

    Write-Host '6/7 Registering services...'
    $nexusEnv = ''
    if ($NexusExchangeConfig) {
        Copy-Item -LiteralPath $NexusExchangeConfig -Destination (Join-Path $app 'nexus-exchange.json') -Force
        $nexusEnv = '<env name="SIPIBRAIN_NEXUS_EXCHANGE_CONFIG" value="%BASE%\nexus-exchange.json" />'
    }
    $runtimeUrl = "postgres://sipibrain_runtime:$runtimePassword@127.0.0.1:5432/$Database"
    $services = @(
        @{ Dir = $app; File = 'sipibrain-service'; Id = 'SIPIBrain'; Template = 'sipibrain-service.xml' },
        @{ Dir = $proxy; File = 'caddy-service'; Id = 'SIPIBrainProxy'; Template = 'caddy-service.xml' }
    )
    foreach ($service in $services) {
        $xml = (Get-Content -LiteralPath (Join-Path $PSScriptRoot $service.Template) -Raw).
            Replace('__ORIGIN__', "https://$HostName").
            Replace('__HOST__', $HostName).
            Replace('__DATABASE_URL__', $runtimeUrl).
            Replace('__NEXUS_ENV__', $nexusEnv).
            Replace('__LOG_DIR__', $logs)
        Set-Content -LiteralPath (Join-Path $service.Dir "$($service.File).xml") -Value $xml -Encoding UTF8
        $wrapper = Join-Path $service.Dir "$($service.File).exe"
        Copy-Item -LiteralPath $WinSWExe -Destination $wrapper -Force
        if (-not (Get-Service -Name $service.Id -ErrorAction SilentlyContinue)) {
            & $wrapper install
            Assert-Native "Registering $($service.Id)"
        }
    }

    $env:SIPIBRAIN_DATABASE_URL = $runtimeUrl
    if ((Invoke-Sql "SELECT count(*) FROM users WHERE role = 'admin';" $Database) -eq '0') {
        Write-Host '    No administrator yet. Create the first one:'
        & (Join-Path $app 'sipibrain.exe') bootstrap-admin
        Assert-Native 'Creating the administrator'
    }

    Write-Host '7/7 Starting and checking...'
    Start-Service SIPIBrain
    Start-Service SIPIBrainProxy
    $healthy = $false
    foreach ($attempt in 1..30) {
        try {
            Invoke-WebRequest -Uri 'http://127.0.0.1:8080/api/session' -UseBasicParsing -TimeoutSec 3 | Out-Null
            $healthy = $true
            break
        } catch { Start-Sleep -Seconds 2 }
    }
    if (-not $healthy) { throw "SIPI Brain did not answer. Check the logs in $logs" }
    if ((Get-Service SIPIBrainProxy).Status -ne 'Running') { throw "The HTTPS proxy is not running. Check the logs in $logs" }
    Write-Host "Done: https://$HostName"
}
finally {
    Remove-Item Env:PGPASSWORD, Env:SIPIBRAIN_DATABASE_URL -ErrorAction SilentlyContinue
}
