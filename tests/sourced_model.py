"""Live retrieval and real local model synthesis; output remains an unapproved note."""
import json, subprocess, time
from pathlib import Path
P=Path(__file__).resolve().parents[1]
ROOT=P/'.checkpoints/terminal-model'
EXE=P/'.checkpoints/build/release/adaptive-runtime.exe'
ID='sources-'+str(time.time_ns())
def call(*args):
 p=subprocess.run([str(EXE),'--root',str(ROOT),*args],capture_output=True,text=True,encoding='utf-8',timeout=330)
 assert p.returncode==0,(args,p.stderr)
 return json.loads(p.stdout)
call('init');call('check-isolation')
call('configure-model',str(P/'evidence/qwen35/manifest-cpu.json'))
urls=['https://example.com','https://www.iana.org/help/example-domains']
call('tool-propose',ID,'research_fetch',json.dumps({'urls':urls}));call('approve',ID)
fetched=call('run',ID)
result=call('source-report',ID+'-report',ID,'Compare what these sources say about the purpose of example domains. Identify evidence and uncertainty.')
t=result['task'];assert t['state']=='proposed' and t['approval_expires']==0
assert t['proposal']['action']=='create_note'
content=t['proposal']['content']
for url in urls:assert url in content,content
assert 'Model analysis (not independently verified)' in content,content
assert len(content.encode())<=4096
assert not any(m.get('task')==ID+'-report' for m in call('recall','example'))
report={'status':'PASS','classification':'live public retrieval and actual isolated Qwen inference','source_task':fetched,'report_task':t,'approval':'report remains an unapproved proposal; not saved to notes'}
(P/'evidence/sourced-model.json').write_text(json.dumps(report,indent=2),encoding='utf-8')
print(json.dumps({'status':'PASS','content':content},indent=2))
