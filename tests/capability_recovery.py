"""Actual debug-process crashes preserve project backups and routine dispatch history."""
import hashlib,json,os,subprocess,time
from pathlib import Path
P=Path(__file__).resolve().parents[1];ROOT=P/'.checkpoints/capability-recovery';EXE=P/'target/debug/adaptive-runtime.exe';ID='crash'+str(time.time_ns())
FIX=P/'.checkpoints'/ID;FIX.mkdir();original='value = 1\n';replacement='value = 2\n';(FIX/'sample.py').write_bytes(original.encode())
def call(*args,crash=None,expected=0):
 env=os.environ.copy();env.pop('ADAPTIVE_TEST_CRASH',None)
 if crash:env['ADAPTIVE_TEST_CRASH']=crash
 p=subprocess.run([str(EXE),'--root',str(ROOT),*args],env=env,capture_output=True,text=True,encoding='utf-8',timeout=30)
 assert p.returncode==expected,(args,p.returncode,p.stdout,p.stderr)
 return json.loads(p.stdout) if p.stdout else None
def propose(id,action,body):
 call('tool-propose',id,action,json.dumps(body));call('approve',id)
call('init');call('check-isolation')
propose(ID,'project_register',{'project':ID,'path':str(FIX)});call('run',ID)
edit=ID+'edit';propose(edit,'project_edit',{'project':ID,'path':'sample.py','expected_sha256':hashlib.sha256(original.encode()).hexdigest(),'replacement':replacement})
call('run',edit,crash='project_after_write',expected=1)
assert (FIX/'sample.py').read_text()==replacement
call('recover');task=call('status',edit);assert task['state']=='outcome_unknown'
prior=json.loads(json.loads(task['receipt'])['prior_receipt']);assert Path(prior['backup']).read_text()==original
# Explicit repair is another hash-bound, separately approved restricted write.
repair=ID+'repair';propose(repair,'project_edit',{'project':ID,'path':'sample.py','expected_sha256':hashlib.sha256(replacement.encode()).hexdigest(),'replacement':original});call('run',repair)
assert (FIX/'sample.py').read_text()==original
routine=ID+'routine';propose(routine,'routine_save',{'id':routine,'first_run':int(time.time())-1,'interval_seconds':0,'steps':[{'action':'create_note','content':'must not be redispatched after crash'}]});call('run',routine)
call('routine-tick',crash='routine_after_prepare',expected=86)
assert call('routine-tick')['dispatched']==[]
run=next(r for r in call('routines')['runs'] if r['routine']==routine)
assert run['status']=='interrupted_requires_review' and json.loads(run['tasks'])==[]
report={'status':'PASS','classification':'actual debug broker/scheduler process crashes','project':'durable backup retained; uncertain effect not retried; separately approved hash-bound repair verified','routine':'interrupted run retained for review; no duplicate dispatch','tasks':[edit,repair],'run':run}
(P/'evidence/capability-recovery.json').write_text(json.dumps(report,indent=2));print(json.dumps(report,indent=2))
