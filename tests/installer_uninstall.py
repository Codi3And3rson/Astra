"""Upgrade, uninstall and reinstall the dedicated Astra test installation."""
from pathlib import Path
import subprocess,os,json,sqlite3,hashlib,ctypes
P=Path(__file__).resolve().parents[1];app=Path(os.environ['LOCALAPPDATA'])/'Programs/Astra';data=Path(os.environ['LOCALAPPDATA'])/'Astra/.runtime'
msi=P/'dist/Astra-0.2.2-x64.msi'
def saved():
 db=sqlite3.connect(data/'state.sqlite');result={t:db.execute(f'SELECT * FROM {t} ORDER BY 1').fetchall() for t in ['tasks','knowledge']};db.close()
 result['outputs']={f.name:hashlib.sha256(f.read_bytes()).hexdigest() for f in (data/'outputs').glob('*.txt')};return result
before=saved();results=[]
for action,name in [('/i','final-upgrade'),('/x','uninstall'),('/i','reinstall')]:
 p=subprocess.run(['msiexec.exe',action,str(msi),'/qn','/norestart','/L*v',str(P/f'evidence/installer-{name}.log')],timeout=180)
 assert p.returncode==0,(name,p.returncode)
 assert saved()==before,'Persistent data changed'
 if action=='/x':
  assert not (app/'adaptive-desktop.exe').exists()
  assert not (data/'bin/adaptive-worker.exe').exists()
  assert not (data.parent/'.model-validation/bin/adaptive-worker.exe').exists()
  db=sqlite3.connect(data/'state.sqlite');assert db.execute("SELECT count(*) FROM meta WHERE key IN ('isolation_verified','model_isolation_verified')").fetchone()[0]==0;db.close()
  assert not (Path(os.environ['APPDATA'])/'Microsoft/Windows/Start Menu/Programs/Astra/Astra.lnk').exists()
 results.append({'test':name,'exit':p.returncode,'data_preserved':True})
(P/'evidence/installer-uninstall.json').write_text(json.dumps(results,indent=2));print(json.dumps(results,indent=2))
