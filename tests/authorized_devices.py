"""Owner-authorized loopback service and read-only Xbox BLE tests. Never send GATT writes."""
import http.server,json,subprocess,threading,time,sqlite3
from pathlib import Path
P=Path(__file__).resolve().parents[1];ROOT=P/'.checkpoints/authorized-devices';EXE=P/'target/debug/adaptive-runtime.exe';ID='authorized'+str(time.time_ns());serial=0;logs=[];counter=0
TOKEN='astra-loopback-'+str(time.time_ns())
class Service(http.server.BaseHTTPRequestHandler):
 def handle_request(self,write=False):
  global counter
  authorized=self.headers.get('Authorization')=='Bearer '+TOKEN
  logs.append({'method':self.command,'path':self.path,'authenticated':authorized,'peer':self.client_address[0]})
  if self.path!='/capabilities' and not authorized:self.send_response(401);self.end_headers();return
  if write:counter+=1
  self.send_response(200);self.send_header('Content-Type','application/json');self.end_headers()
  self.wfile.write(json.dumps({'adapter':'Astra loopback test service','counter':counter,'operations':['GET /capabilities','GET /status','POST /command'],'physical_device':False}).encode())
 def do_GET(self):self.handle_request()
 def do_POST(self):self.handle_request(True)
 def log_message(self,*args):pass
service=http.server.ThreadingHTTPServer(('127.0.0.1',0),Service);threading.Thread(target=service.serve_forever,daemon=True).start()
def call(*args,secret=None,expected=0):
 p=subprocess.run([str(EXE),'--root',str(ROOT),*args],input=secret,capture_output=True,text=True,encoding='utf-8',timeout=100)
 assert p.returncode==expected,(args,p.stdout,p.stderr)
 return json.loads(p.stdout) if p.stdout else None
def task(action,body,approve=True):
 global serial;serial+=1;id=ID+str(serial)
 call('tool-propose',id,action,json.dumps(body))
 if approve:call('approve',id)
 p=subprocess.run([str(EXE),'--root',str(ROOT),'run',id],capture_output=True,text=True,encoding='utf-8',timeout=100)
 result=call('status',id);return {'task':id,'action':action,'exit':p.returncode,'state':result['state'],'receipt':json.loads(result['receipt']) if result['receipt'] else None,'error':p.stderr.strip()}
call('init');call('check-isolation')
report={'classification':{'loopback':'real local HTTP service; not physical LAN hardware','BLE':'real authorized controller addresses; read-only; no pairing or writes'},'loopback':[],'controllers':[]}
try:
 base=f'http://127.0.0.1:{service.server_port}';endpoint=ID+'service'
 report['loopback'].append(task('lan_discover',{'urls':[base+'/capabilities']}))
 report['loopback'].append(task('endpoint_register',{'id':endpoint,'kind':'lan_device','base_url':base,'authenticated':True,'operations':[{'method':'GET','path':'/status'},{'method':'POST','path':'/command'}]}))
 report['loopback'].append(task('endpoint_call',{'endpoint':endpoint,'path':'/status'})) # missing credential must fail
 call('credential-set',endpoint,secret=TOKEN)
 report['loopback'].append(task('endpoint_call',{'endpoint':endpoint,'path':'/status'}))
 report['loopback'].append(task('endpoint_call',{'endpoint':endpoint,'method':'POST','path':'/command','body':'{"command":"increment test counter"}'},approve=False))
 assert counter==0
 report['loopback'].append(task('endpoint_call',{'endpoint':endpoint,'method':'POST','path':'/command','body':'{"command":"increment test counter"}'}))
 assert counter==1
 report['loopback'].append(task('endpoint_call',{'endpoint':endpoint,'path':'/forbidden'}))
 report['loopback'].append(task('endpoint_revoke',{'endpoint':endpoint}))
 report['loopback'].append(task('endpoint_call',{'endpoint':endpoint,'path':'/status'}))
 assert [r['state'] for r in report['loopback']]==['completed','completed','failed','completed','proposed','completed','failed','completed','failed']
 report['loopback_status']='PASS';report['service_bind']=base;report['service_requests']=logs
finally:service.shutdown();service.server_close();report['service_stopped']=True
for suffix,address in [('controller1','74c412b0ebe9'),('controller2','f46ad782b401')]:
 device=ID+suffix
 definition={'device':device,'address':int(address,16),'service':'0000180f-0000-1000-8000-00805f9b34fb','characteristic':'00002a19-0000-1000-8000-00805f9b34fb','simulator':False,'allow_write':False}
 registration=task('device_register',definition)
 inspect=task('device_inspect',{'device':device})
 read=task('device_query',{'device':device})
 revoke=task('device_revoke',{'device':device})
 report['controllers'].append({'bluetooth_address':address,'registration':registration,'service_discovery':inspect,'standard_battery_read':read,'revocation':revoke})
report['physical_BLE_status']='PASS_READ_ONLY' if any(c['standard_battery_read']['state']=='completed' for c in report['controllers']) else 'INCOMPLETE'
report['physical_write_status']='NOT_TESTED_NOT_AUTHORIZED'
(P/'evidence/authorized-devices.json').write_text(json.dumps(report,indent=2));print(json.dumps(report,indent=2))
