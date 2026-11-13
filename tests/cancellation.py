"""Real AppContainer cancellation at asset validation, loading, generation and owner shutdown."""
import json,subprocess,time,sys,os,sqlite3
from pathlib import Path
P=Path(__file__).resolve().parents[1];EXE=P/'target/release/adaptive-runtime.exe'
ROOT=P/'.checkpoints/qwen35-cpu';results=[]
def call(*args):
 p=subprocess.run([str(EXE),'--root',str(ROOT),*args],capture_output=True,text=True,encoding='utf-8',timeout=330)
 assert p.returncode==0,p.stderr
 return json.loads(p.stdout)
call('init');call('check-isolation');call('configure-model',str(P/'evidence/qwen35/manifest-cpu.json'))
for stage in ['immediate','loading','generation','generation']:
 id=f'cancel-{time.time_ns()}';out=ROOT/f'model-{id}.txt'
 proc=subprocess.Popen([str(EXE),'--root',str(ROOT),'infer',id,'Write a long numbered list of 40 useful ideas for organizing a project.',str(os.getpid())],stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True,encoding='utf-8')
 start=time.monotonic()
 while stage!='immediate' and not (out.exists() and (stage=='loading' or out.stat().st_size>10)):
  assert proc.poll() is None,'inference finished before cancellation fixture'
  assert time.monotonic()-start<60,'generation did not start'
  time.sleep(.025)
 stop=time.monotonic();(ROOT/f'cancel-{id}').write_text('test cancellation')
 stdout,stderr=proc.communicate(timeout=5)
 elapsed=time.monotonic()-stop
 assert elapsed<2,(elapsed,stderr)
 db=sqlite3.connect(ROOT/'state.sqlite');assert db.execute('select count(*) from tasks where id=?',(id,)).fetchone()[0]==0;db.close()
 assert not out.exists() or out.stat().st_size==0
 results.append({'stage':stage,'cancel_seconds':elapsed,'exit':proc.returncode,'no_proposal':True})
# Parent exit without a cancellation marker exercises abnormal app shutdown.
parent=subprocess.Popen([sys.executable,'-c','import time;time.sleep(60)'])
id=f'parent-{time.time_ns()}';out=ROOT/f'model-{id}.txt'
proc=subprocess.Popen([str(EXE),'--root',str(ROOT),'infer',id,'Write a long list of 40 project ideas.',str(parent.pid)],stdout=subprocess.PIPE,stderr=subprocess.PIPE)
start=time.monotonic()
while not out.exists():
 assert time.monotonic()-start<30
 time.sleep(.025)
parent.terminate();parent.wait();start=time.monotonic();proc.communicate(timeout=5)
results.append({'stage':'parent_exit','cancel_seconds':time.monotonic()-start,'no_proposal':not any(t['proposal']['id']==id for t in call('status'))})
assert results[-1]['no_proposal']
recovery=call('infer',f'recovery-{time.time_ns()}','Write one short sentence about verifying a backup.')
assert recovery['task']['state']=='proposed'
results.append({'stage':'recovery','success':True})
(P/'evidence/qwen35/cancellation.json').write_text(json.dumps(results,indent=2));print(json.dumps(results,indent=2))
