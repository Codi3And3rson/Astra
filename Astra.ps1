param(
    [ValidateSet('launch','build','promote','rollback','status','backup-git')]
    [string]$Action = 'launch',
    [string]$Release
)
$ErrorActionPreference = 'Stop'
$arguments = @((Join-Path $PSScriptRoot 'tools\local_workflow.py'), $Action)
if ($Release) { $arguments += $Release }
& python @arguments
if ($LASTEXITCODE -ne 0) { throw "Astra workflow stopped safely (exit $LASTEXITCODE)." }
