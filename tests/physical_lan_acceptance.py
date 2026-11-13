"""Owner-authorized physical Pi health read, using a fresh candidate broker ledger.
No service deployment, authentication enrollment, or remote writes.
"""
import hashlib,json,sqlite3,subprocess,time,urllib.request
from pathlib import Path
P=Path(__file__).resolve().parents[1];EXE=P/'.checkpoints/build/release/adaptive-runtime.exe'
ROOT=P/'.checkpoints'/('physical-lan-'+str(time.time_ns()))
URL='http://192.168.1.105:8765/health.json';ENDPOINT='authorized-pi-health'
OUT=P/'evidence/physical-lan-acceptance.json';n=0
report={'status':'PARTIAL','classification':'real authorized LAN target; not loopback or simulator',
 'url':URL,'runtime':str(ROOT),'broker_sha256':hashlib.sha256(EXE.read_bytes()).hexdigest(),
 'previous_user_report':'SSH authentication and PowerShell HTTP GET passed; not counted as this harness evidence',
 'architecture':'Existing narrow host HTTP broker. AppContainer worker network permission remains denied.', 'checks':[]}
def save():OUT.write_text(json.dumps(report,indent=2)+'\n')
def call(*args,expected=0):
 p=subprocess.run([str(EXE),'--root',str(ROOT),*args],capture_output=True,text=True,encoding='utf-8',timeout=60)
 if expected is not None: assert p.returncode==expected,(args,p.stdout,p.stderr)
 return p
def value(*args):return json.loads(call(*args).stdout)
def proposal(action,body,approve=True):
 global n;n+=1;id='physical-lan-'+str(n)
 value('tool-propose',id,action,json.dumps(body))
 if approve:value('approve',id)
 return id
def run(label,action,body,approve=True,expected=0):
 id=proposal(action,body,approve);p=call('run',id,expected=expected);t=value('status',id)
 report['checks'].append({'label':label,'task':t,'exit':p.returncode,'error':p.stderr.strip()});save();return t
try:
 report['init']=value('init');report['isolation']=value('check-isolation');save()
 run('exact read-only registration','endpoint_register',{'id':ENDPOINT,'kind':'lan_device','base_url':'http://192.168.1.105:8765','authenticated':False,'operations':[{'method':'GET','path':'/health.json'}]})
 run('unapproved GET denied','endpoint_call',{'endpoint':ENDPOINT,'path':'/health.json'},False,1)
 t=run('real broker GET','endpoint_call',{'endpoint':ENDPOINT,'path':'/health.json'})
 receipt=json.loads(t['receipt']);result=receipt['result'];body=result['text'];parsed=json.loads(body)
 assert result['status']==200 and result['url']==URL and receipt['request_digest']==t['digest']
 report['retrieval']={'status':'VERIFIED','json':parsed,'text_sha256':hashlib.sha256(body.encode()).hexdigest(),'source':result}
 # Separate independent request: not substituted for the Astra request above.
 opener=urllib.request.build_opener(urllib.request.ProxyHandler({}))
 with opener.open(URL,timeout=10) as response: raw=response.read(1024*1024+1)
 assert len(raw)<=1024*1024
 report['independent_reference']={'client':'Python urllib direct GET, no proxy','raw_sha256':hashlib.sha256(raw).hexdigest(),'same_bytes':raw==body.encode(),'same_json':json.loads(raw)==parsed}
 assert report['independent_reference']['same_bytes'],'response changed between broker and reference requests; investigate before integrity acceptance'
 # All negative requests are expected to be blocked locally, never remote writes.
 for label,body2 in [('POST denied',{'method':'POST','path':'/health.json'}),('DELETE denied',{'method':'DELETE','path':'/health.json'}),('different path denied',{'path':'/not-authorized'}),('origin escape denied',{'path':'http://127.0.0.1:8765/health.json'})]:
  denied=run(label,'endpoint_call',{'endpoint':ENDPOINT,**body2},expected=1)
  assert denied['state']=='failed'
 # A single real read cancellation race; fast completion is not a cancellation pass.
 id=proposal('endpoint_call',{'endpoint':ENDPOINT,'path':'/health.json'})
 child=subprocess.Popen([str(EXE),'--root',str(ROOT),'run',id],stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True,encoding='utf-8')
 begin=time.monotonic();cancel=call('cancel-task',id,expected=None)
 stdout,stderr=child.communicate(timeout=10);t=value('status',id)
 report['cancellation']={'task':t,'cancel_exit':cancel.returncode,'cancel_stderr':cancel.stderr,'run_exit':child.returncode,'run_stderr':stderr,'elapsed_seconds':time.monotonic()-begin,
  'status':'VERIFIED' if t['state']=='outcome_unknown' and json.loads(t['receipt'] or '{}').get('cancelled') else 'NOT VERIFIED: request completed before cancellation could terminate it',
  'server_inflight_observed':False}
 run('endpoint revocation','endpoint_revoke',{'endpoint':ENDPOINT})
 denied=run('fresh GET denied after endpoint revocation','endpoint_call',{'endpoint':ENDPOINT,'path':'/health.json'},expected=1)
 assert 'endpoint disabled or not registered' in json.loads(denied['receipt'])['error']
 before=value('status');events=value('events');value('recover');after=value('status')
 assert before==after
 db=sqlite3.connect(f'file:{ROOT.as_posix()}/state.sqlite?mode=ro',uri=True)
 assert db.execute('PRAGMA quick_check').fetchone()[0]=='ok';db.close()
 report['durability']={'status':'VERIFIED','separate_process_reload_and_recover_unchanged':True,'sqlite_quick_check':'ok','tasks':after,'events':events}
 report['permissions']='VERIFIED broker denials; server access log not collected, so no independent server-side proof of absence'
 report['remaining']=['Controlled delayed GET and server-side request log to prove in-flight cancellation','Authenticated HTTPS service and safe reversible write/readback','Independent server logs for denied operations and disconnection recovery']
 report['read_only_status']='VERIFIED retrieval, exact method/path denials, revocation, stable response bytes and durable receipts; cancellation incomplete'
except Exception as e:
 report['failure']=str(e);raise
finally:
 try:
  if ROOT.exists() and any(e['id']==ENDPOINT and e['active'] for e in value('endpoints')):
   run('cleanup revocation','endpoint_revoke',{'endpoint':ENDPOINT})
 except Exception as e:report['cleanup_error']=str(e)
 save()
print(json.dumps({k:report[k] for k in ['status','read_only_status','cancellation','remaining']},indent=2))
