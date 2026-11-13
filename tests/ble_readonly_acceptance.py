"""Authorized real Xbox GATT reads only. Never pair or submit device commands."""
import json, subprocess, time, hashlib
from pathlib import Path
P=Path(__file__).resolve().parents[1]
EXE=P/'.checkpoints/tls-candidate/runtime/adaptive-runtime.exe'
assert hashlib.sha256(EXE.read_bytes()).hexdigest()=='1a1b6c942d9daaea4ac747b809539f815440e00a08bac49343b8d9b22054884c','staged broker identity changed'
previous=P/'evidence/ble-readonly-acceptance.json'
if previous.exists():
    data=previous.read_bytes()
    archive=previous.with_name('ble-readonly-acceptance-'+hashlib.sha256(data).hexdigest()+'.json')
    if not archive.exists():archive.write_bytes(data)
ROOT=P/'.checkpoints'/('ble-acceptance-'+str(time.time_ns()))
report={'classification':'physical BLE, read-only; no simulator, pairing or writes',
        'runtime':str(ROOT),'broker_sha256':hashlib.sha256(EXE.read_bytes()).hexdigest(),
        'controllers':[], 'status':'PARTIAL'}
serial=0
def call(*args):
    p=subprocess.run([str(EXE),'--root',str(ROOT),*args],capture_output=True,text=True,encoding='utf-8',timeout=90)
    return p
def checked(*args):
    p=call(*args); assert p.returncode==0,(args,p.stderr)
    return json.loads(p.stdout) if p.stdout else None
def task(action,body,approved=True):
    global serial
    serial+=1; id='ble-check-'+str(serial)
    checked('tool-propose',id,action,json.dumps(body))
    if approved: checked('approve',id)
    p=call('run',id); t=checked('status',id)
    return {'action':action,'task':id,'approved':approved,'exit':p.returncode,
            'state':t['state'],'receipt':json.loads(t['receipt']) if t['receipt'] else None,'error':p.stderr.strip()}
checked('init');report['isolation']=checked('check-isolation')
for i,address in enumerate(['74c412b0ebe9','f46ad782b401']):
    device='controller-'+str(i+1); row={'address':address};report['controllers'].append(row)
    try:
        row['register']=task('device_register',{'device':device,'address':int(address,16),'service':'0000180f-0000-1000-8000-00805f9b34fb','characteristic':'00002a19-0000-1000-8000-00805f9b34fb','simulator':False,'allow_write':False})
        row['unapproved_read']=task('device_query',{'device':device},False)
        assert row['unapproved_read']['state']=='proposed' and row['unapproved_read']['exit']!=0
        row['inspect']=task('device_inspect',{'device':device})
        row['read']=task('device_query',{'device':device})
    finally:
        row['revoke']=task('device_revoke',{'device':device})
        row['post_revoke_read']=task('device_query',{'device':device})
        (P/'evidence/ble-readonly-acceptance.json').write_text(json.dumps(report,indent=2)+'\n')
    row['verified']=all(row[k]['state']=='completed' for k in ['register','inspect','read','revoke']) and row['post_revoke_read']['exit']!=0
report['status']='VERIFIED' if any(r.get('verified') for r in report['controllers']) else 'PARTIAL'
report['scope']='At least one authorized real BLE device: register, inspect, read, deny without approval, revoke, deny after revocation'
report['physical_write']='NOT TESTED; not required for this read-only device acceptance scope'
(P/'evidence/ble-readonly-acceptance.json').write_text(json.dumps(report,indent=2)+'\n')
print(json.dumps(report,indent=2))
