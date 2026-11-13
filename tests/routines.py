import json,subprocess,time,sqlite3
from pathlib import Path
P=Path(__file__).resolve().parents[1];ROOT=P/'.checkpoints/routines';EXE=P/'target/debug/adaptive-runtime.exe';ID='r'+str(time.time_ns())
def call(*args):
 p=subprocess.run([str(EXE),'--root',str(ROOT),*args],capture_output=True,text=True,timeout=20)
 assert p.returncode==0,p.stderr
 return json.loads(p.stdout)
call('init');call('check-isolation')
definition={'id':ID,'first_run':int(time.time())-1000,'interval_seconds':60,'authorize_reads':True,'steps':[{'action':'create_note','content':'scheduled note must require fresh approval'}]}
call('tool-propose',ID,'routine_save',json.dumps(definition));call('approve',ID);call('run',ID)
r=call('routine-tick');tasks=r['dispatched'][0]['tasks'];assert call('status',tasks[0])['state']=='proposed'
assert call('routine-tick')['dispatched']==[]
call('approve',tasks[0]);assert call('run',tasks[0])['state']=='completed'
call('routine-control',ID,'pause');assert not next(r for r in call('routines')['routines'] if r['id']==ID)['active']
call('routine-control',ID,'resume');call('routine-control',ID,'delete')
assert not any(r['id']==ID for r in call('routines')['routines'])
assert any(r['routine']==ID for r in call('routines')['runs'])
fixture=P/'.checkpoints'/('routine-project-'+ID);fixture.mkdir();(fixture/'status.txt').write_text('ready')
project=ID+'project';call('tool-propose',project,'project_register',json.dumps({'project':project,'path':str(fixture)}));call('approve',project);call('run',project)
read_id=ID+'reads';definition={'id':read_id,'first_run':int(time.time())-1,'interval_seconds':60,'authorize_reads':True,'max_read_retries':2,'steps':[{'action':'project_read','content':json.dumps({'project':project,'path':'status.txt'})}]}
call('tool-propose',read_id,'routine_save',json.dumps(definition));call('approve',read_id);call('run',read_id)
r=call('routine-tick');assert call('status',r['dispatched'][0]['tasks'][0])['state']=='completed'
call('routine-control',read_id,'pause')
event_id=ID+'event';definition.update(id=event_id,first_run=int(time.time())+3600,event='test-event')
call('tool-propose',event_id,'routine_save',json.dumps(definition));call('approve',event_id);call('run',event_id)
assert call('routine-tick')['dispatched']==[]
r=call('routine-event','test-event');assert call('status',r['dispatched'][0]['tasks'][0])['state']=='completed'
call('routine-control',event_id,'pause')
retry_id=ID+'retry';definition.update(id=retry_id,first_run=int(time.time())-1,event='',steps=[{'action':'project_read','content':json.dumps({'project':project,'path':'missing.txt'})}])
call('tool-propose',retry_id,'routine_save',json.dumps(definition));call('approve',retry_id);call('run',retry_id)
r=call('routine-tick');attempts=r['dispatched'][0]['tasks'];assert len(attempts)==3 and all(call('status',t)['state']=='failed' for t in attempts)
call('routine-control',retry_id,'pause')
report={'status':'PASS','tests':['definition persists across CLI processes','missed schedules coalesced','no duplicate dispatch','consequential step remains unapproved','approved task executes','pause resume delete','history survives deletion','standing scoped read authorization','explicit event trigger','read retries bounded to three attempts']}
(P/'evidence/routines-acceptance.json').write_text(json.dumps(report,indent=2));print(json.dumps(report,indent=2))
