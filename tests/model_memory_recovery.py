"""Real model under a small process job limit; not a low-RAM-machine test."""
import json,subprocess,time
from pathlib import Path
P=Path(__file__).resolve().parents[1];ROOT=P/'.checkpoints/model-memory';EXE=P/'.checkpoints/build/release/adaptive-runtime.exe';ID='memory-'+str(time.time_ns())
def call(*args,expected=0):
 p=subprocess.run([str(EXE),'--root',str(ROOT),*args],capture_output=True,text=True,encoding='utf-8',timeout=330)
 assert p.returncode==expected,(args,p.stdout,p.stderr)
 return json.loads(p.stdout) if expected==0 and p.stdout else p
call('init');call('check-isolation')
manifest=json.loads((P/'evidence/qwen35/manifest-cpu.json').read_text());manifest['profile']['memory_mib']=1024
limited=ROOT/'limited-manifest.json';limited.write_text(json.dumps(manifest))
call('configure-model',str(limited));failure=call('infer',ID,'Write one short sentence.',expected=1)
assert not any(t['proposal']['id']==ID for t in call('status'))
logs={p.name:p.read_text(encoding='utf-8',errors='replace')[-8000:] for p in ROOT.glob('model-'+ID+'.log')}
call('configure-model',str(P/'evidence/qwen35/manifest-cpu.json'))
recovery=call('infer',ID+'-recovery','Write one short sentence about checking a backup.')
assert recovery['task']['state']=='proposed' and recovery['task']['approval_expires']==0
report={'status':'PASS_PROCESS_LIMIT_ONLY','classification':'actual isolated Qwen process at 1024 MiB job limit, then normal-profile recovery; no artificial host memory exhaustion','limited_error':failure.stderr,'limited_logs':logs,'recovery':recovery,'physical_low_memory_machine':'NOT_TESTED'}
(P/'evidence/model-memory-recovery.json').write_text(json.dumps(report,indent=2),encoding='utf-8')
print(json.dumps({'status':report['status'],'limited_error':failure.stderr,'recovery_state':recovery['task']['state']}))
