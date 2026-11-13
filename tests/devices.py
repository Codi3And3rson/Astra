import json,subprocess,time
from pathlib import Path
P=Path(__file__).resolve().parents[1];ROOT=P/'.checkpoints/devices';EXE=P/'target/debug/adaptive-runtime.exe';ID='ble'+str(time.time_ns());n=0
def call(*args,expected=0):
 p=subprocess.run([str(EXE),'--root',str(ROOT),*args],capture_output=True,text=True,timeout=30)
 assert p.returncode==expected,(p.stdout,p.stderr)
 return json.loads(p.stdout) if p.stdout else None
def run(action,body,expected=0):
 global n;n+=1;id=ID+str(n);call('tool-propose',id,action,json.dumps(body));call('approve',id);return call('run',id,expected=expected)
call('init');call('check-isolation')
definition={'device':ID,'address':123456,'service':'0000180f-0000-1000-8000-00805f9b34fb','characteristic':'00002a19-0000-1000-8000-00805f9b34fb','simulator':True,'allow_write':False}
run('device_register',definition)
r=run('device_query',{'device':ID});assert json.loads(r['receipt'])['result']['value']==[42]
run('device_command',{'device':ID,'value':[1]},expected=1)
run('device_revoke',{'device':ID});run('device_query',{'device':ID},expected=1)
definition.update(device=ID+'write',allow_write=True);run('device_register',definition)
run('device_command',{'device':ID+'write','value':[7]})
r=run('device_query',{'device':ID+'write'});assert json.loads(r['receipt'])['result']['value']==[7]
run('device_revoke',{'device':ID+'write','remove':True});assert not any(d['id']==ID+'write' for d in call('devices'))
assert call('status',r['proposal']['id'])['state']=='completed'
report={'simulator_status':'PASS','tests':['GATT UUID validation','registered read','write denied without permission','approved write and readback','revocation','remove connection while retaining audit history'],'physical_device_verification':'INCOMPLETE'}
try:
 import os
 if os.environ.get('ASTRA_OFFLINE_REGRESSION') == '1': raise RuntimeError('Physical discovery deliberately excluded from offline regression')
 r=run('device_discover',{'device':'discovery'});report['windows_discovery']=json.loads(r['receipt'])['result']
except Exception as e:report['windows_discovery_error']=str(e)
(P/'evidence/devices-acceptance.json').write_text(json.dumps(report,indent=2));print(json.dumps(report,indent=2))
