# Creates .env, secrets/ and config/ for the Docker deployment. Existing secrets and config are kept.
# The first run also needs -AdminEmail: the person who registers agents in the console.
param(
    [Parameter(Mandatory = $true)][string]$LanIp,
    [string]$NexusDir,
    [string]$AdminEmail,
    [string]$EmailDomains
)
$ErrorActionPreference = 'Stop'
[System.Net.IPAddress]::Parse($LanIp) | Out-Null
if (-not $NexusDir) { $NexusDir = Join-Path $PSScriptRoot '..\..\..\..\sipe-sipi-nexus' }
$NexusDir = (Resolve-Path -LiteralPath $NexusDir).Path

$envFile = Join-Path $PSScriptRoot '.env'
$secrets = Join-Path $PSScriptRoot 'secrets'
$utf8 = New-Object System.Text.UTF8Encoding($false)

function New-Hex {
    $bytes = New-Object byte[] 32
    $rng = [System.Security.Cryptography.RandomNumberGenerator]::Create()
    try { $rng.GetBytes($bytes) } finally { $rng.Dispose() }
    -join ($bytes | ForEach-Object { $_.ToString('x2') })
}

$oldDomains = ''
if (Test-Path -LiteralPath $envFile) {
    $oldDomains = (@(Get-Content -LiteralPath $envFile | Where-Object { $_ -like 'SIPI_EMAIL_DOMAINS=*' }) -replace '^[^=]+=', '') | Select-Object -First 1
    $lines = @(Get-Content -LiteralPath $envFile | Where-Object { $_ -notmatch '^(SIPI_LAN_IP|SIPI_NEXUS_DIR|SIPI_EMAIL_DOMAINS)=' })
} else {
    $lines = @(
        "POSTGRES_PASSWORD=$(New-Hex)",
        "MIGRATOR_PASSWORD=$(New-Hex)",
        "RUNTIME_PASSWORD=$(New-Hex)",
        "NEXUS_BRAIN_CONNECTOR_TOKEN=$(New-Hex)"
    )
}
$config = Join-Path $PSScriptRoot 'config'
$authority = Join-Path $config 'authority.json'
if (-not (Test-Path -LiteralPath $authority)) {
    if (-not $AdminEmail -or $AdminEmail -notmatch '^[^@\s]+@[^@\s]+\.[^@\s]+$') {
        throw 'First install: pass -AdminEmail <your email>, the person who registers agents.'
    }
    New-Item -ItemType Directory -Force -Path $config | Out-Null
    $template = [System.IO.File]::ReadAllText((Join-Path $PSScriptRoot 'authority.template.json'))
    [System.IO.File]::WriteAllText($authority, $template.Replace('{{ADMIN_EMAIL}}', $AdminEmail), $utf8)
    if (-not $EmailDomains) { $EmailDomains = $AdminEmail.Split('@')[1] }
}
$whitelist = Join-Path $config 'whitelist.json'
if (-not (Test-Path -LiteralPath $whitelist)) {
    [System.IO.File]::WriteAllText($whitelist, "{`n  `"authorizations`": []`n}`n", $utf8)
}
if (-not $EmailDomains) { $EmailDomains = $oldDomains }
if (-not $EmailDomains) { throw 'Pass -EmailDomains <domain[,domain]>: the mail domains of the people who will contribute.' }
$lines += "SIPI_EMAIL_DOMAINS=$EmailDomains"
$lines += "SIPI_LAN_IP=$LanIp"
$lines += "SIPI_NEXUS_DIR=$($NexusDir -replace '\\', '/')"
[System.IO.File]::WriteAllText($envFile, ($lines -join "`n") + "`n", $utf8)

$config = Join-Path $secrets 'nexus-exchange.json'
if (-not (Test-Path -LiteralPath $config)) {
    New-Item -ItemType Directory -Force -Path $secrets | Out-Null
    # The Nexus image has the library that makes the key; on a clean install it does not exist yet.
    docker build -t sipi-nexus -f (Join-Path $NexusDir 'apps\agents\sipi-nexus\Dockerfile') $NexusDir
    if ($LASTEXITCODE -ne 0) { throw 'Building the Nexus image failed.' }
    $public = docker run --rm sipi-nexus python -c 'from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey as K; print(K.generate().public_key().public_bytes_raw().hex())'
    if ($LASTEXITCODE -ne 0) { throw 'Generating the recipient key failed.' }
    $token = ($lines | Where-Object { $_ -like 'NEXUS_BRAIN_CONNECTOR_TOKEN=*' }) -replace '^[^=]+=', ''
    [System.IO.File]::WriteAllText((Join-Path $secrets 'manifest.key'), (New-Hex), $utf8)
    [System.IO.File]::WriteAllText((Join-Path $secrets 'recipient.pub'), $public.Trim(), $utf8)
    $json = [ordered]@{
        issuer                    = 'sipi-brain'
        audience                  = 'sipi-nexus'
        connector_token           = $token
        manifest_signing_key_file = '/run/sipi/manifest.key'
        recipient_public_keys     = @{ 'sipi-nexus' = '/run/sipi/recipient.pub' }
    } | ConvertTo-Json
    [System.IO.File]::WriteAllText($config, $json, $utf8)
}
Write-Host "Ready. Next: docker compose -f $PSScriptRoot\compose.yaml up -d --build"
