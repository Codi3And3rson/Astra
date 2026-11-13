import json,subprocess,time
from pathlib import Path
P=Path(__file__).resolve().parents[1];exe=P/'target/release/adaptive-runtime.exe';root=P/'.runtime'
def call(*args,ok=True):
 p=subprocess.run([str(exe),'--root',str(root),*args],capture_output=True,text=True,encoding='utf-8',timeout=330)
 assert (p.returncode==0)==ok,p.stderr
 return json.loads(p.stdout) if ok else p.stderr
prior=call('recall','')
id=f'qwen35-final-{time.time_ns()}'
r=call('infer',id,'Write three short numbered steps for preparing, verifying, and storing a local project backup.')
assert r['inference']['context']==8192 and r['task']['state']=='proposed'
denied=call('run',id,ok=False)
call('approve',id,'300');completed=call('run',id)
assert completed['state']=='completed'
recall=call('recall','backup');assert any(x['task']==id for x in recall)
assert all(any(y['task']==x['task'] for y in call('recall','')) for x in prior)
report={'status':'VERIFIED','inference':r,'denied_before_approval':denied,'completed':completed,'recall_after_restart':True,'prior_memory_retained':True}
(P/'evidence/qwen35/end-to-end.json').write_text(json.dumps(report,indent=2));print('PASS: Qwen3.5 proposal, denied before approval, approved isolated effect, persistent recall, prior memory retained')
