"""Project enrollment, index, stale-edit denial, restricted writes and terminal scope."""
import hashlib, json, subprocess, time
from pathlib import Path
P=Path(__file__).resolve().parents[1]; ROOT=P/'.checkpoints/projects-v2'; EXE=P/'target/debug/adaptive-runtime.exe'
FIX=P/'.checkpoints'/('project-fixture-'+str(time.time_ns())); FIX.mkdir(parents=True,exist_ok=True)
(FIX/'sample.py').write_text('import os\nvalue = 1\n')
(FIX/'README.md').write_text('Synthetic project fixture\n')
PREFIX='p'+str(time.time_ns()); n=0
def call(*a,expected=0):
 p=subprocess.run([str(EXE),'--root',str(ROOT),*a],capture_output=True,text=True,encoding='utf-8',timeout=40)
 assert p.returncode==expected,(a,p.stdout,p.stderr)
 return json.loads(p.stdout) if p.stdout else None
def run(action,body,expected=0):
 global n;n+=1;id=PREFIX+str(n)
 call('tool-propose',id,action,json.dumps(body));call('approve',id)
 return call('run',id,expected=expected)
call('init');call('check-isolation')
run('project_read',{'project':PREFIX,'path':'sample.py'},expected=1)
run('project_register',{'project':PREFIX,'path':str(FIX)})
r=run('project_index',{'project':PREFIX});assert json.loads(r['receipt'])['result']['count']==2
r=run('project_search',{'project':PREFIX,'query':'value'});assert len(json.loads(r['receipt'])['result']['matches'])==1
r=run('project_read',{'project':PREFIX,'path':'sample.py'});h=json.loads(r['receipt'])['result']['sha256']
run('project_edit',{'project':PREFIX,'path':'sample.py','expected_sha256':'0'*64,'replacement':'bad'},expected=1)
assert (FIX/'sample.py').read_text()=='import os\nvalue = 1\n'
r=run('project_edit',{'project':PREFIX,'path':'sample.py','expected_sha256':h,'replacement':'import os\nvalue = 2\n'})
assert (FIX/'sample.py').read_text()=='import os\nvalue = 2\n'
assert Path(json.loads(r['receipt'])['result']['backup']).read_text()=='import os\nvalue = 1\n'
r=run('terminal',{'shell':'powershell','directory':str(FIX),'timeout_seconds':10,'command':"Get-Content -LiteralPath 'sample.py'; Write-Output 'PS-OK'; exit 7"})
receipt=json.loads(r['receipt']);assert receipt['exit']==7 and 'PS-OK' in receipt['stdout'] and 'value = 2' in receipt['stdout'],receipt
r=run('terminal',{'shell':'cmd','directory':str(FIX),'timeout_seconds':10,'command':'type sample.py'})
assert 'value = 2' in json.loads(r['receipt'])['stdout']
target=FIX/'new project'
r=run('terminal',{'shell':'powershell','directory':str(FIX),'timeout_seconds':10,
 'command':"New-Item -ItemType Directory -Path 'new project' -ErrorAction Stop | Out-Null",'verify_directory':str(target)})
assert r['state']=='failed' and not json.loads(r['receipt'])['task_succeeded'] and not target.exists(),r
assert 'denied' in json.loads(r['receipt'])['stderr'].lower(),r
run('project_revoke',{'project':PREFIX})
run('project_read',{'project':PREFIX,'path':'sample.py'},expected=1)
run('terminal',{'shell':'cmd','directory':str(FIX),'timeout_seconds':10,'command':'type sample.py'},expected=1)
import sqlite3
with sqlite3.connect(ROOT/'state.sqlite') as db: assert db.execute('SELECT COUNT(*) FROM sandbox_grants').fetchone()[0]==0
report={'status':'PASS','tests':['enrollment required','index and search','stale edit rejected','restricted verified edit with backup','PowerShell output and exit code','project cmd read','revocation','temporary ACL cleanup']}
(P/'evidence/projects-acceptance.json').write_text(json.dumps(report,indent=2));print(json.dumps(report,indent=2))
