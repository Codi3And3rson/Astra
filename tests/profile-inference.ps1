param([ValidateSet('cpu','vulkan')][string]$Mode='cpu')
$ErrorActionPreference='Stop'
$project=Split-Path $PSScriptRoot
$runtimeRoot=Join-Path $project ".checkpoints\qwen35-$Mode"
$taskId="profile-$([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())"
$output=Join-Path $project "evidence\qwen35\profile-$Mode-output.json"
$errorLog=Join-Path $project "evidence\qwen35\profile-$Mode-error.txt"
$arguments=@('--root',('"'+$runtimeRoot+'"'),'infer',$taskId,'"Write exactly three numbered steps to prepare and verify a local project backup. Keep the total under 100 words."')
$watch=[Diagnostics.Stopwatch]::StartNew()
$child=Start-Process -FilePath (Join-Path $project 'target\release\adaptive-runtime.exe') -ArgumentList $arguments -WindowStyle Hidden -RedirectStandardOutput $output -RedirectStandardError $errorLog -PassThru
$samples=@();$firstToken=$null;$gpuAvailable=$true
while(-not $child.HasExited){
    $models=@(Get-Process llama-completion -ErrorAction SilentlyContinue)
    $gpu=$null
    try {
        $counters=(Get-Counter '\GPU Engine(*)\Utilization Percentage' -ErrorAction Stop).CounterSamples
        $matched=@($counters | Where-Object { $instance=$_.InstanceName; @($models | Where-Object {$instance -like "pid_$($_.Id)_*"}).Count -gt 0 })
        if($matched.Count -gt 0){$gpu=($matched | Measure-Object CookedValue -Maximum).Maximum}
    } catch { $gpuAvailable=$false }
    $stream=Join-Path $runtimeRoot "model-$taskId.txt"
    if($null -eq $firstToken -and (Test-Path $stream) -and (Get-Item $stream).Length -gt 0){$firstToken=$watch.Elapsed.TotalSeconds}
    if($models.Count -gt 0 -and ($models | Measure-Object CPU -Sum).Sum -gt 0){
        $samples+=@{seconds=$watch.Elapsed.TotalSeconds;cpu_seconds=($models | Measure-Object CPU -Sum).Sum;working_set_bytes=($models | Measure-Object WorkingSet64 -Sum).Sum;private_bytes=($models | Measure-Object PrivateMemorySize64 -Sum).Sum;max_gpu_engine_percent=$gpu}
    }
    Start-Sleep -Milliseconds 100
    $child.Refresh()
}
$child.WaitForExit()
$report=@{mode=$Mode;task=$taskId;exit=$child.ExitCode;wall_seconds=$watch.Elapsed.TotalSeconds;first_output_observed_seconds=$firstToken;gpu_counter_available=$gpuAvailable;logical_processors=[Environment]::ProcessorCount;samples=$samples}
$report | ConvertTo-Json -Depth 6 | Set-Content -Encoding utf8 (Join-Path $project "evidence\qwen35\profile-$Mode.json")
if($child.ExitCode -ne 0){throw (Get-Content $errorLog -Raw)}
$report | Select-Object mode,exit,wall_seconds,first_output_observed_seconds,gpu_counter_available
