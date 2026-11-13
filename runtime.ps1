param([Parameter(ValueFromRemainingArguments=$true)][string[]]$RuntimeArgs)
$ErrorActionPreference = 'Stop'
$runtimeExe = Join-Path $PSScriptRoot 'target\release\adaptive-runtime.exe'
if (-not (Test-Path -LiteralPath $runtimeExe)) { throw 'Build first using the instructions in README.md.' }
if (-not $RuntimeArgs) { & $runtimeExe help }
else { & $runtimeExe --root (Join-Path $PSScriptRoot '.runtime') @RuntimeArgs }
exit $LASTEXITCODE
