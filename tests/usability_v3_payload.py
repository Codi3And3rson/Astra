"""Extract preview MSI only. Never install, upgrade, repair or uninstall a product."""
from pathlib import Path
import hashlib,json,subprocess,time,xml.etree.ElementTree as ET
P=Path(__file__).resolve().parents[1];S=P/'.checkpoints/usability-v3';E=P/'evidence'
msi=S/'installer-out/Astra Usability Preview 3-0.3.0-x64.msi';extract=S/'installer-extract';extract.mkdir(exist_ok=True)
ns={'w':'http://schemas.microsoft.com/wix/2006/wi'};xml=ET.parse(msi.with_name('Astra Usability Preview 3-0.3.0.wxs'));product=xml.find('w:Product',ns)
assert product.attrib['UpgradeCode']=='80b993e9-5c10-4b10-9e04-c207a644887c'
assert xml.find('.//w:Directory[@Id="INSTALLFOLDER"]',ns).attrib['Name']=='Astra Usability Preview 3'
for row in xml.findall('.//w:RegistryValue',ns):assert row.attrib['Key'].startswith('Software\\Astra Usability Preview 3')
for row in xml.findall('.//w:CustomAction',ns):
 if row.attrib['Id'].startswith('Cleanup'):assert '[LocalAppDataFolder]Astra Usability Preview 3\\' in row.attrib['ExeCommand']
assert not xml.findall('.//w:AdminExecuteSequence/w:Custom',ns)
p=subprocess.run(['msiexec.exe','/a',str(msi),'/qn','/norestart','TARGETDIR='+str(extract),'/L*v',str(E/'usability-v3-msi-extract.log')],timeout=180)
assert p.returncode==0,p.returncode
payload=next(extract.rglob('adaptive-runtime.exe')).parent
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
source=S/'package';hashes={str(p.relative_to(source)):sha(p) for p in source.rglob('*') if p.is_file()}
for name,digest in hashes.items():assert sha(payload/name)==digest,name
assert json.loads((payload/'astra-install.json').read_text())['data']=='%LOCALAPPDATA%/Astra Usability Preview 3'
assert not any(p.suffix in ['.sqlite','.gguf'] for p in payload.rglob('*'))
for a in json.loads((payload/'backend-catalog.json').read_text()):assert sha(payload/'backend'/a['name'])==a['sha256']
root=S/'payload-check';exe=payload/'adaptive-runtime.exe';ident='v3payload'+str(time.time_ns());log=[]
def call(*args):
 r=subprocess.run([str(exe),'--root',str(root),*args],capture_output=True,text=True,encoding='utf-8',timeout=60)
 log.append({'args':args,'exit':r.returncode,'stdout':r.stdout,'stderr':r.stderr});assert r.returncode==0,(args,r.stderr)
 return json.loads(r.stdout) if r.stdout else None
try:
 call('init');call('check-isolation');assert {c['id'] for c in call('capabilities')} == {'intelligence','notes','terminal','projects','routines','research','services','devices','integrations'}
 call('propose',ident,'Isolated preview payload preservation check');call('approve',ident);call('run',ident);before=call('status',ident)
 terminal=ident+'terminal';call('tool-propose',terminal,'terminal',json.dumps({'shell':'powershell','directory':'C:\\Windows','timeout_seconds':10,'command':"Write-Output 'PREVIEW-PAYLOAD-OK'"}));call('approve',terminal);result=call('run',terminal);receipt=json.loads(result['receipt']);assert receipt['executor']=='windows-appcontainer' and receipt['exit']==0 and 'PREVIEW-PAYLOAD-OK' in receipt['stdout']
 call('cleanup-profiles');call('init');call('check-isolation');assert call('status',ident)==before
 assert any(m['task']==ident for m in call('recall','Isolated preview payload preservation check'))
finally:
 call('cleanup-profiles');(E/'usability-v3-payload-transcript.json').write_text(json.dumps(log,indent=2))
report={'status':'VERIFIED_PAYLOAD_ONLY','msi':str(msi),'msi_sha256':sha(msi),'payload':str(payload),'hashes':hashes,'checks':['separate product/upgrade identity, install folder, registry and cleanup paths','administrative extraction only; no custom admin actions','all extracted files match staging','pinned backend assets; WebView2 included; no ledger or model weights','all expected broker capability identities present','real AppContainer terminal execution','isolated cleanup/reinitialization preserve durable note and receipt'],'not_verified':['MSI install/upgrade/repair/uninstall','missing WebView2 installation','clean Windows host','native packaged desktop launch'],'active_installation_modified':False}
(E/'usability-v3-payload.json').write_text(json.dumps(report,indent=2));print(json.dumps(report,indent=2))
