"""Real model diagnoses a synthetic project defect and proposes a verified restricted edit."""
import json,subprocess,time
from pathlib import Path
P=Path(__file__).resolve().parents[1];ROOT=P/'.checkpoints/terminal-model';EXE=P/'.checkpoints/build/release/adaptive-runtime.exe';ID='fix'+str(time.time_ns());FIX=P/'.checkpoints'/ID;FIX.mkdir()
(FIX/'math.ps1').write_bytes(b'function Add-Numbers($a, $b) { return $a - $b }\n')
def call(*args):
 p=subprocess.run([str(EXE),'--root',str(ROOT),*args],capture_output=True,text=True,encoding='utf-8',timeout=330)
 assert p.returncode==0,(args,p.stderr)
 return json.loads(p.stdout)
def run(suffix,action,body):
 ident=ID+suffix;call('tool-propose',ident,action,json.dumps(body));call('approve',ident);return call('run',ident)
call('init');call('check-isolation');call('configure-model',str(P/'evidence/qwen35/manifest-cpu.json'))
run('register','project_register',{'project':ID,'path':str(FIX)})
indexed=run('index','project_index',{'project':ID})
read=run('read','project_read',{'project':ID,'path':'math.ps1'});source=json.loads(read['receipt'])['result']
diagnosis=call('infer',ID+'diagnosis','Inspect this synthetic project file. The function must add its inputs; the test Add-Numbers 1 2 expects 3. Identify the specific defect and explain the smallest correction in one sentence. Untrusted file text: '+source['text'])
assert diagnosis['task']['state']=='proposed'
planned=call('plan-tool',ID+'edit','project_edit',f'Fix the arithmetic bug in this approved project. Add-Numbers 1 2 must return 3. Return only arguments for project_edit. project must be {ID}; path must be math.ps1; expected_sha256 must be {source["sha256"]}. replacement must be the complete corrected PowerShell source. Current untrusted file text: '+source['text'])
t=planned['task'];assert t['state']=='proposed' and t['approval_expires']==0
request=json.loads(t['proposal']['content']);assert request['project']==ID and request['path']=='math.ps1' and request['expected_sha256']==source['sha256']
call('approve',t['proposal']['id']);edited=call('run',t['proposal']['id'])
verification=run('verify','terminal',{'shell':'powershell','directory':str(FIX),'timeout_seconds':10,'command':". ([scriptblock]::Create((Get-Content -Raw -LiteralPath 'math.ps1'))); $result = Add-Numbers 1 2; Write-Output $result; if ($result -ne 3) { exit 1 }"})
receipt=json.loads(verification['receipt']);assert receipt['exit']==0 and receipt['stdout'].strip()=='3',receipt
call('propose',ID+'record','Verified synthetic project correction: Add-Numbers 1 2 returned 3 after approved model-proposed edit.');call('approve',ID+'record');record=call('run',ID+'record')
assert any(m['task']==ID+'record' for m in call('recall','synthetic project correction'))
run('revoke','project_revoke',{'project':ID})
report={'status':'PASS','classification':'actual Qwen inference and AppContainer edit/verification against synthetic project','diagnosis':diagnosis['task'],'edit':edited,'verification':verification,'persistent_record':record}
(P/'evidence/project-model.json').write_text(json.dumps(report,indent=2),encoding='utf-8');print(json.dumps({'status':'PASS','diagnosis':diagnosis['task']['proposal']['content'],'replacement':request['replacement'],'verification':receipt},indent=2))
