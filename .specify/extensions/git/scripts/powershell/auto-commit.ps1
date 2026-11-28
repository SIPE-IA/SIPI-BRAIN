#!/usr/bin/env pwsh
# Delegate hook behavior to the shared Python implementation.
param(
    [Parameter(Position = 0, Mandatory = $true)]
    [string]$EventName,
    [Parameter(Position = 1)]
    [string]$GeneratedMessage = "",
    [string]$MessageFile = ""
)

$python = Get-Command python -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $python) {
    $python = Get-Command python3 -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
}
if (-not $python) {
    Write-Error "Python 3.9+ is required to run the scoped Spec Kit auto-commit hook."
    exit 1
}

$arguments = @('-B', (Join-Path $PSScriptRoot '../python/auto_commit.py'), $EventName)
if ($GeneratedMessage) { $arguments += $GeneratedMessage }
if ($MessageFile) { $arguments += @('--message-file', $MessageFile) }
& $python.Source @arguments
exit $LASTEXITCODE
