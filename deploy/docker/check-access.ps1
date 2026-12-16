# Verifies that only the allowed entrance answers. Run from any PC that has the certificate.
param(
    [Parameter(Mandatory = $true)][string]$Ip,
    [Parameter(Mandatory = $true)][string]$Ca,
    [Parameter(Mandatory = $true)][string]$Token
)
$ErrorActionPreference = 'Continue'
$Ca = (Resolve-Path -LiteralPath $Ca).Path
$script:failed = 0

function Get-Status([string[]]$Arguments) {
    # 000 means the connection itself failed.
    & curl.exe -s -o NUL -m 10 --ssl-no-revoke --cacert $Ca -w '%{http_code}' @Arguments
}
function Assert([bool]$Ok, [string]$Label) {
    if ($Ok) { Write-Host "ok    $Label" } else { Write-Host "FAIL  $Label"; $script:failed++ }
}
function Test-Open([int]$Port) {
    $client = New-Object System.Net.Sockets.TcpClient
    try { return $client.ConnectAsync($Ip, $Port).Wait(3000) -and $client.Connected }
    catch { return $false }
    finally { $client.Dispose() }
}

$mcp = "https://${Ip}:9443/mcp"
$good = "Authorization: Bearer $Token"
Assert (Test-Open 9443) 'port 9443 is reachable'
Assert ((Get-Status @('-X', 'POST', $mcp)) -eq '401') 'no credential -> 401'
Assert ((Get-Status @('-X', 'POST', '-H', 'Authorization: Bearer wrong', $mcp)) -eq '401') 'wrong credential -> 401'
Assert ((Get-Status @('-X', 'POST', '-H', $good, $mcp)) -notin @('000', '401', '403')) 'valid credential gets in'
Assert ((Get-Status @('-X', 'POST', '-H', $good, "http://${Ip}:9443/mcp")) -notmatch '^2') 'valid credential without HTTPS is refused'
Assert ((Get-Status @("https://${Ip}:9443/")) -eq '404') 'root -> 404'
Assert ((Get-Status @('-H', $good, "https://${Ip}:9443/api/nexus-exchange/v1/memory-rules")) -eq '404') 'Brain API -> 404'
foreach ($port in 8443, 8080, 5432, 41242) {
    Assert (-not (Test-Open $port)) "port $port is closed"
}
if ($script:failed) { Write-Host "$script:failed check(s) failed"; exit 1 }
Write-Host 'All checks passed.'
