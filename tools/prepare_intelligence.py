r"""Explicit online provisioning; runtime never downloads. Output is outside daily data.

Run with --destination C:\...\capabilities\intelligence-v1. Retains wheelhouse,
licenses, Python archive and pinned model artifacts for offline reconstruction.
"""
import argparse, hashlib, json, shutil, subprocess, sys, urllib.request, zipfile
from pathlib import Path

PACKAGES = ['numpy', 'onnxruntime', 'tokenizers', 'sqlite-vec', 'tree-sitter',
            'tree-sitter-python', 'tree-sitter-javascript', 'tree-sitter-rust',
            'duckdb', 'networkx', 'sympy', 'markitdown[docx,pptx,xlsx]', 'pdfplumber', 'pyarrow']

def digest(p):
    with p.open('rb') as f: return hashlib.file_digest(f, 'sha256').hexdigest()

def download(url, path):
    if not path.exists():
        temporary=path.with_suffix(path.suffix+'.download')
        with urllib.request.urlopen(url, timeout=120) as r, temporary.open('wb') as f:
            shutil.copyfileobj(r, f)
        temporary.replace(path)

def main():
    ap = argparse.ArgumentParser(); ap.add_argument('--destination', type=Path, required=True)
    ap.add_argument('--offline', action='store_true'); args = ap.parse_args()
    dest = args.destination.resolve(); dest.mkdir(parents=True, exist_ok=True)
    bundle = dest/'bundle'; bundle.mkdir(exist_ok=True)
    wheels = dest/'wheelhouse'; wheels.mkdir(exist_ok=True)
    archive = dest/'python-3.12.10-embed-amd64.zip'
    source_lock=Path(__file__).resolve().parents[1]/'protocols/intelligence-resources.lock.json'
    expected=json.loads(source_lock.read_text()) if source_lock.exists() else None
    if args.offline:
        lock=json.loads((dest/'preservation-lock.json').read_text())
        if digest(archive)!=lock['python']['sha256']: raise ValueError('Python archive hash mismatch')
        if {p.name:digest(p) for p in wheels.glob('*.whl')}!=lock['wheels']: raise ValueError('wheelhouse hash mismatch')
        prior=json.loads((dest/'manifest.json').read_text())
        for name,asset_hash in prior['assets'].items():
            if name.startswith('bge-small-en-v1.5/') and digest(bundle/name)!=asset_hash: raise ValueError('model hash mismatch')
    if not args.offline:
        download('https://www.python.org/ftp/python/3.12.10/python-3.12.10-embed-amd64.zip', archive)
        if expected:
            for name in expected['wheels']:
                if (wheels/name).exists(): continue
                package,version=name.split('-')[:2]
                with urllib.request.urlopen(f'https://pypi.org/pypi/{package}/{version}/json',timeout=60) as r: metadata=json.load(r)
                url=next(x['url'] for x in metadata['urls'] if x['filename']==name)
                download(url,wheels/name)
        else:
            subprocess.run([sys.executable, '-m', 'pip', 'download', '--dest', str(wheels),
                            '--python-version', '3.12', '--platform', 'win_amd64', '--implementation', 'cp',
                            '--abi', 'cp312', '--only-binary=:all:', *PACKAGES], check=True)
    if expected:
        if digest(archive)!=expected['python']['sha256']: raise ValueError('source lock: Python archive mismatch')
        if {p.name:digest(p) for p in wheels.glob('*.whl')}!=expected['wheels']: raise ValueError('source lock: wheelhouse mismatch')
    with zipfile.ZipFile(archive) as z: z.extractall(bundle)
    site = bundle/'site-packages'; site.mkdir(exist_ok=True)
    subprocess.run([sys.executable, '-m', 'pip', 'install', '--no-index', '--find-links', str(wheels),
                    '--target', str(site), '--python-version', '3.12', '--platform', 'win_amd64',
                    '--implementation', 'cp', '--abi', 'cp312', '--only-binary=:all:', '--no-compile',
                    '--no-deps',*[str(p) for p in sorted(wheels.glob('*.whl'))]], check=True)
    (bundle/'python312._pth').write_text('python312.zip\n.\nsite-packages\n', encoding='utf-8')
    model = bundle/'bge-small-en-v1.5'; model.mkdir(exist_ok=True)
    revision_file = dest/'model-source.json'
    if not args.offline:
        if not revision_file.exists():
            if expected: revision=expected['model']['revision']
            else:
                with urllib.request.urlopen('https://huggingface.co/api/models/Xenova/bge-small-en-v1.5', timeout=60) as r:
                    revision = json.load(r)['sha']
            revision_file.write_text(json.dumps({'repository':'Xenova/bge-small-en-v1.5','revision':revision},indent=2))
        revision = json.loads(revision_file.read_text())['revision']
        for name in ['onnx/model_quantized.onnx', 'tokenizer.json', 'config.json', 'README.md']:
            download(f'https://huggingface.co/Xenova/bge-small-en-v1.5/resolve/{revision}/{name}', model/Path(name).name)
        download('https://raw.githubusercontent.com/FlagOpen/FlagEmbedding/master/LICENSE', model/'LICENSE')
        download('https://huggingface.co/BAAI/bge-small-en-v1.5/resolve/main/README.md', model/'BAAI-model-card.md')
    if expected:
        if json.loads(revision_file.read_text())!=expected['model']: raise ValueError('source lock: model revision mismatch')
        for name,sha in expected.get('model_assets',{}).items():
            if digest(model/name)!=sha: raise ValueError('source lock: model asset mismatch')
    worker=Path(__file__).with_name('intelligence_worker.py').read_bytes().replace(b'\r\n',b'\n')
    (bundle/'intelligence_worker.py').write_bytes(worker)
    # pip moves directories from a protected temporary tree. Restore inheritance
    # inside this dedicated bundle so its task-specific AppContainer RX grant works.
    subprocess.run(['icacls',str(bundle),'/inheritance:e','/T','/Q'],check=True,stdout=subprocess.DEVNULL)
    files = sorted(p for p in bundle.rglob('*') if p.is_file())
    manifest = {'version':1, 'root':str(bundle), 'assets':{str(p.relative_to(bundle)).replace('\\','/'):digest(p) for p in files},
                'model_source':json.loads(revision_file.read_text())}
    (dest/'manifest.json').write_text(json.dumps(manifest,indent=2),encoding='utf-8')
    inventory = {'python':{'file':archive.name,'sha256':digest(archive)},
                 'wheels':{p.name:digest(p) for p in sorted(wheels.glob('*.whl'))},'model':manifest['model_source'],
                 'model_assets':{p.name:digest(p) for p in sorted(model.iterdir()) if p.is_file()}}
    (dest/'preservation-lock.json').write_text(json.dumps(inventory,indent=2),encoding='utf-8')
    print(json.dumps({'manifest':str(dest/'manifest.json'),'files':len(files)}))

if __name__ == '__main__': main()
