"""Reproducible architecture benchmarks using only a verified synthetic candidate.

Example: python tools/image_architecture_benchmark.py CANDIDATE schnell --case text
All raw logs, output PNGs, hardware samples and manifests remain in acceptance.
No downloads, promotion, daily data or installed application access.
"""
import argparse
import ctypes
import json
import os
from pathlib import Path
import subprocess
import time
import image_setup
import local_workflow as w
import native_acceptance as native

ASSETS = Path.home() / 'AstraLocal/image-validation/architectures'
CASES = {
    'edit': 'Change the robot to cobalt blue while retaining the garden and the white ASTRA sign.',
    'composition': 'A studio photograph of exactly three objects on a white table: a red cube on the left, a blue sphere in the center, and a yellow cone on the right. Plain pale gray background, soft shadows. No other objects.',
    'text': 'A small friendly orange robot tending purple flowers in a sunlit garden, holding a white sign with the exact word ASTRA in bold black letters. Detailed illustration.',
    'quality': 'A cinematic photograph of a glass teapot containing amber tea beside a folded blue linen napkin on a dark wooden table, morning sunlight through a window, realistic reflections, fine textures, shallow depth of field.',
}

class Memory(ctypes.Structure):
    _fields_ = [('length', ctypes.c_ulong), ('load', ctypes.c_ulong)] + [(k, ctypes.c_ulonglong) for k in ('total', 'available', 'page_total', 'page_available', 'virtual_total', 'virtual_available', 'extended')]

def memory():
    m = Memory(); m.length = ctypes.sizeof(m)
    if not ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(m)):
        raise ctypes.WinError()
    return dict(total_bytes=m.total, available_bytes=m.available, load_percent=m.load,
                commit_limit_bytes=m.page_total, commit_available_bytes=m.page_available)

def manifest(name):
    filenames = {'schnell':'schnell.gguf', 'dev':'dev-Q4_K_M.gguf', 'sdxl':'sdxl.safetensors'}
    base = Path.home() / 'AstraLocal/image-validation/assets'
    if name == 'sd15':
        return image_setup.manifest(base)
    m = image_setup.manifest(base, ASSETS / filenames[name])
    m.update(name={'schnell':'FLUX.1 Schnell Q4_K', 'dev':'FLUX.1 Dev Q4_K_M experimental', 'sdxl':'SDXL 1.0 base'}[name],
             image_kind={'schnell':'flux-schnell', 'dev':'flux-dev', 'sdxl':'sdxl'}[name],
             model_source=str(ASSETS / 'sources.json'))
    if name != 'sdxl':
        m['components'] = {k:str(ASSETS / v) for k,v in {'clip_l':'clip_l.safetensors','t5xxl':'t5-Q4_K_M.gguf','vae':'ae.safetensors'}.items()}
        for path in m['components'].values():
            m['assets'].append(dict(path=path, sha256=w.digest(path)))
    return m

def run(args):
    base = native.location(args.candidate)
    if not base.exists(): native.prepare(args.candidate, filesystem_only=True)
    release = w.release_path(args.candidate); w.verify_release(release)
    root = base / 'data/.runtime'
    if not w.read(base / 'data/managed-runtime.json').get('synthetic'):
        raise RuntimeError('Synthetic runtime required')
    ident = f'arch-{args.model}-{args.case}-{time.time_ns()}'
    m = manifest(args.model); path = base / (ident + '-manifest.json'); w.atomic(path,m)
    w.broker(release,root,'configure-images',str(path),log=base/(ident+'-configure.log'))
    request = dict(operation='generate', id=ident, instruction=CASES[args.case],
                   quality=args.quality, backend=args.backend, aspect='square', style='auto', seed=42)
    if args.reference: request['reference']=args.reference
    stop = base / (ident+'.stop'); hardware=base/(ident+'-gpu.jsonl')
    code = r'''
      while (!(Test-Path -LiteralPath $env:ASTRA_SAMPLE_STOP)) {
        $procs=@(Get-Process -Name sd-cli -ErrorAction SilentlyContinue | Select-Object Id,CPU,WorkingSet64,PeakWorkingSet64,PrivateMemorySize64);
        $ids=@($procs | ForEach-Object {$_.Id});
        $gpu=@((Get-Counter '\GPU Engine(*)\Utilization Percentage' -ErrorAction SilentlyContinue).CounterSamples | Where-Object { $_.InstanceName -match '^pid_(\d+)_' -and $ids -contains [int]$Matches[1] } | Select-Object InstanceName,CookedValue,Status);
        @{time=[DateTime]::UtcNow.ToString('o');processes=$procs;gpu=$gpu} | ConvertTo-Json -Compress -Depth 5 | Add-Content -LiteralPath $env:ASTRA_SAMPLE_OUT;
        Start-Sleep -Seconds 1
      }
    '''
    env=os.environ.copy();env.update(ASTRA_SAMPLE_STOP=str(stop),ASTRA_SAMPLE_OUT=str(hardware))
    sampler=subprocess.Popen(['powershell','-NoProfile','-NonInteractive','-Command',code],env=env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,creationflags=0x08000000)
    samples=[];start=time.perf_counter();cancelled=False
    try:
        with (base/(ident+'-stdout.json')).open('w',encoding='utf-8') as out, (base/(ident+'-stderr.txt')).open('w',encoding='utf-8') as err:
            p=subprocess.Popen([str(release/w.EXES[0]),'--root',str(root),'images',json.dumps(request)],stdout=out,stderr=err)
            while p.poll() is None:
                elapsed=time.perf_counter()-start;samples.append(dict(elapsed_seconds=elapsed,**memory()))
                if args.cancel_after and elapsed>=args.cancel_after and not cancelled:
                    # Same cancellation endpoint used by the native bridge.
                    (root / ('cancel-'+ident)).write_text('owner cancellation');cancelled=True
                if elapsed>1950:
                    p.kill();raise RuntimeError('Benchmark supervisor deadline')
                time.sleep(1)
    finally:
        stop.write_text('stop');sampler.wait(timeout=30)
        w.atomic(base/(ident+'-system.json'),samples)
    result=dict(id=ident,request=request,model=args.model,exit=p.returncode,wall_seconds=time.perf_counter()-start,
                hardware=str(hardware),minimum_available_bytes=min(s['available_bytes'] for s in samples),
                memory_before=samples[0],memory_after=memory(),cancel_requested=cancelled)
    w.atomic(base/(ident+'-benchmark.json'),result);print(json.dumps(result,indent=2),flush=True)
    if p.returncode and not cancelled:
        raise SystemExit(p.returncode)

if __name__=='__main__':
    p=argparse.ArgumentParser(__doc__);p.add_argument('candidate');p.add_argument('model',choices=['sd15','sdxl','schnell','dev'])
    p.add_argument('--case',choices=CASES,default='composition');p.add_argument('--quality',choices=['draft','balanced','high'],default='draft')
    p.add_argument('--backend',choices=['vulkan','cpu'],default='vulkan');p.add_argument('--reference');p.add_argument('--cancel-after',type=int)
    run(p.parse_args())
