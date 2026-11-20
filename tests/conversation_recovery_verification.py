"""Narrow crash window and concurrency checks with synthetic backend; no production edits."""
import concurrent.futures, importlib.util, json, os, sqlite3, subprocess, time
from contextlib import closing
from pathlib import Path
P=Path(__file__).resolve().parents[1]
E=Path(os.environ['ASTRA_CONVERSATION_EVIDENCE']).resolve()
f=json.loads((E/'frontend-fixture.json').read_text(encoding='utf-8-sig'));exe=Path(f['release'])/'adaptive-runtime.exe';root=E/'edge/.runtime';root.mkdir(parents=True)
spec=importlib.util.spec_from_file_location('w',P/'tools/local_workflow.py');w=importlib.util.module_from_spec(spec);spec.loader.exec_module(w)
checks=[]
def record(name,status='PASS',**details):checks.append(dict(name=name,status=status,**details));print(name+': '+status,flush=True)
def call(*args):
 p=subprocess.run([str(exe),'--root',str(root),*map(str,args)],capture_output=True,text=True,encoding='utf-8',timeout=35)
 return p

def read_rows(turn):
 with closing(sqlite3.connect(root/'conversations.sqlite')) as db:return db.execute('SELECT role,content FROM messages WHERE turn=? ORDER BY seq',(turn,)).fetchall()
try:
 assert call('init').returncode==0;assert call('check-isolation').returncode==0
 assets=E/'edge-assets';assets.mkdir();backend=assets/'backend.exe';model=assets/'fixture.bin';model.write_bytes(b'SYNTHETIC')
 subprocess.run([str(Path.home()/'.cargo/bin/rustc.exe'),'--edition=2024','-O',str(P/'tests/fixtures/conversation_backend.rs'),'-o',str(backend)],capture_output=True,check=True)
 manifest=dict(version=1,name='Edge fixture',backend=str(backend),model=str(model),assets=[dict(path=str(p),sha256=w.digest(p)) for p in (backend,model)],model_source='synthetic',backend_source='synthetic',profile=dict(context=8192,threads=1,max_tokens=256,gpu_layers=0,memory_mib=1024,deadline_seconds=60,qwen35=False))
 w.atomic(E/'edge-manifest.json',manifest);assert call('configure-model',E/'edge-manifest.json').returncode==0
 with concurrent.futures.ThreadPoolExecutor(2) as pool:
  ps=list(pool.map(lambda _:call('infer','concurrent','VERIFY_OK'),range(2)))
 assert sum(p.returncode==0 for p in ps)==1;assert len(read_rows('concurrent'))==2
 record('concurrent duplicate turn IDs yield one successful turn and two rows',process_exits=[p.returncode for p in ps])
 p=call('infer','whitespace','VERIFY_WHITESPACE');assert p.returncode==0,p.stderr
 raw=(root/'model-whitespace.txt').read_text(encoding='utf-8');archived=read_rows('whitespace')[1][1]
 assert raw=='  Exact first line\nlast line  [end of text]\n';assert archived=='Exact first line\nlast line'
 record('archive stores normalized presentation text; raw bytes remain in separate output file','LIMITATION_CONFIRMED',raw=raw,archived=archived)
 proc=subprocess.Popen([str(exe),'--root',str(root),'infer','crash-window','VERIFY_DELAYED'],stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
 output=root/'model-crash-window.txt';receipt=root/'model-crash-window-receipt.json';end=time.monotonic()+10
 while not(output.exists() and output.stat().st_size>0):
  assert proc.poll() is None and time.monotonic()<end;time.sleep(.005)
 with closing(sqlite3.connect(root/'conversations.sqlite',timeout=1)) as db:
  db.execute('BEGIN IMMEDIATE')
  while not receipt.exists():
   assert proc.poll() is None and time.monotonic()<end;time.sleep(.005)
  observed=json.loads(receipt.read_text());assert observed['exit']==0 and not observed['timed_out']
  proc.kill();proc.communicate(timeout=5);db.rollback()
 assert read_rows('crash-window')==[('user','VERIFY_DELAYED')]
 restart=call('conversation-history');assert restart.returncode==0
 assert read_rows('crash-window')==[('user','VERIFY_DELAYED')]
 assert output.read_text()=='Fixture completed response'
 record('crash after successful backend exit before assistant commit has no automatic reconciliation','LIMITATION_CONFIRMED',receipt=observed,archive_rows=read_rows('crash-window'),raw_output_retained=True)
finally:
 call('cleanup-profiles');w.atomic(E/'edge-results.json',dict(checks=checks,classification='Synthetic real AppContainer backend and packaged broker; forced SQLite writer lock + broker termination, not power-loss simulation'))
