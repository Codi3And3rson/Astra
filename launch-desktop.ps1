$ErrorActionPreference = 'Stop'
$desktopExe = Join-Path $PSScriptRoot 'desktop\target\release\adaptive-desktop.exe'
$brokerExe = Join-Path $PSScriptRoot 'target\release\adaptive-runtime.exe'
$database = Join-Path $PSScriptRoot '.runtime\state.sqlite'
foreach ($required in @($desktopExe, $brokerExe, $database)) {
    if (-not (Test-Path -LiteralPath $required -PathType Leaf)) {
        throw "Missing $required. Follow DESKTOP.md setup instructions."
    }
}
Start-Process -FilePath $desktopExe -WorkingDirectory $PSScriptRoot -WindowStyle Normal
