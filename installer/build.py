"""Build per-user MSI. Runtime data/model weights are never installer components."""
from pathlib import Path
import json,shutil,subprocess,uuid,sys,hashlib,argparse
from xml.sax.saxutils import escape
P=Path(__file__).resolve().parents[1]
parser=argparse.ArgumentParser();parser.add_argument('version',nargs='?',default='0.2.2');parser.add_argument('--runtime-dir',type=Path,default=P/'target/release');parser.add_argument('--desktop-dir',type=Path,default=P/'desktop/target/release');parser.add_argument('--stage-dir',type=Path);parser.add_argument('--output-dir',type=Path,default=P/'dist');args=parser.parse_args();version=args.version
assert len(version.split('.'))==3 and all(p.isdigit() for p in version.split('.'))
stage=args.stage_dir or P/'.bootstrap'/('package-'+version);stage.mkdir(parents=True,exist_ok=True)
for src,name in [(args.desktop_dir/'adaptive-desktop.exe','adaptive-desktop.exe'),(args.runtime_dir/'adaptive-runtime.exe','adaptive-runtime.exe'),(args.runtime_dir/'adaptive-worker.exe','adaptive-worker.exe'),(P/'.bootstrap/MicrosoftEdgeWebView2RuntimeInstallerX64.exe','MicrosoftEdgeWebView2RuntimeInstallerX64.exe')]:shutil.copy2(src,stage/name)
(stage/'astra-install.json').write_text(json.dumps({'version':version,'data':'%LOCALAPPDATA%/Astra','model_included':False}))
(stage/'backend').mkdir(exist_ok=True)
catalog=json.loads((P/'evidence/qwen35/backend-catalog.json').read_text())
for a in catalog:
 src=P/'vendor/llama-b12110'/a['name']
 assert hashlib.file_digest(src.open('rb'),'sha256').hexdigest()==a['sha256']
 shutil.copy2(src,stage/'backend'/a['name'])
(stage/'licenses').mkdir(exist_ok=True)
for source,name in [('vendor/LICENSE-llama.txt','llama-MIT.txt'),('vendor/llama-b12110/LICENSE-LLVM-OpenMP','LLVM-OpenMP.txt'),('evidence/qwen35/LICENSE','Qwen-Apache-2.0.txt')]:shutil.copy2(P/source,stage/'licenses'/name)
shutil.copy2(P/'evidence/qwen35/backend-catalog.json',stage/'backend-catalog.json')
out=args.output_dir;out.mkdir(parents=True,exist_ok=True)
ns=uuid.UUID('c2ac4160-a67b-46fc-b810-9706f79284a5');components=[];files={}
def tree(folder,relative=''):
 xml=''
 for item in sorted(folder.iterdir()):
  rel=f'{relative}/{item.name}'
  ident='C'+uuid.uuid5(ns,rel).hex
  if item.is_dir():xml+=f'<Directory Id="D{ident}" Name="{escape(item.name)}">'+tree(item,rel)+'</Directory>'
  else:
   components.append(ident);files[item.name]=ident
   xml+=f'<Component Id="{ident}" Guid="{uuid.uuid5(ns,rel)}" Win64="yes"><File Id="F{ident}" Source="{escape(str(item))}" KeyPath="no" /><RegistryValue Root="HKCU" Key="Software\\Astra\\Components" Name="{ident}" Type="integer" Value="1" KeyPath="yes" /><RemoveFolder Id="R{ident}" On="uninstall" /></Component>'
 return xml
payload=tree(stage)
desktop=files['adaptive-desktop.exe'];broker=files['adaptive-runtime.exe'];webview=files['MicrosoftEdgeWebView2RuntimeInstallerX64.exe']
text=f'''<?xml version="1.0" encoding="UTF-8"?>
<Wix xmlns="http://schemas.microsoft.com/wix/2006/wi">
<Product Id="{uuid.uuid5(ns,version)}" Name="Astra" Language="1033" Version="{version}" Manufacturer="Astra Local" UpgradeCode="{ns}">
<Package InstallerVersion="500" Compressed="yes" InstallScope="perUser" InstallPrivileges="limited" Platform="x64" Description="Astra private local intelligence" />
<MajorUpgrade DowngradeErrorMessage="A newer version of Astra is installed." Schedule="afterInstallInitialize" />
<MediaTemplate EmbedCab="yes" CompressionLevel="low" />
<Property Id="WINDOWS_BUILD"><RegistrySearch Id="WindowsBuild" Root="HKLM" Key="SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion" Name="CurrentBuildNumber" Type="raw" Win64="yes" /></Property><Condition Message="Astra requires 64-bit Windows 11 or later.">Installed OR (VersionNT64 AND WINDOWS_BUILD &gt;= 22000)</Condition>

<Icon Id="AstraIcon" SourceFile="{P/'desktop/icons/icon.ico'}" /><Property Id="ARPPRODUCTICON" Value="AstraIcon" />
<Property Id="WEBVIEW_MACHINE"><RegistrySearch Id="WebViewMachine" Root="HKLM" Key="SOFTWARE\\Microsoft\\EdgeUpdate\\Clients\\{{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}}" Name="pv" Type="raw" Win64="no" /></Property>
<Property Id="WEBVIEW_USER"><RegistrySearch Id="WebViewUser" Root="HKCU" Key="Software\\Microsoft\\EdgeUpdate\\Clients\\{{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}}" Name="pv" Type="raw" /></Property>
<Directory Id="TARGETDIR" Name="SourceDir"><Directory Id="LocalAppDataFolder"><Directory Id="Programs" Name="Programs"><Directory Id="INSTALLFOLDER" Name="Astra">{payload}</Directory></Directory></Directory>
<Directory Id="ProgramMenuFolder"><Directory Id="AstraMenu" Name="Astra"><Component Id="Shortcut" Guid="{uuid.uuid5(ns,'shortcut')}" Win64="yes">
<Shortcut Id="StartMenu" Name="Astra" Target="[INSTALLFOLDER]adaptive-desktop.exe" WorkingDirectory="INSTALLFOLDER" Icon="AstraIcon" />
<RemoveFolder Id="RemoveMenu" On="uninstall" /><RemoveFolder Id="RemoveProgramsIfEmpty" Directory="Programs" On="uninstall" /><RegistryValue Root="HKCU" Key="Software\\Astra" Name="Installed" Type="integer" Value="1" KeyPath="yes" />
</Component></Directory></Directory></Directory>
<Feature Id="Main" Title="Astra" Level="1">{''.join(f'<ComponentRef Id="{c}" />' for c in components)}<ComponentRef Id="Shortcut" /></Feature>
<CustomAction Id="InstallWebView" FileKey="F{webview}" ExeCommand="/silent /install" Execute="deferred" Return="check" Impersonate="yes" />
<CustomAction Id="CleanupProfiles" FileKey="F{broker}" ExeCommand='--root "[LocalAppDataFolder]Astra\\.runtime" cleanup-profiles' Execute="deferred" Return="check" Impersonate="yes" />
<CustomAction Id="CleanupValidation" FileKey="F{broker}" ExeCommand='--root "[LocalAppDataFolder]Astra\\.model-validation" cleanup-profiles' Execute="deferred" Return="check" Impersonate="yes" />
<InstallExecuteSequence>
<Custom Action="InstallWebView" After="InstallFiles">NOT REMOVE AND NOT WEBVIEW_MACHINE AND NOT WEBVIEW_USER</Custom>
<Custom Action="CleanupValidation" Before="CleanupProfiles">REMOVE="ALL" AND NOT UPGRADINGPRODUCTCODE</Custom>
<Custom Action="CleanupProfiles" Before="RemoveFiles">REMOVE="ALL" AND NOT UPGRADINGPRODUCTCODE</Custom>
</InstallExecuteSequence>
<UIRef Id="WixUI_InstallDir" /><Property Id="WIXUI_INSTALLDIR" Value="INSTALLFOLDER" />
<WixVariable Id="WixUILicenseRtf" Value="{P/'installer/License.rtf'}" />
<Property Id="WIXUI_EXITDIALOGOPTIONALCHECKBOXTEXT" Value="Launch Astra" />
<Property Id="WIXUI_EXITDIALOGOPTIONALCHECKBOX" Value="1" />
<Property Id="WixShellExecTarget" Value="[#F{desktop}]" />
<CustomAction Id="LaunchAstra" BinaryKey="WixCA" DllEntry="WixShellExec" Impersonate="yes" />
<UI><Publish Dialog="ExitDialog" Control="Finish" Event="DoAction" Value="LaunchAstra">WIXUI_EXITDIALOGOPTIONALCHECKBOX = 1 AND NOT Installed</Publish></UI>
</Product></Wix>'''
wxs=out/f'Astra-{version}.wxs';wxs.write_text(text,encoding='utf-8')
wix=P/'.bootstrap/wix'
subprocess.run([str(wix/'candle.exe'),'-nologo','-arch','x64','-out',str(out/f'Astra-{version}.wixobj'),str(wxs)],check=True)
subprocess.run([str(wix/'light.exe'),'-nologo','-ext',str(wix/'WixUIExtension.dll'),'-ext',str(wix/'WixUtilExtension.dll'),'-out',str(out/f'Astra-{version}-x64.msi'),str(out/f'Astra-{version}.wixobj')],check=True)
print(out/f'Astra-{version}-x64.msi')
