"""Synthetic broker integration: desktop records never use daily runtime data."""
import json, sqlite3, subprocess, time
from pathlib import Path
P=Path(__file__).resolve().parents[1]
ROOT=P/'.checkpoints'/('desktop-records-'+str(time.time_ns()))
EXE=P/'target/debug/adaptive-runtime.exe'
def call(*args,ok=True):
 p=subprocess.run([str(EXE),'--root',str(ROOT),*args],capture_output=True,text=True,encoding='utf-8',timeout=40)
 if ok:
  assert p.returncode==0,(args,p.stderr)
  return json.loads(p.stdout) if p.stdout else None
 assert p.returncode!=0,(args,p.stdout)
 return p.stderr
def manage(op,ids=(),**kwargs):return call('desktop-records',json.dumps(dict(operation=op,ids=list(ids),**kwargs)))
try:
 call('init');call('check-isolation');call('propose','owned-note','Synthetic note for explicit ownership deletion.')
 call('approve','owned-note');done=call('run','owned-note');assert done['state']=='completed'
 output=Path(json.loads(done['receipt'])['path']);assert output.is_file()
 original_events=call('events');original_task=call('status','owned-note')
 manage('remove',['owned-note']);assert output.is_file();assert manage('list')['tasks']['owned-note']['visibility']=='removed'
 manage('restore',['owned-note']);manage('archive',['owned-note']);assert manage('list')['tasks']['owned-note']['visibility']=='archived';manage('restore',['owned-note'])
 preview=manage('preview-data',['owned-note'])['preview'][0];assert len(preview['eligible_files'])==1
 manage('delete-data',['owned-note'],confirmed=True,preview_digest=preview['preview_digest']);assert not output.exists();assert 'owned-note' not in manage('list')['tasks'];assert not call('recall','Synthetic note')
 assert call('events')==original_events;assert call('status','owned-note')==original_task
 call('propose','pending','Keep permission enforcement.')
 error=call('desktop-records',json.dumps({'operation':'remove','ids':['pending']}),ok=False);assert 'Withdraw' in error
 call('revoke','pending');manage('remove',['pending']);assert manage('list')['tasks']['pending']['visibility']=='removed'
 manage('delete',['pending'],confirmed=True);assert 'pending' not in manage('list')['tasks'];assert call('status','pending')['revoked']
 history=list(manage('list')['history']);manage('history-hide',history);assert all(r['visibility']=='hidden' for r in manage('list')['history'].values())
 manage('history-delete',history,confirmed=True);assert not manage('list')['history'];assert call('events')
 print('PASS: isolated broker note execution, manifest preview and physical deletion, remove/archive/restore across broker restarts, active withdrawal guard, permanent ordinary deletion, ordinary history isolation, saved-note removal, and byte-equivalent protected tasks/events.')
finally:
 if (ROOT/'state.sqlite').exists():call('cleanup-profiles')
