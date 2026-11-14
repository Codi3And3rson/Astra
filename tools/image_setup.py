"""Explicit initial online asset setup; inference and the release pipeline stay offline.

Default output is an isolated validation directory, never the daily data tree.
"""
import argparse
import hashlib
import json
from pathlib import Path
import urllib.request
import zipfile

TAG='master-1094-3bad892'
MODEL_COMMIT='228d79cb20811466f5c5710aa91f05dabd0b8a14'
MODEL='DreamShaper_8_pruned.safetensors'
MODEL_SHA='879db523c30d3b9017143d56705015e15a2cb5628762c11d086fed9538abd7fd'

def sha(path):
    with Path(path).open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()

def manifest(assets,model=None):
    assets=Path(assets).resolve();backend=assets/'vulkan/sd-cli.exe';model=Path(model or assets/MODEL).resolve()
    if model.suffix.lower() not in ('.safetensors','.gguf'):raise ValueError('Use a compatible safetensors or GGUF checkpoint')
    files=[backend,*sorted((assets/'vulkan').glob('*.dll')),model]
    return dict(version=1,name='DreamShaper 8' if sha(model)==MODEL_SHA else model.stem,
        backend=str(backend),model=str(model),assets=[dict(path=str(p),sha256=sha(p)) for p in files],
        backend_source='https://github.com/leejet/stable-diffusion.cpp/releases/tag/'+TAG,
        model_source='https://huggingface.co/Lykon/DreamShaper/tree/'+MODEL_COMMIT,
        profile=dict(context=2048,threads=8,max_tokens=128,gpu_layers=0,memory_mib=12288,deadline_seconds=300,qwen35=False))

def download(assets):
    assets.mkdir(parents=True,exist_ok=True)
    archive='sd-master-3bad892-bin-win-vulkan-x64.zip'
    release=json.load(urllib.request.urlopen('https://api.github.com/repos/leejet/stable-diffusion.cpp/releases/tags/'+TAG))
    asset=next(x for x in release['assets'] if x['name']==archive)
    target=assets/'vulkan.zip'
    if not target.exists():urllib.request.urlretrieve(asset['browser_download_url'],target)
    expected=asset.get('digest')
    if expected and expected!='sha256:'+sha(target):raise ValueError('Backend archive hash mismatch')
    with zipfile.ZipFile(target) as z:
        for item in z.infolist():
            dest=(assets/'vulkan'/item.filename).resolve()
            if not dest.is_relative_to((assets/'vulkan').resolve()):raise ValueError('Unsafe archive')
        z.extractall(assets/'vulkan')
    model=assets/MODEL
    if not model.exists():urllib.request.urlretrieve(f'https://huggingface.co/Lykon/DreamShaper/resolve/{MODEL_COMMIT}/{MODEL}',model)
    if sha(model)!=MODEL_SHA:raise ValueError('DreamShaper 8 hash mismatch')
    (assets/'provenance.json').write_text(json.dumps(dict(backend_tag=TAG,archive_sha256=sha(target),publisher_digest=expected,model_sha256=MODEL_SHA),indent=2))
    return manifest(assets)

if __name__=='__main__':
    parser=argparse.ArgumentParser(__doc__)
    parser.add_argument('action',choices=['download','manifest'])
    parser.add_argument('--assets',type=Path,default=Path.home()/'AstraLocal/image-validation/assets')
    parser.add_argument('--model',type=Path)
    args=parser.parse_args()
    value=download(args.assets) if args.action=='download' else manifest(args.assets,args.model)
    path=args.assets/'image-model.json';path.write_text(json.dumps(value,indent=2),encoding='utf-8');print(path)
