"""Destructive only to installed test program files; user ledger and model preserved."""
from pathlib import Path
import subprocess,os,json,sqlite3,hashlib
P=Path(__file__).resolve().parents[1];app=Path(os.environ['LOCALAPPDATA'])/'Programs/Astra';data=Path(os.environ['LOCALAPPDATA'])/'Astra/.runtime'
def state():
 db=sqlite3.connect(data/'state.sqlite')
 rows={t:db.execute(f'SELECT * FROM {t} ORDER BY 1').fetchall() for t in ['tasks','knowledge']};db.close()
 rows['outputs']={f.name:hashlib.sha256(f.read_bytes()).hexdigest() for f in (data/'outputs').glob('*.txt')}
 return rows
before=state();results=[]
def msi(action,version,log):
 result=subprocess.run(['msiexec.exe',action,str(P/f'dist/Astra-{version}-x64.msi'),'/qn','/norestart','/L*v',str(P/f'evidence/{log}.log')],timeout=180)
 assert result.returncode==0,(action,version,result.returncode)
 assert state()==before,'Persistent task, memory or output changed'
 results.append({'test':log,'exit':result.returncode,'data_preserved':True})
target=(app/'backend/llama-common.dll').resolve();assert target.is_relative_to(app.resolve()) and target.is_file()
expected=hashlib.sha256(target.read_bytes()).hexdigest();target.unlink()
msi('/fa','0.2.0','installer-repair');assert hashlib.sha256(target.read_bytes()).hexdigest()==expected
msi('/i','0.2.1','installer-upgrade');assert (app/'astra-install.json').read_text().find('0.2.1')>=0
(P/'evidence/installer-lifecycle.json').write_text(json.dumps(results,indent=2));print(json.dumps(results,indent=2))
