"""Seed an isolated runtime for native UI inspection; no active user data changes."""
import json,subprocess
from pathlib import Path
P=Path(__file__).resolve().parents[1];BASE=P/'.checkpoints/native-ui';EXE=BASE/'target/release/adaptive-runtime.exe';ROOT=BASE/'.runtime'
def call(*args,expected=0):
 p=subprocess.run([str(EXE),'--root',str(ROOT),*args],capture_output=True,text=True,encoding='utf-8',timeout=30)
 assert p.returncode==expected,(args,p.stderr)
 return json.loads(p.stdout) if p.stdout else None
def task(id,action,content,run=False,expected=0):
 existing={t['proposal']['id'] for t in call('status')}
 if id in existing:return
 call('tool-propose',id,action,content if isinstance(content,str) else json.dumps(content))
 if run:call('approve',id);call('run',id,expected=expected)
call('init');call('check-isolation')
task('ui-saved-note-v2','create_note','Native UI regression fixture: persistent note with Unicode café and <script>untrusted</script>.',True)
task('ui-pending-note','create_note','Native UI regression proposal awaiting owner approval.')
task('ui-terminal-result','terminal',{'shell':'powershell','directory':'C:\\Windows','timeout_seconds':10,'command':"Write-Output 'UI-FIXTURE-RESULT'"},True)
task('ui-service','endpoint_register',{'id':'ui-offline','kind':'local','base_url':'http://127.0.0.1:1','operations':[{'method':'GET','path':'/status'}]},True)
task('ui-service-failure','endpoint_call',{'endpoint':'ui-offline','path':'/status'},True,1)
task('ui-device','device_register',{'device':'ui-simulator','address':123456,'service':'0000180f-0000-1000-8000-00805f9b34fb','characteristic':'00002a19-0000-1000-8000-00805f9b34fb','simulator':True},True)
task('ui-workflow','workflow_plan',{'steps':[{'action':'create_note','content':'UI workflow first note'},{'action':'create_note','content':'UI workflow second note'}]},True)
print(json.dumps({'runtime':str(ROOT),'tasks':len(call('status')),'classification':'isolated synthetic UI fixtures; terminal executed through CLI; no physical hardware'}))
