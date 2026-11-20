"""Administrative MSI extraction and isolated payload lifecycle, not a clean install."""
import hashlib,json,subprocess,time,sys
from pathlib import Path
P=Path(__file__).resolve().parents[1];PAYLOAD=Path(sys.argv[1]) if len(sys.argv)>1 else P/'.checkpoints/msi-extract-0.3.0/Programs/Astra';ROOT=P/'.checkpoints/payload-runtime';EXE=PAYLOAD/'adaptive-runtime.exe';ID='payload'+str(time.time_ns())
def digest(p):return hashlib.file_digest(p.open('rb'),'sha256').hexdigest()
hashes={}
for name,source in [('adaptive-runtime.exe',P/'.checkpoints/build/release'),('adaptive-worker.exe',P/'.checkpoints/build/release'),('adaptive-desktop.exe',P/'.checkpoints/desktop-build/release')]:
 hashes[name]=digest(PAYLOAD/name);assert hashes[name]==digest(source/name)
assert json.loads((PAYLOAD/'astra-install.json').read_text())['version']=='0.3.0'
assert (PAYLOAD/'MicrosoftEdgeWebView2RuntimeInstallerX64.exe').is_file()
for asset in json.loads((PAYLOAD/'backend-catalog.json').read_text()):assert digest(PAYLOAD/'backend'/asset['name'])==asset['sha256']
def call(*args):
 p=subprocess.run([str(EXE),'--root',str(ROOT),*args],capture_output=True,text=True,encoding='utf-8',timeout=40)
 assert p.returncode==0,(args,p.stderr)
 return json.loads(p.stdout) if p.stdout else None
call('init');call('check-isolation');assert {c['id'] for c in call('capabilities')} == {'intelligence','notes','terminal','projects','routines','research','services','devices','integrations'}
call('propose',ID,'Payload lifecycle preserved note');call('approve',ID);call('run',ID)
before=call('status',ID)
call('cleanup-profiles');assert call('status',ID)==before
call('init');call('check-isolation');assert call('status',ID)==before
assert any(m['task']==ID for m in call('recall','Payload lifecycle preserved note'))
terminal=ID+'terminal';call('tool-propose',terminal,'terminal',json.dumps({'shell':'powershell','directory':'C:\\Windows','timeout_seconds':10,'command':"Write-Output 'PACKAGED-PS-OK'"}));call('approve',terminal)
r=call('run',terminal);assert 'PACKAGED-PS-OK' in json.loads(r['receipt'])['stdout']
call('cleanup-profiles')
report={'status':'PASS_PAYLOAD_ONLY','classification':'administrative MSI extraction; no installation or upgrade of working application','hashes':hashes,'tests':['MSI payload matches optimized builds','pinned backend hashes','offline WebView2 installer included','extracted broker isolation','packaged PowerShell host execution','cleanup and reinitialization preserve notes and history'],'not_verified':['clean Windows install','missing WebView2 installation','MSI upgrade/uninstall','physical low-memory machine']}
(P/'evidence/candidate-payload.json').write_text(json.dumps(report,indent=2));print(json.dumps(report,indent=2))
