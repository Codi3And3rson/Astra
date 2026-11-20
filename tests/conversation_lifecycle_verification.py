"""Actual release transitions on a copied synthetic conversation ledger. Never daily home."""
import argparse, importlib.util, json, shutil, sqlite3, time, sys
from contextlib import closing
from pathlib import Path
from unittest.mock import patch
P=Path(__file__).resolve().parents[1]
p=argparse.ArgumentParser();p.add_argument('--evidence',required=True);p.add_argument('--release',required=True);p.add_argument('--old-release',required=True);a=p.parse_args()
E=Path(a.evidence).resolve();release=Path(a.release).resolve();old=Path(a.old_release).resolve()
assert E.is_relative_to(Path.home()/'AstraLocal/conversation-verification')
spec=importlib.util.spec_from_file_location('workflow',P/'tools/local_workflow.py');w=importlib.util.module_from_spec(spec);spec.loader.exec_module(w)
for r in (release,old):w.verify_release(r)
home=E/('lifecycle-'+str(time.time_ns()));home.mkdir();source=E/'data'
with w.exclusive(source/'.runtime/lifecycle.lock'):w.backup_data(source,home/'data')
w.HOME=home
for r in (release,old):shutil.copytree(r,home/'releases'/r.name)
root=home/'data/.runtime';w.atomic(root/'managed-runtime.json',{'synthetic':True});w.atomic(root.parent/'managed-runtime.json',{'synthetic':True});w.atomic(home/'state.json',{'current':old.name,'previous':None})
log=home/'verification.log';checks=[]
def originals():
 with closing(sqlite3.connect(root/'conversations.sqlite')) as db:
  return dict(messages=db.execute('SELECT * FROM messages ORDER BY seq').fetchall(),artifacts=db.execute('SELECT turn,raw,raw_sha256 FROM response_artifacts ORDER BY turn').fetchall())
def states():
 with closing(sqlite3.connect(root/'conversations.sqlite')) as db:return dict(db.execute('SELECT id,status FROM turns').fetchall())
actual_run=w.run
def git_only(args,*aa,**kw):return '' if str(args[0])=='git' else actual_run(args,*aa,**kw)
success=False
try:
 w.broker(home/'releases'/old.name,root,'init',log=log);w.broker(home/'releases'/old.name,root,'check-isolation',log=log)
 before=originals();before_states=states()
 with patch.object(w,'run',side_effect=git_only):
  w.transition(release.name)
  assert originals()==before and states()==before_states
  active=w.broker(home/'releases'/release.name,root,'conversation-history')['conversation']
  w.broker(home/'releases'/release.name,root,'infer','after-update','VERIFY_OK retained after rollback',log=log)
  after=originals();after_states=states();assert len(after['messages'])==len(before['messages'])+2;assert after_states['after-update']=='completed'
  w.transition(old.name)
  assert originals()==after and states()==after_states
  checks.append('actual rollback preserves pre/post-update originals, immutable raw artifacts and lifecycle outcomes')
  w.transition(release.name)
  assert originals()==after and states()==after_states
  assert w.broker(home/'releases'/release.name,root,'conversation-history')['conversation']==active
  checks.append('forward switch preserves active conversation and does not regenerate/replay responses')
  snap=sorted((home/'snapshots').iterdir())[-1]/'.runtime/conversations.sqlite'
  with closing(sqlite3.connect(snap)) as db:
   assert db.execute("SELECT status FROM turns WHERE id='after-update'").fetchone()[0]=='completed'
   assert db.execute('PRAGMA integrity_check').fetchone()[0]=='ok'
  checks.append('transition snapshot preserves new-schema committed turn status with integrity check')
 success=True
finally:
 w.broker(home/'releases'/release.name,root,'cleanup-profiles',log=log)
 report=dict(status='PASS' if success else 'FAIL',error=None if success else str(sys.exc_info()[1]),checks=checks,old=old.name,new=release.name,synthetic_home=str(home),limits='Git checkout/tag mocked; brokers, models, snapshots, leases and controller state are real; no daily promotion')
 (E/'lifecycle-results.json').write_text(json.dumps(report,indent=2));print(json.dumps(report,indent=2))
