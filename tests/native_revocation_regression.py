from pathlib import Path
import subprocess,json,time,sqlite3,hashlib
P=Path.cwd();S=P/'.checkpoints/usability-v3';root=S/'.checkpoints'/('revocation-regression-'+str(time.time_ns()));exe=S/'target/release/adaptive-runtime.exe';logs=[]
def call(*args,expected=0):
 r=subprocess.run([str(exe),'--root',str(root),*args],capture_output=True,text=True,timeout=30);logs.append({'args':args,'exit':r.returncode,'stdout':r.stdout,'stderr':r.stderr});assert r.returncode==expected,(args,r.stdout,r.stderr);return json.loads(r.stdout) if expected==0 and r.stdout else None
call('init');call('check-isolation')
request=json.dumps({'shell':'cmd','command':'echo ASTRA-REVOKED-MUST-NOT-RUN','directory':'C:\\Windows\\System32','timeout_seconds':10})
for ident,approved in [('pending',False),('approved',True)]:
 call('terminal-propose',ident,request)
 if approved:call('approve',ident)
 call('revoke',ident);before=call('status',ident);call('approve',ident,expected=1);call('run',ident,expected=1);assert before==call('status',ident)
 assert before['state']=='revoked' and before['revoked'] and before['receipt'] is None
 db=sqlite3.connect((root/'state.sqlite').as_uri()+'?mode=ro',uri=True);events=[x[0] for x in db.execute('select kind from events where task=?',(ident,))];db.close();assert 'started' not in events and events.count('owner_approved')==int(approved)
call('terminal-propose','fresh',request);assert call('approve','fresh')['state']=='approved';call('revoke','fresh');call('cleanup-profiles')
report={'status':'PASS','scope':'isolated real broker regression; not native acceptance','broker_sha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'root':str(root),'checks':['pending revocation cannot be undone','approved revocation cannot be undone','approve/run failures leave receipt and ledger state unchanged','no execution-start event','fresh proposal ID can still be approved'],'calls':logs};(P/'evidence/native-revocation-regression.json').write_text(json.dumps(report,indent=2));print('PASS')
