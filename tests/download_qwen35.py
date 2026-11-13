"""Pinned publisher metadata captured before download. Never changes active configuration."""
import hashlib, json, urllib.request, zipfile
from pathlib import Path
root=Path(__file__).resolve().parents[1]
meta=json.loads((root/'evidence/qwen35/quant.json').read_text())
asset=next(x for x in meta['siblings'] if x['rfilename']=='Qwen3.5-9B-Q4_K_M.gguf')
def download(url,path,expected):
    if path.exists() and hashlib.file_digest(path.open('rb'),'sha256').hexdigest()==expected:
        print('Already verified',path,flush=True);return
    partial=path.with_suffix('.partial')
    h=hashlib.sha256();count=0
    with urllib.request.urlopen(url,timeout=60) as src,partial.open('wb') as dst:
        while chunk:=src.read(4*1024*1024):
            dst.write(chunk);h.update(chunk);count+=len(chunk)
    if h.hexdigest()!=expected: raise ValueError('Download integrity mismatch; partial retained, not activated')
    partial.replace(path); print('Verified',path,count,expected,flush=True)
download(f"https://huggingface.co/unsloth/Qwen3.5-9B-GGUF/resolve/{meta['sha']}/{asset['rfilename']}",root/'models'/asset['rfilename'],asset['lfs']['sha256'])
release=json.loads((root/'evidence/qwen35/release.json').read_text())
v=next(x for x in release['assets'] if x['name']=='llama-b12110-bin-win-vulkan-x64.zip')
archive=root/'.bootstrap/llama-b12110-vulkan.zip'
download(v['browser_download_url'],archive,v['digest'].split(':')[1])
with zipfile.ZipFile(archive) as z:z.extractall(root/'vendor/llama-b12110-vulkan')
