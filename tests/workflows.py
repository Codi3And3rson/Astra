import json,subprocess,time
from pathlib import Path
P=Path(__file__).resolve().parents[1];ROOT=P/'.checkpoints/workflows';EXE=P/'target/debug/adaptive-runtime.exe';ID='wf'+str(time.time_ns())
def call(*args,expected=0):
 p=subprocess.run([str(EXE),'--root',str(ROOT),*args],capture_output=True,text=True,timeout=30)
 assert p.returncode==expected,(args,p.stdout,p.stderr)
 return json.loads(p.stdout) if p.stdout else None
call('init');call('check-isolation')
plan={'steps':[{'action':'terminal','content':json.dumps({'shell':'powershell','command':"Write-Output 'verified workflow step'",'directory':'C:\\Windows','timeout_seconds':10})},{'action':'create_note','content':'Approved verification record'}]}
call('tool-propose',ID,'workflow_plan',json.dumps(plan));call('approve',ID);r=call('run',ID);steps=json.loads(r['receipt'])['steps']
assert all(call('status',id)['state']=='proposed' for id in steps)
call('approve',steps[1]);call('run',steps[1],expected=1)
call('approve',steps[0]);r=call('run',steps[0]);assert r['state']=='completed' and 'verified workflow step' in r['receipt']
assert call('run',steps[1])['state']=='completed'
assert any(r['task']==steps[1] for r in call('recall','verification record'))
report={'status':'PASS','tests':['plan creates only unapproved steps','out-of-order execution denied','independent approval','PowerShell verification then persistent note','workflow history after restart']}
(P/'evidence/workflows-acceptance.json').write_text(json.dumps(report,indent=2));print(json.dumps(report,indent=2))
