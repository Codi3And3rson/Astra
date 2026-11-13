"""Equivalent Windows separators must use the same sandbox identity and ledger."""
import json,subprocess,time
from pathlib import Path
P=Path(__file__).resolve().parents[1];ROOT=P/'.checkpoints'/('path-alias-'+str(time.time_ns()));EXE=P/'target/debug/adaptive-runtime.exe'
def call(root,*args):
 p=subprocess.run([str(EXE),'--root',root,*args],capture_output=True,text=True,encoding='utf-8',timeout=30)
 assert p.returncode==0,(root,args,p.stderr)
 return json.loads(p.stdout) if p.stdout else None
normal=str(ROOT);forward=normal.replace('\\','/');mixed=normal.replace('\\.checkpoints\\','/.checkpoints/')
a=call(forward,'init');b=call(normal,'init');assert a['profile']==b['profile']
case_alias=normal.swapcase()
assert call(case_alias,'init')['profile']==a['profile']
call(mixed,'check-isolation');call(forward,'propose','path-check','Same runtime through equivalent Windows paths.')
call(normal,'approve','path-check');assert call(mixed,'run','path-check')['state']=='completed'
assert call(forward,'status','path-check')==call(normal,'status','path-check')
call(case_alias,'propose','case-check','Same sandbox after a desktop path casing change.')
call(normal,'approve','case-check');assert call(case_alias,'run','case-check')['state']=='completed'
call(normal,'cleanup-profiles')
report={'status':'PASS','tests':['slash and backslash profile identity','mixed-separator isolation','approval and execution across aliases','case-insensitive identity reuse and execution','same ledger receipts','profile cleanup']}
(P/'evidence/runtime-paths.json').write_text(json.dumps(report,indent=2));print(json.dumps(report,indent=2))
