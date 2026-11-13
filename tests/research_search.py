import json,subprocess,time
from pathlib import Path
P=Path(__file__).resolve().parents[1];ROOT=P/'.checkpoints/research-search';EXE=P/'target/debug/adaptive-runtime.exe';ID='search'+str(time.time_ns())
def call(*args):
 p=subprocess.run([str(EXE),'--root',str(ROOT),*args],capture_output=True,text=True,encoding='utf-8',timeout=65)
 assert p.returncode==0,p.stderr
 return json.loads(p.stdout)
call('init');call('check-isolation')
config={'id':ID,'kind':'search','base_url':'https://en.wikipedia.org','operations':[{'method':'GET','path':'/w/api.php'}]}
call('tool-propose',ID,'endpoint_register',json.dumps(config));call('approve',ID);call('run',ID)
query=ID+'query';call('tool-propose',query,'research_search',json.dumps({'endpoint':ID,'path':'/w/api.php','query':'AppContainer'}));call('approve',query)
report={'provider':'Wikipedia MediaWiki search','task':query}
try:
 result=call('run',query);receipt=json.loads(result['receipt']);data=json.loads(receipt['result']['text']);assert 'query' in data and 'search' in data['query'];report.update(status='PASS',result_count=len(data['query']['search']))
except Exception as error:report.update(status='INCOMPLETE',error=str(error))
(P/'evidence/research-search.json').write_text(json.dumps(report,indent=2));print(json.dumps(report,indent=2));assert report['status']=='PASS'
