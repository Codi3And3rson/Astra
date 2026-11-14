"""Summarize retained architecture evidence; visual quality is reviewed separately."""
import argparse
import json
from pathlib import Path
import local_workflow as w
import native_acceptance as native

def report(candidate):
    base=native.location(candidate)
    hardware_path=base/'hardware.json'
    logical=json.loads(hardware_path.read_text(encoding='utf-8-sig'))['cpu']['NumberOfLogicalProcessors'] if hardware_path.exists() else None
    results=[]
    for file in sorted(base.glob('arch-*-benchmark.json')):
        b=json.loads(file.read_text(encoding='utf-8'))
        record=base/'data/.runtime/images'/f"{b['id']}.json"
        r=json.loads(record.read_text(encoding='utf-8')) if record.exists() else {}
        m=r.get('measurement',{})
        hardware=Path(b['hardware'])
        if hardware.parent.resolve()!=base.resolve():
            raise ValueError('Hardware evidence must stay in the selected acceptance directory')
        samples=[json.loads(line) for line in hardware.read_text(encoding='utf-8-sig').splitlines()] if hardware.exists() else []
        gpu=[];invalid=0;working=[];private=[]
        for sample in samples:
            for counter in sample.get('gpu',[]):
                value=counter.get('CookedValue')
                if counter.get('Status')==0 and isinstance(value,(int,float)) and 0<=value<=100:
                    gpu.append(value)
                else: invalid+=1
            for process in sample.get('processes',[]):
                working.append(process['PeakWorkingSet64']);private.append(process['PrivateMemorySize64'])
        results.append(dict(id=b['id'],model=b['model'],quality=b['request']['quality'],
            status=r.get('status','no generation record'),error=r.get('error'),
            width=r.get('width'),height=r.get('height'),steps=r.get('steps'),
            wall_seconds=b['wall_seconds'],inference_seconds=m.get('elapsed_ms',0)/1000,
            cpu_seconds=m.get('cpu_ms',0)/1000,
            mean_cpu_machine_percent=(100*m.get('cpu_ms',0)/m['elapsed_ms']/logical) if logical and m.get('elapsed_ms') else None,
            job_peak_process_bytes=m.get('peak_process_memory_bytes'),
            sampled_peak_working_set_bytes=max(working,default=0),
            sampled_peak_private_bytes=max(private,default=0),
            minimum_system_available_bytes=b['minimum_available_bytes'],
            maximum_valid_gpu_engine_percent=max(gpu,default=None),invalid_gpu_samples=invalid,
            cancellation_requested=b['cancel_requested'],image_sha256=r.get('sha256')))
    target=base/'architecture-summary.json';w.atomic(target,results)
    print(json.dumps(results,indent=2))
    return results

if __name__=='__main__':
    p=argparse.ArgumentParser(__doc__);p.add_argument('candidate');report(p.parse_args().candidate)
