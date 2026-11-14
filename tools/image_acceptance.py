"""Real model acceptance against a verified pair, always with separate synthetic data.

prepare creates a native walkthrough. generate exercises a real offline CLI job
and samples Windows GPU counters. It does not stand in for native UI acceptance.
"""
import argparse,json,os,subprocess,time
from pathlib import Path
import local_workflow as w
import native_acceptance as native
import image_setup

def prepare(candidate,assets):
    native.prepare(candidate,filesystem_only=True)
    base=native.location(candidate);root=base/'data/.runtime'
    m=image_setup.manifest(assets);path=base/'image-model.json';w.atomic(path,m)
    w.broker(w.release_path(candidate),root,'configure-images',str(path),log=base/'image-setup.jsonl')
    print('Image model verified in '+str(base))

def generate(candidate,instruction,reference=None,backend='auto',quality='draft'):
    base=native.location(candidate);release=w.release_path(candidate);w.verify_release(release)
    root=base/'data/.runtime';ident='accept-image-'+str(time.time_ns())
    req=dict(operation='generate',id=ident,instruction=instruction,quality=quality,backend=backend,aspect='square',style='illustration')
    if reference:req['reference']=reference
    stop=base/(ident+'.stop');sample=base/(ident+'-hardware.jsonl')
    # Static command with paths passed through environment, no interpolation of prompt data.
    code=r'''while (!(Test-Path -LiteralPath $env:ASTRA_SAMPLE_STOP)) {
      $procs=@(Get-Process -Name sd-cli -ErrorAction SilentlyContinue | Select-Object Id,CPU,WorkingSet64,PeakWorkingSet64);
      $ids=@($procs | ForEach-Object {$_.Id});
      $engines=@(Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine -ErrorAction SilentlyContinue | Where-Object { $_.Name -match '^pid_(\d+)_' -and $ids -contains [int]$Matches[1] } | Select-Object Name,UtilizationPercentage);
      @{time=[DateTime]::UtcNow.ToString('o');processes=$procs;gpu_engines=$engines} | ConvertTo-Json -Compress -Depth 5 | Add-Content -LiteralPath $env:ASTRA_SAMPLE_OUT;
      Start-Sleep -Seconds 2
    }'''
    env=os.environ.copy();env['ASTRA_SAMPLE_STOP']=str(stop);env['ASTRA_SAMPLE_OUT']=str(sample)
    sampler=subprocess.Popen(['powershell','-NoProfile','-NonInteractive','-Command',code],env=env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,creationflags=0x08000000)
    start=time.perf_counter()
    try:
        p=subprocess.run([str(release/w.EXES[0]),'--root',str(root),'images',json.dumps(req)],capture_output=True,text=True,encoding='utf-8',timeout=650)
    finally:
        stop.write_text('stop');sampler.wait(timeout=30)
    value=dict(id=ident,request=req,wall_ms=round((time.perf_counter()-start)*1000),exit=p.returncode,stdout=p.stdout,stderr=p.stderr,hardware_samples=str(sample))
    w.atomic(base/(ident+'-acceptance.json'),value)
    print(json.dumps(value,indent=2))
    if p.returncode:raise SystemExit(p.returncode)

if __name__=='__main__':
    p=argparse.ArgumentParser(__doc__);p.add_argument('action',choices=['prepare','generate']);p.add_argument('candidate')
    p.add_argument('--assets',type=Path,default=Path.home()/'AstraLocal/image-validation/assets')
    p.add_argument('--instruction',default='Create an illustration of a tiny friendly orange robot tending flowers in a sunlit garden, no text')
    p.add_argument('--reference');p.add_argument('--backend',choices=['auto','vulkan','cpu'],default='auto');p.add_argument('--quality',choices=['draft','balanced','high'],default='draft')
    a=p.parse_args()
    if a.action=='prepare':prepare(a.candidate,a.assets)
    else:generate(a.candidate,a.instruction,a.reference,a.backend,a.quality)
