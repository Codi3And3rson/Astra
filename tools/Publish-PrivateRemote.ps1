param([Parameter(Mandatory=$true)][ValidatePattern('^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$')][string]$Repository)
$ErrorActionPreference = 'Stop'
$source = Split-Path $PSScriptRoot -Parent
& gh auth status
if ($LASTEXITCODE -ne 0) { throw 'Authenticate with gh auth login first. No repository was created.' }
$existing = & git -C $source remote
if ($existing -contains 'origin') { throw 'origin already exists; review it before publishing.' }
# Private by construction. Source only; runtime, models and raw evidence are excluded.
& gh repo create $Repository --private --source $source --remote origin --push
if ($LASTEXITCODE -ne 0) { throw 'Private repository creation/push did not complete. Inspect gh output.' }
& gh repo view $Repository --json visibility --jq '.visibility'
if ($LASTEXITCODE -ne 0) { throw 'Could not verify remote visibility.' }
