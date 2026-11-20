"""Real specialist/AppContainer acceptance on synthetic data; never daily runtime."""
import json, os, sqlite3, subprocess, time
from pathlib import Path
P=Path(__file__).resolve().parents[1]
EXE=P/'target/release/adaptive-runtime.exe'
ROOT=P/'.checkpoints'/('intelligence-'+str(time.time_ns()))
FIX=ROOT.with_name(ROOT.name+'-project');FIX.mkdir(parents=True)
MANIFEST=Path(os.environ.get('ASTRA_INTELLIGENCE_MANIFEST',str(Path.home()/'AstraLocal/capabilities/intelligence-v1/manifest.json')))
n=0

def call(*args,expected=0):
    p=subprocess.run([str(EXE),'--root',str(ROOT),*args],capture_output=True,text=True,encoding='utf-8',timeout=180)
    assert p.returncode==expected,(args,p.stdout,p.stderr)
    return json.loads(p.stdout) if p.stdout else None

def run(op, expected=0, **kwargs):
    global n
    n+=1; id='specialist-'+str(n)
    print('Checking '+op,flush=True)
    call('tool-propose',id,'intelligence',json.dumps(dict(operation=op,**kwargs)))
    call('run',id,expected=1) # proposal cannot grant its own authority
    call('approve',id)
    result=call('run',id,expected=expected)
    if expected: return
    assert result['state']=='completed',result
    replay=call('run',id);assert replay==result
    return json.loads(result['receipt'])['result']

def main():
    call('init');call('check-isolation')
    try:
        assert not call('intelligence-status')['configured']
        bad=json.loads(MANIFEST.read_text());bad['assets']['intelligence_worker.py']='0'*64
        tampered=ROOT/'tampered-manifest.json';tampered.write_text(json.dumps(bad))
        call('configure-intelligence',str(tampered),expected=1)
        call('configure-intelligence',str(MANIFEST))
        assert call('intelligence-status')['configured']
        assert run('math',data={'expression':'x**3 + 1/3','operation':'differentiate'})['result']=='3*x**2'
        assert run('math',data={'expression':'1/3 + 1/6','operation':'simplify'})['result']=='1/2'
        run('math',data={'expression':"__import__('os').system('whoami')",'operation':'simplify'},expected=1)
        assert run('graph',data={'edges':[['a','b'],['b','c']],'source':'a','target':'c'})['path']==['a','b','c']
        assert run('data',data={'rows':[{'v':2},{'v':4},{'v':6}],'column':'v'})['mean']==4
        (FIX/'sample.py').write_text('class Example:\n    def method(self):\n        return 42\n',encoding='utf-8')
        (FIX/'sample.md').write_text('# Synthetic\nA document for offline testing.',encoding='utf-8')
        (FIX/'sample.csv').write_text('v\n10\n20\n30\n',encoding='utf-8')
        # Construct a tiny real PDF without requiring host document libraries.
        objects=[b'<< /Type /Catalog /Pages 2 0 R >>',b'<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
                 b'<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>',
                 b'<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>']
        stream=b'BT /F1 12 Tf 20 150 Td (Synthetic PDF evidence) Tj ET'
        objects.append(b'<< /Length '+str(len(stream)).encode()+b' >>\nstream\n'+stream+b'\nendstream')
        pdf=b'%PDF-1.4\n';offsets=[]
        for i,obj in enumerate(objects): offsets.append(len(pdf));pdf+=str(i+1).encode()+b' 0 obj\n'+obj+b'\nendobj\n'
        xref=len(pdf);pdf+=b'xref\n0 6\n0000000000 65535 f \n'+b''.join(f'{x:010d} 00000 n \n'.encode() for x in offsets)
        pdf+=f'trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF'.encode();(FIX/'sample.pdf').write_bytes(pdf)
        bundle=Path(json.loads(MANIFEST.read_text())['root'])
        subprocess.run([str(bundle/'python.exe'),'-I','-B','-c',
                        'import pyarrow as a, pyarrow.parquet as p, sys; p.write_table(a.table({"v":[2,4,6]}),sys.argv[1])',str(FIX/'sample.parquet')],check=True)
        call('tool-propose','project','project_register',json.dumps({'project':'fixture','path':str(FIX)}));call('approve','project');call('run','project')
        result=run('code',project='fixture',path='sample.py')
        assert {x['name'] for x in result['symbols']} >= {'Example','method'},result
        assert 'Synthetic' in run('document',project='fixture',path='sample.md')['markdown']
        assert 'Synthetic PDF evidence' in run('document',project='fixture',path='sample.pdf')['pages'][0]['text']
        assert run('data',project='fixture',path='sample.csv',data={'column':'v'})['sum']==60
        assert run('data',project='fixture',path='sample.parquet',data={'column':'v'})['mean']==4
        assert run('search',project='fixture',query='return')['matches'][0]['line']==3
        assert run('search',project='fixture',query=r'ret.rn\s+\d+')['matches'][0]['line']==3
        call('tool-propose','traversal','intelligence',json.dumps({'operation':'code','project':'fixture','path':'../secret.py'}),expected=1)
        for id,content in [('car','The automobile requires a replacement battery.'),('food','The recipe calls for flour and butter.')]:
            call('propose',id,content);call('approve',id);call('run',id)
        assert run('memory_index')['indexed']==2
        result=run('memory_search',query='How can I fix my car?')
        assert result['matches'][0]['task']=='car',result
        assert 'vector' not in result['matches'][0]
        call('propose','new','A new note makes the index incomplete.');call('approve','new');call('run','new')
        run('memory_search',query='new information',expected=1)
        call('tool-propose','revoke-project','project_revoke',json.dumps({'project':'fixture'}));call('approve','revoke-project');call('run','revoke-project')
        run('code',project='fixture',path='sample.py',expected=1)
        call('tool-propose','revoke-task','intelligence',json.dumps({'operation':'math','data':{'expression':'1','operation':'simplify'}}))
        call('approve','revoke-task');call('revoke','revoke-task');call('run','revoke-task',expected=1)
        call('tool-propose','cancel-specialist','intelligence',json.dumps({'operation':'math','data':{'expression':'x**2','operation':'integrate'}}))
        call('approve','cancel-specialist')
        process=subprocess.Popen([str(EXE),'--root',str(ROOT),'run','cancel-specialist'],stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
        try:
            for _ in range(100):
                if call('status','cancel-specialist')['state']=='started': break
                time.sleep(.05)
            call('cancel-task','cancel-specialist')
            stdout,stderr=process.communicate(timeout=60)
            assert process.returncode!=0 and 'cancel' in stderr,(stdout,stderr)
        finally:
            if process.poll() is None: process.kill();process.wait()
        with sqlite3.connect(ROOT/'state.sqlite') as db:
            assert db.execute('SELECT COUNT(*) FROM sandbox_grants').fetchone()[0]==0
        report={'status':'PASS','synthetic_root':str(ROOT),'cases':['actual AppContainer probe','manifest tampering rejected','exact approval required','symbolic exact arithmetic','Python injection rejected','graph path','DuckDB aggregation','Tree-sitter syntax','Markdown and PDF conversion','CSV and Parquet analysis','regex line search','path traversal denied','BGE semantic ranking','persistent model-bound vectors','stale index denied','project revocation','task revocation','owner cancellation','no replay','temporary grants removed']}
        (P/'evidence/intelligence-acceptance.json').write_text(json.dumps(report,indent=2));print(json.dumps(report,indent=2))
    finally: call('cleanup-profiles')

if __name__=='__main__':main()
