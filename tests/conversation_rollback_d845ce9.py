"""Candidate rollback fixture: real controller/brokers, Git movement mocked; no daily writes."""
import hashlib,importlib.util,json,shutil,sqlite3,time
from pathlib import Path
from unittest.mock import patch
P=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location('workflow',P/'tools/local_workflow.py');w=importlib.util.module_from_spec(spec);spec.loader.exec_module(w)
base=w.HOME;new='d845ce94dfc5-1795209114765623500';old='a5c93a046e3d-1795206418721330800'
e=base/'conversation-verification'/('rollback-d845ce9-'+str(time.time_ns()));e.mkdir(parents=True)
source=base/'acceptance'/new/'data/.runtime/conversations.sqlite'
def state(path):
 with sqlite3.connect('file:'+str(path)+'?mode=ro',uri=True) as d:
  assert d.execute('pragma integrity_check').fetchone()[0]=='ok'
  return {t:d.execute('select * from '+t+' order by 1').fetchall() for t in ['messages','turns','response_artifacts','selection','conversations']}
def encoded(x):return json.dumps(x,default=lambda b:{'hex':b.hex()},sort_keys=True)
def save(name,x):(e/name).write_text(encoded(x),encoding='utf8')
original=state(source);save('original.json',original)
report=P/'FINAL_CONVERSATION_ACCEPTANCE_d845ce9.md';shutil.copy2(report,e/'report-before.md')
user_report=P/'CONVERSATION_ACCEPTANCE_REPORT.txt';user_hash=w.digest(user_report)
for i in [old,new]:
 w.verify_release(base/'releases'/i);shutil.copytree(base/'releases'/i,e/'home/releases'/i)
w.HOME=e/'home';root=w.HOME/'data/.runtime';root.mkdir(parents=True)
with sqlite3.connect('file:'+str(source)+'?mode=ro',uri=True) as a,sqlite3.connect(root/'conversations.sqlite') as b:a.backup(b)
w.atomic(root/'managed-runtime.json',{'synthetic':True});w.atomic(root.parent/'managed-runtime.json',{'synthetic':True})
w.atomic(w.HOME/'state.json',{'current':old,'previous':None})
log=e/'broker.log';actual=w.run;git_calls=[]
def git_only(args,*a,**kw):
 if str(args[0])=='git':git_calls.append(list(map(str,args)));return ''
 return actual(args,*a,**kw)
checks=[]
def check(name):checks.append(name);print('PASS: '+name,flush=True)
try:
 w.broker(w.release_path(old),root,'init',log=log);w.broker(w.release_path(old),root,'check-isolation',log=log)
 assert state(root/'conversations.sqlite')==original
 with patch.object(w,'run',side_effect=git_only):
  w.transition(new);assert w.read(w.HOME/'state.json')['current']==new
  assert state(root/'conversations.sqlite')==original;check('update to exact candidate preserves every original table')
  # Keep a connection open with a committed FULL-synchronous WAL transaction.
  with sqlite3.connect(root/'conversations.sqlite') as db:
   db.execute('pragma wal_autocheckpoint=0');db.execute('pragma synchronous=FULL');c=original['selection'][0][1];now=int(time.time());raw=b'TEST DATA post-update raw response  \n'
   db.execute('insert into turns values(?,?,?,?,?,?,?,?)',('rollback-post-update',c,'create_note','recovered',None,'backend_exit_unknown',None,now))
   for role,content in [('user','TEST DATA post-update request cafe\n  original'),('assistant','TEST DATA post-update raw response  \n')]:
    db.execute('insert into messages(conversation,turn,role,content,model,created) values(?,?,?,?,?,?)',(c,'rollback-post-update',role,content,'synthetic rollback fixture',now))
   db.execute('insert into response_artifacts values(?,?,?)',('rollback-post-update',raw,hashlib.sha256(raw).hexdigest()));db.commit()
   wal_bytes=(root/'conversations.sqlite-wal').stat().st_size;assert wal_bytes>0
   expected=state(root/'conversations.sqlite');save('post-update.json',expected)
   w.transition(old);assert w.read(w.HOME/'state.json')['current']==old
   assert state(root/'conversations.sqlite')==expected
   snapshot=w.HOME/'snapshots'/w.read(w.HOME/'state.json')['snapshot']/'.runtime/conversations.sqlite'
   assert state(snapshot)==expected;check('rollback and snapshot preserve live committed WAL, originals, all turn metadata and raw artifacts')
  w.transition(new);assert state(root/'conversations.sqlite')==expected
  assert w.read(w.HOME/'state.json')['current']==new and not(w.HOME/'transition.json').exists()
  # Real packaged read path on both releases; no inference or task creation.
  for i in [old,new]:
   page=w.broker(w.release_path(i),root,'conversation-history',log=log)
   assert page['conversation']==c and any(m['turn']=='rollback-post-update' for m in page['messages'])
  assert state(root/'conversations.sqlite')==expected;check('forward switch and both packaged readers retain active selection and exact rows')
 assert state(source)==original and w.digest(user_report)==user_hash
 for i in [old,new]:w.verify_release(base/'releases'/i)
 check('original acceptance profile, user report and original release hashes unchanged')
 save('final.json',state(root/'conversations.sqlite'))
 save('result.json',{'status':'PASS','candidate':new,'rollback_target':old,'checks':checks,'original_messages':len(original['messages']),'final_messages':len(expected['messages']),'wal_bytes_before_rollback':wal_bytes,'git_calls_mocked':git_calls,'limits':'Synthetic copied profile and injected post-update transaction, real controller/snapshots/leases/brokers/AppContainer; only Git movement mocked; no daily promotion, model inference or limits changed'})
finally:
 w.broker(w.release_path(new),root,'cleanup-profiles',log=log)
print('EVIDENCE: '+str(e),flush=True)
